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


def symbols(blob):
    pe = unpack_from("<I", blob, 60)[0]
    tag, machine, sections, _, start, n, opt, _ = unpack_from("<4sHHIIIHH", blob, pe)
    need(tag == b"PE\0\0" and machine == 0x8664, "expected AMD64 PE")
    names = start + 18 * n
    need(start and n and names + 4 <= len(blob), "missing COFF symbols")
    size = unpack_from("<I", blob, names)[0]
    need(4 <= size <= len(blob) - names, "invalid string table")
    i = 0
    while i < n:
        a, b, value, sec, _, storage, extra = unpack_from(
            "<IIIhHBB", blob, start + 18 * i
        )
        i += 1 + extra
        need(i <= n, "auxiliary count")
        if a or storage != 2 or not 1 <= sec <= sections:
            continue
        need(4 <= b < size, "name offset")
        end = blob.index(0, names + b, names + size)
        sym = blob[names + b : end]
        addr = pe + 24 + opt + 40 * (sec - 1)
        virt, _, raw, ptr = unpack_from("<IIII", blob, addr + 8)
        flags = unpack_from("<I", blob, addr + 36)[0]
        yield sym, ptr + value, min(virt, raw) - value, flags


def compare(build):
    blob = Path(build).read_bytes()
    entries = list(symbols(blob))
    for sym, file in ((b"blocks_win", "windows.bin"), (b"blocks_sysv", "sysv.bin")):
        matches = [row for row in entries if row[0] == sym]
        need(len(matches) == 1, f"symbol count {sym!r}")
        _, offset, room, flags = matches[0]
        need(flags & 0xA0000000 == 0x20000000, "expected executable, non-writable")
        want = Path(__file__).with_name(file).read_bytes()
        need(0 < len(want) <= room, "range")
        need(blob[offset : offset + len(want)] == want, "instruction mismatch")
        print(Path(build).name, sym.decode(), offset, len(want), "identical")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: linked.py test.exe")
    compare(sys.argv[1])
