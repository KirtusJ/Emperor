"""Count only two named whitespace flags on LF-terminated additions.

All failures are explicit under python -O. The Git run is local, with
no working tree, no external diff, no text conversion and no user config.
"""

from argparse import ArgumentParser
from itertools import product
import os
from pathlib import Path
import re
from subprocess import run
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parent
WS = b" \t\r"


def need(v, msg):
    if not v:
        raise ValueError(msg)


def indent(body):
    size = len(body)-len(body.lstrip(b" \t"))
    return body[:size].count(b" \t")


def flags(body):
    interior = body.rstrip(WS)
    return len(interior) < len(body), bool(indent(interior))


def observe(lines):
    runargs = [
        "git", "-c", "core.autocrlf=false",
        "-c", "core.whitespace=blank-at-eol,space-before-tab,-blank-at-eof,-cr-at-eol",
        "diff", "--no-index", "--no-ext-diff", "--no-textconv", "--no-color",
        "--check", "--text", "--", "old", "new",
    ]
    with TemporaryDirectory() as d:
        env = {k: v for k, v in os.environ.items() if not k.upper().startswith("GIT_")}
        env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull,
                   GIT_ATTR_NOSYSTEM="1", LC_ALL="C", GIT_CEILING_DIRECTORIES=str(Path(d).parent))
        (Path(d) / "old").write_bytes(b"")
        (Path(d) / "new").write_bytes(b"".join(row+b"\n" for row in lines)+b"sentinel\n")
        p = run(runargs, cwd=d, env=env, capture_output=True, timeout=45)
        need(p.returncode == 3 and not p.stderr, (p.returncode, p.stderr[:140]))
    result = {}
    records = p.stdout.split(b"\n")
    need(records[-1] == b"" and len(records)%2 == 1, "broken git diagnostics")
    for header, detail in zip(records[0:-1:2], records[1::2]):
        r = re.fullmatch(b"new:([0-9]+): (.+)\\.", header)
        need(r, header[:60])
        n = int(r[1])
        need(1 <= n <= len(lines) and n not in result, n)
        need(detail == b"+"+lines[n-1], (n, detail[:40], lines[n-1][:40]))
        bits = r[2].split(b", ")
        eq = (b"trailing whitespace" in bits, b"space before tab in indent" in bits)
        need(sum(eq) == len(bits), header[:140])
        result[n] = eq
    return [result.get(i+1, (False, False)) for i in range(len(lines))]


def machine(name):
    p = (ROOT / (name+".ft01")).read_bytes()
    src = (ROOT / "Lines.lean").read_text(encoding="utf-8")
    header = f"def {name} : Bytes :="
    need(src.count(header) == 1, "ambiguous literal")
    raw = src.split(header)[1].split("\n\n", 1)[0].strip()
    need(re.fullmatch(r"\[[0-9,\s]+\]", raw), "unexpected proof syntax")
    need(bytes(map(int, raw[1:-1].split(","))) == p, "different literal "+name)
    need(p[:4] == b"FT01" and p[4] < 8, name)
    rows, i = [], 5
    for _ in range(p[4]+1):
        row = []
        while len(row) < 256:
            b, q, n = p[i:i+3]
            i += 3
            need(b >= len(row) and q <= p[4] and n < 2, name)
            row.extend([(q, n)]*(b+1-len(row)))
        rows.append(row)
    need(i == len(p), name)
    return rows


def apply(rows, data):
    q = total = 0
    for b in data:
        q, n = rows[q][b]
        total += n
    return total, q


def check(args, data, expected=b"", status=0):
    p = run(args, input=data, capture_output=True, timeout=20)
    need(p.returncode == status and (expected is None or p.stdout == expected),
         (args, p.returncode, p.stdout[:100], p.stderr[:120]))
    return p.stdout


def native(path, name, raw, expected):
    table = ROOT / (name+".ft01")
    cert = (ROOT / (name+".sl01")).read_bytes()
    check([path.states, "exact", table, str(table.read_bytes()[4]+1)], cert)
    other = ROOT / ("events.ft01" if name == "diagnostics" else "diagnostics.ft01")
    with TemporaryDirectory() as d:
        for mode in ("p32", "p64"):
            data = check([path.assistant, "derive", mode], table.read_bytes(), None)
            target = Path(d) / "data"
            target.write_bytes(data)
            for abi in ("windows", "sysv"):
                sym = ROOT.parent / f"{mode}-{abi}.bin"
                check([path.checker, mode, abi, sym], data)
                check([path.assistant, "check", mode, abi, table, sym], data)
            check([path.reader, mode, table, target], raw,
                  f"{len(raw)}\t{expected}\t0\n".encode("ascii"))
            check([path.reader, mode, other, target], raw, status=2)


def main():
    ap = ArgumentParser()
    for key in ["checker", "assistant", "states", "reader"]:
        ap.add_argument(key, type=Path)
    args = ap.parse_args()
    lines = [bytes(x) for n in range(8) for x in product(b" \t\rX", repeat=n)]
    for b in range(256):
        if b != 10:
            lines.extend([bytes([b]), b" \t"+bytes([b])+b" \t"])
    actual = observe(lines)
    stream = b"".join(row+b"\n" for row in lines)
    a = machine("events")
    d = machine("diagnostics")
    total_a = total_d = disagreements = 0
    for i, (line, bits) in enumerate(zip(lines, actual)):
        need(flags(line) == bits, (i, line, bits))
        n = indent(line) + int(bits[0])
        t = sum(bits)
        need(apply(a, line+b"\n") == (n, 0), ("events", line))
        need(apply(d, line+b"\n") == (t, 0), ("diagnostics", line))
        need(bool(n) == bool(t), ("decision", line))
        need(apply(a, line)[0] == indent(line), ("immediate", line))
        need(apply(d, line)[0] == int(bits[1]), ("deferred", line))
        disagreements += n != t
        total_a += n
        total_d += t
    need((len(lines), len(stream), disagreements, total_a, total_d, sum(map(any, actual))) ==
         (22355, 169521, 894, 19565, 18506, 17240), "unexpected comparison result")
    for k in (1, 2, 3, 64, 65, 512, 4097, 65536):
        row = b" \t"*k+b"\n"
        need(apply(a, row) == (k+1, 0) and apply(d, row) == (1, 0), k)
    print("lines", len(lines), "bytes", len(stream), "disagreements", disagreements,
          "immediate", total_a, "flags", total_d, "flagged lines", sum(map(any, actual)), flush=True)
    for name, total in [("events", total_a), ("diagnostics", total_d)]:
        native(args, name, stream, total)


if __name__ == "__main__":
    main()
