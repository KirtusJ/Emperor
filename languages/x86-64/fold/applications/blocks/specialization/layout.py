"""Read named symbols in this trusted, unstripped local Windows GNU build."""
from pathlib import Path
import sys

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parent))
from linked import compare, symbols, need


def compact(build):
    blob = Path(build).read_bytes()
    entries = list(symbols(blob))
    for symbol, file in ((b"compact_win", "windows.bin"), (b"compact_sysv", "sysv.bin")):
        values = [e for e in entries if e[0] == symbol]
        need(len(values) == 1, "name")
        _, at, room, flags = values[0]
        raw = (here / file).read_bytes()
        need(flags & 0xA0000000 == 0x20000000 and 0 < len(raw) <= room, "section")
        need(blob[at:at + len(raw)] == raw, "linked body")
        print(Path(build).name, symbol.decode(), len(raw), "identical")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: layout.py LOCAL-BUILD.exe")
    compare(sys.argv[1])
    compact(sys.argv[1])
