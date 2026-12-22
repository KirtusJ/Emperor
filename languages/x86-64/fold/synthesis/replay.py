"""Inert replay. Pass --kernel from a Splendida lake environment for Lean."""
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory
import argparse
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import interlock
import tasks

APPLICATIONS = {
    "members": "members/members.ft01", "blocks": "blocks/blocks.ft01",
    "frames": "frames/spans.ft01", "mbox": "mbox/starts.ft01",
}


def program_list():
    folders = sorted((HERE / "programs").iterdir())
    if {p.name for p in folders} != set(APPLICATIONS) | set(tasks.TASKS) | {"interlock"}:
        raise ValueError("unexpected set of programs")
    for folder in folders:
        files = {a + ext for a in ("sysv", "windows") for ext in (".bin", ".sf01")}
        policy = folder / "policy.ft01"
        if folder.name in APPLICATIONS:
            policy = HERE.parent / "applications" / APPLICATIONS[folder.name]
        else:
            files.add("policy.ft01")
            if folder.name == "interlock":
                expected = interlock.encode()
            else:
                expected = tasks.table(*tasks.TASKS[folder.name][:2])
            if policy.read_bytes() != expected:
                raise ValueError(folder.name + " policy")
        if files != {f.name for f in folder.iterdir()}:
            raise ValueError(folder.name + " unexpected inventory")
        yield folder, policy


def require(command, data, expected, status=0, cwd=None):
    result = run(command, input=data, capture_output=True, timeout=150, cwd=cwd)
    if result.returncode != status or result.stdout != expected:
        raise RuntimeError(command, result.returncode, result.stderr[:350], status, len(expected))


def check_pair(args, variant, policy, path, proof, work):
    raw = policy.read_bytes()
    image = path.read_bytes()
    tag = 1 if variant == "sysv" else 2
    type_cmd = [args.emperor, "check", "er01", variant]
    spec_cmd = [args.splendida, "check", "er01", variant]
    require(type_cmd, image, image)
    require(spec_cmd + [policy, path], proof, b"")
    if path.parent.name == "interlock":
        for label, status in (("4", 0), ("0", 1), ("5", 2)):
            require([args.splendida, "check-fault", label, "er01", variant, policy, path],
                    proof, b"", status=status)
    if args.kernel:
        receipt = b"SV01" + bytes([tag, len(image)]) + len(raw).to_bytes(2, "little") + bytes([len(proof)])
        lean = ["lean", "-s", "65536", "--run", "FoldReplay.lean", "er01", variant]
        require(lean + [policy, path], proof, receipt + image + raw + proof, cwd=args.kernel)
    # Keep the source well-formed and change only the expected event in
    # every run. Flipping just one can merge neighbors and test only the
    # decoder. A static byte checker cannot detect this discrepancy.
    changed = work / "policy.ft01"
    alternative = bytearray(raw)
    for j in range(7, len(raw), 3):
        alternative[j] ^= 1
    changed.write_bytes(alternative)
    require(spec_cmd + [changed, path], proof, b"", status=1)
    # A different ABI tag must be an invalid certificate.
    require(spec_cmd + [policy, path], proof[:4] + bytes([3-tag]) + proof[5:], b"", status=2)
    # A trailing byte must fail both checks independently.
    extended = work / "bytes.bin"
    extended.write_bytes(image + b"\0")
    require(type_cmd, extended.read_bytes(), b"", status=2)
    require(spec_cmd + [policy, extended], proof, b"", status=2)
    if args.kernel and path.parent.name == "interlock":
        require(lean + [changed, path], proof, b"", status=1, cwd=args.kernel)


def main(args):
    args.emperor = args.emperor.resolve(strict=True)
    args.splendida = args.splendida.resolve(strict=True)
    interlock.verify()
    with TemporaryDirectory() as temp:
        for i, (folder, policy) in enumerate(program_list(), 1):
            for abi in ("sysv", "windows"):
                check_pair(args, abi, policy, folder / f"{abi}.bin",
                           (folder / f"{abi}.sf01").read_bytes(), Path(temp))
            print(i, folder.name, "both ABIs", flush=True)
        print(2*i, "accepted pairs,", 8*i, "specific Rust refusals plus six fault checks;",
              "kernel receipts and two kernel controls" if args.kernel else "Rust only")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("emperor", type=Path)
    parser.add_argument("splendida", type=Path)
    parser.add_argument("--kernel", type=Path)
    main(parser.parse_args())
