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


def switching(args):
    q = ROOT / "detail"
    ordered = [ROOT / (name + ".ft01") for name in ["escape", "clear", "raised"]]
    if args.cascade:
        check([args.cascade, "table", *ordered], b"", (ROOT / "spans.ft01").read_bytes())
        check([args.cascade, "prove", *ordered], b"", (ROOT / "spans.fc01").read_bytes())
        for a, b in [(q, ROOT), (ROOT, q)]:
            command = [args.cascade, "check", *ordered, a / "spans.ft01"]
            check(command, (a / "spans.fc01").read_bytes(), b"")
            check(command, (b / "spans.fc01").read_bytes(), b"", status=2)
    for tag, abi in enumerate(("sysv", "windows"), 1):
        image, cert = q / (abi + ".bin"), q / (abi + ".sf01")
        policy = q / "spans.ft01"
        mapping = q / "spans.fc01"
        extras = [q / (n + "-" + abi + ".bin") for n in ("inert", "mask", "dependent", "independent")]
        for sample in [image, *extras]:
            proof = cert.read_bytes()
            raw = sample.read_bytes()
            check([args.emperor, "check", "er01", abi], raw, raw)
            check([args.fold, "check", "er01", abi, policy, sample], proof, b"")
            check([args.fold, "prove", "er01", abi, policy, sample], b"", proof)
        check([args.fold, "check", "er01", abi, policy, ROOT / (abi + ".bin")],
              cert.read_bytes(), b"", status=1)
        if args.lean:
            for selected in (image, q / ("independent-" + abi + ".bin")):
                items = [p.read_bytes() for p in [*ordered, policy, mapping, selected, cert]]
                wish = b"VC01" + bytes([tag]) + b"".join(len(r).to_bytes(2, "little") for r in items)
                cmd = ["lake", "env", "lean", "-s", "64000", "--run",
                       "CascadeReplay.lean", *ordered, policy, abi, selected, cert]
                check(cmd, items[4], wish + b"".join(items), cwd=args.lean)
                print(abi, selected.name, "kernel reply checked", flush=True)
    # Same length, offset, event history and final coarse state.
    for head in (b"~}x12}", b"~1234}"):
        check([args.reader, "--detail-at", "6"], head,
              b'{"status":"pending","bytes":6,"count":0,"candidates":[10,11]}\n')
        check([args.reader, "--detail-at", "6"], head + b"x~",
              b'{"status":"ready","bytes":8,"count":1,"exact_at":7,"escape_bit":false,"length_capped":0}\n')
    blob = b"}" * 16382
    check([args.reader, "--detail-at", "2"], blob,
          b'{"status":"pending","bytes":16382,"count":0,"candidates":[0,6]}\n')
    check([args.reader, "--detail-at", "2"], blob + b"~1234~",
          b'{"status":"ready","bytes":16388,"count":1,"exact_at":16383,"escape_bit":false,"length_capped":0}\n')
    check([args.reader, "--detail-at", "3"], b"~12}",
          b'{"status":"ready","bytes":4,"count":0,"exact_at":3,"escape_bit":true,"length_capped":2}\n')
    for pos in ("5", "-1", "", "+5", "2x", "18446744073709551616"):
        check([args.reader, "--detail-at", pos], b"~123", b"", status=1)
    print("detailed images, equal-width controls and desktop handoffs passed")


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
    ap.add_argument("--cascade", type=Path, help="independent quotient tool")
    ap.add_argument("--lean", type=Path, help="Splendida proof/lean directory with built modules")
    conf = ap.parse_args()
    for key, value in vars(conf).items():
        if value is not None:
            setattr(conf, key, value.resolve(strict=True))
    with TemporaryDirectory() as temp:
        run_case(conf, Path(temp))
    switching(conf)
