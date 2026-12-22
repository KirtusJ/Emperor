"""Validate authoring records offline. No credentials, compiler or execution."""
import argparse
from collections import Counter
import json
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import trial
import tasks

LANGS = ("emperor", "rust", "c")
SUCCESS = {"accepted", "repaired"}


def check(ok, detail):
    if not ok:
        raise ValueError(detail)


def number(record, name):
    n = record[name]
    check(type(n) is int and n >= 0, ("bad measurement", name))
    return n


def file_rows(path, mode):
    with path.open(encoding="utf8") as f:
        raw = [json.loads(line) for line in f]
    meta, builds, warmups, rows = raw[0], raw[1:5], raw[5:11], raw[11:]
    check((meta["kind"], meta["plan"], meta["mode"]) == ("session", trial.PLAN, mode), "header")
    paths = ("emperor", *trial.CONTROLS)
    for b, path in zip(builds, paths, strict=True):
        check((b["kind"], b["path"]) == ("build", path), "build order")
        for name in ("build_ns", "launch_ns", "file_bytes"):
            number(b, name)
    for r, path in zip(warmups, (*paths, "rust", "c"), strict=True):
        check((r["kind"], r["path"]) == ("warmup", path), "warmup order")
        number(r, "host_ns")
    return rows


def verify(task, lang, path, index, row, live):
    kind = "live" if live else "paired"
    check((row["kind"], row["index"], row["task"], row["lang"], row["path"])
          == (kind, index, task.name, lang, path), ("job", index, path))
    feedback = ""
    spent = 0
    outcome = None
    check(1 <= len(row["turns"]) <= 2, "attempts")
    for j, turn in enumerate(row["turns"]):
        check(outcome is None, "post-terminal attempt")
        check(turn["request"] == trial.digest(task.prompt(lang, feedback)), "prompt mismatch")
        if live:
            spent += number(turn, "assistant_ns")
        if "failure" in turn:
            check(turn["status"] == "adapter" and turn["submission"] is None, "service status")
            outcome = "adapter"
            continue
        if live:
            number(turn, "tokens_in")
            number(turn, "tokens_out")
        spent += number(turn, "frontend_ns")
        proposal = turn["submission"]
        if proposal is None:
            # A deliberately omitted syntax error cannot be checked again.
            check(turn["status"] == "syntax" and "host_ns" not in turn and turn["reason"], "syntax")
            reason = turn["reason"]
        else:
            _, table, err = trial.parse(lang, json.dumps(proposal, separators=(",", ":")))
            check(not err and table is not None, "unreplayable proposal")
            reason = tasks.counterexample(task, table)
            check(turn["status"] == ("logic" if reason else "correct"), "bad verdict")
            check(turn.get("reason", "") == reason, "counterexample")
            fields = ["admit_ns"]
            if not reason:
                fields.append("scan_ns")
            if path in ("rust", "c"):
                fields += ["build_ns", "launch_ns", "exit_ns"]
            inner = sum(number(turn, name) for name in fields)
            host = number(turn, "host_ns")
            check(host >= inner, "phase totals exceed host")
            spent += host
        if reason:
            feedback = tasks.revision(proposal, reason)
            if j == 1:
                outcome = "failed"
        else:
            outcome = "accepted" if j == 0 else "repaired"
    check(outcome is not None and outcome == row["outcome"], "outcome")
    check(number(row, "elapsed_ns") >= spent, "phase totals exceed wall")


def collect(live, paired):
    jobs = list(tasks.schedule())
    check(len(live) == len(jobs) and len(paired) == 4 * len(jobs), "incomplete run")
    comparisons = {}
    for i, (task, lang) in enumerate(jobs):
        row = live[i]
        verify(task, lang, lang, i, row, True)
        for k in range(4):
            p = paired[4 * i + k]
            path = (lang, *trial.CONTROLS)[(i+k) % 4]
            verify(task, lang, path, i, p, False)
            check(trial.fingerprint(p) == trial.fingerprint(row), "different answers")
            comparisons[i, path] = p
    return comparisons


def cost(row, phase):
    return sum(t.get(phase + "_ns", 0) for t in row["turns"])


def stats(ns):
    if not ns:
        return "n/a"
    return "/".join(f"{v/1e6:.6f}" for v in (min(ns), median(ns), max(ns), sum(ns)))


def summarize(live, paired):
    comparisons = collect(live, paired)
    print(len(live), "live jobs and", len(paired), "paired jobs. Times in ms, min/median/max/sum.")
    for lang in LANGS:
        rows = [r for r in live if r["lang"] == lang]
        ok = [r for r in rows if r["outcome"] in SUCCESS]
        print(lang, dict(Counter(r["outcome"] for r in rows)),
              dict(Counter(t["status"] for r in rows for t in r["turns"])))
        print("  Tokens in/out", *(sum(t.get(key, 0) for r in rows for t in r["turns"])
                                   for key in ("tokens_in", "tokens_out")))
        print("  Wall, all", stats([r["elapsed_ns"] for r in rows]))
        print("  Wall, successful", stats([r["elapsed_ns"] for r in ok]))
        for phase in ("assistant", "frontend", "host"):
            print("  Live, all", phase, stats([cost(r, phase) for r in rows]))
        for r in rows:
            if r["outcome"] != "accepted":
                print(" ", r["task"], r["outcome"], *(t["status"] for t in r["turns"]))
        print("  Paired replay on successful jobs only. Estimates reuse live assistant duration.")
        reference = [cost(comparisons[r["index"], lang], "host") for r in ok]
        for path in (lang, *trial.CONTROLS):
            pairs = [comparisons[r["index"], path] for r in ok]
            times = [cost(p, "host") for p in pairs]
            local = [p["elapsed_ns"] for p in pairs]
            combined = [cost(r, "assistant") + dt for r, dt in zip(ok, local)]
            print("   ", path, "host", stats(times), "faster hosts than", lang,
                  sum(dt < base for dt, base in zip(times, reference)))
            print("      local", stats(local), "estimated total", stats(combined))
            if path in ("rust", "c"):
                print("      build", stats([cost(p, "build") for p in pairs]))
    for path in trial.CONTROLS:
        ok = [p for p in paired if p["path"] == path and p["outcome"] in SUCCESS]
        print(path, "all successful replay hosts", stats([cost(p, "host") for p in ok]))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("live", type=Path)
    cli.add_argument("replay", type=Path)
    args = cli.parse_args()
    summarize(file_rows(args.live, "live"), file_rows(args.replay, "replay"))
