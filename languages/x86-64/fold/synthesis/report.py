"""Check and summarize complete GB4F-enabled compare.rs stdout captures.

Use python3 -IBSO report.py CAPTURE [CAPTURE ...]. Each file stands alone.
Inputs, FT01 result words and the full measurement order are reconstructed
without calling the benchmark. A capture cannot establish how the timings
were obtained or which machine produced them.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
from statistics import median


HERE = Path(__file__).resolve().parent
APPS = HERE.parent / "applications"
READINGS = HERE.parents[3] / "os/query/reading/readings.jsonl"
HEADER = "task,case,method,round,slot,bytes,repeats,word,elapsed_ns"
SIZE = 524288
REPEATS = 6
CASES = 14
TIMINGS = 2056
# Rust Duration holds a u64 seconds field and a subsecond remainder.
NS_LIMIT = (1 << 64) * 1_000_000_000
DENSE = ("rust-dense", "c-dense", "rust-repeat")
PACKED = ("gb4f", "p64f")
METHODS = {
    "members": DENSE + PACKED + ("search", "hand"),
    "frames": DENSE + ("search", "hand"),
    "blocks": DENSE + PACKED + ("search", "hand", "compact"),
    "mbox": DENSE + PACKED + ("search", "hand"),
    "interlock": DENSE + ("rust-4096", "c-4096", "gb4f", "gb4f-4096",
                          "p64f", "p64f-4096", "factor", "factor-4096"),
}
POLICIES = {
    "members": (APPS / "members/members.ft01", 3),
    "frames": (APPS / "frames/spans.ft01", 10),
    "blocks": (APPS / "blocks/blocks.ft01", 4),
    "mbox": (APPS / "mbox/starts.ft01", 6),
    "interlock": (HERE / "programs/interlock/policy.ft01", 5),
}
PATTERNS = {
    "members": rb'{"k":"a:b","y":[{"key":0},"\\\""],"nested":{"x":false}}',
    "frames": b"~abc~abcd~}^\0zz~}",
    "blocks": b"data /* one */ /a\n x/**/y/* *\0 * /hello*/ ***\n",
    "mbox": b"From one\nnot a match\n>From a\nFrom two\r\n\nFrom \0\n",
    "interlock": bytes((1, 2, 3, 0, 2, 0, 1, 3)),
}


def table(path, states):
    raw = path.read_bytes()
    if raw[:5] != b"FT01" + bytes([states - 1]):
        raise ValueError(f"unexpected FT01 header in {path}")
    cursor = 5
    rows = []
    for _ in range(states):
        row = []
        while len(row) < 256:
            if cursor + 3 > len(raw):
                raise ValueError(f"incomplete FT01 row in {path}")
            end, target, event = raw[cursor:cursor + 3]
            cursor += 3
            edge = target, event
            if (end < len(row) or target >= states or event > 1
                    or (row and row[-1] == edge)):
                raise ValueError(f"invalid FT01 range in {path}")
            row.extend([edge] * (end + 1 - len(row)))
        rows.append(row)
    if cursor != len(raw):
        raise ValueError(f"trailing FT01 bytes in {path}")
    return rows


def result_word(rows, data):
    state = count = 0
    for byte in data:
        state, pulse = rows[state][byte]
        count += pulse
    return state << 32 | count


def readings():
    # Preserve the exact JSONL bytes, including escapes and any whitespace.
    lines = [line for line in READINGS.read_bytes().split(b"\n") if line]
    if len(lines) != 30:
        raise ValueError("expected 30 nonempty reading records")
    data = b"[" + b",".join(lines * 8) + b"]"
    pairs = 0

    def count_pairs(items):
        nonlocal pairs
        pairs += len(items)
        return dict(items)

    objects = json.loads(data.decode("utf-8"), object_pairs_hook=count_pairs)
    if (len(data) != 616001 or len(objects) != 240 or pairs != 720
            or not all(isinstance(item, dict) for item in objects)):
        raise ValueError("unexpected reading corpus or JSON member count")
    return data


def workloads():
    uniform = bytearray(SIZE)
    rng = 7131
    for i in range(SIZE):
        rng = (rng * 1664525 + 1013904223) & 0xffffffff
        uniform[i] = rng >> 24
    for task, pattern in PATTERNS.items():
        if task == "members":
            yield task, "readings", readings()
        copies, extra = divmod(SIZE, len(pattern))
        data = pattern * copies + pattern[:extra]
        yield task, "pattern", data
        if task == "interlock":
            for name, pos in (("late", SIZE - 1), ("half", SIZE // 2), ("next", 4096), ("early", 5)):
                yield task, name, data[:pos] + b"\xff" + data[pos + 1:]
        else:
            yield task, "uniform", uniform


def expected_cases():
    tables = {task: table(*policy) for task, policy in POLICIES.items()}
    cases = {}
    for task, case, data in workloads():
        word = result_word(tables[task], data)
        if case == "readings" and word != 720:
            raise ValueError("FT01 disagrees with the JSON object-pair count")
        if task == "interlock" and word != (0 if case == "pattern" else (4 << 32) | 1):
            raise ValueError(f"unexpected interlock result for {case}")
        cases[task, case] = len(data), word
    if len(cases) != CASES:
        raise ValueError("unexpected case inventory")
    return cases


def williams(methods):
    """Alternate positive and negative offsets, then reverse each row."""
    n = len(methods)
    offsets = [0]
    for distance in range(1, n // 2 + 1):
        offsets.extend((distance, -distance))
    rows = [[methods[(i + d) % n] for d in offsets[:n]] for i in range(n)]
    rows += [row[::-1] for row in rows]
    positions = Counter(pair for row in rows for pair in enumerate(row))
    neighbors = Counter(pair for row in rows for pair in zip(row, row[1:]))
    for i, first in enumerate(methods):
        for second in methods:
            if positions[i, second] != 2 or neighbors[first, second] != (0 if first == second else 2):
                raise ValueError("unbalanced measurement design")
    return rows


def read_capture(stream, cases):
    # The fixed unquoted ASCII records fit in 128 characters even with a
    # 29-digit duration and CRLF. Require the terminator to catch a clipped
    # final decimal that would otherwise pass as a valid time.
    def line(number):
        text = stream.readline(128)
        if not text.endswith("\n"):
            raise ValueError(f"missing, partial or oversized line {number}")
        return text[:-1].removesuffix("\r")

    if line(1) != HEADER:
        raise ValueError("unexpected capture header")
    number = 1
    measurements = {}
    for (task, case), (length, word) in cases.items():
        values = {method: [] for method in METHODS[task]}
        for rnd, order in enumerate(williams(METHODS[task])):
            for slot, method in enumerate(order):
                number += 1
                prefix = f"{task},{case},{method},{rnd},{slot},{length},{REPEATS},{word}"
                actual, _, ns = line(number).rpartition(",")
                if actual != prefix:
                    raise ValueError(f"line {number} expected {prefix},elapsed_ns")
                if (not ns.isascii() or not ns.isdecimal() or ns[0] == "0"
                        or int(ns) >= NS_LIMIT):
                    raise ValueError(f"invalid elapsed_ns on line {number}")
                values[method].append(int(ns))
        scale = REPEATS * (1000 if task == "interlock" else length)
        measurements[task, case] = {name: median(samples) / scale for name, samples in values.items()}
    if number - 1 != TIMINGS or stream.read(1):
        raise ValueError(f"expected exactly {TIMINGS} timing rows")
    return measurements


def summary(path, cases):
    try:
        with path.open("r", encoding="utf-8-sig", newline="") as stream:
            measurements = read_capture(stream, cases)
    except (ValueError, OSError) as exc:
        raise ValueError(f"{path} - {exc}") from exc
    lines = [f"{path.name}  {CASES} cases, {TIMINGS} timing rows, {REPEATS} calls per row"]
    gaps = []
    for task, methods in METHODS.items():
        unit = "us/call" if task == "interlock" else "ns/byte"
        lines.append(f"{task}  median {unit}")
        rows = [("case", *methods, "repeat%")]
        for (name, case), times in measurements.items():
            if name == task:
                gap = 100 * (times["rust-repeat"] / times["rust-dense"] - 1)
                gaps.append(abs(gap))
                rows.append((case, *(f"{times[m]:.3f}" for m in methods), f"{gap:+.2f}"))
        widths = [max(map(len, column)) for column in zip(*rows)]
        for row in rows:
            lines.append("  ".join(s.rjust(w) if i else s.ljust(w)
                                   for i, (s, w) in enumerate(zip(row, widths))))
    lines.append("repeat% = 100 * (rust-repeat / rust-dense - 1) using the medians. "
                 f"Absolute gap across cases, median {median(gaps):.2f}%, max {max(gaps):.2f}%.")
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("capture", type=Path, nargs="+")
    args = parser.parse_args()
    try:
        cases = expected_cases()
        print("\n\n".join(summary(path, cases) for path in args.capture))
    except (ValueError, OSError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
