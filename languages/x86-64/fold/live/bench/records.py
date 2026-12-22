"""Offline consistency checks of the published runs. No builds or model calls."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE / "author"))
import analyze
import pairs
import report
import overlap_report
import tasks
import trial

ROOT = HERE / "results"


def require(value, message):
    if not value:
        raise ValueError(message)


def query_audit():
    log = json.loads((ROOT / "pairs.json").read_text(encoding="utf8"))
    require(log["complete"] and log["repetitions"] == 11, "pair session")
    rows = log["rows"]
    require(len(rows) == 1192, "pair coverage")
    require(set(log["workers"]) == set(pairs.WORKERS) and
            all(v["returncode"] == 0 for v in log["workers"].values()), "worker exit")
    for name, (a,b) in pairs.POLICIES.items():
        for tag, seed, data in pairs.vectors(name,a,b):
            case = log["cases"][f"{name}/{tag}"]
            out = pairs.oracle(a,b,seed,data)
            require(out == (case["expected_count"],case["expected_final"]), "bad expected result")
            require((case["a"],case["b"],case["bytes"],case["initial"],case["sha256"])
                    == (a,b,len(data),seed,sha256(data).hexdigest()), "bad case")
    commands = Counter()
    for i, r in enumerate(rows):
        worker = r["worker"]
        commands[worker] += 1
        require(r["ok"] and r["seq"] == i and r["request_reply_ns"] >= 0 and
                r["command"] == commands[worker], "pair row")
        if r["operation"] == "query":
            case = log["cases"][r["case"]]
            require((r["count"],r["final"],r["bytes"])
                    == (case["expected_count"],case["expected_final"],case["bytes"]), "bad reply")
        else:
            require(r["operation"] in ("open","swap") and r["worker_ns"] >= 0 and
                    (r["generation"],r["status"]) ==
                    (r["expected_generation"],r["expected_status"]), "bad change")
    rebuilt = dict(log)
    pairs.summarize(rebuilt)
    for field in ("counts", "summary", "paired_queries"):
        require(rebuilt[field] == log[field], field)
    measured = [r for r in rows if r["phase"] == "measure"]
    for accepted in (True,False):
        swaps = [r for r in measured if r["operation"] == "swap" and (r["status"]==0) == accepted]
        require(len(swaps) == 88, "swap coverage")
        print("accept" if accepted else "refuse", "worker and pipe microseconds",
              *(median(r[name] for r in swaps)/1e3 for name in ("worker_ns","request_reply_ns")))
    for n in (0,64,4096,1048576):
        print(n, "bytes, median round trips in ms")
        for worker in pairs.WORKERS:
            vals = [r["request_reply_ns"] for r in measured if r["operation"] == "query"
                    and r["bytes"] == n and r["worker"] == worker]
            require(len(vals) == 44, "query coverage")
            print(" ",worker, median(vals)/1e6)


def qualification():
    rows = iter(report.file_rows(ROOT / "author-fixture.jsonl","fixture"))
    for i, (task,lang) in enumerate(tasks.schedule()):
        first = None
        for path in (lang,*trial.CONTROLS):
            r = next(rows)
            require(r["kind"] == "fixture" and r["outcome"] == "accepted","bad qualification")
            report.verify(task,lang,path,i,dict(r,kind="paired"),False)
            if first is None:
                first = trial.fingerprint(r)
            require(trial.fingerprint(r) == first,"fixture mismatch")
    require(next(rows,None) is None, "extra qualification")


if __name__ == "__main__":
    analyze.print_report(*analyze.compare(ROOT/"live.jsonl",ROOT/"paired.jsonl"))
    query_audit()
    qualification()
    report.summarize(report.file_rows(ROOT/"author-live.jsonl","live"),
                     report.file_rows(ROOT/"author-replay.jsonl","replay"))
    overlap_report.screen(ROOT/"sizes.csv")
    overlap_report.simultaneous(ROOT/"mix.csv")
    print("Published records agree with the offline checks.")
