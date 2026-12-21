"""Summarize the recorded rounds from this directory or another test run."""

from collections import defaultdict
import csv
from pathlib import Path
from statistics import median
import sys


def read(path):
    with path.open("r", encoding="utf-8-sig", newline="") as f:
        return list(csv.DictReader(f))


def rounds(group):
    for key, rows in group.items():
        if [int(r["round"]) for r in rows] != list(range(1, 12)):
            raise ValueError(f"expected rounds 1 to 11 in order for {key}")
        if any(int(r["calls"]) < 1 for r in rows):
            raise ValueError("a block must contain at least one call")


def show(folder):
    grouped = defaultdict(list)
    for r in read(folder / "paired.csv"):
        n = int(r["bytes"])
        if n * int(r["calls"]) != 2097152:
            raise ValueError("unexpected block size")
        if r["native_first"] != ("true" if int(r["round"]) % 2 else "false"):
            raise ValueError("unexpected order")
        grouped[r["kind"], n].append(r)
    if set(grouped) != {
        (kind, n) for n in (32, 4096, 1048576) for kind in ("sparse", "dense", "mixed")
    }:
        raise ValueError("expected all nine workloads")
    rounds(grouped)
    print("kind,bytes,events,state,native_ns,plain_ns,median_ratio,min_ratio,max_ratio")
    for (kind, n), rows in grouped.items():
        [(e, s)] = set((int(r["events"]), int(r["state"])) for r in rows)
        if not (0 <= s < 4 and 0 <= e and 4 * e + s <= n):
            raise ValueError("invalid progress")
        left = [int(r["native_ns"]) / int(r["calls"]) for r in rows]
        right = [int(r["plain_ns"]) / int(r["calls"]) for r in rows]
        if min(*left, *right) <= 0:
            raise ValueError("invalid time")
        ratio = [a / b for a, b in zip(left, right)]
        print(f"{kind},{n},{e},{s},{median(left):.1f},{median(right):.1f},"
              f"{median(ratio):.3f},{min(ratio):.3f},{max(ratio):.3f}")
    print("scope,operation,median_ns,min_ns,max_ns")
    for scope in ("receiver", "process"):
        g = defaultdict(list)
        for r in read(folder / (scope + ".csv")):
            g[r["operation"]].append(r)
        if set(g) != {"type", "check", "prove"}:
            raise ValueError("unexpected receiver modes")
        rounds(g)
        for op, rows in g.items():
            v = [int(r["total_ns"]) / int(r["calls"]) for r in rows]
            if min(v) <= 0:
                raise ValueError("invalid time")
            print(f"{scope},{op},{median(v):.1f},{min(v):.1f},{max(v):.1f}")


if __name__ == "__main__":
    show(Path(sys.argv[1]) if len(sys.argv) == 2 else Path("."))
