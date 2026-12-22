"""Build and exercise the two first-fault workers in both modes."""

import argparse
from pathlib import Path
from struct import pack, unpack
import subprocess
import tempfile
from threading import Timer

HERE = Path(__file__).resolve().parent
MARKER = b"/*MATRIX*/ 255"
LIMIT = 1 << 20
FIRST = bytes([0, 1, 2, 3, 1, 2, 4, 0, 2, 0, 3, 1, 4, 0, 1, 2])
SECOND = bytes([4, 3, 1, 0, 0, 0, 2, 3, 1, 0, 0, 1, 2, 3, 3, 2])


def specialize(source, table):
    if source.count(MARKER) != 1 or len(table) != 16:
        raise ValueError("expected one marker and 16 transitions")
    if any(type(x) is not int or not 0 <= x <= 4 for x in table):
        raise ValueError("each transition must be an integer from 0 to 4")
    return source.replace(MARKER, b", ".join(str(x).encode("ascii") for x in table))


def expected(table, state, data):
    events = 0
    for x in data:
        if state != 4:
            state = table[4 * state + x] if x < 4 else 4
            events += int(state == 4)
    return events, state


def exercise(exe, fixed):
    with subprocess.Popen([exe], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        timer = Timer(60, proc.kill)  # A missing flush must fail instead of hanging.
        timer.start()
        try:
            def exchange(request, want):
                proc.stdin.write(request)
                proc.stdin.flush()
                got = proc.stdout.read(len(want))
                if got != want:
                    raise AssertionError((exe, request[:33], len(request), got, want))
                return got

            def install(need, offer, refused):
                exchange(b"\x01" + need + offer, bytes([refused]))

            def scan(table, initial, data):
                request = pack("<BBI", 2, initial, len(data)) + data
                want = pack("<IB", *expected(table, initial, data))
                return unpack("<IB", exchange(request, want))

            install(FIRST, SECOND, True)
            install(FIRST, FIRST, False)
            for i in range(16):
                altered = bytearray(FIRST)
                altered[i] = (altered[i] + 1) % 5
                for need, offer in [(FIRST, altered), (altered, FIRST)]:
                    install(need, offer, True)
                    scan(FIRST, i // 4, bytes([i % 4]))
                altered[i] = 5 if i % 2 == 0 else 255
                install(altered, altered, True)
                scan(FIRST, i // 4, bytes([i % 4]))
            sample = bytes([1, 1, 2, 0, 3, 10, 13, 26, 255, 0])
            for table in (FIRST, SECOND):
                if table == SECOND:
                    install(SECOND, SECOND, fixed)
                    if fixed:
                        scan(FIRST, 0, b"\0")
                        break
                for state in range(5):
                    for x in range(256):
                        scan(table, state, bytes([x]))
                    whole = scan(table, state, sample)
                    for cut in range(len(sample) + 1):
                        left, mid = scan(table, state, sample[:cut])
                        right, end = scan(table, mid, sample[cut:])
                        if (left + right, end) != whole:
                            raise AssertionError((exe, state, cut))
                scan(table, 0, bytes(LIMIT))
                scan(table, 0, bytes(LIMIT - 1) + b"\xff")
                scan(table, 4, bytes(LIMIT))
                install(FIRST, SECOND, True)
                scan(table, 0, b"\0")
            proc.stdin.close()
            if proc.stdout.read() or proc.wait() != 0:
                raise AssertionError(f"{exe} failed clean EOF or wrote extra bytes")
        finally:
            timer.cancel()


def malformed(exe):
    good = b"\x01" + FIRST + FIRST
    empty = pack("<BBI", 2, 0, 0)
    cases = [
        (empty, b""),
        (b"\x01" + FIRST + SECOND + empty, b"\x01"),
        (good + b"\x03", b"\0"),
        (good + good[:-1], b"\0"),
        (good + empty[:-1], b"\0"),
        (good + pack("<BBI", 2, 5, 0), b"\0"),
        (good + pack("<BBI", 2, 0, LIMIT + 1) + bytes(LIMIT + 1), b"\0"),
        (good + pack("<BBI", 2, 4, 2) + b"\xff", b"\0"),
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
    folder = Path(tempfile.mkdtemp(prefix="matrix-controls-"))
    print(f"Build outputs in {folder}")
    for ext, command in compilers.items():
        source = (HERE / f"matrix.{ext}").read_bytes()
        for fixed in (False, True):
            stem = folder / f"matrix_{ext}_{'fixed' if fixed else 'param'}"
            src, exe = stem.with_suffix("." + ext), stem.with_suffix(".exe")
            src.write_bytes(specialize(source, FIRST) if fixed else source)
            subprocess.run([*command, src, "-o", exe], check=True)
            exercise(exe, fixed)
            malformed(exe)
            print(f"{stem.name} passed")


if __name__ == "__main__":
    main()
