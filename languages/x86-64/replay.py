"""Trusted checkout only. Rebuild the Rust recognizer and independent controls."""
from pathlib import Path
import argparse
import subprocess as sp
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parent


def run(*cmd, **kwargs):
    sp.run(cmd, cwd=ROOT, check=True, **kwargs)


def examine(work, llvm):
    tests = work / "tests.exe"
    check = work / "check.exe"
    for extra, out in [("--test", tests), ("-O", check)]:
        run("rustc", "--edition", "2021", "-Dwarnings", extra, "check.rs", "-o", out)
    run(tests, "--nocapture")

    def verdict(code, args, expected):
        result = sp.run([check, *args], input=code, capture_output=True)
        if result.returncode != expected:
            raise ValueError((code.hex(), args, expected, result))

    raw = (ROOT / "borrow.bin").read_bytes()
    if raw != bytes.fromhex("83 ff 0b 19 c0 f7 d8 c3"):
        raise ValueError("unexpected source")
    verdict(raw, ["10"], 0)
    verdict(raw, ["11"], 1)
    for args in [[], ["-1"], ["10", "10"], ["4294967296"], ["+10"], [""]]:
        verdict(raw, args, 2)
    for bad in [raw[:-1], raw+b"\x00", raw[:3] + b"\x1b" + raw[4:],
                bytes.fromhex("31 c0 83 f9 0b 0f 92 c0 c3")]:
        verdict(bad, ["10"], 1)
    verdict(bytes.fromhex("31 c0 83 ff 00 0f 92 c0 c3"), ["4294967295"], 1)
    verdict(bytes.fromhex("31 c0 83 ff ff 0f 96 c0 c3"), ["4294967295"], 0)
    obj, body = work / "control.o", work / "control.bin"
    for opt in ("asm", "O3", "Os", "Oz"):
        if opt == "asm":
            if llvm:
                run("clang", "-target", "x86_64-unknown-linux-gnu", "-c", "borrow.s", "-o", obj)
            else:
                run("as", "--64", "borrow.s", "-o", obj)
        else:
            cc = ["clang", "-target", "x86_64-unknown-linux-gnu"] if llvm else ["gcc", "-m64"]
            run(*cc, "-"+opt, "-ffreestanding", "-c", "reference.c", "-o", obj)
        run("rust-objcopy" if llvm else "objcopy", "-j", ".text", "-O", "binary", obj, body)
        code = body.read_bytes()
        if opt == "asm" and code != raw:
            raise ValueError("assembly differs")
        status = sp.run([check, "10"], input=code).returncode
        if status not in (0, 1) or (opt == "asm" and status):
            raise ValueError("checker error or assembly mismatch")
        print(opt, len(code), code.hex(" "), "accepted" if not status else "outside grammar")
    if llvm:
        run("clang", "-target", "x86_64-pc-windows-msvc", "-O3", "-ffreestanding",
            "-c", "reference.c", "-o", obj)
        run("rust-objcopy", "--dump-section", f".text={body}", obj, work / "copy.obj")
        print("Windows target", body.read_bytes().hex(" "))


if __name__ == "__main__":
    options = argparse.ArgumentParser(description=__doc__)
    options.add_argument("--llvm", action="store_true")
    args = options.parse_args()
    with TemporaryDirectory() as temp:
        examine(Path(temp), args.llvm)
