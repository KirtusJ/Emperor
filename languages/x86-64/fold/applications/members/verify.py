"""Run fixed counter tests. Optional literal proofs and local benchmark inputs."""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parent
PINS = (
    "a73e7a883f6ea8de113dff59702975e60119b4b58d451d518a929f31c92e2059",
    "f83b3b354030d5dd58740c68ac4fecef64cb730a0d12a90362a7f23077f50d78",
    "c7d10f76a744c265ac121f1cc4c3da2cef710c732e290f7ae180a2a53028e4d8",
)


def require(ok, info):
    if not ok:
        raise ValueError(info)


def run(cmd, data, expect, status=0, cwd=ROOT):
    proc = subprocess.run(cmd, input=data, cwd=cwd, timeout=210, capture_output=True)
    require((proc.returncode, proc.stdout) == (status, expect),
            (cmd, proc.returncode, proc.stdout[:100], proc.stderr[:180]))
    if not status:
        require(not proc.stderr, proc.stderr[:180])


def check(args):
    table = ROOT / "members.ft01"
    raw = table.read_bytes()
    lower = (ROOT / "members.sl01").read_bytes()
    run([args.states, "prove", table], b"", lower)
    run([args.states, "exact", table, "3"], lower, b"")
    with TemporaryDirectory() as t:
        for abi in ("sysv", "windows"):
            image = ROOT / (abi + ".bin")
            b = image.read_bytes()
            cert = (ROOT / (abi + ".sf01")).read_bytes()
            run([args.emperor, "check", "er01", abi], b, b)
            pair = ["er01", abi, table, image]
            run([args.fold, "prove", *pair], b"", cert)
            run([args.fold, "check", *pair], cert, b"")
            # Change colon to semicolon. The shape remains well-typed.
            wrong = b.replace(b"\x41\x80\xf3\x3a", b"\x41\x80\xf3\x3b")
            require(wrong != b, "mutation absent")
            run([args.emperor, "check", "er01", abi], wrong, wrong)
            file = Path(t) / (abi + ".bin")
            file.write_bytes(wrong)
            run([args.fold, "check", *pair[:-1], file], cert, b"", 1)
    if args.lean:
        f = args.lean.parent.parent / "tests/data/members.reference"
        require(f.read_bytes()[:38] == raw, "policy mismatch with indexed replay")
        proof = raw + b"".join((ROOT / n).read_bytes() for n in
                               ("windows.bin", "windows.sf01", "sysv.bin", "sysv.sf01"))
        run(["lake", "env", "lean", "-s", "64000", "--run", ROOT / "Proof.lean"],
            b"", proof, cwd=args.lean)
        out = b"SN01\x03" + len(raw).to_bytes(2, "little") + len(lower).to_bytes(2, "little")
        run(["lake", "env", "lean", "-s", "64000", "--run", "StateReplay.lean", table, "3"],
            lower, out + raw + lower, cwd=args.lean)
        print("Literal member theorems and three-state bound passed.")


def count(data):
    seen = []
    # Count pairs before conversion to a dictionary, preserving duplicates.
    def pairs(items):
        seen.append(len(items))
    json.loads(data.decode("utf-8"), object_pairs_hook=pairs)
    return sum(seen)


def verify(reader, data):
    total = count(data)
    for option in ([], ["--indexed"]):
        run([reader, *option], data, f"{total}\n".encode())
    return total


def documents(args):
    examples = [
        b'{"a":2,"a":3}', b'{"":"::","\\u003a":"x:y"}',
        b'null', b'["a:",":",{},[]]', b'{"sub":{"a":[1,{"x:y":2}]}}',
        json.dumps({"Î:🍦": ["\x00", "\r:\t", {"\\": 'a"b'}]},
                   ensure_ascii=False).encode(),
    ]
    for pad in (4091, 4092, 4093, 4094, 4095, 8190):
        for n in (0, 1, 2, 3, 4, 33, 1001):
            value = "x" * pad + "\\" * n + '":{}'
            examples.append(json.dumps([value, {value: {"a": value}}]).encode())
    for data in examples:
        verify(args.reader, data)
    for opt in ([], ["--indexed"]):
        run([args.reader, *opt], b'{"a":"', b"", 1)
        run([args.reader, *opt], b":", b"1\n")
    run([args.reader, "--other"], b"", b"", 1)
    print(len(examples), "valid documents matched the reference on both paths.")
    if args.corpus:
        sizes = []
        for path, pin in zip(args.corpus, PINS):
            b = path.read_bytes()
            require(sha256(b).hexdigest() == pin, path)
            value = verify(args.reader, b)
            sizes.append((len(b), value))
            print(path.name, len(b), "bytes", value, "members", b.count(b":"), "raw colons")
        n, used, total = 0, 1, 0
        while True:
            length, members = sizes[n % 3]
            if used + length + 2 > 256 << 20:
                break
            used += length + int(n > 0)
            n += 1
            total += members
        require(total == 2115047, total)
        print(n, "documents,", (256 << 20) - used - 1, "padding spaces,", total, "members")


if __name__ == "__main__":
    parser = ArgumentParser()
    for name in ("emperor", "fold", "states", "reader"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--lean", type=Path)
    parser.add_argument("--corpus", type=Path, nargs=3, metavar=("CATALOG", "CANADA", "RELEASES"))
    options = parser.parse_args()
    for name in ("emperor", "fold", "states", "reader", "lean"):
        path = getattr(options, name)
        if path is not None:
            setattr(options, name, path.resolve(strict=True))
    check(options)
    documents(options)
