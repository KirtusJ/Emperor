"""Reproduce the closed unsigned threshold fixture. Never execute proposed bytes."""
import argparse
import hashlib
from pathlib import Path
from statistics import median
import subprocess
from tempfile import TemporaryDirectory
from time import perf_counter_ns

ROOT = Path(__file__).resolve().parent
EXPECTED = {
    "inclusive": bytes.fromhex("31 c0 83 ff 0a 0f 96 c0 c3"),
    "below":     bytes.fromhex("31 c0 83 ff 0b 0f 92 c0 c3"),
}


def require(condition, subject):
    if not condition:
        raise ValueError(subject)


def rebuild(work, llvm):
    for name, expected in EXPECTED.items():
        src, obj, raw = ROOT / (name + ".s"), work / (name + ".o"), work / name
        if llvm:
            assemble = ["clang", "-target", "x86_64-unknown-linux-gnu", "-c"]
            copy = "rust-objcopy"
        else:
            assemble = ["as", "--64"]
            copy = "objcopy"
        subprocess.run([*assemble, src, "-o", obj], check=True)
        subprocess.run([copy, "-O", "binary", "-j", ".text", obj, raw], check=True)
        require(raw.read_bytes() == expected, name)


def compare(cmp, candidate, refs):
    """For stable, small regular files in a trusted test directory only."""
    matches = []
    for ref in refs:
        code = subprocess.run([cmp, "-s", "--", ref, candidate]).returncode
        if code == 0:
            matches.append(ref.name)
        elif code != 1:
            raise OSError(f"comparison failed ({code})")
    if len(matches) > 1:
        raise ValueError("ambiguous reference identity")
    return matches[0] if matches else None


def time_ms(action):
    action()
    times = []
    for _ in range(9):
        start = perf_counter_ns()
        action()
        times.append((perf_counter_ns() - start) / 1e6)
    return " ".join(f"{t:.3f}" for t in (min(times), median(times), max(times)))


def exercise(work, args):
    refs = [work / name for name in EXPECTED]
    a, b = EXPECTED.values()
    rebuild(work, args.llvm)
    for name, match in [("A", "below"), ("B", "inclusive"), ("C", "inclusive")]:
        candidate = ROOT / "proposals" / (name + ".bin")
        require(compare(args.cmp, candidate, refs[:1]) == (match if name != "A" else None), name)
        require(compare(args.cmp, candidate, refs) == match, name)
        print(name, match)

    p = work / "received"
    p.write_bytes(a)
    (work / "received.md").write_text("Wrong note: tests signed x < 11.", encoding="ascii")
    require(compare(args.cmp, p, refs) == "inclusive", "note changed decision")
    # A comparison already matching the first entry must fail on a missing second one.
    for candidate, choices, error in [(p, refs + [work / "absent"], OSError),
                                      (p, [refs[0], refs[0]], ValueError),
                                      (work / "absent", refs, OSError)]:
        try:
            compare(args.cmp, candidate, choices)
        except error:
            continue
        raise ValueError("could not distinguish comparison or reference errors")

    # Show why reopening a submission after comparison is not a safe handoff.
    signed = a[:6] + b"\x9e" + a[7:]
    p.write_bytes(signed)
    require(p.read_bytes() != refs[0].read_bytes(), "changed file")
    require(compare(args.cmp, p, refs) is None, "signed change")

    # Both mixed forms, all proper prefixes, all one-byte extensions and substitutions.
    old = a[:6] + b[6:]
    wrong = b[:6] + a[6:]
    for value in [old, wrong, signed, a + b"\x00", b + b"\x00", b"", a[:-1]]:
        p.write_bytes(value)
        (work / "received.sha256").write_text(hashlib.sha256(value).hexdigest(), encoding="ascii")
        require(compare(args.cmp, p, refs) is None, "unauthorized")
    require((0xffffffff > 10) and int.from_bytes(b"\xff"*4, "little", signed=True) <= 10,
            "signed witness")

    def reject(data):
        require(data not in (a, b), "byte equality")
        if args.all_cmp:
            p.write_bytes(data)
            require(compare(args.cmp, p, refs) is None, "cmp")

    for raw in (a, b):
        for i, original in enumerate(raw):
            reject(raw[:i])
            for value in range(256):
                if value != original:
                    reject(raw[:i] + bytes([value]) + raw[i+1:])
        for value in range(256):
            reject(raw + bytes([value]))
    print("4590 substitutions, 18 prefixes, 512 extensions, all cmp:", args.all_cmp)
    p.write_bytes(b)

    def reuse():
        require(compare(args.cmp, p, refs) == "below", "comparison")

    print("min median max in ms, fresh processes after a warmup")
    print("generate and check both", time_ms(lambda: rebuild(work, args.llvm)))
    print("two comparisons       ", time_ms(reuse))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--llvm", action="store_true", help="use clang and rust-objcopy")
    parser.add_argument("--cmp", default="cmp", help="local GNU cmp executable")
    parser.add_argument("--all-cmp", action="store_true", help="run cmp for the full edit sweep")
    with TemporaryDirectory() as directory:
        exercise(Path(directory), parser.parse_args())
