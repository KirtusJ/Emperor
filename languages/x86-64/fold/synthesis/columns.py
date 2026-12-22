"""Regenerate two independent five-state requests in fresh directories."""
import argparse
import hashlib
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory

# Rows index current state; columns index input bytes 0, 1, 2 and 3.
CASES = [
    ([(2,0,3,1), (4,2,1,3), (0,4,2,3), (1,3,0,4)], 101,
     "c3b10953b943f5e1210960dbc87d9574b10a12891127d174601ec6ee857e7d88"),
    ([(1,2,0,4), (2,3,4,0), (3,0,1,2), (4,1,2,0)], 179,
     "097a69d54c0a09ce2a30ba90764ad16640278455d34c6a2f2bb2564db661a8b7"),
]


def source(cells):
    out = bytearray(b"FT01\x04")
    for i in range(5):
        row = list(cells[i]) + [4] * 252 if i < 4 else [4] * 256
        for x, dest in enumerate(row):
            if x == 255 or dest != row[x + 1]:
                out.extend((x, dest, int(i != 4 and dest == 4)))
    return bytes(out)


def require(command, data, expected, cwd=None):
    r = run(command, input=data, cwd=cwd, capture_output=True, timeout=240)
    if r.returncode or (expected is not None and r.stdout != expected):
        raise ValueError(command, r.returncode, r.stderr[:200])


def test(args, root):
    src = root / "selected.ft01"
    for index, (cells, size, expected) in enumerate(CASES):
        raw = source(cells)
        if hashlib.sha256(raw).hexdigest() != expected:
            raise ValueError("changed task")
        src.write_bytes(raw)
        folder = root / str(index)
        require([args.tool, src, folder, "--factor"], b"", None)
        if ((folder / "COMPLETE").read_bytes() != b"ER01\n"
                or (folder / "policy.ft01").read_bytes() != raw):
            raise ValueError("incomplete or wrong source")
        for name, tag, extra in (("sysv", 1, 42), ("windows", 2, 40)):
            path = folder / (name + ".bin")
            img = path.read_bytes()
            proof = (folder / (name + ".sf01")).read_bytes()
            if len(img) != size + extra:
                raise ValueError("body size changed")
            require([args.emperor, "check", "er01", name], img, img)
            require([args.splendida, "check-fault", "4", "er01", name, src, path], proof, b"")
            if args.kernel:
                sv = b"SV01" + bytes([tag, len(img)]) + len(raw).to_bytes(2, "little")
                receipt = sv + bytes([len(proof)]) + img + raw + proof
                require(["lean", "-s", "65536", "--run", "FoldReplay.lean",
                         "er01", name, src, path], proof, receipt, args.kernel)
            print(index + 1, name, size, hashlib.sha256(img + proof).hexdigest())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("tool", "emperor", "splendida"):
        parser.add_argument(key, type=lambda p: Path(p).resolve(strict=True))
    parser.add_argument("--kernel", type=Path)
    with TemporaryDirectory() as d:
        test(parser.parse_args(), Path(d))
