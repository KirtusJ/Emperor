"""Construct proof obligations for the fixed tables. Only local trusted tools run."""
import csv
from collections import Counter
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from design import cells, confirm, pairs


def need(cond, why):
    if not cond:
        raise ValueError(why)


def read(name):
    with (HERE / name).open(encoding="ascii", newline="") as source:
        return list(csv.DictReader(source, delimiter="\t"))


def key(cell, limit, code, tag, *, reverse=False, first=0, actual=0, expected=0):
    port = (cell.abi == "win64") ^ reverse
    if tag == "other-abi":
        # Ask about the register encoded in the other convention only.
        payload = bytes([1, not port]) + bytes(5)
    elif tag == "accepted":
        payload = b"\x02" + bytes(6)
    elif tag == "outside":
        payload = bytes(7)
    elif tag == "mismatch":
        payload = b"\x03" + first.to_bytes(4, "little") + bytes([actual, expected])
    else:
        raise ValueError(tag)
    need(len(code) <= 32 and len(payload) == 7, cell.name)
    return bytes([12 + len(code), port]) + limit.to_bytes(4, "little") + payload + code


def judgments():
    confirm()
    design = cells()
    targets = []
    proved = {}
    for cell, obj, v in zip(design, read("extents.tsv"), read("decisions.tsv"), strict=True):
        need(cell.name == obj["cell"] == v["cell"], cell.name)
        need(obj["status"] == "measured" and obj["code_relocations"] == "0", cell.name)
        code = bytes.fromhex(obj["bytes"])
        k = cell.limit
        if k is None:
            policy, label = 10, "signed-probe-10"
        elif k < 0:
            policy, label = 0, "no-bound-probe-0"
        else:
            policy, label = k, str(k)
        need(v["policy"] == label, cell.name)
        targets.append(key(cell, policy, code, v["decision"]))
        targets.append(key(cell, policy, code, v["reversed"], reverse=True))
        if v["decision"] == "accepted":
            need(k is not None and k >= 0, cell.name)
            proved[cell.name] = code
    need(len(targets) == 912 and len(proved) == 220, "individual cells")
    directions = Counter()
    for a, b, gap in pairs(design):
        if a.name not in proved or b.name not in proved:
            continue
        for left, right in ((a, b), (b, a)):
            # Ask the opposite member's question. Derive the desired answer
            # from the independently fixed source limits, including direction.
            first = max(left.limit, right.limit)
            tag = "mismatch" if gap else "accepted"
            targets.append(key(left, right.limit, proved[left.name], tag,
                               first=first, actual=first <= left.limit, expected=first <= right.limit))
            directions[gap] += 1
    need(directions == {0: 2380, 1: 2400}, "direction multiplicities")
    return targets


def replay(companion):
    targets = judgments()
    unique = list(dict.fromkeys(targets))
    print("uses", len(targets), "unique", len(unique))
    print("unique by tag", sorted(Counter(x[6] for x in unique).items()))
    # The same literal obligation needs just one discharge. Multiplicity
    # and pair grouping are separately checked facts about this producer.
    checked = set()
    for i in range(0, len(unique), 256):
        group = unique[i:i+256]
        data = b"".join(group)
        proc = subprocess.run(["lake", "env", "lean", "--run", "ThresholdReplay.lean"],
                              cwd=companion, input=data, capture_output=True, timeout=180)
        need(proc.returncode == 0 and not proc.stderr and proc.stdout == data,
             ("different replay", i, proc.returncode, proc.stderr[:200], len(proc.stdout)))
        checked.update(group)
    need(all(x in checked for x in targets), "missing literal")
    print("all literal judgments replayed")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: replay.py SPLENDIDA-CHECKOUT")
    replay(Path(sys.argv[1]).resolve(strict=True) / "proof" / "lean")
