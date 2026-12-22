"""A five-state switch protocol. FT01 table and trace oracle."""
import itertools
from pathlib import Path
import sys

# 0 idle, 1 left, 2 right, 3 both, 4 fault. The first fault emits once.
# Control byte 0 is no-op, 1/2 set one latch, 3 clears a nonempty set.
ROWS = ((0, 1, 2, 4), (1, 4, 3, 0), (2, 3, 4, 0), (3, 4, 4, 0), (4, 4, 4, 4))


def cell(q, b):
    d = ROWS[q][b] if b < 4 else 4
    return d, int(q != 4 and d == 4)


def oracle(q, data):
    if q == 4:
        return 4, 0
    for b in data:
        if b == 0:
            continue
        if b == 3 and q:
            q = 0
        elif b in (1, 2) and not (b & q):
            q |= b
        else:
            return 4, 1
    return q, 0


def encode():
    buf = bytearray(b"FT01\x04")
    for q in range(5):
        for b in range(256):
            d, n = cell(q, b)
            if b == 255 or cell(q, b + 1) != (d, n):
                buf.extend([b, d, n])
    return bytes(buf)


def verify():
    calls = 0
    for seed in range(5):
        for b in range(256):
            if cell(seed, b) != oracle(seed, (b,)):
                raise ValueError((seed, b))
        for n in range(9):
            for seq in itertools.product(range(4), repeat=n):
                q, total = seed, 0
                for b in seq:
                    q, hits = cell(q, b)
                    total += hits
                if (q, total) != oracle(seed, seq):
                    raise ValueError((seed, seq, q, total))
                calls += 1
    print("1280 cells,", calls, "short traces, including sink and invalid clears")


if __name__ == "__main__":
    verify()
    with Path(sys.argv[1]).open("xb") as out:
        out.write(encode())
