"""Elaborate and audit isolated application groups. Development only."""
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
AUDITOR = "tests/Axioms.lean"
FLAGS = ["lean", "-j", "1", "-s", "64000", "-DwarningAsError=true"]
REJECTED = 23  # Only a completed dependency audit can satisfy a negative control.


def inventory():
    # Keep the audit program separate from the application roots. No other
    # tracked Lean source can escape the exact inventory, including new files.
    tracked = check_output(["git", "ls-files", "-z", "--", "*.lean", ":!" + AUDITOR], cwd=ROOT)
    sources = set(tracked.decode("utf-8").split("\0")) - {""}
    group = [p for files in GROUPS for p in files]
    expected = set(group) | {EXTERNAL}
    if len(expected) != len(group) + 1 or sources != expected:
        raise ValueError(("update proof inventory", sorted(sources ^ expected)))
    missing = sorted(p for p in expected | {AUDITOR} if not (ROOT / p).is_file())
    if missing:
        raise ValueError(("missing Lean sources", missing))
    for files in GROUPS:
        if not files or len({Path(p).stem for p in files}) != len(files):
            raise ValueError(("empty group or duplicate module", files))
    print(f"{len(group)} application files. Separate x86lean toolchain for {EXTERNAL}.", flush=True)


def environment(directory, support):
    env = os.environ.copy()
    # Resolve these freshly built application modules before the peer library.
    env["LEAN_PATH"] = os.pathsep.join([str(directory), str(support)])
    return env


def elaborate(lean, env, directory, path):
    out = directory / (path.stem + ".olean")
    command = FLAGS + ["-R", str(path.parent), "-o", str(out), str(path)]
    run(command, cwd=lean, env=env, timeout=300, check=True)
    if not out.is_file():
        raise ValueError(f"no elaboration result for {path}")


def audit(lean, env, modules, expected=0):
    command = FLAGS + ["--run", str(ROOT / AUDITOR), *modules]
    result = run(command, cwd=lean, env=env, timeout=300)
    if result.returncode != expected:
        raise ValueError(("unexpected dependency audit status", modules, result.returncode, expected))


def controls(lean, support):
    # The same support module is harmless when merely imported. Using its
    # axiom in a private theorem must fail even with no axiom in that source.
    cases = [
        ("AuditPremise", "namespace Other\naxiom premise : False\nend Other", REJECTED),
        ("AuditClean", "import AuditPremise\ntheorem clean : 6 = 6 := rfl", 0),
        ("AuditBorrowed", "import AuditPremise\nprivate theorem claim : False := Other.premise",
         REJECTED),
        ("AuditNative", "theorem computed : 1 + 1 = 2 := by native_decide", REJECTED),
    ]
    with TemporaryDirectory() as temp:
        directory = Path(temp)
        env = environment(directory, support)
        for name, text, status in cases:
            print(f"Audit control {name}, expected status {status}", flush=True)
            path = directory / (name + ".lean")
            path.write_text(text + "\n", encoding="utf-8")
            elaborate(lean, env, directory, path)
            audit(lean, env, [name], status)


def verify(dependency):
    lean = dependency.resolve(strict=True)
    version = "leanprover/lean4:v4.19.0"
    if (lean / "lean-toolchain").read_text().strip() != version:
        raise ValueError("unexpected peer Lean toolchain")
    actual = check_output(["lean", "--version"], text=True, cwd=lean)
    if "version 4.19.0," not in actual:
        raise ValueError(actual)
    inventory()
    support = (lean / ".lake/build/lib/lean").resolve(strict=True)
    controls(lean, support)
    for files in GROUPS:
        with TemporaryDirectory() as temp:
            directory = Path(temp)
            env = environment(directory, support)
            for rel in files:
                print(rel, flush=True)
                elaborate(lean, env, directory, ROOT / rel)
            audit(lean, env, [Path(p).stem for p in files])


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("supply the path to a built Splendida proof/lean directory")
    verify(Path(sys.argv[1]))
