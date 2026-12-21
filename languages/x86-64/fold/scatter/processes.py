"""Exercise the three standalone programs through pipes and file handles."""
from argparse import ArgumentParser
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory
import gzip
import re
import stat
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
from examples import build, command


def expected(mode, data):
    if mode == "lf-byte":
        return [m.start() for m in re.finditer(b"\n", data)]
    if mode == "gzip-magic-end":
        return [m.end()-1 for m in re.finditer(b"\x1f\x8b", data)]
    return [i for i, b in enumerate(data) if b & 9 and (not i or not (data[i-1] & 9))]


def test(args):
    p = Path(__file__).resolve().parent / "examples"
    modes = ("lf-byte", "gzip-magic-end", "qa-run")
    n = 16384
    data = [b"", b"\n", b"abc", b"\r\n\n\0\xff", b"partial\r", b"\x1f\x8b",
            bytes(10*n+3), bytes(range(256))*131, b"\x00"*(n-1)+b"\x1f\x8b\x1f",
            b"\x00"*(n-1)+b"\x08\x09\x01\x00\x08", b"\n"*(n+1),
            b"\x01"*(n+3), gzip.compress(b"first")+gzip.compress(b"second")]
    with TemporaryDirectory() as d:
        q = Path(d)/"case #1"
        build(q, args.encoder, args.source, args.proof)
        if {x.name for x in p.iterdir()} != {x.name for x in q.iterdir()}:
            raise ValueError("catalog mismatch")
        for file in p.iterdir():
            if file.read_bytes() != (q/file.name).read_bytes():
                raise ValueError(file.name)
        # Misbinding otherwise good inputs.
        for abi, wrong in (("windows","sysv"), ("sysv","windows")):
            src = p/f"gzip-{abi}.ef01"
            raw = (p/f"gzip-{abi}.ew01").read_bytes()
            cert = p/f"gzip-{abi}.sf01"
            command(args.encoder, "check", wrong, src, stdin=raw, status=2)
            command(args.proof, "check", abi, p/"gzip.ft01", src,
                    p/f"gzip-{wrong}.sf01", stdin=raw, status=2)
            command(args.proof, "check", abi, p/"pixel.ft01", src, cert, stdin=raw, status=2)
        fixture = Path(d)/"data [1] # µ.bin"
        trials = 0
        for raw in data:
            fixture.write_bytes(raw)
            fixture.chmod(stat.S_IREAD)
            try:
                for mode in modes:
                    wanted = b"".join(f"{i}\n".encode() for i in expected(mode,raw))
                    for action in ("index", "verify"):
                        cmd = [args.reader, mode, action]
                        with fixture.open("rb") as f:
                            pfile = run(cmd, stdin=f, capture_output=True, check=True)
                        if pfile.stdout != wanted or command(*cmd, stdin=raw) != wanted:
                            raise ValueError((mode,action,len(raw)))
                        trials += 2
            finally:
                fixture.chmod(stat.S_IREAD|stat.S_IWRITE)
        # Keep a change of state at a worker cut, a batch cut and EOF.
        limit = 1 << 20
        edge = bytearray(2 * limit + 7)
        for offset in [limit // 4, (limit + 2) // 3, limit // 2, limit,
                       limit + limit // 2, 2 * limit, len(edge) - 2]:
            edge[offset-2:offset+2] = b"\x0a\x1f\x8b\x01"
        jobs = 0
        for raw in (b"", b"\x1f\x8b\n\x09\x08\x00\x01", bytes(edge)):
            fixture.write_bytes(raw)
            for mode in modes:
                want = b"".join(f"{i}\n".encode() for i in expected(mode, raw))
                for action in ("index", "verify"):
                    for width in ("1", "3", "4", "32"):
                        cmd = (args.reader, mode, action, "--jobs", width)
                        with fixture.open("rb") as f:
                            result = run(cmd, stdin=f, capture_output=True, check=True)
                        if result.stdout != want or command(*cmd, stdin=raw) != want:
                            raise ValueError((mode, action, width, len(raw)))
                        jobs += 2
        for args_bad in [(), ("0",), ("-1",), ("+1",), ("01",), ("33",), ("2", "tail")]:
            if command(args.reader, "lf-byte", "verify", "--jobs", *args_bad, status=3):
                raise ValueError("output for invalid worker selection")
        print(jobs, "batched file and pipe reports, 7 worker refusals")
        command(args.reader, "gzip", "index", status=3)
        command(args.reader, "lf-byte", "extra", status=3)
        command(args.reader, "qa-run", "index", "tail", status=3)
        print(trials, "file and pipe reports, all examples identical")


if __name__ == "__main__":
    parser = ArgumentParser()
    for key in ("encoder","source","proof","reader"):
        parser.add_argument(key, type=Path)
    test(parser.parse_args())
