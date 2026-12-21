"""Recompute paired comparisons on the exact tabulated runs of compare.rs."""
import csv
from pathlib import Path
from statistics import median, quantiles

CASES = ("flat", "flips", "delimiters", "uniform", "stuffed", "tiny")
HEADS = (0, 12, 22)
CELLS = [(method, h) for method in ("compact", "detail", "inert") for h in HEADS]
CELLS += [("rust-direct", 64), ("rust-bits", 64)]
RUNS = range(1, 12)


def read(path):
    values, canonical, orders = {}, {}, set()
    with path.open(newline="", encoding="ascii") as handle:
        for row in csv.DictReader(handle):
            case, method = row["case"], row["method"]
            epoch, head, rank, ns, n, parts, count, seed = (
                int(row[k]) for k in ("round", "head", "order", "ns", "bytes", "parts", "events", "raw")
            )
            key = (case, epoch, method, head)
            slot = (case, epoch, rank)
            if (case not in CASES or epoch not in RUNS or (method, head) not in CELLS
                    or not 0 <= rank < 11 or key in values or slot in orders
                    or ns <= 0 or n <= 0 or not 0 <= count <= n):
                raise ValueError(row)
            if case == "tiny":
                if parts != 65536 or not parts <= n <= 16*parts:
                    raise ValueError(row)
            elif (parts, n) != (192, 192 * 8191):
                raise ValueError(row)
            if not (0 <= seed < 6 or 8 <= seed < 14):
                raise ValueError(row)
            if method == "compact" and seed in (8, 13):
                raise ValueError(row)
            value = (n, count, {8: 0, 13: 12}.get(seed, seed))
            if value != canonical.setdefault(case, value):
                raise ValueError(row)
            orders.add(slot)
            values[key] = ns / n
    if len(values) != len(CASES)*len(RUNS)*len(CELLS):
        raise ValueError("incomplete trial")
    return values


def report(path):
    times = read(path)
    for case in CASES:
        print(case)
        for method, h in CELLS:
            ns = [times[case, i, method, h] for i in RUNS]
            print(method, h, f"{median(ns):.3f}", end=" ")
            if method == "detail":
                for against in ("compact", "inert"):
                    rel = sorted(times[case, i, against, h]/ns[i-1] for i in RUNS)
                    print(against + "/detail", *(f"{rel[j]:.3f}" for j in (1, 5, 9)), end=" ")
            print()


# Exact inputs used by the second experiment. Keep raw states distinct here.
SAMPLES = {
    "artifact": (147, 1200651, 7400, 1),
    "escaped": (667, 5455651, 7400, 1),
    "uniform2": (192, 1572672, 5935, 5),
    "delimiters2": (192, 1572672, 40300, 9),
    "tiny2": (100000, 849819, 3259, 5),
}
NATIVE = ("detail", "mask", "dependent", "independent")
RUST = ("rust-direct", "rust-bits", "rust-dense", "rust-class")
GROUPS = [(m, h) for m in NATIVE for h in HEADS] + [(m, 64) for m in RUST]
TRIALS = range(1, 14)
FIELDS = "round,order,case,parts,bytes,method,head,ns,events,raw".split(",")


def followup(path):
    times, orders = {}, set()
    with path.open(newline="", encoding="ascii") as handle:
        source = csv.DictReader(handle)
        if source.fieldnames != FIELDS:
            raise ValueError("columns")
        for row in source:
            if None in row or None in row.values():
                raise ValueError(row)
            case, m = row["case"], row["method"]
            epoch, head, rank, ns, parts, n, count, state = (
                int(row[k]) for k in ("round", "head", "order", "ns", "parts", "bytes", "events", "raw")
            )
            key, slot = (case, epoch, m, head), (case, epoch, rank)
            if (case not in SAMPLES or (parts, n, count, state) != SAMPLES[case]
                    or epoch not in TRIALS or (m, head) not in GROUPS or ns <= 0
                    or not 0 <= rank < len(GROUPS) or slot in orders or key in times):
                raise ValueError(row)
            orders.add(slot)
            times[key] = ns / n
    if len(times) != len(SAMPLES)*len(TRIALS)*len(GROUPS):
        raise ValueError("incomplete trial")
    for case in SAMPLES:
        print(case)
        for m, h in GROUPS:
            ns = [times[case, i, m, h] for i in TRIALS]
            print(m, h, f"{median(ns):.3f}", end=" ")
            if m == "independent":
                for other in NATIVE[:-1]:
                    ratios = [times[case, i, other, h] / ns[i-1] for i in TRIALS]
                    q = quantiles(ratios, n=10, method="inclusive")
                    print(other + "/independent",
                          *(f"{v:.3f}" for v in (q[0], median(ratios), q[-1])), end=" ")
            print()


if __name__ == "__main__":
    from argparse import ArgumentParser
    ap = ArgumentParser()
    ap.add_argument("file", type=Path)
    ap.add_argument("--followup", action="store_true")
    args = ap.parse_args()
    (followup if args.followup else report)(args.file)
