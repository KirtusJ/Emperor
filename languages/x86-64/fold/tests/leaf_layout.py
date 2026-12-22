"""Inspect unstripped local x86-64 builds as data. Never launch the files."""

from pathlib import Path
from runpy import run_path
from struct import calcsize, iter_unpack
import sys


ROOT = Path(__file__).resolve().parents[1]
PE = run_path(str(ROOT / "applications" / "blocks" / "linked.py"))
need = PE["need"]


def records(blob, start, count, fmt):
    end = start + count * calcsize(fmt)
    need(0 <= start <= end <= len(blob), "ELF record bounds")
    return iter_unpack(fmt, memoryview(blob)[start:end])


def elf_locations(blob, wanted):
    """Final ELF64 little-endian images with ordinary section indices."""
    (head,) = records(blob, 0, 1, "<16sHHIQQQIHHHHHH")
    ident, kind, machine, _, _, ph, sh, _, eh, psz, pn, ssz, sn, _ = head
    need(ident[:7] == b"\x7fELF\x02\x01\x01" and kind in (2, 3) and machine == 62,
         "expected x86-64 ELF executable or PIE")
    need((eh, psz, ssz) == (64, 56, 64) and pn and sn, "ELF header sizes")
    segments = list(records(blob, ph, pn, "<IIQQQQQQ"))
    sections = list(records(blob, sh, sn, "<IIQQQQIIQQ"))
    for _, kind, _, _, at, size, link, _, _, step in sections:
        if kind not in (2, 11):  # SHT_SYMTAB or SHT_DYNSYM
            continue
        need(step == 24 and size % step == 0 and 0 < link < sn, "symbol table")
        names = sections[link]
        base, length = names[4:6]
        need(names[1] == 3 and base + length <= len(blob), "ELF string table")
        for name, info, other, sec, value, width in records(blob, at, size // step, "<IBBHQQ"):
            need(name < length, "ELF string offset")
            end = blob.find(b"\0", base + name, base + length)
            need(end >= 0, "unterminated ELF name")
            symbol = blob[base + name:end]
            if symbol not in wanted:
                continue
            # A final linker may localize a hidden definition.
            need(kind == 2 and (info >> 4 == 0 or other & 3 == 2), f"visible {symbol!r}")
            need(0 < sec < sn, "ELF section index")
            _, section_type, flags, va, offset, span = sections[sec][:6]
            need(section_type == 1 and flags & 7 == 6, "expected allocated executable text")
            need(offset + span <= len(blob) and va <= value <= va + span, "text bounds")
            pos = offset + value - va
            need(any(t == 1 and f & 7 == 5 and off <= pos and
                     pos + width <= off + file_size <= len(blob) and
                     value == addr + pos - off and value + width <= addr + mem_size
                     for t, f, off, addr, _, file_size, mem_size, _ in segments),
                 "expected readable executable segment")
            yield symbol, sec, pos, va + span - value, (info & 15, width)


def pe_locations(blob, wanted):
    for symbol, sec, at, available, flags in PE["locations"](blob):
        if symbol in wanted:
            need(flags & 0xE0000000 == 0x60000000, "expected readable executable text")
            yield symbol, sec, at, available, None


def check(blob, expected):
    """Compare the entry, readable alias and end label in one text section."""
    triples = {}
    for entry in expected:
        alias = entry.upper() + b"_TEXT"
        triples[entry] = (entry, alias, alias + b"_END")
    wanted = {label for trio in triples.values() for label in trio}
    scan = pe_locations if blob.startswith(b"MZ") else elf_locations
    found = {}
    for name, sec, pos, room, metadata in scan(blob, wanted):
        need(name not in found, f"duplicate {name!r}")
        found[name] = (sec, pos, room, metadata)
    need(found.keys() == wanted, f"missing {wanted - found.keys()!r}")
    for entry, names in triples.items():
        code, view, end = (found[k] for k in names)
        body = expected[entry]
        need(code[:3] == view[:3] and end[0] == code[0], f"alias {entry!r}")
        need(0 < len(body) <= code[2] and code[1] + len(body) == end[1], f"extent {entry!r}")
        if code[3] is not None:
            need(code[3] == (2, len(body)) and view[3] == (1, len(body)), f"type/size {entry!r}")
        need(blob[code[1]:end[1]] == body, f"linked bytes {entry!r}")


def packed_image(layout, abi):
    # Read-only counterpart to src/packed.rs::check_fenced. LFENCE precedes
    # the input load, extending both the exit and return-to-loop branches.
    raw = bytearray((ROOT / "packed" / f"{layout}-{abi}.bin").read_bytes())
    base = 11 if abi == "sysv" else 10
    need(raw[base+4] == 0x74 and raw[-16] == 0x75, "packed branch layout")
    raw[base+5] += 3
    raw[-15] -= 3
    raw[base+9:base+9] = b"\x0f\xae\xe8"
    return bytes(raw)


def images(windows):
    def pair(folder, prefix, suffix=""):
        path = ROOT / "applications" / folder
        return {(prefix + label + suffix).encode(): (path / (abi + ".bin")).read_bytes()
                for abi, label in (("windows", "win"), ("sysv", "sysv"))}

    host = "windows" if windows else "sysv"
    yield {b"ef01_fixed_pair": (ROOT / "examples" / f"pair-{host}.bin").read_bytes()}
    blocks = pair("blocks", "blocks_")
    blocks.update(pair("blocks/specialization", "compact_"))
    yield blocks
    yield pair("utf8", "scalar32_")
    yield pair("mbox", "archive_", "64")
    yield {f"emperor_{m}_{a}".encode(): packed_image(m, a)
           for m in ("p32", "p64") for a in ("sysv", "windows")}


def main(paths):
    if paths == ["--self-test"]:
        cases = run_path(str(Path(__file__).with_name("leaf_layout_cases.py")))
        cases["test"](check)
        return
    if len(paths) != 5:
        raise SystemExit("usage: leaf_layout.py LINES STREAM COUNT MAIL PACKED_READER")
    windows = Path(paths[0]).read_bytes().startswith(b"MZ")
    for path, expected in zip(map(Path, paths), images(windows)):
        blob = path.read_bytes()
        need(blob.startswith(b"MZ") == windows, "mixed object formats")
        check(blob, expected)
        print(path.name, len(expected), "exact linked entries and aliases")


if __name__ == "__main__":
    main(sys.argv[1:])
