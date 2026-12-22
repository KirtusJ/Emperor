"""Revision benchmark. Offline except with an explicit, operator-supplied adapter."""
import argparse
from contextlib import ExitStack
import datetime
import json
import os
from pathlib import Path
import platform
import subprocess as sp
import sys
import tempfile
import threading
from time import perf_counter_ns as now

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from cases import BACKENDS, Task, digest, parse, schedule

SUFFIX = ".exe" if os.name == "nt" else ""
MARK = b"/*MATRIX*/ 255"


def record(log, row):
    log.write(json.dumps(row, separators=(",", ":"), sort_keys=True) + "\n")
    log.flush()


def compile_file(command, cwd):
    t = now()
    sp.run(command, check=True, timeout=180, cwd=cwd, stdin=sp.DEVNULL)
    return now() - t


class Worker:
    def __init__(self, exe):
        self.child = sp.Popen([exe], stdin=sp.PIPE, stdout=sp.PIPE)
        self.timer = threading.Timer(3600, self.child.kill)
        self.timer.daemon = True
        self.timer.start()

    def exchange(self, request, n):
        self.child.stdin.write(request)
        self.child.stdin.flush()
        data = self.child.stdout.read(n)
        if len(data) != n:
            raise RuntimeError("worker ended before a complete reply")
        return data

    def close(self):
        try:
            self.child.stdin.close()
            if self.child.wait(15) or self.child.stdout.read(1):
                raise RuntimeError("worker shutdown or extra output")
        finally:
            self.timer.cancel()
            if self.child.poll() is None:
                self.child.kill()
                self.child.wait()
            self.child.stdout.close()


class Build:
    def __init__(self, args, scratch, stack, log):
        self.root = scratch
        self.workers = {}
        self.commands = {
            "c": [args.cc, "-std=c11", "-O3", "-Wall", "-Wextra", "-Wpedantic", *args.cc_flags],
            "rs": [args.rustc, "--edition=2021", "-O", "-C", "overflow-checks=yes"],
        }
        self.source = {ext: (HERE / "controls" / ("matrix." + ext)).read_bytes()
                       for ext in ["rs", "c"]}
        if any(text.count(MARK) != 1 for text in self.source.values()):
            raise ValueError("specialization marker")
        self.bin = scratch / "bin"
        self.bin.mkdir()
        for name in BACKENDS:
            if name.endswith("_edit"):
                continue
            if name == "emperor":
                built = compile_file(
                    ["cargo", "build", "--release", "--offline", "--locked", "--bin",
                     "live-matrix", "--target-dir", scratch / "target"], HERE.parent)
                exe = scratch / "target" / "release" / ("live-matrix" + SUFFIX)
            else:
                ext = "c" if name == "c_data" else "rs"
                exe = self.bin / (name + SUFFIX)
                built = compile_file([*self.commands[ext], HERE / "controls" / ("matrix." + ext),
                                      "-o", exe], scratch)
            t = now()
            worker = Worker(exe)
            stack.callback(worker.close)
            self.workers[name] = worker
            record(log, dict(kind="build", path=name, build_ns=built,
                             launch_ns=now() - t, file_bytes=exe.stat().st_size))

    def fixed(self, name, offer):
        ext = "c" if name == "c_edit" else "rs"
        src = self.root / ("fixed." + ext)
        out = self.bin / (name + SUFFIX)
        extra = ["-C", "incremental=" + str(self.root / "inc")] if ext == "rs" else []
        if len(offer) != 16 or any(type(x) is not int or x > 4 or x < 0 for x in offer):
            raise ValueError("invalid source substitution")
        src.write_bytes(self.source[ext].replace(MARK, b", ".join(str(x).encode() for x in offer)))
        built = compile_file([*self.commands[ext], *extra, src, "-o", out], self.root)
        return out, built

    def apply(self, task, name, offer):
        t = now()
        times = {}
        if name.endswith("_edit"):
            exe, times["build_ns"] = self.fixed(name, offer)
            a = now()
            worker = Worker(exe)
            times["launch_ns"] = now() - a
        else:
            worker = self.workers[name]
        try:
            a = now()
            ack = worker.exchange(b"\x01" + task.want + offer, 1)
            times["admit_ns"] = now() - a
            if ack != bytes([int(task.want != offer)]):
                raise RuntimeError(("wrong admission", task.name, name, list(offer), ack))
            if ack == b"\0":
                a = now()
                for i, (req, reply) in enumerate(task.queries):
                    got = worker.exchange(req, 5)
                    if got != reply:
                        raise RuntimeError(("wrong result", task.name, name, i, reply, got))
                    if i == 0:
                        times["first_ns"] = now() - a
                times["validation_ns"] = now() - a
        finally:
            if name.endswith("_edit"):
                a = now()
                worker.close()
                times["exit_ns"] = now() - a
        times["local_ns"] = now() - t
        return times


def ask(adapter, prompt):
    """The trusted adapter reads a prompt and returns a result envelope.

    Omit provider-specific details from results. Only integers can reach a
    worker. Driver errors are recorded, never silently retried or scored.
    """
    try:
        run = sp.run([sys.executable, "-IB", adapter], input=prompt.encode(),
                     timeout=180, capture_output=True)
        if run.returncode or len(run.stdout) > 16384:
            return None, {"failure": "adapter"}
        env = json.loads(run.stdout)
        raw = env["text"]
        if type(raw) is not str:
            raise ValueError("expected assistant text")
        stats = {k: env[k] for k in ("tokens_in", "tokens_out", "provider_ms")
                 if type(env.get(k)) in (int, float) and env[k] >= 0}
        return raw, stats
    except (sp.TimeoutExpired, OSError, KeyError, TypeError, ValueError, RecursionError):
        return None, {"failure": "adapter"}


def cycle(build, task, name, kind, index, adapter=None, proposals=None, ref=None):
    feedback = ""
    row = dict(kind=kind, index=index, path=name, task=task.name, turns=[])
    if ref is not None:
        row["source_index"] = ref
    started = now()
    for attempt in range(2):
        prompt = task.prompt(feedback)
        turn = {"request": digest(prompt)}
        if adapter:
            a = now()
            raw, meta = ask(adapter, prompt)
            turn["assistant_ns"] = now() - a
            turn.update(meta)
        else:
            item = proposals[attempt]
            if item == "adapter":
                raw = None
                turn["failure"] = "adapter"
            else:
                raw = json.dumps(item)
        a = now()
        offer = parse(raw)
        turn["parse_ns"] = now() - a
        turn["matrix"] = None if offer is None else list(offer)
        row["turns"].append(turn)
        if raw is None:
            row["outcome"] = "adapter"
            break
        if offer is not None:
            turn.update(build.apply(task, name, offer))
        feedback = task.reply(offer)
        if not feedback:
            row["outcome"] = "repaired" if attempt else "accepted"
            break
    else:
        row["outcome"] = "failed"
    row["elapsed_ns"] = now() - started
    return row


def fixed_suite(build, log, count):
    for i in range(count):
        task = Task(i % 2, i % 5)
        for j in range(5):
            name = BACKENDS[(i + j) % 5]
            # Check both a non-compliant edit and its corrected successor.
            row = cycle(build, task, name, "forced", i, proposals=[list(task.bad), list(task.want)])
            record(log, row)
            if row["outcome"] != "repaired":
                raise RuntimeError("scripted failure path")


def run(args, log, scratch):
    record(log, dict(kind="session", utc=datetime.datetime.now(datetime.timezone.utc).isoformat(),
                     system=platform.system(), machine=platform.machine(), python=platform.python_version(),
                     plan=digest((HERE / "Plan.md").read_text(encoding="utf8")),
                     mode="live" if args.assistant else "offline"))
    with ExitStack() as stack:
        build = Build(args, scratch, stack, log)
        warm = Task(0, 0)
        warm.name = "warmup"
        warm.want = bytes(16)
        warm.queries = [(bytes([2, 0, 2, 0, 0, 0, 1, 2]), bytes(5))]
        for name in BACKENDS:
            record(log, dict(kind="warmup", path=name, **build.apply(warm, name, warm.want)))
        if args.assistant:
            failures = 0
            for i, (task, name) in enumerate(schedule()):
                row = cycle(build, task, name, "live", i, adapter=args.assistant)
                record(log, row)
                print(i, name, row["outcome"], round(row["elapsed_ns"] / 1e6, 2), flush=True)
                failures = failures + 1 if row["outcome"] == "adapter" else 0
                if failures == 3:
                    raise RuntimeError("three consecutive provider failures")
        if args.replay:
            rows = [json.loads(s) for s in args.replay.read_text(encoding="utf8").splitlines()]
            jobs = [(r, item) for r, item in zip((r for r in rows if r["kind"] == "live"),
                                                 schedule(), strict=True)]
            for i, (r, (task, original)) in enumerate(jobs):
                if (r["index"], r["task"], r["path"]) != (i, task.name, original):
                    raise ValueError("unexpected schedule")
                trials = ["adapter" if "failure" in t else t["matrix"] for t in r["turns"]]
                for j in range(5):
                    name = BACKENDS[(j + i) % 5]
                    row = cycle(build, task, name, "paired", j, proposals=trials, ref=i)
                    if (row["outcome"] != r["outcome"] or
                            [t["request"] for t in row["turns"]] != [t["request"] for t in r["turns"]]):
                        raise RuntimeError("replay changed outcome or feedback")
                    record(log, row)
        fixed_suite(build, log, args.forced)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument("--assistant", type=Path, help="trusted Python adapter (up to 100 calls)")
    mode.add_argument("--replay", type=Path, help="validate recorded proposals on all paths, offline")
    p.add_argument("--out", required=True, type=Path, help="new JSONL file")
    p.add_argument("--scratch", type=Path, help="parent of a new private build directory")
    p.add_argument("--forced", type=int, default=10, choices=range(1, 101))
    p.add_argument("--rustc", default="rustc")
    p.add_argument("--cc", default="cc")
    p.add_argument("--cc-flags", nargs=argparse.REMAINDER, default=[])
    args = p.parse_args()
    scratch = Path(tempfile.mkdtemp(prefix="cycles-", dir=args.scratch)).resolve()
    print("Builds:", scratch, flush=True)
    with args.out.open("x", encoding="utf8", newline="\n") as log:
        run(args, log, scratch)


if __name__ == "__main__":
    main()
