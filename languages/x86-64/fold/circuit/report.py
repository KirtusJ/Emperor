"""Validate two complete event and locality runs without executing native code."""
from pathlib import Path
from statistics import median
from collections import defaultdict
import sys


def need(value, detail):
    if not value:
        raise ValueError(detail)


def rows(path, title, expected):
    with path.open(encoding="utf-8-sig") as stream:
        need(stream.readline().rstrip("\n") == title, path)
        for n, prefix in enumerate(expected, 2):
            fields = stream.readline().rstrip("\n").split(",")
            need(fields[:-1] == list(map(str, prefix)), (path, n, fields))
            s = fields[-1]
            need(1 <= len(s) <= 20 and s.isascii() and s.isdigit() and s[0] != "0", (path, n))
            yield (*prefix, int(s))
        need(stream.read(1) == "", (path, "trailing rows"))


def order(n):
    for r in range(n):
        for slot, shift in enumerate([0, 1, 3, 2]):
            yield r, slot, (r + shift) % 4


def network():
    # Counts are claims in the published replay. Recompute them by running
    # the optional workload against the external file.
    for abi in ("SystemV", "Windows"):
        for case, events, misses in (("live", 121, 6149), ("mixed", 4096, 307954),
                                     ("intermittent", 561, 51214)):
            for r, slot, k in order(8):
                calls = [events * 576, events * 560, misses, events * 560][k]
                method = ["linked", "shared", "cached", "host"][k]
                yield abi, case, r, slot, method, events, calls


def locality():
    for r, slot, k in order(12):
        alt, memo = k >= 2, bool(k % 2)
        calls = 256 if memo and not alt else 4096 * 128
        yield r, slot, str(alt).lower(), str(memo).lower(), 4096, calls


def summary(path, local):
    data = defaultdict(list)
    if local:
        for _, _, alt, cache, n, _, t in rows(
                path, "round,slot,alternating,cached,events,calls,ns", locality()):
            data["alternating" if alt == "true" else "blocked",
                 "cached" if cache == "true" else "full"].append(t / n / 1000)
    else:
        for abi, case, _, _, method, n, _, t in rows(
                path, "abi,trial,round,slot,method,events,calls,ns", network()):
            data[abi + "/" + case, method].append(t / n / 1000)
    lines = [path.name + "   median microseconds per event"]
    for task in dict.fromkeys(k[0] for k in data):
        lines.append(task + "  " + "  ".join(
            f"{method} {median(v):.3f}" for (k, method), v in data.items() if k == task))
    return "\n".join(lines)


if __name__ == "__main__":
    if len(sys.argv) != 1:
        raise SystemExit("run report.py without arguments")
    root = Path(__file__).resolve().parent / "measurements"
    print("\n".join(summary(root / f"{kind}{i}.csv", kind == "locality")
                    for kind in ("bw", "locality") for i in (1, 2)))
