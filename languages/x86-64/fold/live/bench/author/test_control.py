"""Check unchanged and fixed two-state controls using trusted local compilers.

Use python -IB test_control.py [--rustc PATH] [--cc PATH] [--cc-flags ...].
The final option consumes the remaining arguments. Only the literal expressions
below are compiled. The workers accept no expressions over their binary pipes.
"""

import argparse
from pathlib import Path
from struct import pack
import subprocess
import tempfile
from threading import Timer

HERE = Path(__file__).resolve().parent
LIMIT = 1 << 20
PREFIX = 13
EDITS = {
    b"/*FIXED*/ false": b"true",
    b"/*NEXT*/ false": b"(b == 13) || (s && b == 255)",
    b"/*EMIT*/ false": b"s && (b == 10 || b == 13)",
}


def fixed_source(source):
    for before, after in EDITS.items():
        if source.count(before) != 1:
            raise ValueError(f"expected one {before!r}")
        source = source.replace(before, after)
    return source


def cell(s, b):
    next_state = s if b == 255 else int(b == 13)
    return next_state + (2 if s and b in (10, 13) else 0)


TABLE = bytes(cell(s, b) for s in (0, 1) for b in range(256))
INCUMBENT = bytes([1]) * 512


def config(required, proposed, prefix=PREFIX):
    return bytes([1, prefix]) + required + proposed


def suffix(data):
    return pack("<BI", 2, len(data)) + data


def expected(data):
    count, state = 0, 1
    for x in data:
        event, state = divmod(cell(state, x), 2)
        count += event
    return pack("<IB", count, state)


def exercise(exe, fixed):
    with subprocess.Popen([exe], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        timer = Timer(60, proc.kill)
        timer.start()
        try:
            def check(request, want):
                proc.stdin.write(request)
                proc.stdin.flush()
                got = proc.stdout.read(len(want))
                if got != want:
                    raise AssertionError((exe, request[:12], len(request), want, got))

            good = config(TABLE, TABLE)
            check(good, b"\0")
            for i in range(512):
                wrong = bytearray(TABLE)
                wrong[i] ^= 1
                check(config(TABLE, wrong), b"\1")
                wrong[i] = TABLE[i] ^ 2
                check(config(wrong, TABLE), b"\1")
                wrong[i] = 4 if i % 2 == 0 else 255
                check(config(wrong, wrong), b"\1")
            # A matching table still has to preserve both parts of the prefix.
            check(config(TABLE, TABLE, prefix=10), b"\1")
            bad_event = bytearray(TABLE)
            bad_event[PREFIX] = 3
            check(config(bad_event, bad_event), b"\1")
            check(config(INCUMBENT, INCUMBENT), bytes([fixed]))
            if not fixed:
                check(suffix(b"\r\r"), pack("<IB", 0, 1))
            check(good, b"\0")
            # The empty request must start in 1 even after a query ended in 0.
            for data in (b"\n", b"", b"\r\r\n", bytes(range(256)), b"\r" * LIMIT):
                check(suffix(data), expected(data))
            for x in range(256):
                # First query visits row 1. The leading zero reaches row 0.
                for data in (bytes([x]), bytes([0, x])):
                    check(suffix(data), expected(data))
            proc.stdin.close()
            if proc.stdout.read() or proc.wait() != 0:
                raise AssertionError(f"{exe} failed clean EOF or wrote extra bytes")
        finally:
            timer.cancel()


def malformed(exe):
    good = config(TABLE, TABLE)
    wrong = config(TABLE, INCUMBENT)
    cases = [
        (suffix(b""), b""),
        (wrong + suffix(b""), b"\1"),
        (good + wrong + suffix(b"\r"), b"\0\1"),
        (b"\x01", b""),
        (good[:-1], b""),
        (good + b"\x03", b"\0"),
        (good + suffix(b"")[:-1], b"\0"),
        (good + suffix(b"abc")[:-1], b"\0"),
        (good + suffix(bytes(LIMIT + 1)), b"\0"),
    ]
    for i, (request, want) in enumerate(cases):
        p = subprocess.run([exe], input=request, capture_output=True, timeout=15)
        if p.returncode != 1 or p.stdout != want:
            raise AssertionError((exe, i, p.returncode, p.stdout, p.stderr))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rustc", default="rustc")
    parser.add_argument("--cc", default="cc")
    parser.add_argument("--cc-flags", nargs=argparse.REMAINDER, default=[])
    args = parser.parse_args()
    compilers = {
        "rs": [args.rustc, "--edition=2021", "-O", "-C", "overflow-checks=yes"],
        "c": [args.cc, "-std=c11", "-O3", "-Wall", "-Wextra", "-Wpedantic", *args.cc_flags],
    }
    folder = Path(tempfile.mkdtemp(prefix="author-controls-"))
    print(f"Build outputs in {folder}")
    for ext, command in compilers.items():
        source = (HERE / f"control.{ext}").read_bytes()
        for fixed in (False, True):
            stem = folder / f"control_{ext}_{'fixed' if fixed else 'resident'}"
            src, exe = stem.with_suffix("." + ext), stem.with_suffix(".exe")
            src.write_bytes(fixed_source(source) if fixed else source)
            subprocess.run([*command, src, "-o", exe], check=True)
            exercise(exe, fixed)
            malformed(exe)
            print(f"{stem.name} passed")


if __name__ == "__main__":
    main()
