"""Secondary resident-worker experiment. Read PairPlan.md before running."""

import argparse
from collections import Counter, defaultdict
from datetime import datetime, timezone
import hashlib
from itertools import combinations
import json
import os
from pathlib import Path
import platform
import statistics
from struct import Struct
import subprocess
import sys
import threading
import time

POLICIES = {"crlf": (13, 10), "equal": (255, 255)}
SIZES = (0, 64, 4096, 1 << 20)
LIVE = ("replay", "reports")
WORKERS = {
    "replay": ("live-pair", "replay"),
    "reports": ("live-pair", "reports"),
    "rust": ("pair-rs",),
    "c": ("pair-c",),
}
ACK = Struct("<BQQ")
RESULT = Struct("<IB")
HEADER = Struct("<BBBI")


def now():
    return datetime.now(timezone.utc).isoformat()


def oracle(a, b, state, data):
    hits = 0
    for x in data:
        if state and x == b:
            hits += 1
        state = int(x == a)
    return hits, state


def vectors(name, a, b):
    prefix = b"record" + bytes([a])
    suffix = bytes([b]) + b"next" + bytes([a, b])
    yield "prefix", 0, prefix
    yield "suffix", 1, suffix
    yield "empty_carry", 1, b""
    yield "probe", 1, bytes([b, a, b, a])
    motif = bytes([b, 0, a, b, 255, 26, 7, a]) if name == "crlf" else bytes([a]) * 8
    for n in SIZES:
        yield str(n), 0, motif * (n // len(motif))


def rotated(index):
    # In four successive orders each path follows every other path once.
    names = tuple(WORKERS)
    return [names[(index + delta) % 4] for delta in (0, 1, 3, 2)]


class Run:
    def __init__(self, folder, repetitions):
        self.folder = folder
        self.repetitions = repetitions
        self.log = {
            "schema": "live-pairs-1", "complete": False, "started_utc": now(),
            "repetitions": repetitions, "os": platform.platform(),
            "cpu": platform.processor() or platform.machine(), "python": sys.version,
            "clock": vars(time.get_clock_info("perf_counter")),
            "driver_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
            "workers": {}, "cases": {}, "rows": [],
        }
        self.procs = {}
        self.commands = Counter()
        self.frames = {}
        self.pending = None
        self.stop = threading.Event()

    def watchdog(self):
        # One watchdog for the entire experiment, outside the exchange loop.
        while not self.stop.wait(1):
            pending = self.pending
            if pending and time.monotonic() - pending[1] > 30 and self.pending is pending:
                pending[0].kill()

    def prepare(self):
        for policy, (a, b) in POLICIES.items():
            for key, state, data in vectors(policy, a, b):
                case = policy + "/" + key
                n = len(data)
                count, final = oracle(a, b, state, data)
                self.frames[case] = HEADER.pack(a, b, state, n) + data
                self.log["cases"][case] = {
                    "a": a, "b": b, "initial": state, "bytes": n,
                    "sha256": hashlib.sha256(data).hexdigest(),
                    "expected_count": count, "expected_final": final,
                }
        for name, (base, *args) in WORKERS.items():
            exe = self.folder / (base + (".exe" if os.name == "nt" else ""))
            self.log["workers"][name] = {
                "argv": [exe.name, *args], "sha256": hashlib.sha256(exe.read_bytes()).hexdigest()
            }
        for name, worker in self.log["workers"].items():
            exe, *args = worker["argv"]
            self.procs[name] = subprocess.Popen(
                [self.folder / exe, *args], stdin=subprocess.PIPE, stdout=subprocess.PIPE
            )

    def exchange(self, name, frame, fmt, **fields):
        proc = self.procs[name]
        rows = self.log["rows"]
        self.commands[name] += 1
        row = {"seq": len(rows), "worker": name, "command": self.commands[name],
               "first_command": self.commands[name] == 1, "ok": False, **fields}
        rows.append(row)
        self.pending = (proc, time.monotonic())
        try:
            start = time.perf_counter_ns()
            sent = proc.stdin.write(frame)
            proc.stdin.flush()
            reply = proc.stdout.read(fmt.size)
            elapsed = time.perf_counter_ns() - start
        finally:
            self.pending = None
        if sent != len(frame) or len(reply) != fmt.size:
            row.update(sent=sent, reply_hex=reply.hex())
            raise RuntimeError(f"short exchange at row {row['seq']}")
        row["request_reply_ns"] = elapsed
        if fmt is ACK:
            status, generation, internal = fmt.unpack(reply)
            row.update(status=status, generation=generation, worker_ns=internal)
            row["ok"] = (status, generation) == (row["expected_status"], row["expected_generation"])
        else:
            count, final = fmt.unpack(reply)
            row.update(count=count, final=final)
            case = self.log["cases"][row["case"]]
            row["ok"] = (count, final) == (case["expected_count"], case["expected_final"])
        if not row["ok"]:
            raise RuntimeError(f"unexpected reply at row {row['seq']}")

    def change(self, name, operation, phase, block, variant, refuse, generation):
        a, b = POLICIES[self.policy]
        y = b ^ int(refuse)
        frame = bytes([a, b, 2 if operation == "open" else 3, a, y, variant, 0])
        self.exchange(name, frame, ACK, operation=operation, policy=self.policy,
                      phase=phase, block=block, variant=variant, proposed=[a, y],
                      expected_status=int(refuse), expected_generation=generation)

    def query(self, name, key, phase, block, variant):
        case = self.policy + "/" + key
        self.exchange(name, self.frames[case], RESULT, operation="query", policy=self.policy,
                      phase=phase, block=block, variant=variant, case=case,
                      bytes=self.log["cases"][case]["bytes"])

    def run_policy(self, policy, index):
        self.policy = policy
        generation = active = 0
        for name in (LIVE if index == 0 else LIVE[::-1]):
            self.change(name, "open", "setup", None, 0, False, 0)
        for i, key in enumerate(("prefix", "suffix", "empty_carry", "probe")):
            for name in rotated(i + index):
                self.query(name, key, "boundary", None, active)

        for block in range(self.repetitions + 1):
            phase = "warmup" if block == 0 else "measure"
            for target in (1, 0):
                stride = block + index + target
                for refuse in ((True, False) if stride % 2 else (False, True)):
                    if not refuse:
                        generation += 1
                        active = target
                    order = LIVE if (stride + refuse) % 2 else LIVE[::-1]
                    for name in order:
                        self.change(name, "swap", phase, block, target, refuse, generation)
                        self.query(name, "probe", "probe", block, active)
                for i in range(4):
                    j = (stride + i) % 4
                    for name in rotated(stride + j):
                        self.query(name, str(SIZES[j]), phase, block, active)

        # Opening a fresh slot ends the old job. A refusal returns a zero sentinel.
        for name in LIVE:
            self.change(name, "open", "refusal_check", None, 1, True, 0)

    def close(self):
        errors = []
        for name, proc in self.procs.items():
            try:
                proc.stdin.close()
                proc.wait(timeout=10)
                if proc.stdout.read(1) or proc.returncode != 0:
                    errors.append(f"{name} trailing bytes or exit {proc.returncode}")
            except (OSError, subprocess.TimeoutExpired) as exc:
                errors.append(f"{name} {exc}")
                proc.kill()
                proc.wait()
            finally:
                proc.stdout.close()
                self.log["workers"][name]["returncode"] = proc.returncode
        if errors:
            self.log["close_errors"] = errors

    def run(self):
        guard = threading.Thread(target=self.watchdog, daemon=True)
        guard.start()
        try:
            self.prepare()
            for i, policy in enumerate(POLICIES):
                self.run_policy(policy, i)
        finally:
            self.stop.set()
            guard.join()
            self.close()
        if "close_errors" in self.log:
            raise RuntimeError(", ".join(self.log["close_errors"]))


def distribution(values):
    return {"n": len(values), "min": min(values),
            "median": statistics.median(values), "max": max(values)}


def summarize(log):
    rows = log["rows"]
    log["counts"] = {
        "attempted": len(rows), "correct": sum(row["ok"] for row in rows),
        "phase": Counter(row["phase"] for row in rows),
        "operation": Counter(row["operation"] for row in rows),
        "status": Counter(str(row["status"]) for row in rows if "status" in row),
        "status_by_operation": {
            op: Counter(str(row.get("status", "missing")) for row in rows if row["operation"] == op)
            for op in ("open", "swap")
        },
    }
    if not log["complete"]:
        return
    groups = defaultdict(list)
    timings = defaultdict(dict)
    for row in rows:
        if row["phase"] == "measure":
            key = (row["worker"], row["policy"], row["variant"], row["operation"],
                   row.get("bytes"), row.get("status"))
            groups[key].append(row)
            if row["operation"] == "query":
                group = (row["policy"], row["variant"], row["bytes"], row["block"])
                timings[group][row["worker"]] = row["request_reply_ns"]
    summary = []
    for (worker, policy, variant, operation, size, status), group in groups.items():
        if len(group) != log["repetitions"]:
            raise RuntimeError("incomplete measurement group")
        record = {"worker": worker, "policy": policy, "variant": variant,
                  "operation": operation,
                  "request_reply_ns": distribution([r["request_reply_ns"] for r in group])}
        if operation == "swap":
            record.update(status=status, worker_ns=distribution([r["worker_ns"] for r in group]))
        else:
            record.update(bytes=size)
        summary.append(record)
    if len(groups) != 80 or len(rows) != 40 + 96 * (log["repetitions"] + 1):
        raise RuntimeError("incomplete schedule")
    log["summary"] = summary
    differences = defaultdict(list)
    for (policy, variant, size, _), times in timings.items():
        for left, right in combinations(WORKERS, 2):
            differences[policy, variant, size, left, right].append(times[left] - times[right])
    if len(differences) != 96 or any(len(v) != log["repetitions"] for v in differences.values()):
        raise RuntimeError("incomplete paired comparisons")
    log["paired_queries"] = [
        {"policy": policy, "variant": variant, "bytes": size, "left": left, "right": right,
         "left_minus_right_ns": distribution(values)}
        for (policy, variant, size, left, right), values in differences.items()
    ]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--repetitions", type=int, default=11)
    args = parser.parse_args()
    if args.repetitions < 1:
        parser.error("--repetitions must be positive")
    trial = Run(args.bin.resolve(), args.repetitions)
    log = trial.log
    with args.out.open("x", encoding="utf-8") as out:
        try:
            trial.run()
            log["complete"] = True
            summarize(log)
        except BaseException as exc:
            log["complete"] = False
            log["error"] = f"{type(exc).__name__}: {exc}"
            summarize(log)
            raise
        finally:
            log["finished_utc"] = now()
            json.dump(log, out, indent=2, allow_nan=False)
            out.write("\n")
    print(f"{log['counts']['correct']} checked exchanges written to {args.out}")


if __name__ == "__main__":
    main()
