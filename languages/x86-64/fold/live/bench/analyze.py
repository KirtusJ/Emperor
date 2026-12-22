"""Validate the revision ledger and print comparable measured time distributions."""
import argparse
import json
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from cases import BACKENDS, Task, digest, parse, schedule

SCHEDULE = tuple(schedule())


def require(value, message):
    if not value:
        raise ValueError(message)


def ns(value):
    return type(value) is int and value >= 0


def elapsed(row, component):
    return sum(t.get(component, 0) for t in row["turns"])


def validate(row, task):
    require(row["task"] == task.name and row["path"] in BACKENDS, "wrong task or path")
    turns = row["turns"]
    require(1 <= len(turns) <= 2 and ns(row["elapsed_ns"]), "attempt count or time")
    outcome = None
    feedback = ""
    for i, t in enumerate(turns):
        require(not outcome and t["request"] == digest(task.prompt(feedback)), "unexpected prompt")
        require(all(ns(v) for k, v in t.items() if k.endswith("_ns")), "invalid time")
        require(("assistant_ns" in t) == (row["kind"] == "live"), "provider timing")
        require("parse_ns" in t, "missing parse")
        m = parse(json.dumps(t["matrix"]))
        require(m is not None or t["matrix"] is None, "invalid ledger entry")
        if row["kind"] == "forced":
            require(m == (task.want if i else task.bad), "incorrect scripted offer")
        if "failure" in t:
            require(m is None and t["failure"] == "adapter", "invalid adapter failure")
            outcome = "adapter"
        else:
            feedback = task.reply(m)
            if not feedback:
                outcome = "repaired" if i else "accepted"
        wanted = {"local_ns", "admit_ns"} if m is not None else set()
        if m is not None and row["path"].endswith("_edit"):
            wanted.update(("launch_ns", "build_ns", "exit_ns"))
        if m == task.want:
            wanted.update(("first_ns", "validation_ns"))
            require(t["first_ns"] <= t["validation_ns"], "scan intervals")
        actual = {k for k in t if k.endswith("_ns")} - {"parse_ns", "assistant_ns"}
        require(actual == wanted, "missing or extraneous local phases")
        require(t.get("local_ns", 0) >= sum(t[k] for k in actual - {"local_ns", "first_ns"}),
                "local timing overlap")
    require((outcome or "failed") == row["outcome"], "outcome")
    require(sum(elapsed(row, k) for k in ("local_ns", "assistant_ns", "parse_ns")) <=
            row["elapsed_ns"], "inconsistent elapsed time")


def ledger(file, mode):
    with file.open(encoding="utf8") as f:
        rows = [json.loads(line) for line in f]
    header = rows[0]
    require(header["kind"] == "session" and header["mode"] == mode, "mode")
    require(header["plan"] == digest((HERE / "Plan.md").read_text(encoding="utf8")), "plan changed")
    for i, name in enumerate(BACKENDS[:3]):
        build = rows[1 + i]
        require((build["kind"], build["path"]) == ("build", name), "missing build")
        require(ns(build["build_ns"]) and ns(build["launch_ns"]), "build time")
    for i, name in enumerate(BACKENDS):
        warm = rows[4 + i]
        require((warm["kind"], warm["path"]) == ("warmup", name), "missing warmup")
        require(ns(warm["local_ns"]), "warmup time")
    n = 50 if mode == "live" else 250
    require(len(rows) == 9 + n + 50, "missing or extra records")
    main, forced = rows[9:9 + n], rows[9 + n:]
    for i, row in enumerate(main):
        if mode == "live":
            task, name = SCHEDULE[i]
            require(row["kind"] == "live" and row["index"] == i and row["path"] == name, "live order")
        else:
            index, position = divmod(i, 5)
            task = SCHEDULE[index][0]
            require(row["kind"] == "paired" and row["source_index"] == index and
                    row["index"] == position and row["path"] == BACKENDS[(index + position) % 5],
                    "paired order")
        validate(row, task)
    for j, row in enumerate(forced):
        i, col = divmod(j, 5)
        require((row["kind"], row["index"], row["path"]) ==
                ("forced", i, BACKENDS[(i + col) % 5]), "scripted order")
        validate(row, Task(i % 2, i % 5))
    return rows[:9], main, forced


def compare(live_file, paired_file):
    setup, live, forced = ledger(live_file, "live")
    _, paired, forced_again = ledger(paired_file, "offline")
    for row in paired:
        src = live[row["source_index"]]
        require(src["outcome"] == row["outcome"] and
                [t["matrix"] for t in row["turns"]] == [t["matrix"] for t in src["turns"]],
                "changed proposal")
    return setup, live, paired, forced, forced_again


def succeeded(row):
    return row["outcome"] in ("accepted", "repaired")


def dist(ns_values):
    v = list(ns_values)
    if not v:
        return "no successes"
    return "/".join(f"{t/1e6:.6f}" for t in (min(v), median(v), max(v), sum(v)))


def print_report(setup, live, paired, forced, forced_again):
    print("All times in ms. Distribution columns are min/median/max/sum.")
    for row in setup[1:4]:
        print(row["path"], "build", row["build_ns"]/1e6, "launch", row["launch_ns"]/1e6)
    print("Remote attempts", sum(len(r["turns"]) for r in live))
    print("Assistant per task", dist(elapsed(r, "assistant_ns") for r in live))
    print("Input/output tokens", *(sum(elapsed(r, k) for r in live) for k in ("tokens_in", "tokens_out")))
    paired_ok = {}
    for path in BACKENDS:
        actual = [r for r in live if r["path"] == path]
        print("\n" + path, *(f"{v}={sum(r['outcome'] == v for r in actual)}"
               for v in ("accepted", "repaired", "failed", "adapter")))
        print("observed", dist(r["elapsed_ns"] for r in actual))
        print("success", dist(r["elapsed_ns"] for r in actual if succeeded(r)))
        print("assistant", dist(elapsed(r, "assistant_ns") for r in actual))
        p = [r for r in paired if r["path"] == path and succeeded(r)]
        times = [elapsed(r, "local_ns") for r in p]
        paired_ok[path] = times
        print("paired local", dist(times))
        print("paired + observed assistant estimate", dist(
            r["elapsed_ns"] + elapsed(live[r["source_index"]], "assistant_ns") for r in p))
        for field in ("build_ns", "launch_ns", "admit_ns", "first_ns", "validation_ns"):
            if any(elapsed(r, field) for r in p):
                print(field.removesuffix("_ns"), dist(elapsed(r, field) for r in p))
        for group in (forced, forced_again):
            print("scripted repair", dist(r["elapsed_ns"] for r in group if r["path"] == path))
    for path in BACKENDS[1:]:
        differences = [b - a for a, b in zip(paired_ok["emperor"], paired_ok[path], strict=True)]
        print("local ms saved by Emperor vs", path, dist(differences),
              "wins", sum(x > 0 for x in differences), "of", len(differences))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("live", type=Path)
    p.add_argument("replay", type=Path)
    args = p.parse_args()
    print_report(*compare(args.live, args.replay))
