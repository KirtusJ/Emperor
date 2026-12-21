"""Validate the block experiment and recompute paired elapsed times (stdlib only)."""
import argparse
import csv
import hashlib
import json
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
HEADER = "case,size,quotes,colons,backslashes,retained,round,order,path,calls,ns,count,cpu".split(",")
PATHS = ("scalar", "direct", "short", "checked", "hybrid")
FILES = {
    "catalog": ("citm_catalog.json", "a73e7a883f6ea8de113dff59702975e60119b4b58d451d518a929f31c92e2059",
                (1727204, 53210, 25869, 2, 157262, 25869)),
    "canada": ("canada.json", "f83b3b354030d5dd58740c68ac4fecef64cb730a0d12a90362a7f23077f50d78",
               (2251051, 24, 8, 0, 35269, 8)),
    "releases": ("releases.json", "c7d10f76a744c265ac121f1cc4c3da2cef710c732e290f7ae180a2a53028e4d8",
                 (1704395, 75350, 23416, 0, 201652, 19124)),
}


def check(value, reason):
    if not value:
        raise ValueError(reason)


def describe(data):
    # A sequence of pairs preserves multiplicity, including repeated names.
    total = 0

    def observe(pairs):
        nonlocal total
        total += len(pairs)
        return None

    json.loads(data, object_pairs_hook=observe)
    q, c, s = b'"', b':', b'\\'
    retained = len(data) % 64
    for i in range(0, len(data) - 63, 64):
        segment = data[i:i + 64]
        # Count maximal runs directly, without constructing the bit mask.
        special = segment.count(q) + segment.count(c) + segment.count(s)
        if special == 0:
            retained += 1
            continue
        if special > 32:
            retained += 64
            continue
        n = 0
        gap = False
        for byte in segment:
            ordinary = byte not in (34, 58, 92)
            if not (ordinary and gap):
                n += 1
            gap = ordinary
        retained += n if n <= 32 else 64
    return len(data), data.count(q), data.count(c), data.count(s), retained, total


def inputs(directory):
    for label, (name, digest, row) in FILES.items():
        if directory:
            data = (directory / name).read_bytes()
            check(hashlib.sha256(data).hexdigest() == digest, name)
            check(describe(data) == row, f"{name} reference mismatch")
        yield label, row
    for label, item in (
        ("plain", b'{"k":"' + b"x" * 245 + b'"}'),
        ("dense", b'{"":0}'),
        ("slash", b'{"k":"' + b"\\" * 244 + b'x"}'),
    ):
        for n in (256, 16384, 1048576):
            copies = (n - 1) // (len(item) + 1)
            body = (b'[' + b','.join([item] * copies) + b']').ljust(n)
            result = describe(body)
            check(result[0] == n and result[-1] == copies, (label, n))
            yield label, result


def report(source, directory=None):
    rows = csv.reader(source, strict=True)
    check(next(rows, None) == HEADER, "unexpected columns")
    platform = None
    # Pair the paths in each rotation before taking a speed ratio.
    out = []
    for label, (size, quotes, colons, slashes, kept, members) in inputs(directory):
        calls = max(262144 // size, 1)
        actual = []
        rep = 1
        while True:
            row = {}
            pos = 0
            while True:
                line = next(rows, None)
                check(line and len(line) == len(HEADER), ("incomplete", label, size, rep, pos))
                if platform is None:
                    platform = line[-1]
                    check(platform in ("scalar", "avx2"), "unknown classifier")
                paths = PATHS if platform == "avx2" else PATHS[:4]
                path = paths[(rep + pos) % len(paths)]
                ns = int(line[10])
                expected = (label, size, quotes, colons, slashes, kept, rep, pos,
                            path, calls, ns, members, platform)
                check(ns > 0 and line == list(map(str, expected)), (expected, line))
                row[path] = ns / (calls * size)
                pos += 1
                if pos == len(paths):
                    break
            actual.append(row)
            rep += 1
            if rep > 2 * len(paths):
                break
        times = " ".join(f"{median(a[k] for a in actual):.3f}" for k in paths)
        ratios = [a["direct"] / a["short"] for a in actual]
        vs_rust = [a["scalar"] / a["short"] for a in actual]
        vs_check = [a["scalar"] / a["checked"] for a in actual]
        out.append(f"{label} {size} {100 * kept / size:.2f}% {times} {median(ratios):.3f} "
                   f"{median(vs_rust):.3f} {median(vs_check):.3f} "
                   f"{sum(value > 1 for value in ratios)}/{len(actual)}")
    check(next(rows, None) is None, "extra data")
    print("case bytes kept", *paths, "direct/short scalar/short scalar/checked short_wins_vs_direct")
    print(*out, sep="\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("table", type=Path, nargs="?", default=HERE / "block-times.csv")
    parser.add_argument("--corpus", type=Path, help="verify input files and recount with Python")
    args = parser.parse_args()
    with args.table.open(encoding="ascii", newline="") as handle:
        report(handle, args.corpus)
