"""Reproduce a frozen assembler comparison, taking only local sources as data."""
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
import io
import os
import subprocess
import sys

import capstone as cs
from elftools.elf.elffile import ELFFile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from receipt import END, sector, require

SOURCE = "9af1a9a62574add31b07214e1fdd4ffb7b6f9861798c3cac23a1baac2f35bbbb"
HAND = "87ccabd7d74acabc5bcfa49127e13e9080e50697853a453ee6df1a6afdba20f8"
POSITION, ADDED = 100, 16
LIVE = END + ADDED
# These offsets are from the baseline, not from the proposed bytes.
RETARGET = 80
SIGNATURE = b"\x55\xaa"


def fixed(name, wanted):
    data = (HERE/name).read_bytes()
    require(sha256(data).hexdigest() == wanted, "changed source " + name)
    return data


def decode(raw):
    decoder = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_16)
    decoder.detail = True
    seq = list(decoder.disasm(raw, 0))
    require(sum(i.size for i in seq) == len(raw), "incomplete linear decode")
    require(not any(any(i.prefix) for i in seq), "instruction prefix")
    return {i.address: i for i in seq}


def edge(i):
    if not (i.group(cs.CS_GRP_JUMP) or i.group(cs.CS_GRP_CALL)):
        return None
    require((i.size, i.bytes[0]) in {(3, 0xe8), (2, 0xeb), (2, 0x72), (2, 0x74),
                                   (2, 0x75), (2, 0x76), (2, 0x77)}, "wrong relative form")
    direct = i.address+i.size+int.from_bytes(i.bytes[1:], "little", signed=True)
    require(direct == i.operands[0].imm, "wrapped or misread target")
    return direct


def moved(a):
    return a + ADDED if a >= POSITION else a


def inspect(raw, symbols, src):
    base = sector()
    require(len(raw) == 512 and raw[:10] == base[:10], "size or entry")
    require(raw[LIVE:] == bytes(510-LIVE) + SIGNATURE, "envelope")
    old = decode(base[:END])
    code = decode(raw[:LIVE])
    require(set(code) == {moved(a) for a in old} | {100, 102, 104, 106, 109, 111, 114},
            "unexpected layout")
    for pc, op in old.items():
        cur = code[moved(pc)]
        dst = edge(op)
        if dst is None:
            require(op.bytes == cur.bytes, ("changed inherited instruction", pc))
        else:
            require(dst in old and op.bytes[0] == cur.bytes[0] and op.size == cur.size, "shape change")
            expect = POSITION if pc == RETARGET else moved(dst)
            require(edge(cur) == expect, ("wrong resolution", pc))
    # Exact new data instructions. The other four are relative transfers.
    for pc, form in ((100, "3c3f"), (104, "88f0"), (109, "88d0")):
        require(code[pc].bytes.hex() == form, ("bad insertion", pc))
    for pc, first, target in [(102, 0x75, 116), (106, 0xe8, moved(157)),
                              (111, 0xe8, moved(157)), (114, 0xeb, 93)]:
        require(code[pc].bytes[0] == first and edge(code[pc]) == target, ("bad edge", pc))
    # Cross-check resolved labels and instruction count against this fixed listing.
    instructions, labels = [], {}
    for line in src.decode("ascii").splitlines():
        line = line.split("#", 1)[0].strip()
        if not line or line.startswith("."):
            continue
        if line.endswith(":"):
            labels[line[:-1]] = len(instructions)
        else:
            instructions.append(line.split())
    require(len(instructions) == len(code), "assembler inserted or omitted instructions")
    positions = [*code, LIVE]
    require(all(symbols.get(label) == positions[idx] for label, idx in labels.items()), "symbol offsets")
    for words, ins in zip(instructions, code.values(), strict=True):
        op = {"callw": "call", "retw": "ret"}.get(words[0], words[0])
        if op == "jnz" and ins.bytes[0] == 0x75:
            op = "jne"  # the same short form, ZF clear
        require(op == ins.mnemonic, (ins.address, op, ins.mnemonic))
        target = edge(ins)
        if target is not None:
            require(target in code and symbols.get(words[1]) == target, ("label mismatch", ins.address))
    return len(code)


def extract(obj):
    stream = io.BytesIO(obj)
    elf = ELFFile(stream)
    require(elf.elfclass == 32 and elf.little_endian and elf["e_machine"] == "EM_386"
            and elf["e_type"] == "ET_REL", "unexpected ELF")
    text = [i for i, sec in enumerate(elf.iter_sections()) if sec.name == ".text"]
    require(len(text) == 1, "text count")
    section = elf.get_section(text[0])
    require(section["sh_type"] == "SHT_PROGBITS" and section["sh_flags"] == 6
            and section["sh_size"] == 512, "section contract")
    for i, sec in enumerate(elf.iter_sections()):
        if sec["sh_size"] == 0:
            continue
        require(i == text[0] or not (sec["sh_flags"] & 2), "additional allocated content")
        require(sec["sh_type"] not in ("SHT_REL", "SHT_RELA", "SHT_RELR"), "unresolved relocations")
    symtab = elf.get_section_by_name(".symtab")
    require(symtab is not None, "missing symbols")
    symbols = {}
    for sym in symtab.iter_symbols():
        if sym.name and sym["st_shndx"] == text[0]:
            require(sym.name not in symbols, "duplicate symbol")
            symbols[sym.name] = sym["st_value"]
    require(symbols.get("_start") == 0 and symbols.get("code_end") == LIVE, "code boundary")
    return section.data(), symbols


def assemble():
    src = fixed("query.s", SOURCE)
    clang = os.environ.get("CLANG", "clang")
    copy = os.environ.get("OBJCOPY", "rust-objcopy")

    with TemporaryDirectory() as tmp:
        p = Path(tmp)

        def run(*args):
            return subprocess.run(args, cwd=tmp, check=True, capture_output=True, timeout=25)

        for tool in clang, copy:
            print(run(tool, "--version").stdout.decode().splitlines()[:3])
        (p/"query.s").write_bytes(src)
        result = run(clang, "--target=i386-unknown-linux-gnu", "-fintegrated-as",
                     "-x", "assembler", "-c", "query.s", "-o", "query.o")
        require(not result.stderr, result.stderr[:512])
        data, symbols = extract((p/"query.o").read_bytes())
        sites = inspect(data, symbols, src)
        result = run(copy, "-O", "binary", "--only-section=.text", "query.o", "query.bin")
        require(not result.stderr and (p/"query.bin").read_bytes() == data, "flat extraction")
    print("ELF and independent flat extraction", sites, "instructions", LIVE, "live bytes")
    return data


def hand():
    pairs = fixed("hand.hex", HAND).decode("ascii").split()
    require(all(len(p) == 2 for p in pairs), "hex pair")
    return bytes.fromhex("".join(pairs)) + bytes(311) + SIGNATURE


if __name__ == "__main__":
    asm = assemble()
    specimen = hand()
    count = sum(a != b for a, b in zip(asm, specimen)) + abs(len(asm)-len(specimen))
    print("lengths", len(asm), len(specimen), "different positions", count)
    require(count == 0, "encoding disagreement")
    print("agreement on shared listing", sha256(asm).hexdigest())
