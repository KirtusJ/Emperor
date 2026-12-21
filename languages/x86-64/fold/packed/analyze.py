"""Rebuild the full paired comparison from a single run, without trimming."""
import csv
from pathlib import Path
from statistics import median
import sys

ROOT = Path(__file__).resolve().parent
PATHS = "P32 P64 rust32 rust64 unscaled ER01 matrix branch".split()
ORDER = (0, 1, 7, 2, 6, 3, 5, 4)
CASES = {
    "emoji":  (669326, 623275, 0),
    "layout": (2318308, 1974996, 0),
    "ascii":  (1048576, 1048576, 0),
    "random": (1048576, 993228, 1),
    "late":   (1048576, 393216, 0),
}
OPS = ["generate32", "type32", "binding32", "generate64", "type64", "binding64"]
WIDTHS = ["1", "32", "4096", "whole"]
HEADER = "case,path,width,round,position,bytes,repetitions,elapsed_ns,count,state".split(",")


def row_keys(paths, order, ops):
    for op in ops:
        for i in range(16):
            yield ("setup", op, 0, i, 0, 0,
                   1024 if op.startswith("type") or op in ("accelerated", "transfer") else 96, 0, 0)
    for case, (size, count, state) in CASES.items():
        reps = (1048575 + size) // size
        for width in [1, 32, 4096, size]:
            for i in range(16):
                for pos, slot in enumerate(order):
                    path = paths[(slot+i) % len(paths)]
                    yield (case, path, width, i, pos, size, reps, count, state)
        for i in range(16):
            yield (case, "lossy", size, i, 0, size, reps, count, "-")


def read(f, paths=PATHS, order=ORDER, ops=OPS, total=2736, *, fenced=False):
    n = len(paths)
    if sorted(order) != list(range(n)):
        raise ValueError("invalid order")
    neighbors = [(x, y) for k in range(n) for x, y in
                 zip([(u+k) % n for u in order], [(u+k) % n for u in order[1:]])]
    if set(neighbors) != {(x, y) for x in range(n) for y in range(n) if x != y}:
        raise ValueError("non-balanced neighbor order")
    times = {}
    records = csv.reader(f, strict=True)
    if next(records, None) != HEADER:
        raise ValueError("header")
    for expected, r in zip(row_keys(paths, order, ops), records, strict=True):
        wire = list(map(str, expected))
        if fenced and wire[1] in ("P32", "P64", "GB01"):
            wire[1] += "F"
        if r[:7]+r[8:] != wire or len(r) != 10:
            raise ValueError(("row", records.line_num, expected, r[:10]))
        if not r[7].isascii() or not r[7].isdigit() or not 0 < int(r[7]) <= 2**64-1:
            raise ValueError(("elapsed", records.line_num))
        case, path, width, i, _, size, reps, _, _ = expected
        key = case, path, width, i
        if key in times:
            raise ValueError("duplicate")
        times[key] = (int(r[7]), max(size, 1)*reps)
    if len(times) != total:
        raise ValueError("incomplete run")
    return times


def values(t, case, path, w):
    width = CASES[case][0] if w == "whole" else int(w)
    return [t[case, path, width, i] for i in range(16)]


def compare(t, case, path, w, ref):
    a, b = values(t, case, path, w), values(t, case, ref, w)
    if any(i[1] != j[1] for i, j in zip(a, b)):
        raise ValueError("different byte counts")
    ratios = [i[0]/j[0] for i, j in zip(a, b)]
    return median(ratios), sum(i[0] < j[0] for i, j in zip(a, b))


def ns(t, case, path, w):
    return median(a/b for a, b in values(t, case, path, w))


def report(t):
    yield "# Measured times and paired comparisons"
    yield ""
    yield "[Study](MEASUREMENT.md) · [Raw run](timings.csv) · [Analysis program](analyze.py)"
    yield ""
    yield "Median elapsed nanoseconds per input byte. Whole means one call per buffer. Each cell has 16 observations. The bulk path has a different interface and runs separately."
    yield ""
    yield "| Width | Input | " + " | ".join(PATHS) + " | Bulk |"
    yield "|---|---|" + "---:|"*9
    for w in WIDTHS:
        for case in CASES:
            a = " | ".join(f"{ns(t, case, p, w):.3f}" for p in PATHS)
            bulk = f"{ns(t, case, 'lossy', w):.3f}" if w == "whole" else "—"
            yield f"| {w} | {case} | {a} | {bulk} |"
    yield ""
    yield "## Paired time ratios"
    yield ""
    yield "Each cell gives the median of the per-round ratios and the number of strict wins for the numerator out of 16. A smaller ratio favors the numerator. The first two columns on whole inputs are the primary comparisons."
    yield ""
    pairs = [("P32", "rust32"), ("P64", "rust64"), ("P32", "ER01"), ("P64", "ER01"),
             ("P32", "matrix"), ("P64", "matrix"), ("rust64", "unscaled")]
    yield "| Width | Input | "+" | ".join(f"{p} / {q}" for p, q in pairs)+" |"
    yield "|---|---|" + "---:|"*len(pairs)
    for w in WIDTHS:
        for case in CASES:
            a = [compare(t, case, p, w, q) for p, q in pairs]
            yield f"| {w} | {case} | "+" | ".join(f"{r:.3f} ({n})" for r, n in a)+" |"
    yield ""
    for p, q in pairs:
        stats = [compare(t, c, p, "whole", q) for c in CASES]
        wins = sum(n for _, n in stats)
        count = sum(r < 1 and n >= 12 for r, n in stats)
        yield f"* {p} against {q} won {wins} of 80 whole-buffer pairs. {count} of 5 inputs met both thresholds."
    yield ""
    yield "## Setup"
    yield ""
    yield "Median nanoseconds per operation across 16 batches. Binding includes validation and policy agreement. It is timed independently of the other two operations."
    yield ""
    yield "| Operation | ns per operation |"
    yield "|---|---:|"
    for op in OPS:
        yield f"| {op} | {ns(t, 'setup', op, '0'):.2f} |"


def for_fenced_run(lines):
    # Report only the analysis of the supplied file. In particular, never
    # attach the archived results link to names with the new schedule.
    for line in lines:
        if "(timings.csv)" in line:
            yield "Supplied schedule with load fences. No archived times enter this report."
        else:
            yield line.replace("P32", "P32F").replace("P64", "P64F").replace("GB01", "GB01F")


def main():
    if len(sys.argv) == 3 and sys.argv[1] == "--fenced":
        with Path(sys.argv[2]).open(encoding="ascii", newline="") as f:
            t = read(f, fenced=True)
        sys.stdout.buffer.write(("\n".join(for_fenced_run(report(t)))+"\n").encode("utf-8"))
        return
    if len(sys.argv) > 2:
        raise ValueError("zero arguments to verify or one CSV to analyze")
    check = len(sys.argv) == 1
    csv_path = ROOT / "timings.csv" if check else Path(sys.argv[1])
    with csv_path.open(encoding="ascii", newline="") as f:
        t = read(f)
    result = "\n".join(report(t))+"\n"
    if check:
        if (ROOT / "ANALYSIS.md").read_text(encoding="utf-8") != result:
            raise ValueError("tables do not match run")
        print("2736 rows, balanced order, exact results and tables checked")
    else:
        sys.stdout.buffer.write(result.encode("utf-8"))


if __name__ == "__main__":
    main()
