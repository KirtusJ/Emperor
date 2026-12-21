"""Regenerate the six inert examples and byte literals from pinned policies.
Output goes into an empty directory. No code from there is loaded or run.
"""
from pathlib import Path
from subprocess import run
import sys

CASES = {
    "lines": ("41 80 f8 0a 41 0f 94 c0 44 01 c0",
              lambda s, x: (0, x == 10), 1),
    "gzip": ("45 89 c3 41 80 f8 8b 41 0f 94 c3 45 21 da 44 01 d0 "
             "41 80 f8 1f 41 0f 94 c2",
             lambda s, x: (x == 31, s == 1 and x == 139), 2),
    "pixel": ("41 80 e0 09 41 80 f8 00 41 0f 95 c0 45 89 c3 "
              "41 80 fa 00 41 0f 94 c2 45 21 d3 44 01 d8 45 89 c2",
              lambda s, x: (bool(x & 9), s == 0 and bool(x & 9)), 2),
}


def counter(abi, text):
    entry = "4889f9440fb6d289f2" if abi == "sysv" else "450fb6d0"
    code = bytes.fromhex(text)
    skip = len(code) + 13
    return (bytes.fromhex(entry + "31c04531c94139d173") + bytes([skip])
            + bytes.fromhex("460fb60409") + code + bytes.fromhex("41ffc14139d172")
            + bytes([256 - skip]) + bytes.fromhex("49c1e2204c09d0c3"))


def table(step, states):
    data = bytearray(b"FT01") + bytes([states - 1])
    for s in range(states):
        for b in range(256):
            t = step(s, b)
            if b == 255 or t != step(s, b + 1):
                data.extend([b, *t])
    return bytes(data)


def new(path, data):
    with path.open("xb") as f:
        f.write(data)


def command(*args, stdin=b"", status=0):
    p = run(args, input=stdin, capture_output=True)
    if p.returncode != status:
        raise ValueError((args, p.returncode, p.stderr))
    return p.stdout


def build(out, emperor, fold, proof):
    out = Path(out)
    out.mkdir(parents=True, exist_ok=False)
    entries = ["// Fixed literal images for immutable linkage. See examples.py."]
    for name, (text, step, states) in CASES.items():
        policy = out / f"{name}.ft01"
        new(policy, table(step, states))
        for abi, call, variant in (("sysv", "sysv64", "SystemV"),
                                   ("windows", "win64", "Windows")):
            stem = f"{name}-{abi}"
            src = out / f"{stem}.ef01"
            cert = out / f"{stem}.sf01"
            new(src, counter(abi, text))
            new(cert, command(fold, "prove", abi, policy, src))
            raw = command(emperor, "derive", abi, src)
            new(out / f"{stem}.ew01", raw)
            for cmd in ((emperor, "check", abi, src),
                        (proof, "check", abi, policy, src, cert)):
                command(*cmd, stdin=raw)
                for change in (raw[:-1], raw+b"\0", raw[:8]+b"\x90"+raw[9:]):
                    command(*cmd, stdin=change, status=1)
            unit = f"{name}_{abi}"
            entries.extend(["entry!(", f"    {unit},", f"    EM_{unit.upper()},",
                            f"    EM_{unit.upper()}_BYTES,", f'    "{call}",',
                            f"    {variant},", f'    "{name}",', f'    "{stem}",',
                            f"    {len(raw)},"])
            for i in range(0, len(raw), 14):
                seq = ",".join(str(x) for x in raw[i:i+14])
                entries.append(f'    ".byte {seq}",')
            entries.append(");")
    new(out / "linked.rs", ("\n".join(entries)+"\n").encode("ascii"))


if __name__ == "__main__":
    if len(sys.argv) != 5:
        raise SystemExit("examples.py NEW_DIR EMPEROR_SCATTER SPLENDIDA_FOLD SPLENDIDA_SCATTER")
    build(*sys.argv[1:])
