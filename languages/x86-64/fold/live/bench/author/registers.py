"""Bounded editor for a subset of ER01. No arbitrary instruction bytes."""
import json
import operator

BIN = {"and": operator.and_, "or": operator.or_, "xor": operator.xor}
CMP = {"lt": operator.lt, "ge": operator.ge, "eq": operator.eq,
       "ne": operator.ne, "le": operator.le, "gt": operator.gt}


def reg(x):
    if type(x) is not str or x not in ("X", "Y", "Z"):
        raise ValueError("expected register X, Y or Z")
    return "XYZ".index(x)


def imm(x):
    if type(x) is not int or not 0 <= x < 256:
        raise ValueError("expected byte literal")
    return x


def parse(text):
    if type(text) is not str or len(text) > 4096:
        raise ValueError("answer length")
    try:
        code = json.loads(text)
    except (ValueError, RecursionError) as e:
        raise ValueError("expected a JSON array") from e
    if type(code) is not list or not 1 <= len(code) <= 18:
        raise ValueError("expected 1 to 18 instructions")
    bits = [False, True, False]
    out = bytearray([len(code)])
    emitted = False
    for i, item in enumerate(code, 1):
        if type(item) is not list or len(item) < 2 or type(item[0]) is not str:
            raise ValueError("invalid instruction %d" % i)
        op, d, *args = item
        d = reg(d)
        if op == "copy" and len(args) == 1:
            a = reg(args[0])
            out.extend([0, d, a, 0])
            bits[d] = bits[a]
        elif op in BIN and len(args) == 1:
            k = list(BIN).index(op)
            isreg = type(args[0]) is str
            a = reg(args[0]) if isreg else imm(args[0])
            r = bits[a] if isreg else a <= 1
            out.extend([1 + k if isreg else 4 + k, d, a, 0])
            bits[d] = (bits[d] or r) if k == 0 else (
                (bits[d] and r) or (k == 2 and isreg and a == d))
        elif op in CMP and len(args) == 2:
            out.extend([7 + list(CMP).index(op), d, reg(args[0]), imm(args[1])])
            bits[d] = True
        elif op == "emit" and not args:
            if emitted or not bits[d]:
                raise ValueError("emit needs a proven bit and may occur only once")
            out.extend([13, d, 0, 0])
            emitted = True
        else:
            raise ValueError("unknown instruction or wrong argument count at %d" % i)
    if not emitted:
        raise ValueError("missing emit")
    return bytes(out)


def expand(code):
    """Interpret only the validated edit. The native worker has separate checks."""
    binary, comparisons = tuple(BIN.values()), tuple(CMP.values())
    steps = [code[i:i + 4] for i in range(1, len(code), 4)]
    table = bytearray()
    for s in range(2):
        for b in range(256):
            r = [b, s, b]
            event = 0
            for op, d, a, k in steps:
                if op == 0:
                    r[d] = r[a]
                elif op < 4:
                    r[d] = binary[op - 1](r[d], r[a])
                elif op < 7:
                    r[d] = binary[op - 4](r[d], a)
                elif op < 13:
                    r[d] = int(comparisons[op - 7](r[a], k))
                else:
                    event = r[d]
            if r[1] > 1:
                raise ValueError(f"Y is not 0 or 1 at state {s} byte {b}")
            table.append(r[1] + 2 * event)
    return bytes(table)
