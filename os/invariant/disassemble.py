"""Compare the abstract decoder's distinct forms with Capstone 5 on data only."""
from collections import Counter
from pathlib import Path
import re
import sys

import capstone as cs


def require(ok, why):
    if not ok:
        raise ValueError(why)


def independent(ins):
    m, arg = ins.mnemonic, ins.op_str
    text = f"{m} {arg}".strip()
    direct = {
        "xor ah, ah": "SetAh(0)",
        "mov ax, si": "LoseAh",
        "inc bh": "ChangeBh",
        "mov bl, dh": "ChangeBl",
        "inc bl": "ChangeBl",
        "mov al, byte ptr [bx]": "Load",
        "mov byte ptr [bx], dl": "Store",
        "push ax": "PushAx",
        "pop ax": "PopAx",
        "ret": "Ret",
        "int 0x16": "Key",
        "int 0x10": "Video",
    }
    if text in direct:
        return direct[text]
    if m in ("jb", "je", "jne", "jbe", "ja", "call", "jmp"):
        # Use the decoded absolute destination, accounting for IP wrap.
        delta = (int(arg, 0) - ins.address - ins.size + 32768) % 65536 - 32768
        kind = {"call": "Call", "jmp": "Jump"}.get(m, "Branch")
        return f"{kind}({delta})"
    immediate = re.fullmatch(r"mov (ah|bx|bh|byte ptr \[bx\]), (0x[\da-f]+|\d+)", text)
    if immediate:
        dest, v = immediate.groups()
        if dest == "byte ptr [bx]":
            return "Store"
        return f"Set{dest.capitalize()}({int(v, 0)})"
    if (text in {"xor dx, dx", "xor si, si", "mov dh, dl", "mov al, ah",
                 "inc dh", "inc al", "shl dl, cl", "shr al, cl", "or dl, al",
                 "add si, ax", "das"}
            or re.fullmatch(r"(?:mov (?:al|cl)|(?:cmp|sub|and|sbb) al), (?:0x[\da-f]+|\d+)", text)):
        return "Plain"
    raise ValueError(text)


def compare(decoder, raw, expected):
    decoded = list(decoder.disasm(raw, 0x7c00))
    require(len(decoded) == 1 and decoded[0].size == len(raw), f"length {raw.hex()}")
    found = independent(decoded[0])
    require(found == expected, f"{raw.hex()} decoded as {found}, expected {expected}")


def recount(body, cases):
    # Reconstruct the positive corpus from the actual image and the observed
    # vocabulary. This checks frequency bookkeeping, not grammar completeness.
    sizes = {}
    for b in cases:
        require(sizes.setdefault(b[0], len(b)) == len(b), "ambiguous lead byte")
    observed = Counter()

    def record(code):
        parts = []
        pos = 10
        while pos < len(code):
            piece = code[pos:pos + sizes.get(code[pos], 0)]
            if piece not in cases:
                return 0
            parts.append(piece)
            pos += len(piece)
        observed.update(parts)
        return 1

    total = record(body)
    require(total == 1, "original missing")
    for pos in range(10, len(body)):
        for x in range(256):
            if x != body[pos]:
                total += record(body[:pos] + bytes([x]) + body[pos + 1:])
    require(observed == cases, "instruction multiplicities")
    return total


def main(path):
    decoder = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_16)
    body = (Path(__file__).resolve().parents[1] / "pbos.bin").read_bytes()[:183]
    require(len(body) == 183, "truncated input")
    header = body[:10]
    start = [(m, args) for _, _, m, args in decoder.disasm_lite(header, 0x7c00)]
    require(start == [("xor", "ax, ax"), ("mov", "ds, ax"), ("mov", "ss, ax"),
                      ("mov", "sp, 0x7c00"), ("sti", "")], "entry")
    cases, counts = {}, None
    for line in path.read_text(encoding="ascii").splitlines():
        if line.startswith("catalog "):
            require(counts is None, "repeated header")
            counts = list(map(int, line.split()[1:]))
        if line.startswith("form "):
            _, hex_bytes, meaning, n = line.split()
            raw = bytes.fromhex(hex_bytes)
            require(raw not in cases and int(n) > 0, "duplicate or zero count")
            compare(decoder, raw, meaning)
            cases[raw] = int(n)
    require(counts is not None and len(counts) == 2 and counts[1] == len(cases), "catalog size")
    require(counts[0] == 1 + 183 * 255 - 2550 - 26299, "image count")
    require(sum(len(b) * count for b, count in cases.items()) == 173 * counts[0],
            "byte accounting")
    require(recount(body, cases) == counts[0], "vocabulary replay")
    for raw, wrong in ((b"\x88\x17", "Load"), (b"\x75\xf9", "Branch(249)"),
                       (b"\x50\x58", "PushAx")):
        try:
            compare(decoder, raw, wrong)
        except ValueError:
            continue
        raise ValueError("missed incorrect effect or boundary")
    print("Capstone", cs.__version__, counts[0], "images including the original,",
          len(cases), "distinct suffix forms,", sum(cases.values()), "instances,",
          "three false descriptions rejected")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: python disassemble.py CATALOG")
    main(Path(sys.argv[1]))
