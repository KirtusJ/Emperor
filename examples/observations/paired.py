"""Report observed A - B and bound its mean over the intended occasions."""

import argparse
import csv
import re
from fractions import Fraction
from pathlib import Path


def limits(cell):
    if cell == "":
        return Fraction(0), Fraction(10)
    if not re.fullmatch(r"[0-9]+(?:\.[0-9]+)?", cell):
        raise ValueError(f"expected an unsigned decimal, got {cell!r}")
    value = Fraction(cell)
    if value > 10:
        raise ValueError(f"reading exceeds 10: {cell!r}")
    return value, value


def report(roster, observations):
    ids = roster.read_text(encoding="utf-8").splitlines()
    expected = set(ids)
    valid_ids = all(re.fullmatch("[0-9]+", i) for i in ids)
    if not ids or len(ids) != len(expected) or not valid_ids:
        raise ValueError("expected a nonempty list of unique occasion IDs")

    seen = set()
    paired = {}
    low = high = Fraction(0)
    with observations.open(encoding="utf-8", newline="") as data:
        rows = csv.reader(data, strict=True)
        if next(rows, None) != ["occasion", "A", "B"]:
            raise ValueError("expected the header occasion,A,B")
        for i, a, b in rows:
            if i not in expected or i in seen:
                raise ValueError(f"unexpected or duplicate occasion {i!r}")
            seen.add(i)
            a_min, a_max = limits(a)
            b_min, b_max = limits(b)
            low += a_min - b_max
            high += a_max - b_min
            if a and b:
                paired[i] = a_min - b_min
    if seen != expected:
        raise ValueError("missing occasions: " + ", ".join(sorted(expected - seen)))

    n = len(ids)
    mean = sum(paired.values()) / len(paired) if paired else "undefined"
    print(f"observed_mean={mean}")
    print(f"coverage={len(paired)}/{n}")
    print("used=" + ",".join(i for i in ids if i in paired))
    print(f"full_bounds=[{low / n}, {high / n}]")
    print(f"full_mean={mean if len(paired) == n else 'unknown'}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("roster", type=Path)
    parser.add_argument("observations", type=Path)
    args = parser.parse_args()
    try:
        report(args.roster, args.observations)
    except (OSError, csv.Error, ValueError) as error:
        parser.error(str(error))
