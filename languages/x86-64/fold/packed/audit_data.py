"""Negative controls for the paired-data reader, no local package search."""

from io import StringIO
from pathlib import Path
import runpy

ROOT = Path(__file__).resolve().parent
read = runpy.run_path(str(ROOT / "analyze.py"))["read"]
rows = (ROOT / "timings.csv").read_text(encoding="ascii").splitlines(keepends=True)


def reject(data, **kw):
    try:
        read(StringIO("".join(data)), **kw)
    except ValueError:
        return
    raise RuntimeError("invalid measurement accepted")


def main():
    data = read(StringIO("".join(rows)))
    if len(data) != 2736:
        raise RuntimeError("positive control")
    reject(rows[:-1])
    reject(rows+[rows[-1]])
    reject(rows[:98]+[rows[99], rows[98]]+rows[100:])
    reject(rows[:97]+[rows[98]]+rows[98:])
    for i in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]:
        d = rows[97].strip().split(",")
        d[i] = "-" if i != 7 else "0"
        reject(rows[:97]+[",".join(d)+"\n"]+rows[98:])
    print("14 analysis controls refused")
    for src, hist, config, label in (
        ("basic.csv", ROOT / "timings.csv", {}, ",P32F,"),
        ("four.csv", ROOT / "grouped/timings.csv", dict(
            paths=("rust64", "P64", "GB01", "ER01"), order=(0, 1, 3, 2),
            ops=runpy.run_path(str(ROOT / "analyze.py"))["OPS"] +
                ["full", "transfer", "accelerated"], total=1504), ",GB01F,"),
    ):
        current = (ROOT / "fenced" / src).read_text(encoding="ascii")
        previous = hist.read_text(encoding="ascii")
        read(StringIO(current), fenced=True, **config)
        reject([current], **config)
        reject([previous], fenced=True, **config)
        reject([current.replace(label, label[:-2]+",", 1)], fenced=True, **config)
    print("Two fenced schedules checked and six schedule substitutions refused")


if __name__ == "__main__":
    main()
