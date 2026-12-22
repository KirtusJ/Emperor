"""Bounded step authoring. Offline qualification by default."""
import argparse
from contextlib import ExitStack
from datetime import datetime, timezone
import json
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE))
import booleans
import registers
import tasks
from cycle import Worker, ask, compile_file, digest, now, record, SUFFIX

CONTROLS = ("history", "rust_data", "c_data")
MARKERS = (b"/*NEXT*/ false", b"/*EMIT*/ false", b"/*FIXED*/ false")
PLAN = digest((HERE / "Plan.md").read_text(encoding="utf8"))


def parse(lang, text):
    # Preserve only submissions which have passed a closed grammar. Errors
    # are classified without echoing any rejected assistant-supplied text.
    try:
        if lang == "emperor":
            code = registers.parse(text)
            cells = registers.expand(code)
            return code, cells, ""
        x, y, cells = booleans.parse(text)
        return (x, y), cells, ""
    except ValueError as e:
        return None, None, str(e)


def patch(source, exprs):
    # The only entry point calls this with two expressions rendered from
    # the internal syntax tree. No substring of a reply becomes source.
    for key, value in zip(MARKERS, (*exprs, "true"), strict=True):
        if source.count(key) != 1:
            raise ValueError("template marker")
        source = source.replace(key, value.encode("ascii"))
    return source


class Hosts:
    def __init__(self, work, args, stack, log):
        self.work = work
        self.workers = {}
        self.compilers = {
            "c": [args.cc, "-std=c11", "-O3", *args.cc_flags],
            "rust": [args.rustc, "--edition=2021", "-O", "-C", "overflow-checks=yes"],
        }
        self.source = {"c": HERE / "control.c", "rust": HERE / "control.rs"}
        for name in ("emperor", *CONTROLS):
            if name in ("emperor", "history"):
                binary = "live-author" if name == "emperor" else "live-resident"
                build = compile_file(["cargo", "build", "--release", "--offline", "--locked",
                                      "--target-dir", work / name, "--bin", binary], HERE.parent.parent)
                exe = work / name / "release" / (binary + SUFFIX)
            else:
                lang = name.removesuffix("_data")
                exe = work / (name + SUFFIX)
                build = compile_file([*self.compilers[lang], self.source[lang], "-o", exe], work)
            start = now()
            worker = Worker(exe)
            stack.callback(worker.close)
            self.workers[name] = worker
            record(log, dict(kind="build", path=name, build_ns=build, launch_ns=now()-start,
                             file_bytes=exe.stat().st_size))

    def specialize(self, name, exprs):
        src = self.work / ("program" + self.source[name].suffix)
        exe = self.work / ("program-" + name + SUFFIX)
        src.write_bytes(patch(self.source[name].read_bytes(), exprs))
        extra = ["-C", "incremental=" + str(self.work / "inc")] if name == "rust" else []
        cost = compile_file([*self.compilers[name], *extra, src, "-o", exe], self.work)
        return exe, cost

    def check(self, task, name, edit, cells):
        metrics = {}
        start = now()
        if name in self.workers:
            worker = self.workers[name]
        else:
            exe, metrics["build_ns"] = self.specialize(name, edit)
            t = now()
            worker = Worker(exe)
            metrics["launch_ns"] = now()-t
        try:
            t = now()
            payload = edit if name == "emperor" else cells
            response = worker.exchange(bytes([1, task.prefix]) + task.want + payload, 1)
            metrics["admit_ns"] = now()-t
            if response != bytes([int(cells != task.want)]):
                raise RuntimeError(("admission disagrees with independent check", name, task.name))
            if response == b"\0":
                t = now()
                result = worker.exchange(b"\2" + len(task.body).to_bytes(4, "little") + task.body, 5)
                metrics["scan_ns"] = now()-t
                if result != task.reply:
                    raise RuntimeError(("suffix mismatch", task.name, name, result, task.reply))
        finally:
            if name not in self.workers:
                t = now()
                worker.close()
                metrics["exit_ns"] = now()-t
        metrics["host_ns"] = now()-start
        return metrics


def exercise(hosts, task, lang, path, i, mode, adapter=None, stored=None):
    row = dict(kind=mode, task=task.name, index=i, lang=lang, path=path, turns=[])
    feedback = ""
    start = now()
    for attempt in range(2):
        prompt = task.prompt(lang, feedback)
        turn = {"request": digest(prompt)}
        row["turns"].append(turn)
        if adapter:
            t = now()
            raw, meta = ask(adapter, prompt)
            turn["assistant_ns"] = now()-t
            turn.update(meta)
        else:
            original = stored[attempt]
            raw = json.dumps(original["submission"], separators=(",", ":"))
            if "failure" in original:
                turn["failure"] = "adapter"
        if "failure" in turn:
            turn.update(status="adapter", submission=None)
            row["outcome"] = "adapter"
            break
        t = now()
        edit, cells, reason = parse(lang, raw)
        turn["frontend_ns"] = now()-t
        if cells is None:
            # Invalid strings are not included in the published log. Only
            # their rejection and diagnostic are replayed.
            if stored is not None and original.get("status") == "syntax":
                reason = original["reason"]
            submission = None
            turn.update(status="syntax", submission=None, reason=reason)
        else:
            submission = json.loads(raw)
            turn["submission"] = submission
            turn.update(hosts.check(task, path, edit, cells))
            reason = tasks.counterexample(task, cells)
            if not reason:
                turn["status"] = "correct"
                row["outcome"] = "repaired" if attempt else "accepted"
                break
            turn.update(status="logic", reason=reason)
        feedback = tasks.revision(submission, reason)
    else:
        row["outcome"] = "failed"
    row["elapsed_ns"] = now()-start
    return row


def fingerprint(row):
    return (row["index"], row["task"], row["lang"], row["outcome"],
            [(t["request"], t["status"], t["submission"], t.get("reason")) for t in row["turns"]])


def load_source(file):
    rows = [json.loads(x) for x in file.read_text(encoding="utf8").splitlines()]
    if rows[0]["plan"] != PLAN or rows[0]["mode"] != "live":
        raise ValueError("wrong run or plan")
    return [r for r in rows if r["kind"] == "live"]


def run(hosts, args, log):
    # An unrelated two-state test warms every resident path and primes rustc.
    # This step never sends a prompt. Its timings remain in the log.
    q = tasks.Problem(0)
    q.name = "warmup"
    q.prefix = 7
    q.want = bytes(int(i % 256 == 7) + 2*int(i == 265) for i in range(512))
    q.body = b"\t"
    q.reply = b"\1\0\0\0\0"
    for name in ("emperor", "history", "rust_data", "c_data", "rust", "c"):
        sample = ([["eq", "Z", "X", 9], ["and","Z","Y"], ["emit","Z"], ["eq","Y","X",7]]
                  if name == "emperor" else ["b==7", "s&&b==9"])
        edit, table, reason = parse(name, json.dumps(sample))
        if reason or table != q.want:
            raise ValueError("warmup")
        record(log, dict(kind="warmup", path=name, **hosts.check(q, name, edit, table)))
    if args.replay:
        jobs = zip(tasks.schedule(), load_source(args.replay), strict=True)
        for i, ((task, lang), src) in enumerate(jobs):
            for k in range(4):
                path = (lang, *CONTROLS)[(i+k) % 4]
                row = exercise(hosts, task, lang, path, i, "paired", stored=src["turns"])
                if fingerprint(row) != fingerprint(src):
                    raise RuntimeError("replay drift")
                record(log, row)
        return
    if not args.assistant:
        import fixtures
        for i, (task, lang) in enumerate(tasks.schedule()):
            correct = (fixtures.programs()[task.index] if lang == "emperor"
                       else fixtures.EXPRESSIONS[task.index])
            source = [{"submission": correct}]
            for path in (lang, *CONTROLS):
                row = exercise(hosts, task, lang, path, i, "fixture", stored=source)
                if row["outcome"] != "accepted":
                    raise RuntimeError("unrealizable task")
                record(log, row)
        return
    consecutive = 0
    for i, (task, lang) in enumerate(tasks.schedule()):
        row = exercise(hosts, task, lang, lang, i, "live", adapter=args.assistant)
        record(log, row)
        print(i, task.name, lang, row["outcome"], round(row["elapsed_ns"]/1e6,2), flush=True)
        consecutive = consecutive + 1 if row["outcome"] == "adapter" else 0
        if consecutive == 3:
            raise RuntimeError("three consecutive service failures")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument("--assistant", type=Path, help="trusted Python adapter (up to 72 calls)")
    mode.add_argument("--replay", type=Path)
    p.add_argument("--out", required=True, type=Path)
    p.add_argument("--scratch", type=Path)
    p.add_argument("--rustc", default="rustc")
    p.add_argument("--cc", default="cc")
    p.add_argument("--cc-flags", nargs=argparse.REMAINDER, default=[])
    args = p.parse_args()
    mode = "live" if args.assistant else "replay" if args.replay else "fixture"
    work = Path(tempfile.mkdtemp(prefix="author-", dir=args.scratch)).resolve()
    print("Builds:", work, flush=True)
    with args.out.open("x", encoding="utf8", newline="\n") as log, ExitStack() as stack:
        record(log, dict(kind="session", mode=mode, plan=PLAN,
                         utc=datetime.now(timezone.utc).isoformat()))
        hosts = Hosts(work, args, stack, log)
        run(hosts, args, log)


if __name__ == "__main__":
    main()
