"""Compare named symbols of the local unstripped Windows GNU test build.

For trusted local test artifacts only. This compares file bytes, without
loading a candidate or modeling what a particular loader will do to them.
"""

from pathlib import Path
from struct import unpack_from
import sys


def need(ok, reason):
    if not ok:
        raise ValueError(reason)


def locations(blob):
    """File-backed external symbols with long names in a GNU PE32+ image."""
    need(len(blob) >= 64 and blob[:2] == b"MZ", "DOS header")
    pe = unpack_from("<I", blob, 60)[0]
    need(64 <= pe <= len(blob) - 24, "PE header offset")
    tag, machine, sections, _, start, n, opt, _ = unpack_from("<4sHHIIIHH", blob, pe)
    need(tag == b"PE\0\0" and machine == 0x8664, "expected AMD64 PE")
    first = pe + 24 + opt
    limit = first + 40 * sections
    need(0 < sections <= 96 and opt >= 112 and limit <= len(blob), "section table")
    need(unpack_from("<H", blob, pe + 24)[0] == 0x20B, "expected PE32+")
    image, headers = unpack_from("<II", blob, pe + 24 + 56)
    need(limit <= headers <= start <= len(blob) - 4, "header or symbol bounds")
    need(0 < n <= (len(blob) - 4 - start) // 18, "COFF symbol count")
    names = start + 18 * n
    size = unpack_from("<I", blob, names)[0]
    need(4 <= size <= len(blob) - names, "invalid string table")
    spans = []
    for addr in range(first, limit, 40):
        virt, rva, raw, ptr = unpack_from("<IIII", blob, addr + 8)
        flags = unpack_from("<I", blob, addr + 36)[0]
        need(rva + virt <= image, "section virtual range")
        need(not raw or headers <= ptr <= start - raw, "section file range")
        spans.append((virt, raw, ptr, flags))
    i = 0
    while i < n:
        a, b, value, sec, _, storage, extra = unpack_from(
            "<IIIhHBB", blob, start + 18 * i
        )
        i += 1 + extra
        need(i <= n, "auxiliary count")
        if a or storage != 2 or sec in (-2, -1, 0):
            continue
        need(1 <= sec <= sections, "section number")
        need(4 <= b < size, "name offset")
        end = blob.find(b"\0", names + b, names + size)
        need(end > names + b, "missing or unterminated name")
        sym = blob[names + b : end]
        virt, raw, ptr, flags = spans[sec - 1]
        need(value <= virt, "symbol outside section")
        if raw and value <= raw:  # omit uninitialized storage, keep end labels
            yield sym, sec, ptr + value, min(virt, raw) - value, flags


def symbols(blob):
    for sym, _, offset, room, flags in locations(blob):
        yield sym, offset, room, flags


def compare(build):
    blob = Path(build).read_bytes()
    entries = list(symbols(blob))
    for sym, file in ((b"blocks_win", "windows.bin"), (b"blocks_sysv", "sysv.bin")):
        matches = [row for row in entries if row[0] == sym]
        need(len(matches) == 1, f"symbol count {sym!r}")
        _, offset, room, flags = matches[0]
        need(flags & 0xE0000000 == 0x60000000, "expected readable executable text")
        want = Path(__file__).with_name(file).read_bytes()
        need(0 < len(want) <= room, "range")
        need(blob[offset : offset + len(want)] == want, "instruction mismatch")
        print(Path(build).name, sym.decode(), offset, len(want), "identical")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: linked.py test.exe")
    compare(sys.argv[1])
