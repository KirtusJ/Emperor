"""Behavioral tasks for the second, language-specific revision trial."""
from itertools import permutations
import json
from struct import pack

# Name, one-byte accepted prefix, requirement. The reference is kept separately.
CASES = [
    ("crlf", 13, "s means the preceding byte was 13. Count byte 10 immediately following 13."),
    ("repeat", 45, "s means the preceding byte was 45. Count adjacent pairs of byte 45, including overlaps."),
    ("return", 128, "s means the preceding byte was at least 128. Count a transition from that range back to 0..127."),
    ("digit", 55, "s means the preceding byte was in 48..57 inclusive. Count the first non-digit after each nonempty run of those digits. No event at end of file."),
    ("quote", 34, "Byte 34 toggles s. Count byte 44 only while s is on. Other bytes preserve s. No escaping."),
    ("escape", 92, "s means this byte is escaped. An unescaped byte 92 escapes exactly the next byte. Escaped bytes never start another escape. Count escaped byte 110 only."),
    ("level", 201, "Byte above 200 turns s on. Byte below 50 turns s off. Other bytes keep s. Count on-to-off transitions."),
    ("bracket", 91, "Byte 91 sets s true and byte 93 sets s false. Other bytes keep s. Count byte 59 inside this region. No nesting."),
    ("runs", 33, "Count disjoint pairs of 33 in each run of 33. s means one unmatched 33 is pending. Anything other than 33 clears it."),
    ("mask", 5, "s means the preceding byte had low nibble 5. Count bytes with high bit set that follow such a byte."),
    ("close", 60, "Byte 60 starts a region, byte 62 ends it, other bytes keep s. Count each byte 62 that ends an open region. No nesting."),
    ("parity", 1, "s means an odd number of bytes equal to 1 have been read. Count bytes 0 and 255 while s is on. Only byte 1 changes s."),
]


def reference(i, s, b):
    if i == 0:
        return b == 13, s and b == 10
    if i == 1:
        return b == 45, s and b == 45
    if i == 2:
        return b >= 128, s and b < 128
    if i == 3:
        return 48 <= b <= 57, s and not 48 <= b <= 57
    if i == 4:
        return s != (b == 34), s and b == 44
    if i == 5:
        return not s and b == 92, s and b == 110
    if i == 6:
        return b > 200 or (s and b >= 50), s and b < 50
    if i == 7:
        return (s or b == 91) and b != 93, s and b == 59
    if i == 8:
        return not s and b == 33, s and b == 33
    if i == 9:
        return b % 16 == 5, s and b >= 128
    if i == 10:
        return (s or b == 60) and b != 62, s and b == 62
    if i == 11:
        return s != (b == 1), s and b in (0, 255)
    raise ValueError("case")


FORMULA = (
    "Write the two pure expressions in {lang}. Return ONLY a JSON array of two strings "
    '["next-state Boolean", "event Boolean"]. Both expressions use the ORIGINAL s (bool) '
    "and b (unsigned byte). Grammar: Boolean atoms s, true, false, or a comparison where "
    "the left side is b or (b & N) and the right side is N. Comparisons < >= == != <= >. "
    "N is a decimal 0..255 without leading zeroes. Use only parentheses, ! applied to a "
    "Boolean, && and || for Boolean operators. No Boolean comparisons, casts, ternaries "
    "or other identifiers. Use at most 192 tokens, 24 nested levels and 1024 characters "
    "per expression. No prose or code fences."
)
REGISTER = (
    "Write the Emperor ER01 body using the bounded register editor. Return ONLY a JSON array "
    "of 1..18 instruction arrays. Initial unsigned byte registers X=b, Y=s (a bit), Z=b. "
    "Registers are strings X, Y, Z. Instructions execute in order and overwrite destinations. "
    '["copy",D,R] assigns register R to D. ["eq",D,R,N] sets D to the bit R == N. '
    "Also lt, ge, ne, le, gt for <, >=, !=, <=, >. N is a decimal byte 0..255. "
    '["and",D,A], ["or",D,A], ["xor",D,A] update D in place with bitwise AND, OR or XOR '
    "against A (register or byte literal). Comparisons and literals 0 and 1 are bits. "
    "AND gives a bit if either operand is a bit, OR and XOR if both are bits. Copy preserves "
    'type. Exactly one ["emit",R] outputs the event using a bit at that point. '
    "Final Y must be the next state 0 or 1. No branches, extra registers, prose or fences."
)


class Problem:
    def __init__(self, index):
        self.name, self.prefix, self.spec = CASES[index]
        self.index = index
        self.want = bytes(int(n) + 2*int(e) for s in (False, True) for b in range(256)
                          for n, e in [reference(index, s, b)])
        if self.want[self.prefix] != 1:
            raise ValueError("incompatible prefix")
        # The first byte of the suffix distinguishes a migrated pending state from reset.
        witness = next(b for b in range(256) if self.want[256+b] & 2 and self.want[b] < 2)
        self.body = bytes([witness, self.prefix, self.prefix, witness]) + (
            bytes(range(256)) + bytes(reversed(range(256)))) * 8
        s = True
        count = 0
        for b in self.body:
            s, e = reference(index, s, b)
            count += int(e)
        self.reply = pack("<IB", count, int(s))

    def prompt(self, lang, feedback=""):
        card = REGISTER if lang == "emperor" else FORMULA.format(
            lang={"rust": "Rust", "c": "C11 with stdbool.h"}[lang])
        return (f"Implement one step of a binary scanner. Each step reads one byte b (0..255) "
                f"and the previous state s (false or true), initially false. Produce the next "
                f"state and one event bit, true exactly when counted. {self.spec} "
                f"The stream already received the single byte {self.prefix}, with state true "
                f"and no event. The host handles loops and sums. {card}" + feedback)


def schedule():
    # Every ordering occurs twice. Each language occupies each position four times.
    perms = tuple(permutations(("emperor", "rust", "c")))
    for i in range(len(CASES)):
        for lang in perms[i % len(perms)]:
            yield Problem(i), lang


def counterexample(task, proposal):
    if len(proposal) != 512:
        raise ValueError("wrong table length")
    for i, (w, actual) in enumerate(zip(task.want, proposal)):
        if w != actual:
            return (f"For state {i // 256} and byte {i % 256}, got next={actual & 1}, "
                    f"event={actual >> 1}. Need next={w & 1}, event={w >> 1}.")
    return ""


def revision(canonical, reason):
    # Only canonical data from the closed parser may be included in feedback.
    previous = "" if canonical is None else " Previous program " + json.dumps(canonical, separators=(",", ":"))
    return f" Revision required. {reason}{previous} Return the complete corrected program."
