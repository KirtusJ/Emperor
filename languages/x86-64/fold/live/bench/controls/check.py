"""Build and test the adjacent-pair controls with trusted local C and Rust compilers."""

import argparse
from pathlib import Path
from struct import Struct
import subprocess
import tempfile
from threading import Timer

HERE = Path(__file__).resolve().parent
MARKER = b"/*PAIR*/ 256, 256"
HEADER = Struct("<BBBI")
REPLY = Struct("<IB")
LIMIT = 1 << 20
PAIRS = [(10, 13), (255, 255)]


def specialize(source, a, b):
    if source.count(MARKER) != 1 or any(type(x) is not int or not 0 <= x <= 255 for x in (a, b)):
        raise ValueError("expected a single marker and two literal bytes")
    return source.replace(MARKER, f"{a}, {b}".encode("ascii"))


def expected(a, b, state, data):
    # A sequential transition oracle independent of the two window reductions.
    hits = 0
    for x in data:
        if state and x == b:
            hits += 1
        state = int(x == a)
    return hits, state


def exercise(exe, pairs):
    with subprocess.Popen([exe], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        timeout = Timer(30, proc.kill)  # Detect missing flushes without hanging the test.
        timeout.start()
        try:
            def ask(a, b, initial, data):
                proc.stdin.write(HEADER.pack(a, b, initial, len(data)) + data)
                proc.stdin.flush()
                reply = proc.stdout.read(REPLY.size)
                want = REPLY.pack(*expected(a, b, initial, data))
                if reply != want:
                    raise AssertionError((exe, a, b, initial, len(data), reply, want))
                return REPLY.unpack(reply)

            for a, b in pairs:
                sample = bytes([b, a, b, a, a, b, b, a])
                for initial in (0, 1):
                    whole = ask(a, b, initial, sample)
                    for cut in range(len(sample) + 1):
                        left, mid = ask(a, b, initial, sample[:cut])
                        right, end = ask(a, b, mid, sample[cut:])
                        if (left + right, end) != whole:
                            raise AssertionError((exe, a, b, initial, cut))
                    ask(a, b, initial, bytes(range(256)))
                for n in (10, 13, 26):
                    # Exercise LF, CR and control-Z in the binary response.
                    data = bytes([a]) * n if a == b else bytes([a, b]) * n
                    ask(a, b, 1 if a == b else 0, data)
                ask(a, b, 1, bytes([a, b]) * (LIMIT // 2))
            proc.stdin.close()
            if proc.stdout.read() or proc.wait() != 0:
                raise AssertionError(f"{exe} failed clean EOF or wrote extra bytes")
        finally:
            timeout.cancel()


def reject(exe, fixed):
    a, b = fixed or PAIRS[0]
    good = HEADER.pack(a, b, 1, 0)
    bad = [good[:i] for i in range(1, HEADER.size)]
    bad += [
        HEADER.pack(a, b, 2, 0),
        HEADER.pack(a, b, 255, 0),
        HEADER.pack(a, b, 0, LIMIT + 1) + bytes(LIMIT + 1),
        HEADER.pack(a, b, 0, 0xFFFFFFFF),
        HEADER.pack(a, b, 1, 2) + bytes([a]),
    ]
    if fixed:
        bad += [HEADER.pack(a ^ 1, b, 0, 0), HEADER.pack(a, b ^ 1, 0, 0)]
    for i, packet in enumerate(bad):
        p = subprocess.run([exe], input=good + packet, capture_output=True, timeout=15)
        if p.returncode != 1 or p.stdout != REPLY.pack(0, 1):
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
    with tempfile.TemporaryDirectory() as folder:
        for ext, command in compilers.items():
            source = (HERE / f"pair.{ext}").read_bytes()
            for fixed in [None, *PAIRS]:
                tag = "param" if fixed is None else f"{fixed[0]}_{fixed[1]}"
                stem = Path(folder) / f"pair_{ext}_{tag}"
                src, exe = stem.with_suffix("." + ext), stem.with_suffix(".exe")
                src.write_bytes(source if fixed is None else specialize(source, *fixed))
                subprocess.run([*command, src, "-o", exe], check=True)
                exercise(exe, [fixed] if fixed else [*PAIRS, (0, 26), (13, 10), (0, 0)])
                reject(exe, fixed)
                print(f"{stem.name} passed")


if __name__ == "__main__":
    main()
