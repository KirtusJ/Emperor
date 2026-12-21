"""Build the optional proof modules in a local Splendida checkout.

Check the kernel receipts against literal files. Never run a supplied image.
The input limits apply to the proof driver, outside Splendida's Rust core.
"""

from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory
import sys


ROOT = Path(__file__).resolve().parent


def replay(directory, root):
    run(["lake", "build", "Splendida.Observation", "Splendida.RegisterProof"],
        cwd=directory, check=True, timeout=300)
    for name, tag in [("sysv", 1), ("windows", 2)]:
        raw = (ROOT / (name + ".bin")).read_bytes()
        policy = (ROOT / "scalars.ft01").read_bytes()
        cert = (ROOT / (name + ".sf01")).read_bytes()

        def attempt(image=raw, table=policy, witness=cert, abi=name, old=False, code=1):
            (root / "image").write_bytes(image)
            (root / "table").write_bytes(table)
            cmd = ["lake", "env", "lean", "-s", "64000", "--run", "FoldReplay.lean"]
            if not old:
                cmd.append("er01")
            p = run(cmd + [abi, root / "table", root / "image"], cwd=directory,
                    capture_output=True, input=witness, timeout=200)
            expected = b""
            if code == 0:
                header = bytes([tag, len(image), len(table) % 256,
                                len(table) // 256, len(witness)])
                expected = b"SV01" + header + image + table + witness
            if p.returncode != code or p.stdout != expected:
                raise RuntimeError((name, p.returncode, code, p.stdout[:64], p.stderr[:200]))
        attempt(code=0)
        change = bytearray(raw)
        change[51 if name == "windows" else 53] ^= 1
        attempt(image=change)
        attempt(table=policy + b"\0")
        attempt(witness=cert[:-1] + cert[-2:-1])
        attempt(abi="sysv" if name == "windows" else "windows")
        attempt(old=True, code=2)
        attempt(image=raw.ljust(235, b"\0"), code=2)
        attempt(witness=cert.ljust(23, b"\0"), code=2)
        print(name, 9 + len(raw) + len(policy) + len(cert), "receipt and 7 negatives")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: kernel.py <local Splendida repository>")
    with TemporaryDirectory() as tmp:
        replay(Path(sys.argv[1]).resolve() / "proof" / "lean", Path(tmp))
