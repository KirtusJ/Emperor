"""Compare the two frozen tools as byte-producing and byte-checking processes."""

from pathlib import Path
from argparse import ArgumentParser
from subprocess import run
from tempfile import TemporaryDirectory

D = Path(__file__).resolve().parent


def require(cond, reason):
    if not cond:
        raise ValueError(reason)


def check(cmd, data, out=b"", status=0):
    result = run(cmd, input=data, capture_output=True, timeout=20)
    require(result.stdout == out and result.returncode == status,
            (cmd, result.returncode, result.stderr[:100]))


def main():
    p = ArgumentParser()
    for key in ("emperor", "splendida", "examples"):
        p.add_argument(key, type=Path)
    args = p.parse_args()
    data = bytes(2048)
    with TemporaryDirectory() as tmp:
        t = Path(tmp) / "policy"
        t.write_bytes(b"FT01\x00\xff\x00\x00")
        for abi in ("windows", "sysv"):
            for k in range(2, 9):
                raw = args.examples / f"{abi}-{k}.bin"
                check([args.emperor, "emit", abi, str(k)], b"", raw.read_bytes())
                check([args.emperor, "check", abi, str(k), raw], data)
                check([args.splendida, abi, str(k), t, raw], data)
        cmd = [args.emperor, "check", "sysv", "8", raw]
        check(cmd, data[1:], status=2)
        check(cmd, data+b"\0", status=2)
        check(cmd, data[:-1]+b"\x80", status=2)
        check(cmd, b"\x40"+data[1:])
        check([args.splendida, "sysv", "8", t, raw], b"\x40"+data[1:], status=2)
        other = Path(tmp) / "other"
        other.write_bytes(raw.read_bytes()[:-1]+b"\x00")
        check(cmd[:-1]+[other], data, status=2)
        check([args.emperor, "check", "windows", "8", raw], data, status=2)
        for k in ("1", "08", "9", "+2", "3.5", "-1"):
            check([args.emperor, "emit", "sysv", k], b"", status=3)
    print("14 image identities, two receivers and 13 adverse cases")


if __name__ == "__main__":
    main()
