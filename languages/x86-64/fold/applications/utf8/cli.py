"""Replay offline CLI contracts and the separately bound native reader.

All paths are local. A damaged byte sequence only goes to the checkers.
Optional remaining paths supply raw data, never executable images.
"""

from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory
import sys


ROOT = Path(__file__).resolve().parent


def check(cmd, raw, expected, answer=b""):
    p = run(cmd, input=raw, capture_output=True, timeout=45)
    if p.returncode != expected or (answer is not None and p.stdout != answer):
        raise RuntimeError((cmd, p.returncode, p.stdout[:150], p.stderr[:150]))
    return p


def verify(emperor, proof, abi, tmp):
    image = ROOT / (abi + ".bin")
    table = ROOT / "scalars.ft01"
    witness = (ROOT / (abi + ".sf01")).read_bytes()
    data = image.read_bytes()
    args = ["er01", abi]
    opposite = "windows" if abi == "sysv" else "sysv"
    check([emperor, "check", *args], data, 0, data)
    trace = check([emperor, "explain", *args], data, 0, None).stdout
    if not trace.startswith(b"offset\t") or len(trace.splitlines()) < 5:
        raise RuntimeError("missing type derivation")
    check([emperor, "check", abi], data, 2)
    check([emperor, "check", "er01", opposite], data, 2)
    check([emperor, "check", *args], data[:-1], 2)
    check([emperor, "check", *args], data + b"\0", 2)
    check([proof, "prove", *args, table, image], b"", 0, witness)
    replay = [proof, "check", *args, table, image]
    check(replay, witness, 0)
    check(replay, witness + b"\x00", 2)
    check(replay, witness[:-1], 2)
    check([proof, "check", abi, table, image], witness, 2)
    check([proof, "check", "er01", opposite, table, image], witness, 2)
    changed = bytearray(data)
    changed[51 if abi == "windows" else 53] ^= 1
    path = tmp / "changed.bin"
    path.write_bytes(changed)
    check([emperor, "check", *args], changed, 0, changed)
    wrong = check([proof, "check", *args, table, path], witness, 1)
    if b"Step" not in wrong.stderr:
        raise RuntimeError(wrong.stderr[:200])
    print(abi, "offline checks OK", wrong.stderr.decode("ascii").strip())


def corpora(paths):
    yield "empty", b""
    yield "boundary", b"\xef\xbb\xbf\r\n\xc0\x80\xed\x9f\xbf\xf0\x9f\x8f"
    yield "all pairs", b"".join(i.to_bytes(2, "big") for i in range(65536))
    yield "cross read", b"a" * 16383 + b"\xf4\x8f\xbf\xbf" + b"\xf4\x90\xbf"
    for path in paths:
        raw = path.read_bytes()
        yield path.name, raw
        yield path.name + " late errors", raw + b"\xe0\x80\xf0\x90\xff\xf4\x8f\x80"


def main(emperor, proof, reader, *paths):
    with TemporaryDirectory() as tmp:
        for abi in ("sysv", "windows"):
            verify(emperor, proof, abi, Path(tmp))
    for name, raw in corpora(paths):
        count = len(raw.decode("utf-8", errors="replace"))
        check([reader], raw, 0, str(count).encode() + b"\n")
        print(name, len(raw), count)
    p = run([reader, "unknown"], input=b"", capture_output=True, timeout=10)
    if p.returncode == 0 or p.stdout:
        raise RuntimeError("unexpected argument handling")


if __name__ == "__main__":
    if len(sys.argv) < 4:
        raise SystemExit("usage: cli.py emperor-fold splendida-fold count [data ...]")
    main(*(Path(a).resolve(strict=True) for a in sys.argv[1:]))
