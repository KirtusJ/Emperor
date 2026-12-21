"""Reject unmatched observations before computing descriptive ratios."""
import csv
import itertools
import statistics
import sys
from pathlib import Path

METHODS = "rust ordered direct launch1 launch2 launch4 launch8 replay1 replay4".split()
SIZES = (64, 16384, 262144, 4194304)
CASES = ("lines", "gzip", "pixel")
ROUNDS = range(1, 10)


def read(path):
    rows, totals = {}, {}
    with Path(path).open(encoding="ascii", newline="") as f:
        records = csv.DictReader(f)
        if records.fieldnames != "case size round order path calls ns result".split():
            raise ValueError("unexpected header")
        for row in records:
            if None in row or None in row.values():
                raise ValueError(row)
            case, method = row["case"], row["path"]
            size, run, pos, calls, ns, out = (
                int(row[k]) for k in ("size", "round", "order", "calls", "ns", "result"))
            key = (case, size, run, method)
            want = (max(1, 65536 // size) if method in METHODS[:3] else 1) if size > 0 else 0
            if (key in rows or case not in CASES or size not in SIZES or
                    run not in ROUNDS or pos not in range(9) or
                    method != METHODS[(run + pos) % 9] or calls != want or ns < 1 or
                    out < 0 or out >> 32 > int(case != "lines") or
                    (out & 0xffffffff) > size or totals.setdefault((case, size), out) != out):
                raise ValueError(row)
            rows[key] = ns / (calls * size)
    if len(rows) != len(CASES) * len(SIZES) * len(ROUNDS) * len(METHODS):
        raise ValueError("incomplete grid")
    return rows, totals


def report(path):
    rows, _ = read(path)
    print(path, "median ns/byte", *METHODS, "direct/launch4 replay1/replay4")
    for c, n in itertools.product(CASES, SIZES):
        def center(a, b=None):
            ratio = (rows[c, n, r, a] / (rows[c, n, r, b] if b else 1) for r in ROUNDS)
            return f"{statistics.median(ratio):.3f}"
        print(c, n, *(center(m) for m in METHODS),
              center("direct", "launch4"), center("replay1", "replay4"))


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("supply one measurement CSV")
    report(sys.argv[1])
