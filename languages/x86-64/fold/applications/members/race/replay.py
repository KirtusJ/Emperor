"""Replay the data-only classification trace described in Release.md.

Python 3.10 or newer with assertions enabled. No native code execution.
"""
from pathlib import Path
import re


def fixture():
    text = Path(__file__).with_name("classification.txt").read_text(encoding="ascii")
    data, listing = text.split("\n\n")
    values = {int(k, 16): bytes.fromhex(value)
              for k, value in (r.split() for r in data.splitlines())}

    def read(pos, n):
        val = values[pos]
        if len(val) != n:
            raise ValueError("constant width")
        return val

    ops = [(int(k, 16), op) for k, op in
           (r.split(" ", 1) for r in listing.splitlines())]
    return ops, read


TWO64 = 1 << 64
L = TWO64 - 1
D = (1 << 32) - 1
H = L << 64
B = L | H


def classifier(seq, rd):
    def read128(rva):
        return int.from_bytes(rd(rva, 16), "little")

    # Register and stack inputs traced in main and Triplet::derive.
    masks = {11: read128(0xba060), 12: read128(0xba050),
             14: read128(0xba000), 15: read128(0xba040)}
    markers = rd(0xba100, 3)
    assert markers == bytes([34, 58, 92])
    params = {0x190 - 16*i: int.from_bytes(bytes([b])*16, "little")
              for i, b in enumerate(markers)}
    ops = []
    assert len(seq) == 156
    for j, (addr, op) in enumerate(seq):
        name, operands = op.split(" ", 1)
        parts = operands.split(", ")
        a, b = parts[:2]
        if name == "movq":
            assert op == "movq rax, xmm1" and j == 155
            ops.append(("result", 1, None, None))
            continue
        dest = int(a[3:])
        imm = 0
        if b.startswith("xmmword ptr"):
            t = re.fullmatch(r"xmmword ptr \[(r14|rsp|rip)(?: \+ (0x[0-9a-f]+))?\]", b)
            if not t:
                raise ValueError(f"unexpected operand at {addr:#x}: {b}")
            origin, offset = t.groups()
            offset = int(offset or "0", 0)
            if origin == "rip":
                name, value = "literal", read128(seq[j+1][0] + offset)
            elif origin == "r14":
                name, value = "source", offset
            else:
                name, value = "literal", params[offset]
        elif b.startswith("xmm"):
            value = int(b[3:])
            if len(parts) == 3:
                imm = int(parts[2], 0)
        else:
            assert name in ("psrlq", "psllq")
            value = int(b, 0)
        ops.append((name, dest, value, imm))

    def classify(chunk):
        assert len(chunk) == 64
        x = [None] * 16
        for i, mask in masks.items():
            x[i] = mask
        for op, d, s, imm in ops:
            if op == "source":
                x[d] = int.from_bytes(chunk[s:s+16], "little")
                continue
            if op == "literal":
                x[d] = s
                continue
            a = x[d]
            if op == "result":
                return a & L
            if op == "psrlq":
                x[d] = (a >> s) & ((L >> s) * (1 + TWO64))
                continue
            if op == "psllq":
                x[d] = (a << s) & (((L << s) & L) * (1 + TWO64))
                continue
            b = x[s]
            assert b is not None
            if op == "movdqa":
                v = b
            elif op == "pxor":
                v = a ^ b
            elif op in ("pand", "andpd"):
                v = a & b
            elif op in ("por", "orpd"):
                v = a | b
            elif op == "pandn":
                v = (~a) & b
            elif op == "paddq":
                v = ((a + b) & L) | (((a & H) + (b & H)) & H)
            elif op == "pmuludq":
                v = (a & D)*(b & D) | ((((a >> 64) & D)*((b >> 64) & D)) << 64)
            elif op == "movsd":
                v = (a & H) | (b & L)
            elif op == "shufpd":
                lo = (a >> ((imm & 1)*64)) & L
                hi = (b >> (((imm >> 1) & 1)*64)) & L
                v = lo | (hi << 64)
            elif op == "pshufd":
                v = sum(((b >> (32*((imm >> (2*k)) & 3))) & D) << (32*k) for k in range(4))
            else:
                raise ValueError(op)
            assert 0 <= v <= B
            x[d] = v
        raise ValueError("missing final mask move")

    return classify


def scalar(chunk):
    return sum(1 << i for i, c in enumerate(chunk) if c in (34, 58, 92))


def keepbits(m):
    return (m | (m << 1) | 1) & L


def propose(chunk):
    keep = keepbits(scalar(chunk))
    if keep.bit_count() > 32:
        return chunk
    return bytes(v for i, v in enumerate(chunk) if (keep >> i) & 1)


def alter(data, i, x):
    return data[:i] + bytes([x]) + data[i+1:]


def software_count(m, rd):
    bits = keepbits(m)

    def imm(address):
        return int.from_bytes(rd(address, 10)[2:], "little")

    t = bits - (((bits & ~1) >> 1) & imm(0x2369))
    t = (t & imm(0x237f)) + ((t >> 2) & imm(0x237f))
    t = (t + (t >> 4)) & imm(0x23a0)
    return ((t * imm(0x23ad)) & L) >> 56


def gate(source, proposed, classified, rd):
    """Return zero for acceptance or the RVA of the modeled failure branch."""
    n = len(proposed)
    if n > 64:
        return 0x203c
    if n == 64:
        return 0 if source == proposed else 0x206b
    mask = keepbits(classified)
    count = software_count(classified, rd)
    if count > n:
        return 0x23c2
    if mask == L:
        return 0x23cc
    diff = 0
    for j in range(count):
        if not mask:
            return 0x23da
        bit = (mask & -mask).bit_length() - 1
        diff |= source[bit] ^ proposed[j]
        mask &= mask - 1
    if mask:
        return 0x2403
    if diff:
        return 0x240c
    return 0 if count == n else 0x2415


def check(classify, rd):
    for bg in (b"x"*64, bytes([34, 35, 58, 59, 92, 93, 162, 255])*8):
        totals = 0
        for i in range(64):
            for b in range(256):
                chunk = alter(bg, i, b)
                assert classify(chunk) == scalar(chunk), (bg[:8], i, b)
                totals += 1
        print("Classifications passed", totals, "background", bg[:8].hex())

    def agrees(chunk, output):
        return gate(chunk, output, classify(chunk) if len(output) < 64 else None, rd) == 0

    raw = b"x"*64
    part = propose(raw)
    full = b":"*64
    assert agrees(raw, part) and agrees(full, full)
    assert not agrees(raw, b"") and not agrees(raw, raw + b"x")
    assert agrees(raw, raw)
    for i in range(64):
        for marker in (34, 58, 92):
            changed = alter(raw, i, marker)
            assert not agrees(changed, part)
            partial = propose(changed)
            assert agrees(changed, partial)
            assert not agrees(alter(changed, i, 58 if marker != 58 else 92), partial)
        assert not agrees(full, alter(full, i, 34))
        assert not agrees(alter(full, i, 34), full)
        assert agrees(alter(raw, i, 121), part) == (i != 0)
    print("Rejected 192 new markers, 192 replacements and 128 full-copy changes")
    print("Permitted ordinary changes in all 63 skipped positions")
    short = b":xxx"*16
    candidate = propose(short)
    assert len(candidate) == 32 and agrees(short, candidate)
    for i in range(32):
        assert not agrees(short, alter(candidate, i, ord("y")))
    assert not agrees(short, candidate[:-1]) and not agrees(short, candidate + b"x")

    totals = {}
    changed_short = changed_full = 0
    for k in range(1, 65):
        source = b":"*(k-1) + b"x"*(65-k)
        classified = classify(source)
        assert software_count(classified, rd) == k
        for length in range(66):
            proposal = source[:length] + b"y"*max(0, length-64)
            result = gate(source, proposal, classified, rd)
            totals[result] = totals.get(result, 0) + 1
            assert (result == 0) == (length == k or length == 64)
            if result:
                continue
            for j in range(len(proposal)):
                changed = alter(proposal, j, 0x79)
                expected = 0x206b if length == 64 else 0x240c
                assert gate(source, changed, classified, rd) == expected
                if length == 64:
                    changed_full += 1
                else:
                    changed_short += 1
    print("Length checks", sum(totals.values()), {hex(k): v for k, v in totals.items()})
    print("Changed outputs rejected", changed_short, "projected and", changed_full, "full")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions must be enabled, omit -O")
    trace, reader = fixture()
    check(classifier(trace, reader), reader)
