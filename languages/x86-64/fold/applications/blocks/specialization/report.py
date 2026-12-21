"""Report paired elapsed-time ratios without discarding observations."""
from collections import Counter, defaultdict
from csv import DictReader
from itertools import permutations
from pathlib import Path
from statistics import median


def need(ok, why):
    if not ok:
        raise ValueError(why)


def ratio(values):
    return f"{median(values):.3f} [{min(values):.3f}, {max(values):.3f}]"


def report():
    groups = defaultdict(list)
    with Path(__file__).with_name("results.csv").open(encoding="ascii", newline="") as stream:
        for row in DictReader(stream):
            kind = row["kind"]
            x = {name: int(v) for name, v in row.items() if name not in ("kind", "order")}
            n = x["bytes"]
            need(n * x["calls"] == 2**21, "volume")
            need(x["state"] in range(4) and 0 <= x["events"] <= n // 4, "result")
            if kind in ("dense", "sparse"):
                expected = n // 4 if kind == "dense" else (n + 1023) // 1024
                need((x["events"], x["state"]) == (expected, 0), "input")
            need(min(x["old_ns"], x["compact_ns"], x["rust_ns"]) > 0, "duration")
            groups[kind, n].append((row["order"], x))
    need(set(groups) == {(k, n) for k in ("sparse", "dense", "mixed")
                         for n in (32, 4096, 1048576)}, "grid")
    print("kind size | compact/old [min,max] | compact/Rust [min,max] | smaller than old | smaller than Rust")
    total = Counter()
    for (name, n), g in sorted(groups.items(), key=lambda v: (v[0][1], v[0][0])):
        need(Counter(order for order, _ in g) ==
             Counter({"".join(o): 2 for o in permutations("ocp")}), "orders")
        need([r["round"] for _, r in g] == list(range(1, 13)), "rounds")
        need(len({(r["events"], r["state"]) for _, r in g}) == 1, "stable output")
        old = [r["compact_ns"] / r["old_ns"] for _, r in g]
        rust = [r["compact_ns"] / r["rust_ns"] for _, r in g]
        count = [sum(t < 1 for t in v) for v in (old, rust)]
        total["old"] += count[0]
        total["rust"] += count[1]
        print(name, n, "|", ratio(old), "|", ratio(rust), "|", count[0], "|", count[1])
    print("smaller in paired observations", dict(total))


if __name__ == "__main__":
    report()
