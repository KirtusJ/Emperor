"""Compare both fixed test symbols in a trusted local PE/COFF build."""

from pathlib import Path
from runpy import run_path
import sys


read = run_path(str(Path(__file__).resolve().parents[1] / "blocks" / "linked.py"))
need = read["need"]
symbols = read["symbols"]


def compare(build):
    blob = Path(build).read_bytes()
    entries = list(symbols(blob))
    for sym, file in ((b"scalar32_win", "windows.bin"), (b"scalar32_sysv", "sysv.bin")):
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
        raise SystemExit("usage: layout.py test.exe")
    compare(sys.argv[1])
