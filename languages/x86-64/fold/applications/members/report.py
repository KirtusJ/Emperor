"""Validate the paired study and report medians, without dependencies."""
import csv
from pathlib import Path
from statistics import median, quantiles

PROFILES = {
    64: (2, 1), 1024: (26, 0), 4096: (81, 1), 16384: (292, 0),
    65536: (1160, 0), 1048576: (15866, 1), 268435456: (2115047, 0),
}
COLUMNS = "bytes,round,order,mode,ns,checkpoints,members,phase".split(",")


def report(path):
    times = {}
    with path.open(newline="", encoding="ascii") as stream:
        rows = csv.DictReader(stream)
        if rows.fieldnames != COLUMNS:
            raise ValueError("wrong header")
        for row in rows:
            if None in row or None in row.values():
                raise ValueError(row)
            n, k, order, ns, cuts, members, phase = (
                int(row[col]) for col in COLUMNS if col != "mode"
            )
            expected = "regular" if (k + order) % 2 else "indexed"
            key = (n, k, expected)
            if (key in times or n not in PROFILES or (members, phase) != PROFILES[n]
                    or cuts != (n+4095)//4096 or not 1 <= k <= 20 or order not in (0, 1)
                    or row["mode"] != expected or ns <= 0):
                raise ValueError(row)
            times[key] = ns
    if len(times) != len(PROFILES)*40:
        raise ValueError("incomplete trial")
    print("bytes regular_ns indexed_ns paired_ratio p10 p90 median_saved_pct wins/20")
    for n in PROFILES:
        plain, fast = ([times[n, i, method] for i in range(1, 21)]
                       for method in ["regular", "indexed"])
        rel = [a/b for a, b in zip(plain, fast)]
        saved = [100*(1-b/a) for a, b in zip(plain, fast)]
        q = quantiles(rel, n=10, method="inclusive")
        print(n, median(plain), median(fast), *(f"{x:.4f}" for x in (median(rel), q[0], q[-1])),
              f"{median(saved):.2f}", sum(x > 1 for x in rel))


if __name__ == "__main__":
    from argparse import ArgumentParser
    parser = ArgumentParser()
    parser.add_argument("file", type=Path, nargs="?", default=Path(__file__).with_name("measurements.csv"))
    report(parser.parse_args().file)
