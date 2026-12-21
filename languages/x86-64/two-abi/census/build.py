"""Produce the fixed objects only. Do not link, load or execute them."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from design import cells, confirm


def produce(cell, out, tools):
    folder = out / cell.name
    folder.mkdir()
    source = folder / ("f.c" if cell.tool == "clang" else "f.rs")
    source.write_bytes(cell.source().encode("ascii"))
    exe = tools["none" if cell.target.endswith("-none") else cell.tool]
    args = [exe, *cell.args()]
    try:
        proc = subprocess.run(args, cwd=folder, timeout=30, stdin=subprocess.DEVNULL,
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    except subprocess.TimeoutExpired:
        code, log = "timeout", b""
    except OSError as exc:
        code, log = "spawn-error", str(exc).encode("utf-8", "replace")
    else:
        code, log = str(proc.returncode), proc.stdout
    (folder / "compiler.log").write_bytes(log)
    (folder / "exit.txt").write_bytes((code + "\n").encode("ascii"))
    return code


def main():
    if len(sys.argv) != 5:
        raise SystemExit("usage: build.py NEW-DIR CLANG RUSTC-WINDOWS RUSTC-NONE")
    confirm()
    out = Path(sys.argv[1]).resolve()
    tools = {n: Path(arg).resolve(strict=True)
             for n, arg in zip(("clang", "rustc", "none"), sys.argv[2:])}
    out.mkdir(parents=True, exist_ok=False)
    for key, exe in tools.items():
        args = ["--version"] if key == "clang" else ["--version", "--verbose"]
        # Log only locally. Version output can contain an installation path.
        v = subprocess.run([exe, *args], timeout=30, capture_output=True, check=True)
        (out / (key + ".txt")).write_bytes(v.stdout)
    rows = cells()
    with ThreadPoolExecutor(max_workers=2) as pool:
        codes = Counter(pool.map(lambda c: produce(c, out, tools), rows))
    print(len(rows), dict(codes))


if __name__ == "__main__":
    main()
