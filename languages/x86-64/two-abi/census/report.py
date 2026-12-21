"""Regenerate decision tables in memory and summarize the checked records."""
import csv
import io
from collections import Counter
from pathlib import Path
import subprocess
import sys

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here))
from design import cells, confirm, pairs


def must(ok, label):
    if not ok:
        raise ValueError(label)


def parse(blob):
    return list(csv.DictReader(io.StringIO(blob.decode("ascii")), delimiter="\t"))


def ready(exe):
    confirm()
    res = subprocess.run([exe], stdin=subprocess.DEVNULL, capture_output=True, timeout=60, check=True)
    for file, data in (("decisions.tsv", res.stdout), ("pairs.tsv", res.stderr)):
        must(data == (here / file).read_bytes(), f"replay differs for {file}")
    records = parse((here / "extents.tsv").read_bytes())
    judgments = parse(res.stdout)
    design = cells()
    count = Counter()
    limits = set()
    measured = {}
    for x, body, row in zip(design, records, judgments, strict=True):
        must(x.name == body["cell"] == row["cell"], x.name)
        ok = row["decision"] == "accepted" and x.limit is not None and x.limit >= 0
        if ok:
            must(row["reversed"] == "other-abi", x.name)
            limits.add(x.limit)
        measured[x.name] = (ok, body["bytes"])
        count["unwind", body["unwind"]] += 1
        for field in (x.group, x.tool + " " + x.target, x.level):
            if x.limit is not None or field == "signed":
                count[field, "cells"] += 1
                count[field, "accepted"] += int(ok)
    source_pairs = Counter()
    for a, b, gap in pairs(design):
        x, y = measured[a.name], measured[b.name]
        source_pairs[a.abi, gap, "total"] += 1
        if x[1] == "-" or y[1] == "-":
            continue
        source_pairs[a.abi, gap, "extents"] += 1
        source_pairs[a.abi, gap, "byte_equal"] += int(x[1] == y[1])
        if x[0] and y[0]:
            source_pairs[a.abi, gap, "both_accepted"] += 1
            source_pairs[a.abi, gap, "bytes_differ_among_accepted"] += int(x[1] != y[1])
            source_pairs[a.abi, gap, "directions"] += 2
    seen = set()
    for r in parse(res.stderr):
        k = (r.pop("abi"), int(r.pop("distance")))
        must(k not in seen, k)
        seen.add(k)
        for name, n in r.items():
            must(source_pairs[k[0], k[1], name] == int(n), (k, name))
    must(seen == {(a, g) for a in ("win64", "sysv") for g in (0, 1)}, seen)
    print("limits", sorted(limits))
    print("distinct accepted extents", len({b for ok, b in measured.values() if ok}))
    for field in sorted({key[0] for key in count if key[1] == "cells"}):
        print(field, count[field, "accepted"], "/", count[field, "cells"])
    for (key, note), n in sorted(count.items()):
        if key == "unwind":
            print(key, note, n)
    print(res.stderr.decode("ascii"), end="")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: report.py DECISION-EXECUTABLE")
    ready(Path(sys.argv[1]).resolve(strict=True))
