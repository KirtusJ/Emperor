"""Run the tools as separate processes, with optional literal kernel replay."""
from argparse import ArgumentParser
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parent


def check(command, data, expected, status=0, cwd=ROOT):
    result = run(command, input=data, capture_output=True, timeout=240, cwd=cwd)
    if (result.returncode, result.stdout) != (status, expected):
        raise ValueError((command, result.returncode, result.stdout[:120], result.stderr[:300]))


def run_case(args, work):
    policy = ROOT / "spans.ft01"
    table = policy.read_bytes()
    bound = (ROOT / "spans.sl01").read_bytes()
    check([args.states, "prove", policy], b"", bound)
    check([args.states, "exact", policy, "10"], bound, b"")
    if args.lean:
        state = ["lake", "env", "lean", "-s", "64000", "--run", "StateReplay.lean", policy]
        reply = b"SN01\x0a" + len(table).to_bytes(2, "little") + len(bound).to_bytes(2, "little")
        check(state + ["10"], bound, reply + table + bound, cwd=args.lean)
        check(state + ["11"], bound, b"", 1, args.lean)

    for tag, abi in enumerate(("sysv", "windows"), 1):
        src = ROOT / (abi + ".bin")
        image = src.read_bytes()
        proof = (ROOT / (abi + ".sf01")).read_bytes()
        pair = ["er01", abi, policy, src]
        check([args.emperor, "check", *pair[:2]], image, image)
        check([args.fold, "prove", *pair], b"", proof)
        check([args.fold, "check", *pair], proof, b"")
        altered = bytearray(image)
        altered[image.index(bytes.fromhex("20435501"))] ^= 1
        other = work / "changed.bin"
        other.write_bytes(altered)
        check([args.emperor, "check", *pair[:2]], altered, altered)
        check([args.fold, "check", *pair[:-1], other], proof, b"", 1)
        if args.lean:
            fold = ["lake", "env", "lean", "-s", "64000", "--run", "FoldReplay.lean"]
            reply = (b"SV01" + bytes([tag, len(image)]) + len(table).to_bytes(2, "little")
                     + bytes([len(proof)]) + image + table + proof)
            check(fold + pair, proof, reply, cwd=args.lean)
            check(fold + pair[:-1] + [other], proof, b"", 1, args.lean)
    for blob, n in [
        (b"", 0), (b"12345~", 0), (b"~123}~", 0), (b"~123}}~", 1),
        (b"~1234}~\0\0\0\0~", 1), (b"~1234", 0),
        (b"~1234~1234~", 2), (b"~123}~" * 10000, 0),
        (b"\x00" * 8186 + b"~123}}~", 1), (b"~\x00\xff\x00\xff~" * 10000, 10000),
    ]:
        check([args.reader], blob, f"{n}\n".encode("ascii"))
    print("exact type and policy inputs, state bound, two rejected successors, ten streams")
    if args.lean:
        print("kernel outputs checked for successes and refusals")


if __name__ == "__main__":
    ap = ArgumentParser()
    for name in ("emperor", "fold", "states", "reader"):
        ap.add_argument(name, type=Path)
    ap.add_argument("--lean", type=Path, help="Splendida proof/lean directory with built modules")
    conf = ap.parse_args()
    for key, value in vars(conf).items():
        if value is not None:
            setattr(conf, key, value.resolve(strict=True))
    with TemporaryDirectory() as temp:
        run_case(conf, Path(temp))
