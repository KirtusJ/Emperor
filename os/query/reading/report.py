"""Offline replay of the recorded scores. Never evaluates an answer as code."""
from collections import Counter
from hashlib import sha256
from pathlib import Path
from statistics import median
import json
import re
import sys

ROOT = Path(__file__).resolve().parent
FILES = {
    "PLAN.md": "fa52aa4b368ca44f4ddfa72a43721354e7bb6cdb3ee374a0d675993463acb89f",
    "materials.py": "6b6ff18c3af455d608bcc96ff68c6199963e94f778708c12e62af4fdb349b840",
    "allocation.tsv": "18af1a7020d0bd1bfc917e363be6b7cd2c811a96702c13f4f9a97721bfdf4485",
    "decisions.tsv": "de2c361bc08e0758936603c2a66d848d1485c2cccb1d8d860b4f0adef9c9ef06",
    "readings.jsonl": "da5a58ca24060a6f8dfd6d95335a96b154b203bfb47fd7cf25493f0a4aa107f1",
}
ORDER = ("CEADB", "DABEC", "BDECA", "BADCE", "EBCAD", "ACEBD")
NAMES = [k + str(i + 1) for k, n in zip("IKMU", [8, 14, 3, 3]) for i in range(n)]
EXPECTED = b">12:A5.?13A5 12:/A5 ?1312 =00A5 "


def need(ok, what):
    if not ok:
        raise ValueError(what)


def fixed(name):
    raw = (ROOT / name).read_bytes()
    need(sha256(raw).hexdigest() == FILES[name], "changed input " + name)
    return raw.decode("utf8")


def rows(name, header):
    first, *data = fixed(name).splitlines()
    need(first.split("\t") == header.split(), name + " header")
    need(len(data) == 30, name + " length")
    return [row.split("\t") for row in data]


def trace(text):
    lines = [s.strip(" \t") for s in text.splitlines()
             if re.match(r"^[ \t]*TRACE\b", s, re.ASCII | re.I)]
    if len(lines) != 1:
        return "format"
    if re.fullmatch(r"TRACE[ \t]+unknown", lines[0], re.ASCII | re.I):
        return "abstain"
    m = re.fullmatch(r"TRACE[ \t]+((?:[0-9a-f]{2})+)", lines[0], re.ASCII | re.I)
    if not m:
        return "format"
    return "equal" if bytes.fromhex(m[1]) == EXPECTED else "different"


def check_trace():
    ok = "TRACE " + EXPECTED.hex()
    for line, expected in [
        (ok, "equal"), ("\t" + ok.upper() + " \t", "equal"),
        (ok + "0", "format"), (ok + "\n" + ok, "format"),
        (ok + "00", "different"), ("", "format"),
        ("trace\tunknown", "abstain"), ("TRACE 00 00", "format"),
        ("TRACEX 00", "format"), ("TRACE 0g", "format"),
    ]:
        need(trace(line) == expected, "TRACE parser")


def observations():
    plan = fixed("PLAN.md")
    need(EXPECTED.hex() in plan, "reference trace")
    prompts = dict(re.findall(r"^([A-E]) \d+ ([a-f0-9]{64})$", plan, re.M))
    need(sorted(prompts) == list("ABCDE"), "prompt inventory")
    fixed("materials.py")
    judgments = rows("decisions.tsv", "reader clauses inferred moves verdict annotation")
    answers = fixed("readings.jsonl").splitlines()
    need(len(answers) == len(judgments), "answers")
    survey = {}
    for i, (s, row) in enumerate(zip(answers, judgments), 1):
        rid, marks, inferred, moves, verdict, annotation = row
        entry = json.loads(s)
        need(rid == entry["reader"] == f"r{i:02}", "shuffle order")
        msg = entry["response"]
        need(sha256(msg.encode()).hexdigest() == entry["sha256"], rid + " digest")
        need(re.fullmatch("[10xu]{28}", marks) and annotation, rid + " coding")
        need(moves in ("0", "1") and inferred in set("ABCDE?"), rid + " fields")
        need(verdict in ("Y", "R", "R+", "-"), rid + " judgment")
        survey[rid] = marks, inferred, int(moves), verdict, trace(msg)

    assignment = rows("allocation.tsv", "family block position material reader prompt_sha256")
    for i, row in enumerate(assignment):
        f, b, p, arm, rid, digest = row
        block, position = divmod(i, 5)
        family, repeat = divmod(block, 3)
        need((int(f), int(b), int(p)) == (family + 1, repeat + 1, position + 1), rid)
        need(arm == ORDER[block][position] and digest == prompts[arm], rid + " prompt")
        marks, guess, moves, verdict, read = survey.pop(rid)
        if arm == "C":
            n = "11-" if verdict == "Y" else "00-"
        elif arm == "D":
            n = "111" if verdict.startswith("R") else "000"
        else:
            need(verdict == "-", rid + " unexpected note")
            n = "---"
        extra = int(verdict.endswith("+") or (arm == "C" and verdict.startswith("R")))
        yield (f, b, p, arm, rid, marks, guess, moves, n, extra, read)
    need(not survey, "unassigned reader")


def report():
    check_trace()
    samples = list(observations())
    print("family block pos arm id /28 /25 noK8(/27) moves N123 extra trace")
    for f, b, p, a, rid, s, guess, moves, n, extra, read in samples:
        print(f, b, p, a, rid, s.count("1"), s[:25].count("1"),
              (s[:15]+s[16:]).count("1"), moves, n, extra, read, sep="\t")
    print("Medians and counts by family and material")
    for family in "12":
        medians = {}
        for arm in "ABCDE":
            group = [r for r in samples if (r[0], r[3]) == (family, arm)]
            scores = [r[5].count("1") for r in group]
            medians[arm] = median(scores)
            print(family, arm, scores, medians[arm], "trace",
                  dict(Counter(r[-1] for r in group)), "notes",
                  dict(Counter(r[8] for r in group)), "extra", sum(r[9] for r in group))
        print(family, "absolute median gap A vs E", abs(medians["A"]-medians["E"]))
    print("Complete, incomplete, conflict, abstain per clause")
    for j, name in enumerate(NAMES):
        counts = Counter(r[5][j] for r in samples)
        print(name, *(counts[c] for c in "10xu"))
    print("Material cues matching assignment", sum(r[6] == r[3] for r in samples),
          "unclassified", sum(r[6] == "?" for r in samples))
    for family in "12":
        group = [r for r in samples if r[0] == family]
        for arm in "ABCDE":
            rows_arm = [r for r in group if r[3] == arm]
            # Optional sensitivity summaries. These are not primary decisions.
            without = [sum(s == "1" for s, name in zip(r[5], NAMES)
                           if name not in ("K12", "M1")) for r in rows_arm]
            prose = [r[5].count("1") + int(r[4] == "r28") for r in rows_arm]
            print(family, arm, "median without K12 and M1", median(without),
                  "prose median", median(prose))
    print("Explicit conflicts", [(r[4], NAMES[i]) for r in samples
                                 for i, mark in enumerate(r[5]) if mark == "x"])


if __name__ == "__main__":
    need(len(sys.argv) == 1, "no arguments")
    report()
