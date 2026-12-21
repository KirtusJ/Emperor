"""Four-byte example. Supply the offset from an independently reviewed layout."""
import unittest


def revise(original, index, target):
    if (type(original) is not bytes or len(original) != 4 or type(index) is not int
            or index not in (1, 2) or type(target) is not int or not 0 <= target < 64):
        raise ValueError("unsupported revision")
    data = bytearray(original)
    data[index] = (original[index] // 64) * 64 + target
    return bytes(data)


def partial_check(source, result, index, reports_route):
    """Only observations available to the pilot's three consumer checks."""
    return (result[index] & 63 == 37
            and (not reports_route or result[index] >> 6 == source[index] >> 6))


class FieldTests(unittest.TestCase):
    def test_partial_check(self):
        old = bytes.fromhex("ab82c317")
        cases = ((1, True), (2, True), (1, False))
        decisions = []
        for offset, route in cases:
            wanted = revise(old, offset, 37)
            self.assertTrue(partial_check(old, wanted, offset, route))
            lost = bytearray(wanted)
            lost[offset] = 37
            for wrong in (old, bytes(lost), wanted[:-1] + b"\x11"):
                self.assertNotEqual(wrong, wanted)
                decisions.append(partial_check(old, wrong, offset, route))
        self.assertEqual(decisions, [False, False, True, False, False, True, False, True, True])
        self.assertEqual(revise(old, 1, 37)[2] & 63, 3)

    def test_equivalence(self):
        for position in (1, 2):
            for v in range(256):
                for target in range(64):
                    old = bytes([v]) * 4
                    selected = revise(old, position, target)
                    self.assertEqual(selected[position] & 63, target)
                    self.assertEqual(selected[position] >> 6, v >> 6)
                    self.assertEqual(old[:position], selected[:position])
                    self.assertEqual(old[position+1:], selected[position+1:])

    def test_substitution_counts(self):
        old = bytes.fromhex("ab82c317")
        cases = []
        for i in (1, 2, 1):
            expected = revise(old, i, 37)
            for j in range(4):
                for v in range(256):
                    if v == expected[j]:
                        continue
                    altered = expected[:j] + bytes([v]) + expected[j+1:]
                    cases.append((i, altered))
                    self.assertTrue(altered[i] & 63 != 37 or altered[i] >> 6 != old[i] >> 6
                                    or altered[:i] != old[:i] or altered[i+1:] != old[i+1:])
        self.assertEqual(len(cases), 3060)
        self.assertEqual(len(set(cases)), 2040)
        self.assertEqual(len({data for _, data in cases}), 2038)

    def test_bad_contract(self):
        for data, index, target in ((b"", 1, 0), (bytes(5), 2, 37), (bytes(4), True, 3),
                                    (bytes(4), 1, -1), (bytes(4), 1, 64)):
            with self.assertRaises(ValueError):
                revise(data, index, target)


if __name__ == "__main__":
    unittest.main()
