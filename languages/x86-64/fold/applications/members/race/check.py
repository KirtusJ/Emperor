"""Check the members race CSV and report median ns/byte and paired time ratios."""
import argparse
import hashlib
import json
from pathlib import Path
from statistics import median

HEADER = "case,size,round,order,path,calls,ns,state,count"
PATHS = ("direct", "old", "word", "portable", "rust", "hybrid", "c", "cpp")
ORDER = (0, 1, 7, 2, 6, 3, 5, 4)
PAIRED = ("old", "direct", "rust")
FILES = (
    ("catalog", "citm_catalog.json", 1727204, 25869,
     "a73e7a883f6ea8de113dff59702975e60119b4b58d451d518a929f31c92e2059"),
    ("canada", "canada.json", 2251051, 8,
     "f83b3b354030d5dd58740c68ac4fecef64cb730a0d12a90362a7f23077f50d78"),
    ("releases", "releases.json", 1704395, 19124,
     "c7d10f76a744c265ac121f1cc4c3da2cef710c732e290f7ae180a2a53028e4d8"),
)


def describe(data):
    total = 0

    # The decoder visits each nested object and preserves repeated names.
    def observe(pairs):
        nonlocal total
        total += len(pairs)

    json.loads(data, object_pairs_hook=observe)
    return len(data), total


def inputs(corpus):
    for case, name, size, count, digest in FILES:
        if corpus is not None:
            data = (corpus / name).read_bytes()
            if hashlib.sha256(data).hexdigest() != digest:
                raise ValueError(f"{name} SHA-256 mismatch")
            if describe(data) != (size, count):
                raise ValueError(f"{name} size or member count mismatch")
        yield case, size, count

    dense = b"[" + b",".join([b'{"":0}'] * 32768) + b"]"
    first = b'[{"a":{"b":":"},"v":"' + b"x" * 42 + b"\\"
    rest = b'":"},{"a":{"b":":"},"v":"' + b"x" * 38 + b"\\"
    seam = first + rest * 4095 + b'":"}]'
    if seam[63::64] != b"\\" * 4096:
        raise ValueError("misaligned escape in seam")
    yield "dense", *describe(dense)
    yield "seam", *describe(seam)


def read_round(lines, case, size, count, calls, r):
    times = {}
    for j, offset in enumerate(ORDER):
        path = PATHS[(r + offset) % len(PATHS)]
        number, text = next(lines, (None, None))
        if text is None:
            raise ValueError(f"missing {case} round {r} position {j}")
        # The writer emits literal unquoted ASCII fields and decimal integers.
        fields = text.rstrip("\n").split(",")
        if len(fields) != 9:
            raise ValueError(f"line {number} requires nine fields")
        if not fields[6].isdigit() or fields[6].startswith("0"):
            raise ValueError(f"line {number} requires a positive decimal time")
        expected = [case, str(size), str(r), str(j), path, str(calls), fields[6], "0", str(count)]
        if fields != expected:
            raise ValueError(f"line {number} expected {','.join(expected)}")
        times[path] = int(fields[6])
    return times


def report(stream, corpus=None):
    if next(stream, "").rstrip("\n") != HEADER:
        raise ValueError(f"expected header {HEADER}")
    lines = enumerate(stream, 2)
    output = []
    for case, size, count in inputs(corpus):
        calls = max(1, 524288 // size)
        rounds = [read_round(lines, case, size, count, calls, r) for r in range(16)]
        times = [median(row[p] for row in rounds) / (size * calls) for p in PATHS]
        ratios = [median(row[p] / row["word"] for row in rounds) for p in PAIRED]
        output.append([case, size, *(f"{x:.6f}" for x in times + ratios)])
    if next(lines, None) is not None:
        raise ValueError("extra data after final round")
    print("case bytes", *(f"{p}_ns/B" for p in PATHS), *(f"{p}/word" for p in PAIRED))
    for row in output:
        print(*row)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("table", type=Path)
    parser.add_argument("--corpus", type=Path, help="check the three pinned files and recount their members")
    args = parser.parse_args()
    try:
        with args.table.open(encoding="ascii") as stream:
            report(stream, args.corpus)
    except (OSError, ValueError, OverflowError) as error:
        parser.error(str(error))
