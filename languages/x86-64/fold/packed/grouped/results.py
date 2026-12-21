"""Regenerate the schedule-specific tables. No experimental data are dropped."""
from pathlib import Path
import runpy
import sys

D = Path(__file__).resolve().parent
m = runpy.run_path(str(D.parent / "analyze.py"))
paths = ("rust64", "P64", "GB01", "ER01")
order = (0, 1, 3, 2)
ops = m["OPS"] + ["full", "transfer", "accelerated"]
fenced = len(sys.argv) == 3 and sys.argv[1] == "--fenced"
source = Path(sys.argv[2]) if fenced else D / "timings.csv"
with source.open(encoding="ascii", newline="") as f:
    t = m["read"](f, paths, order, ops, 1504, fenced=fenced)


def report():
    yield "# Four-step loop and host-specific controls"
    yield ""
    yield "[Design](../GROUPS.md) · [Raw timings](timings.csv) · [Analysis](results.py)"
    yield ""
    yield "Each time is the median ns per byte from 16 rounds. Each ratio is the median of 16 paired time ratios with the four-step loop in the numerator. Parentheses show strict wins. A smaller ratio favors GB01."
    yield ""
    yield "| Width | Input | Rust 64 | P64 | GB01 | ER01 | vs Rust 64 | vs P64 | vs ER01 |"
    yield "|---|---|---:|---:|---:|---:|---:|---:|---:|"
    for w in ["whole", "4096", "32", "1"]:
        for c in m["CASES"]:
            med = " | ".join(f"{m['ns'](t,c,p,w):.3f}" for p in paths)
            full = [m["compare"](t,c,"GB01",w,r) for r in ["rust64", "P64", "ER01"]]
            ratios = " | ".join(f"{r:.3f} ({n})" for r, n in full)
            yield f"| {w} | {c} | {med} | {ratios} |"
    yield ""
    for w in ["whole", "4096", "32", "1"]:
        st = [m["compare"](t, c, "GB01", w, "rust64") for c in m["CASES"]]
        wins = sum(n for _, n in st)
        matches = sum(n >= 12 and r < 1 for r, n in st)
        yield f"* Width {w} gave {wins} of 80 wins against Rust 64, meeting both thresholds on {matches} of 5 inputs."
    yield ""
    yield "## Setup"
    yield ""
    yield "Medians per operation across 16 batches. Transfer checks a new schedule against a previously verified P64 claim. It excludes the original check, process startup and optional kernel replay."
    yield ""
    yield "| Operation | ns per operation |"
    yield "|---|---:|"
    for op in ops:
        yield f"| {op} | {m['ns'](t,'setup',op,'0'):.2f} |"


lines = m["for_fenced_run"](report()) if fenced else report()
s = "\n".join(lines) + "\n"
if fenced or sys.argv[1:] == ["--render"]:
    sys.stdout.buffer.write(s.encode("utf-8"))
elif sys.argv[1:] or s != (D / "RESULTS.md").read_text(encoding="utf-8"):
    raise ValueError("report mismatch")
else:
    print("1504 measurements match the schedule, outputs and table")
