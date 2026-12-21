"""Compare matched inventory tasks. Requires GNU tools and Bash in PATH."""

import json
import os
from pathlib import Path
import shutil
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

repo = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(repo))
import emperor


def bash(script, root, data=None):
    return subprocess.run(["bash", "-c", "export PATH=/usr/bin:/bin; set -eo pipefail; export LC_ALL=C; " + script],
                          cwd=root, input=data, capture_output=True, timeout=60)


generate = "find . -type f -print0 | cut -z -c3- | sort -z | xargs -0 -r sha256sum -b --"


def full(root, receipt):
    return bash(generate + " | cmp -s - ../" + receipt.name, root).returncode


def cli(root, receipt, wanted):
    return subprocess.run([sys.executable, "-IBS", str(repo / "emperor.py"), "check",
                           str(root), "--receipt", str(receipt), "--expect", wanted],
                          capture_output=True, timeout=60).returncode


def prepare(base, entries):
    root = base / "files"
    root.mkdir(parents=True)
    for name, data in entries:
        (root / name).parent.mkdir(exist_ok=True)
        (root / name).write_bytes(data)
    return root


def comparisons(base):
    a = ("in/source data.bin", b"alpha\x00omega\n")
    b = ("out/answer.txt", b"42\n")
    cases = {
        "original": ([a, b], "0000"),
        "extra": ([a, b, ("extra.txt", b"added\n")], "0101"),
        "removed": ([a], "1111"),
        "input_changed": ([(a[0], b"alpha\x00OMEGA\n"), b], "1111"),
        "swapped": ([(a[0], b"alternate\x00source\n"), (b[0], b"57\n")], "1100"),
        "renamed": ([("in/new name.bin", a[1]), b], "1111"),
        "reverse_creation": ([b, a], "0000"),
    }
    original = prepare(base/"ref", [a, b])
    retained = bash(generate, original)
    retained.check_returncode()
    want = emperor.prepare(original)["id"]
    for name, (entries, predicted) in cases.items():
        root = prepare(base/name, entries)
        old = root.parent/"retained"
        old.write_bytes(retained.stdout)
        actual = bash(generate, root)
        actual.check_returncode()
        local = root.parent/"accompanying"
        local.write_bytes(actual.stdout if name == "swapped" else retained.stdout)
        outcomes = [result for r in (old, local)
                    for result in (bash("sha256sum -c -", root, r.read_bytes()).returncode, full(root, r))]
        control = "".join(map(str, outcomes))
        test = cli(root, old, want)
        status = emperor.check(root, expect=want, receipt=local)["status"]
        print(name, control, test, status)
        if (control != predicted or test != outcomes[1]
                or (status == "match") != (test == 0)
                or emperor.prepare(root, receipt=root.parent/"python")["files"] != len(entries)
                or actual.stdout != (root.parent/"python").read_bytes()):
            raise RuntimeError(name)


def times(base):
    for n, size in [(2, 128), (512, 128), (1, 16 * 1024**2)]:
        root = prepare(base/str(n), [(f"x{i}", bytes(size)) for i in range(n)])
        receipt = root.parent / "retained"
        wanted = emperor.prepare(root, receipt=receipt)["id"]
        methods = [
            ("gnu", lambda: full(root, receipt) == 0),
            ("cli", lambda: cli(root, receipt, wanted) == 0),
            ("import", lambda: emperor.check(root, receipt=receipt, expect=wanted)["status"] == "match")
        ]
        stats = {k: [] for k, _ in methods}
        for k in range(10):
            for name, run in methods:
                start = perf_counter_ns()
                if not run():
                    raise RuntimeError(name)
                if k:
                    stats[name].append(round((perf_counter_ns()-start)/1e6, 3))
            methods = methods[1:] + methods[:1]
        print(n, size, "ms", json.dumps(stats), {k:median(v) for k,v in stats.items()}, flush=True)


if __name__ == "__main__":
    print(sys.version, os.name, shutil.which("bash"))
    with TemporaryDirectory() as tmp:
        comparisons(Path(tmp))
        times(Path(tmp))
