"""Twelve byte-counting tasks as FT01 policies, with a separate reference for each.

Chosen before the search was run on any of them. `python3 -IBSO tasks.py DIR`
writes the policies after comparing each with its reference.
"""
import itertools
from pathlib import Path
import random
import re
import sys

SPACE = b" \t\n\r\v\f"
DIGIT = b"0123456789"
HEX = DIGIT + b"abcdefABCDEF"


def runs(data, members):
    """Maximal runs, counted at their first byte."""
    return sum(b in members and (i == 0 or data[i - 1] not in members) for i, b in enumerate(data))


def quoted(data, event):
    """Bytes equal to `event` with an even number of quotes before them."""
    return sum(b == event and data[:i].count(34) % 2 == 0 for i, b in enumerate(data))


def escapes(data):
    return len(re.findall(rb"\x1b\[[^@-~]*[@-~]", data, re.S))


def strings(data):
    return len(re.findall(rb'"(?:\\.|[^"\\])*"', data, re.S))


def slip(data):
    # RFC 1055 END. Empty packets are ignored.
    return sum(len(p) > 0 for p in data.split(b"\xc0")[:-1])


def comments(data):
    return len(re.findall(rb"//[^\n]*", data))


# name: (states, transition(state, byte) -> (next, event), reference, letters)
TASKS = {
    "words": (2, lambda q, b: (int(b not in SPACE), q == 0 and b not in SPACE),
              lambda d: runs(d, bytes(set(range(256)) - set(SPACE))), b" \na\xff"),
    "numbers": (2, lambda q, b: (int(b in DIGIT), q == 0 and b in DIGIT),
                lambda d: runs(d, DIGIT), b"09/:"),
    "csv-records": (2, lambda q, b: (q ^ (b == 34), q == 0 and b == 10),
                    lambda d: quoted(d, 10), b'"\na'),
    "hex-prefix": (2, lambda q, b: (int(b == 48), q == 1 and b in b"xX"),
                   lambda d: len(re.findall(rb"0[xX]", d)), b"0xX1"),
    "slip-packets": (2, lambda q, b: (int(b != 0xC0), q == 1 and b == 0xC0), slip, b"\xc0\xdb\xdca"),
    "line-comments": (3, lambda q, b: {0: (int(b == 47), 0), 1: (2 if b == 47 else 0, b == 47),
                                       2: (0 if b == 10 else 2, 0)}[q], comments, b"/\na"),
    "c-strings": (3, lambda q, b: {0: (int(b == 34), 0), 1: ({34: 0, 92: 2}.get(b, 1), b == 34),
                                   2: (1, 0)}[q], strings, b'"\\a'),
    "percent-codes": (3, lambda q, b: (1, 0) if b == 37 else (2, 0) if q == 1 and b in HEX
                      else (0, q == 2 and b in HEX),
                      lambda d: len(re.findall(rb"%[0-9a-fA-F]{2}", d)), b"%0fg"),
    "ansi-sequences": (3, lambda q, b: {0: (int(b == 27), 0), 1: (2 if b == 91 else int(b == 27), 0),
                                        2: (2 * (not 64 <= b <= 126), 64 <= b <= 126)}[q],
                       escapes, b"\x1b[1m"),
    "blank-lines": (4, lambda q, b: (1 if b == 13 and q != 2 else 3 if b == 13 else 2 if b == 10 and q == 1
                                     else 0, q == 3 and b == 10),
                    lambda d: len(re.findall(rb"\r\n\r\n", d)), b"\r\na"),
    "base64-groups": (4, lambda q, b: ((q + 1) % 4, q == 3) if chr(b).isalnum() and b < 128 or b in b"+/="
                      else (q, 0),
                      lambda d: len(re.findall(rb"[A-Za-z0-9+/=]", d)) // 4, b"aZ9+=\n"),
    "null-words": (4, lambda q, b: (1, 0) if b == 110 else (q + 1, 0) if q in (1, 2) and b == b"nul"[q]
                   else (0, q == 3 and b == 108), lambda d: d.count(b"null"), b"nul"),
}


def table(states, step):
    out = bytearray(b"FT01") + bytes([states - 1])
    for q in range(states):
        row = [(int(t), int(e)) for t, e in (step(q, b) for b in range(256))]
        out += b"".join(bytes([b, *row[b]]) for b in range(256) if b == 255 or row[b] != row[b + 1])
    return bytes(out)


def count(step, data):
    q = n = 0
    for b in data:
        q, e = step(q, b)
        n += bool(e)
    return n


def main(folder):
    draw = random.Random(12)
    for name, (states, step, reference, letters) in TASKS.items():
        cases = [bytes(w) for n in range(8) for w in itertools.product(letters, repeat=n) if n < 7 or len(letters) < 5]
        cases += [bytes(draw.choice(letters) if draw.random() < 0.8 else draw.randrange(256)
                        for _ in range(draw.randrange(200))) for _ in range(500)]
        for data in cases:
            if count(step, data) != reference(data):
                raise ValueError((name, data, count(step, data), reference(data)))
        (folder / f"{name}.ft01").write_bytes(table(states, step))
        print(name, states, "states,", len(cases), "strings agree")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
