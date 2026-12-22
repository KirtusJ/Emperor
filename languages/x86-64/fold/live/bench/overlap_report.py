"""Describe the predeclared crossover and concurrent-lifetime screens."""
import csv
from collections import defaultdict
from math import ceil
from pathlib import Path
from statistics import median
import sys

SIZES = (0, 64, 1024, 4096, 65536, 262144, 1048576, 16777216)
ARMS = ("Native", "Data")


def check(value):
    if not value:
        raise ValueError("bad row, order or coverage")


def read(name, mixed):
    reps = 64 if mixed else 16
    sizes = (65536,) if mixed else SIZES
    columns = ("update_ns,batch_ns,a_ns,b_ns,c_ns,release_ns" if mixed else
               "prepare_publish_ns,follow_ns,push_ns,check_close_ns")
    groups = defaultdict(dict)
    with Path(name).open(encoding="utf-8-sig", newline="") as f:
        reader = csv.DictReader(f)
        check(reader.fieldnames == ("length,burst,pair,order,kind," + columns).split(","))
        for line, row in enumerate(reader):
            n, i, order = map(int, (row["length"], row["pair"], row["order"]))
            check(order == line % 2 and row["kind"] == ARMS[(order+i) % 2])
            check(row["burst"] in ("true", "false") and 0 <= i < reps and n in sizes)
            key = (row["burst"], n, i)
            if order:
                check(key == previous)
            previous = key
            check(None not in row)
            values = tuple(int(row[x]) for x in columns.split(","))
            check(min(values) >= 0 and sum(values) > 0)
            group = groups[key[:2]]
            check((i, row["kind"]) not in group)
            group[i, row["kind"]] = values
    check(len(groups) == 2*len(sizes))
    for key in sorted(groups):
        group = groups[key]
        check(len(group) == 2*reps)
        yield key, [[group[i, k] for i in range(reps)] for k in ARMS]


def ratio(a, b):
    check(all(x > 0 for x in b))
    return [x/y for x, y in zip(a, b, strict=True)]


def screen(sizes):
    print("bytes distribution | native/data median us | paired ratio, first, second | wins | qualifies")
    winners = defaultdict(set)
    for (burst, n), arms in read(sizes, False):
        a, b = [[sum(e[:3]) for e in rows] for rows in arms]
        r = ratio(a, b)
        x, y = median(r[::2]), median(r[1::2])
        winner = "-"
        if sum(v < .95 for v in r) >= 14 and max(x,y) < .95:
            winner = "native"
        if sum(v > 1.05 for v in r) >= 14 and min(x,y) > 1.05:
            winner = "data"
        if winner != "-":
            winners[burst].add(winner)
        print(n, "bursty" if burst == "true" else "uniform",
              f"{median(a)/1e3:.2f} {median(b)/1e3:.2f} | {median(r):.4f} {x:.4f} {y:.4f}",
              "|", sum(v < 1 for v in r), "|", winner)
    print("Crossover within at least one distribution:", any(len(v) == 2 for v in winners.values()))


def stats(ns):
    return "/".join(f"{x/1e3:.2f}" for x in (median(ns), sorted(ns)[ceil(.95*len(ns))-1], max(ns)))


def simultaneous(mix):
    print("Microseconds median/p95/max. Timeout screen uses 16 ms for all three combined.")
    for (burst, n), arms in read(mix, True):
        for name, rows in zip(ARMS, arms):
            batch = [e[1] for e in rows]
            print(n, "bursty" if burst == "true" else "uniform", name,
                  "updates", stats([e[0] for e in rows]), "batch", stats(batch),
                  "over budget", sum(v > 16_000_000 for v in batch),
                  "readers", *(stats([e[i] for e in rows]) for i in (2,3,4)),
                  "release", stats([e[5] for e in rows]))


if __name__ == "__main__":
    screen(sys.argv[1])
    simultaneous(sys.argv[2])
