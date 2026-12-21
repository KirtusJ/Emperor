"""Check application proofs in isolated output directories. Development only."""
import os
from pathlib import Path
from subprocess import check_output, run
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
FOLD = "languages/x86-64/fold"
# Every local import stays within a single group. Keep the two standalone
# Threshold modules separate even though their filenames are identical.
GROUPS = [
    ["examples/fields/Change.lean"],
    ["examples/observations/Bounds.lean"],
    ["languages/x86-64/Threshold.lean"],
    ["native/Threshold.lean"],
    ["os/Page.lean"],
    ["os/query/Detour.lean"],
    [f"os/invariant/{name}.lean" for name in ("Instance","Startup","Monitor","Interrupts")],
    [f"{FOLD}/packed/whitespace/{name}.lean" for name in ("Lines","LineProof","Wire")],
    [f"{FOLD}/applications/members/Proof.lean"],
    [f"{FOLD}/applications/frames/detail/control/Control.lean"],
]
EXTERNAL = f"{FOLD}/scatter/oracle/Driver.lean"


def verify(dependency):
    lean = dependency.resolve(strict=True)
    version = "leanprover/lean4:v4.19.0"
    if (lean / "lean-toolchain").read_text().strip() != version:
        raise ValueError("unexpected peer Lean toolchain")
    actual = check_output(["lean", "--version"], text=True, cwd=lean)
    if "version 4.19.0," not in actual:
        raise ValueError(actual)
    tracked = check_output(["git","ls-files","-z","--","*.lean"],cwd=ROOT)
    sources = set(tracked.decode("utf-8").split("\0")) - {""}
    group = [p for files in GROUPS for p in files]
    if len(set(group)) != len(group) or EXTERNAL in group or sources != set(group) | {EXTERNAL}:
        raise ValueError(("update proof inventory", sorted(sources ^ (set(group) | {EXTERNAL}))))
    print(f"{len(group)} application files. Separate x86lean toolchain for {EXTERNAL}.", flush=True)
    support = (lean/".lake/build/lib/lean").resolve(strict=True)
    for files in GROUPS:
        with TemporaryDirectory() as d:
            env = os.environ.copy()
            env["LEAN_PATH"] = os.pathsep.join([str(support), d])
            for rel in files:
                print(rel, flush=True)
                path = ROOT / rel
                out = Path(d) / (path.stem+".olean")
                command = ["lean","-j","1","-s","64000","-DwarningAsError=true",
                           "-R",str(path.parent),"-o",str(out),str(path)]
                run(command,cwd=lean,env=env,timeout=300,check=True)
                if not out.is_file():
                    raise ValueError(f"no elaboration result for {rel}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("supply the path to a built Splendida proof/lean directory")
    verify(Path(sys.argv[1]))
