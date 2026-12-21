"""Read only the small, locally built ELF64 and ordinary COFF fixtures.

No inference from RET or padding. This is measurement code for trusted tool
outputs, not a general object reader. Archives and bigobj are out of scope.
"""
from collections import Counter
from io import BytesIO
from pathlib import Path
from struct import unpack_from
import sys

from elftools.elf.elffile import ELFFile
from elftools.elf.relocation import RelocationSection
from elftools.elf.sections import SymbolTableSection

sys.path.insert(0, str(Path(__file__).resolve().parent))
from design import cells, confirm


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def section_name(name):
    return (name == ".pdata" or name.startswith(".pdata$") or name == ".xdata"
            or name.startswith(".xdata$") or name in {".eh_frame", ".debug_frame"})


def notes(sections):
    return ",".join(f"{name}:{size}" for name, size in sections if section_name(name)) or "-"


def one(functions):
    require(functions, "no-symbol")
    require(len(functions) == 1, "ambiguous-symbol")
    return functions[0]


def elf(data):
    f = ELFFile(BytesIO(data))
    require(f.elfclass == 64 and f.little_endian and f["e_machine"] == "EM_X86_64"
            and f["e_type"] == "ET_REL", "elf-target")
    sections = list(f.iter_sections())
    found = []
    for tab in sections:
        if not isinstance(tab, SymbolTableSection):
            continue
        for sym in tab.iter_symbols():
            if sym["st_shndx"] == "SHN_UNDEF":
                continue
            if sym.name == "f":
                found.append(sym)
    sym = one(found)
    require(sym["st_info"]["type"] == "STT_FUNC", "not-function")
    idx = sym["st_shndx"]
    require(isinstance(idx, int) and 0 < idx < len(sections), "bad-section")
    s = sections[idx]
    require(s["sh_type"] == "SHT_PROGBITS" and s["sh_flags"] & 4, "not-code")
    require(sym["st_value"] == 0, "offset")
    size = sym["st_size"]
    raw = s.data()
    require(0 < size <= len(raw), "bad-extent")
    relocation_count = sum(r.num_relocations() for r in sections
                           if isinstance(r, RelocationSection) and r["sh_info"] == idx)
    unwind = notes((sec.name, sec["sh_size"]) for sec in sections)
    return s.name, len(raw), raw[:size], relocation_count, unwind


def coff(data):
    machine, count, _, symbols, n, opt, _ = unpack_from("<HHIIIHH", data)
    require(machine == 0x8664 and opt == 0 and count > 0, "coff-target")
    string_table = symbols + 18 * n
    require(20 + count * 40 <= symbols and string_table + 4 <= len(data), "coff-size")
    size = unpack_from("<I", data, string_table)[0]
    require(4 <= size <= len(data) - string_table, "strings")

    def long_name(offset):
        require(4 <= offset < size, "string-offset")
        start = string_table + offset
        stop = data.index(0, start, string_table + size)
        return data[start:stop]

    sections = []
    for i in range(count):
        hdr = 20 + 40 * i
        name, length, at, relocs, flags = unpack_from("<8s8xII8xH2xI", data, hdr)
        name = name.split(b"\0", 1)[0]
        if name.startswith(b"/"):
            name = long_name(int(name[1:]))
        sections.append((name.decode("ascii"), length, at, relocs, flags))

    found = []
    i = 0
    while i < n:
        pos = symbols + 18 * i
        name, value, sec, typ, storage, aux = unpack_from("<8sIhHBB", data, pos)
        i += 1 + aux
        require(i <= n, "auxiliary")
        if sec <= 0:
            continue
        if name[:4] == bytes(4):
            name = long_name(int.from_bytes(name[4:], "little"))
        if name.rstrip(b"\0") == b"f":
            found.append((sec, value, typ, storage))
    sec, value, typ, storage = one(found)
    require(storage == 2 and typ == 0x20, "not-function")
    require(value == 0 and 1 <= sec <= count, "offset")
    name, length, at, relocs, flags = sections[sec - 1]
    require(flags & 0x20000020 == 0x20000020, "not-code")
    require(at >= 20 + 40 * count and length and at + length <= len(data), "bad-extent")
    require(not flags & 0x01000000, "relocation-overflow")
    unwind = notes((s[0], s[1]) for s in sections)
    return name, length, data[at:at + length], relocs, unwind


def observations(root):
    for cell in cells():
        d = root / cell.name
        source = d / ("f.c" if cell.tool == "clang" else "f.rs")
        require(source.read_bytes() == cell.source().encode("ascii"), "source drift")
        rc = (d / "exit.txt").read_text(encoding="ascii").strip()
        obj = d / "f.o"
        status, section, raw, body, relocs, unwind = "measured", "-", "-", "-", "-", "-"
        if rc != "0":
            status = "compiler-" + rc
        elif not obj.is_file():
            status = "no-object"
        else:
            parse = coff if cell.abi == "win64" else elf
            try:
                section, raw, code, relocs, unwind = parse(obj.read_bytes())
            except ValueError as exc:
                status = "unmeasured-" + str(exc)
            else:
                body = code.hex()
                if relocs:
                    status = "relocation"
        yield cell.name, status, section, raw, relocs, unwind, body


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: extents.py OBJECT-DIR NEW.tsv")
    confirm()
    found = list(observations(Path(sys.argv[1])))
    with Path(sys.argv[2]).open("x", encoding="ascii", newline="\n") as out:
        print("cell\tstatus\tsection\traw_size\tcode_relocations\tunwind\tbytes", file=out)
        for row in found:
            print(*row, sep="\t", file=out)
    print(Counter(row[1] for row in found))
