"""Inherited direct transfers, independent of any gate or behavioral result."""
import argparse
from collections import Counter
from hashlib import sha256
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from assemble import (ADDED, END, LIVE, POSITION, RETARGET, decode, edge,
                      hand, moved, require, sector)

EXPECTED = "1b6927f345fe3504de63edfd7f3b866982bbd1c0564bd23c4070d4d26f313a47"
CENSUS = "fba399df3888101283a9033b5b75028afbe63713386cb0fc823b77ed77f00b10"


def fixed():
    image = hand()
    require(sha256(image).hexdigest() == EXPECTED, "query image differs")
    return image


def inherited():
    old = decode(sector()[:END])
    fields = {}
    for pc, op in old.items():
        dst = edge(op)
        if dst is not None:
            require(dst in old, "original edge")
            fields[pc] = (op.size, dst)
    require(len(fields) == 27 and len(old) == 89, "original field count")
    return set(old), fields


def stale_fields():
    original, image = sector(), fixed()
    _, fields = inherited()
    now = decode(image[:LIVE])
    result = {}
    counts = Counter()
    for src, (size, dst) in fields.items():
        site = moved(src)
        after = site + size
        require(image[site] == original[src] and now[site].size == size, "transfer kind")
        target = edge(now[site])
        if src == RETARGET:
            require(target == POSITION and moved(dst) != target, "intentional retarget")
            counts["retarget"] += 1
            continue
        require(target == moved(dst), "destination")
        field = original[src+1:src+size]
        if image[site+1:after] == field:
            counts["stable"] += 1
            continue
        counts["changed"] += 1
        body = image[:site+1] + field + image[after:]
        landing = after + int.from_bytes(field, "little", signed=True)
        require(edge(decode(body[:LIVE])[site]) == landing, "stale displacement")
        key = sha256(body).hexdigest()[:12]
        require(key not in result and body != image, "specimen identity")
        result[key] = (body, (src, site, target, landing))
    require(counts == Counter(retarget=1, stable=16, changed=10), "population")
    return result


def census():
    starts, fields = inherited()
    returns = {s+w for s, (w, _) in fields.items() if w == 3}
    heads = {d for s, (_, d) in fields.items() if d < s}
    yield "p n src width dest old crosses correct fits stale_pc kind boundary return head".split()
    for p in sorted(starts | {END}):
        for n in range(1, 201-END):
            for s, (size, d) in fields.items():
                old = d - s - size
                crosses = (s < p) != (d < p)
                right = old + n*((d >= p)-(s >= p))
                limit = 1 << (8*(size-1)-1)
                fits = -limit <= right < limit
                land = d + n*(s >= p)
                origin = land - n*(land >= p+n)
                if not crosses:
                    kind = "unchanged"
                elif not 0 <= land < END+n:
                    kind = "outside"
                elif p <= land < p+n:
                    kind = "insertion"
                elif origin in starts:
                    kind = "boundary"
                else:
                    kind = "interior"
                label = origin if kind == "boundary" else ""
                yield [p, n, s, size, d, old, int(crosses), right, int(fits), land, kind,
                       label, int(label in returns), int(label in heads)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--save", type=Path, help="new file for full geometric census")
    args = parser.parse_args()
    rows = census()
    data = bytearray()

    def emit(row):
        data.extend(("\t".join(map(str, row))+"\n").encode("ascii"))

    emit(next(rows))
    count = Counter()
    slice_ = {}
    for row in rows:
        emit(row)
        count[row[10]] += 1
        require(row[8] == 1, "overflow")
        if row[:2] == [POSITION, ADDED] and row[6] and row[2] != RETARGET:
            slice_[row[2]] = row[9]
    print("hypothetical rows", sum(count.values()), dict(count), sha256(data).hexdigest())
    require(sha256(data).hexdigest() == CENSUS, "pre-encoding census differs")
    variants = stale_fields()
    require({src: land for _, (src, _, _, land) in variants.values()} == slice_,
            "actual insertion versus census")
    print("27 old transfers, 1 intentional retarget, 16 stable, 10 changed")
    print("id           old-pc new-pc correct stale")
    for key, (_, layout) in sorted(variants.items()):
        print(key, *layout)
    if args.save is not None:
        with args.save.open("xb") as dest:
            dest.write(data)


if __name__ == "__main__":
    main()
