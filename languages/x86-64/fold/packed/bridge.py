"""End-to-end integration with receiver-selected files and a fixed native loop."""

import argparse
from pathlib import Path
from random import Random
from subprocess import run
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
APP = HERE.parent / "applications"


def call(cmd, data, status=0, wanted=b""):
    p = run(cmd, input=data, capture_output=True, timeout=30)
    if p.returncode != status or (wanted is not None and p.stdout != wanted):
        raise RuntimeError((cmd, len(data), p.returncode, p.stdout[:100], p.stderr[:100]))
    return p.stdout


def policies():
    return [APP / name / (file + ".ft01")
            for name, file in [("blocks", "blocks"), ("mbox", "starts"), ("utf8", "scalars")]]


def reference(raw):
    if raw[:4] != b"FT01" or raw[4] > 7:
        raise ValueError("policy")
    offset = 5
    states = []
    for _ in range(raw[4] + 1):
        row = []
        while len(row) < 256:
            x, q, n = raw[offset:offset+3]
            offset += 3
            if x < len(row) or n > 1 or q > raw[4]:
                raise ValueError("state")
            row += [(q, n)] * (x + 1 - len(row))
        states.append(row)
    if offset != len(raw):
        raise ValueError("end")
    return states


def output(states, blob):
    value = q = 0
    for x in blob:
        q, event = states[q][x]
        value += event
    return f"{len(blob)}\t{value}\t{q}\n".encode("ascii")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("type_checker", type=Path)
    parser.add_argument("assistant", type=Path)
    parser.add_argument("reader", type=Path)
    args = parser.parse_args()
    tool, worker, exe = [p.resolve(strict=True) for p in vars(args).values()]
    rng = Random(0xFEED)
    marker = b"/*--*/\nFrom test\n\xf0\x9f\x8c\x8d\xed\xa0\x80"
    inputs = [b"", bytes(range(256)), rng.randbytes(100_001), marker * 10007]
    inputs += [b"a" * (32768-i) + marker for i in range(len(marker))]
    bodies = 0
    with TemporaryDirectory() as d:
        data = Path(d) / "rows"
        for table in policies():
            t = table.read_bytes()
            states = reference(t)
            expected = [output(states, blob) for blob in inputs]
            for mode, length in [("p32", 1024), ("p64", 2048)]:
                rows = call([worker, "derive", mode], t, wanted=None)
                if len(rows) != length:
                    raise ValueError("length")
                data.write_bytes(rows)
                use = [exe, mode, table, data]
                for blob, out in zip(inputs, expected):
                    call(use, blob, wanted=out)
                    bodies += 1
                for abi in ("windows", "sysv"):
                    src = HERE / f"{mode}-{abi}.bin"
                    shape = [tool, mode, abi, src]
                    goal = [worker, "check", mode, abi, table, src]
                    call(shape, rows)
                    call(goal, rows)
                    for mistake in [rows[:-1], rows+b"\0"]:
                        call(shape, mistake, 2)
                        call(goal, mistake, 2)
                    alternative = bytearray(rows)
                    alternative[0] ^= 8 if mode == "p32" else 64
                    # A legal bit change with a different meaning.
                    call(shape, alternative)
                    call(goal, alternative, 1)
                    other = "windows" if abi == "sysv" else "sysv"
                    call([tool, mode, other, src], rows, 2)
                for bad in [alternative, rows[:-1], rows+b"\0"]:
                    data.write_bytes(bad)
                    call(use, marker, 2)
                data.write_bytes(rows)
                other_policy = next(q for q in policies() if q != table)
                call([exe, mode, other_policy, data], marker, 2)
        call([worker, "derive", "p64"], b"FT01\x08" + b"\xff\0\0"*9, 2)
        call([exe, "implicit", table, data], marker, 3)
    print(bodies, "native stream comparisons with exact results and refusal controls")


if __name__ == "__main__":
    main()
