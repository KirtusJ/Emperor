"""Compare complete, untrimmed replications with the initial rule."""
from pathlib import Path
import runpy
import sys

ROOT = Path(__file__).resolve().parent
initial = runpy.run_path(str(ROOT / "analyze.py"))
CASES, read = initial["CASES"], initial["read"]
compare, ns = initial["compare"], initial["ns"]
TRIALS = ["generic-ordinary", "generic-bounded", "native-bounded", "native-ordinary"]


def report():
    yield "# Four matched controls"
    yield ""
    yield "[Protocol](CONTROL.md) · [Source](measure.rs) · [Analysis](controls.py)"
    yield ""
    yield "Each row compares within a single process. Ratios divide linked time by safe Rust time, paired by round. The range spans five per-input medians. All 16 observations per input are included. Wins count strict improvements. The decision column counts inputs meeting both thresholds."
    yield ""
    yield "| Run | Layout | Width | Paired ratio range | Wins / 80 | Meet / 5 |"
    yield "|---|---|---|---:|---:|---:|"
    runs = {}
    for tag in TRIALS:
        with (ROOT / "controls" / (tag+".csv")).open(encoding="ascii", newline="") as f:
            t = runs[tag] = read(f)
        for p, r in [("P32", "rust32"), ("P64", "rust64")]:
            for w in ["whole", "4096", "32", "1"]:
                st = [compare(t, c, p, w, r) for c in CASES]
                lo, hi = min(a for a, _ in st), max(a for a, _ in st)
                met = sum(a < 1 and b >= 12 for a, b in st)
                wins = sum(b for _, b in st)
                yield (f"| [{tag}](controls/{tag}.csv) | {p} | {w} | "
                       f"{lo:.3f}–{hi:.3f} | {wins} | {met} |")
    yield ""
    yield "## Whole buffers"
    yield ""
    yield "Entries are median ns per byte, including the indicated wrapper. Each pair of times comes from the same run."
    yield ""
    yield "| Run | Input | P32 | Rust 32 | P64 | Rust 64 |"
    yield "|---|---|---:|---:|---:|---:|"
    for tag, t in runs.items():
        for c in CASES:
            vals = " | ".join(f"{ns(t,c,p,'whole'):.3f}" for p in initial["PATHS"][:4])
            yield f"| {tag} | {c} | {vals} |"


if __name__ == "__main__":
    rendered = "\n".join(report())+"\n"
    if sys.argv[1:] == ["--render"]:
        sys.stdout.buffer.write(rendered.encode("utf-8"))
    elif sys.argv[1:] or (ROOT / "CONTROLS.md").read_text(encoding="utf-8") != rendered:
        raise ValueError("readback")
    else:
        print("4 x 2736 timings and summary match")
