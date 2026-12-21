"""Validate the complete measurement grid before publishing any summary."""
from collections import defaultdict
import csv
import itertools
from pathlib import Path
import statistics
import sys


def require(ok, why):
    if not ok:
        raise ValueError(why)


def summarize(lines):
    source = csv.reader(lines, delimiter="\t", strict=True)
    require(next(source) == "slots length declared round position arm visits ns".split(), "schema")
    times = defaultdict(list)
    groups = {}
    arms = ("plain", "once", "repeat")
    orders = list(itertools.permutations(arms))
    modes = ((0, 0), (32, 32), (4064, 4064), (4065, 4065), (12, 4064))
    for slots, size, count, batch, position, arm, visits, ns in source:
        slots, size, count, batch, position, visits, ns = map(
            int, (slots, size, count, batch, position, visits, ns))
        require(0 <= batch < 12 and 0 <= position < 3, "batch")
        require(ns > 0 and visits == (32768 if slots == 4096 else 131072), "timer or denominator")
        if arm == "register":
            require((slots, size, count, position) == (0, 0, 0, 0), "registration")
        else:
            require(slots in (1, 4096) and (size, count) in modes, "unexpected case")
            require(arm == orders[(batch+1) % 6][position], "arm order")
        key = slots, size, count, batch, arm
        require(key not in groups, "duplicate")
        groups[key] = ns
        times[slots, size, count, arm].append(ns / visits)
    require(len(groups) == 372, "incomplete")
    for key in [(0, 0, 0, "register")] + [
            (slots, size, count, arm) for slots in (1, 4096)
            for size, count in modes for arm in arms]:
        a = times[key]
        require(len(a) == 12, "missing measurements")
        yield " ".join(map(str, key)), (statistics.median(a), min(a), max(a))


if __name__ == "__main__":
    require(len(sys.argv) == 2, "supply measure output file")
    with Path(sys.argv[1]).open(encoding="ascii", newline="") as data:
        results = list(summarize(data))
    print("slots bytes declared arm median_ns min_ns max_ns")
    for fields, summary in results:
        print(fields, *(f"{x:.2f}" for x in summary))
