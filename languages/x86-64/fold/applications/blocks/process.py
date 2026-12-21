"""Measure fresh, offline receiver processes. Run from this directory."""

from pathlib import Path
import subprocess
import sys
from time import perf_counter_ns


def run(tools, abi):
    image = f"{abi}.bin"
    proof = Path(f"{abi}.sf01").read_bytes()
    code = Path(image).read_bytes()
    suffix = ".exe" if sys.platform == "win32" else ""
    e = str(tools / f"emperor-fold{suffix}")
    s = str(tools / f"splendida-fold{suffix}")
    tasks = [
        ("type", [e, "check", abi], code, code),
        ("check", [s, "check", abi, "blocks.ft01", image], proof, b""),
        ("prove", [s, "prove", abi, "blocks.ft01", image], b"", proof),
    ]
    print("operation,round,calls,total_ns")
    for i in range(12):
        for name, argv, data, expected in (tasks if i % 2 == 0 else reversed(tasks)):
            start = perf_counter_ns()
            result = subprocess.run(argv, input=data, capture_output=True, timeout=20)
            dt = perf_counter_ns() - start
            if result.returncode or result.stdout != expected or result.stderr:
                raise ValueError(f"unexpected result in {name} round {i}")
            if i:
                print(f"{name},{i},1,{dt}")


if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[2] not in {"windows", "sysv"}:
        raise SystemExit("usage: process.py local-tools-directory windows|sysv")
    run(Path(sys.argv[1]).resolve(strict=True), sys.argv[2])
