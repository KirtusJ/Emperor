"""Check pairing, counts, work and outcomes before reporting time ratios."""
import csv
from pathlib import Path
from collections import defaultdict
from statistics import median
import sys


def analyze(path, other="rust"):
    rows = defaultdict(dict)
    with Path(path).open(newline="", encoding="ascii") as f:
        reader = csv.DictReader(f)
        if reader.fieldnames != "case,size,input,room,round,order,path,calls,ns,result".split(","):
            raise ValueError("header")
        for x in reader:
            task, n = x["case"], int(x["size"])
            if task not in ("lines", "gzip", "pixel") or n not in (64, 16384):
                raise ValueError("case")
            mode, room = x["input"], x["room"]
            if mode not in ("quiet", "mixed", "dense") or room not in ("room", "tight"):
                raise ValueError("mode")
            g, pos, k, dt, y = [int(x[label]) for label in
                                ("round", "order", "calls", "ns", "result")]
            key = (task, n, mode, room)
            method = x["path"]
            if (pos not in (0, 1) or g not in range(10) or
                    method != ("EW01", other)[(g+pos) % 2] or
                    k*n != 131072 or dt <= 0 or y < 0 or y >= 1 << 64 or
                    (method, g) in rows[key] or None in x):
                raise ValueError(x)
            rows[key][method, g] = dt, y
    if len(rows) != 36:
        raise ValueError("grid")
    for key, r in sorted(rows.items()):
        if len(r) != 20 or len({y for dt, y in r.values()}) != 1:
            raise ValueError(key)
        a = [r["EW01", g][0] / 131072 for g in range(10)]
        b = [r[other, g][0] / 131072 for g in range(10)]
        ratio = median(i/j for i, j in zip(a, b))
        yield key, median(a), median(b), ratio


if __name__ == "__main__":
    for key, a, b, ratio in analyze(*sys.argv[1:]):
        print(*key, f"{a:.3f}", f"{b:.3f}", f"{ratio:.2f}")
