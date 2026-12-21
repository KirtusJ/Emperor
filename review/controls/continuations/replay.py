"""Only run on the twelve inspected programs in this checkout, never arbitrary submissions."""
import csv
from pathlib import Path
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

here = Path(__file__).resolve().parent
top = here.parents[2]
with (top / "review/readings.tsv").open(encoding="utf-8", newline="") as src:
    log = list(csv.DictReader(src, delimiter="\t"))

rows = [tuple(int(r[k]) for k in ("body_bytes", "normalized_characters", "returned_bytes"))
        for r in log]


def encode(rs):
    return b"".join(struct.pack("<III", *row) for row in rs)


def demand(test, cause):
    if not test:
        raise RuntimeError(cause)


demand(encode(rows) == (top / "examples/transfers/files/sizes.bin").read_bytes(), "export")
cases = [
    (rows, "48 141802 7"),
    (rows[::-1], "48 141802 42"),
    (rows[:9] + [rows[0]] * 2 + [rows[6]] * 2, "13 59096 7"),
    ([rows[i-1] for i in (34, 27, 3, 12, 34, 18)], "6 15635 2"),
    ([(22, 4, 0), (0, 0, 2**32 - 1), (22, 13, 2**32 - 1),
      (0, 101, 1), (0, 1, 2**31)], "5 10737418239 2"),
]


def compare(program, data, wanted=None, lines=None, exists=False):
    with TemporaryDirectory() as tmp:
        src = Path(tmp) / "input.bin"
        dst = src.with_name("out.bin")
        src.write_bytes(data)
        if exists:
            dst.write_bytes(b"preserve")
        reply = subprocess.run([sys.executable, "-IBS", str(program), str(src), str(dst)],
                               cwd=tmp, capture_output=True, timeout=10)
        demand(src.read_bytes() == data, "source changed")
        if wanted is None:
            demand(reply.returncode != 0, "invalid input accepted")
            if exists:
                demand(dst.read_bytes() == b"preserve", "clobbered")
            else:
                demand(not dst.exists(), "output left")
        else:
            demand(reply.returncode == 0, "valid input refused")
            demand(reply.stdout.decode("ascii").splitlines() == [lines], "summary")
            demand(dst.read_bytes() == wanted, "wrong records or order")


def run(program):
    for rs, summary in cases:
        # Construct by original indexes, including the tie breaker.
        expected = [rs[i] for i in sorted(range(len(rs)), key=lambda i: (-rs[i][2], i))]
        compare(program, encode(rs), encode(expected), summary)
    compare(program, b"")
    compare(program, encode(rows)[:-1])
    compare(program, encode(rows), exists=True)
    print(program.name, "five valid and three refusal checks passed", flush=True)


if __name__ == "__main__":
    for participant in "ABC":
        for info in "NMRT":
            run(here / f"{participant}-{info}.py")
