"""Local parser tests. No model response is executed as code."""

from importlib.util import module_from_spec, spec_from_file_location
import json
from pathlib import Path
import unittest


_spec = spec_from_file_location("booleans", Path(__file__).with_name("booleans.py"))
rules = module_from_spec(_spec)
_spec.loader.exec_module(rules)


def pair(left, right="false"):
    return rules.parse(json.dumps([left, right]))


class BooleanRules(unittest.TestCase):
    def rejected(self, *texts):
        for text in texts:
            for args in ((text, "true"), ("false", text)):
                with self.subTest(args=args), self.assertRaises(ValueError):
                    pair(*args)

    def test_fixed_cells(self):
        next_text, event_text, table = pair("((b==13))", "s&&b == 10")
        self.assertEqual((next_text, event_text), ("(b == 13)", "((s) && (b == 10))"))
        want = bytearray(512)
        want[13] = want[256 + 13] = 1
        want[256 + 10] = 2
        self.assertIs(type(table), bytes)
        self.assertEqual(table, want)
        self.assertEqual(pair("!s", "s")[2], bytes([1]) * 256 + bytes([2]) * 256)
        self.assertEqual(pair("true", "true")[2], bytes([3]) * 512)
        self.assertEqual(pair("false", "false")[2], bytes(512))

    def test_comparisons(self):
        # Reference sets, using remainder instead of bitwise masking.
        for relation, accepted in (
            ("<", range(7)), ("<=", range(8)), ("==", {7}),
            ("!=", set(range(256)) - {7}), (">=", range(7, 256)), (">", range(8, 256)),
        ):
            with self.subTest(relation=relation):
                table = pair(f"b{relation}7", f"( b & 15 ) {relation} 7")[2]
                row = bytes((x in accepted) + 2 * (x % 16 in accepted) for x in range(256))
                self.assertEqual(table, row * 2)
        self.assertEqual(pair("b<0", "b>255")[2], bytes(512))
        self.assertEqual(pair("(b&0)==0", "(b&255)==255")[2],
                         (bytes([1]) * 255 + bytes([3])) * 2)

    def test_precedence(self):
        left = "s || b==13 && !s"
        right = "!s && b<10 || (b&3)>=2"
        want = bytes((state or x == 13) + 2 * ((not state and x < 10) or x % 4 >= 2)
                     for state in (False, True) for x in range(256))
        self.assertEqual(pair(left, right)[2], want)
        self.assertNotEqual(pair("(s || b==13) && !s", right)[2], want)
        self.assertEqual(pair("!!s", "!((b&1)!=1)")[2],
                         bytes(state + 2 * (x % 2) for state in (0, 1) for x in range(256)))

    def test_template_text(self):
        raw = r'  ["\u0073 \t&&\r\n!( b >= 239 )", "(((b & 128) != 0))"]  '
        left, right, table = rules.parse(raw)
        self.assertEqual(left, "((s) && (!(b >= 239)))")
        self.assertEqual(right, "((b & 128) != 0)")
        self.assertEqual(pair(left, right), (left, right, table))
        self.assertEqual(table, bytes((x < 239 and state) + 2 * (x >= 128)
                                      for state in (False, True) for x in range(256)))

    def test_outer_frame(self):
        for bad in (
            None, 1, True, [], ["s", "s"], b'["s","s"]', "", "s", "null",
            '"s"', '["s"]', '["s","s","s"]', '{"s":"true"}', '["s",true]',
            '[[],"s"]', '[1,"s"]', '["s",null]', '[NaN,"s"]', '["s",Infinity]',
            '["s","s",]', '["s","s"] []', '["s","s"] prose', '["s","s"]\x00',
            '["s\n","s"]', r'["s","\udfff"]', '["s","s"]\u00a0',
            "[" * 1800 + "]" * 1800,
        ):
            with self.subTest(raw=str(bad)[:40]), self.assertRaises(ValueError):
                rules.parse(bad)

    def test_invalid_operands(self):
        self.rejected(
            "", "  ", "1", "0", "True", "FALSE", "ss", "s1", "state", "b", "(b)",
            "b<", "s==true", "false != s", "b==s", "b<true", "s<1", "1<b", "b==b",
            "b<1<2", "b==0==true", "b+1>2", "b & 3 == 1", "b == 1 & 3",
            "(b & 3)", "(b & b) == 0", "(b & 3 & 7) == 1", "(b | 3) == 1",
            "(b) == 1", "((b & 3)) == 1", "b == (1)", "!b", "!b==1", "!!b < 1",
            "!(b & 7)==3", "!!(b&7)!=0", "!((b&7))==3", "s && !b>=0",
            "s s", "s()", "s &&", "|| s", "s | s", "s & s", "s ^ s", "()",
            "(", ")", "(s", "s)", "s&&()", "b ! = 2", "b = 2", "b < = 3", "s & & s",
            "(b & 7", "(b & ) < 2", "s || true && b", "true || broken()",
        )
        for number in ("00", "01", "000", "256", "999", "0xff", "1e2", "1.0", "-1",
                       "+1", "1u", "1_2", "1 2", "١", "９", "9" * 950):
            self.rejected("b == " + number, "(b & " + number + ") > 0")

    def test_untrusted_text(self):
        self.rejected(
            "s; return true", "s/* comment */", "s // trailing", "s\n#define X 1",
            "s\\\n&&s", "s\0", "s\u202e", "s\u00a0", "s\v", "s\f",
            "b == 1;}", "true ? s : false", "s = true", 's && "literal"',
            "s || {true}", "s && f(b)", "true || panic!()", "s || b[0] == 1",
            "s || (*p)==0", "s && (b as u8) == 0", "b == 'x'", "s || /*NEXT*/ false",
        )

    def test_limits(self):
        raw = '["s","s"]'.ljust(rules.MAX_RAW)
        self.assertEqual(rules.parse(raw), pair("s", "s"))
        with self.assertRaises(ValueError):
            rules.parse(raw + " ")
        text = "s".ljust(rules.MAX_EXPR)
        self.assertEqual(pair(text, text), pair("s", "s"))
        self.rejected(text + " ")

        many = "&&".join(["s"] * 96)
        self.assertEqual(pair("!" + many)[2], bytes(512))
        self.rejected(many + "&&s")
        for expr in ("!" * 24 + "s", "(" * 24 + "s" + ")" * 24,
                     "!" * 12 + "(" * 12 + "s" + ")" * 12,
                     "(" * 23 + "(b & 1) == 0" + ")" * 23):
            self.assertEqual(len(pair(expr)[2]), 512)
            self.rejected("!" + expr, "(" + expr + ")")


if __name__ == "__main__":
    unittest.main()
