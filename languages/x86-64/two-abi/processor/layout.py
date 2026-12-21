"""Confirm named linked instructions in the trusted, unstripped local GNU build."""
import csv
from pathlib import Path
from struct import unpack_from
import sys

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parents[1] / "fold" / "applications" / "blocks"))
from linked import symbols, need

NEW = {
    "X01":"31c081ff0b0000000f92c0c3",
    "X02":"31c081f90b0000000f92c0c3",
    "X03":"81ff0b00000019c0f7d8c3",
    "X04":"81f90b00000019c0f7d8c3",
    "X05":"31c083ff800f92c0c3",
    "X06":"31c081ff800000000f92c0c3",
    "X07":"31c083f9ff0f96c0c3",
    "X08":"31db31c083f90a0f96c0c3",
    "X09":"c64424084331c083f90a0f96c0c3",
    "X10":"c644240843c6442408a531c083f90a0f96c0c3",
}


def check(path):
    with (here.parent / "controls.tsv").open(encoding="ascii") as src:
        controls = {x["id"]: x["bytes"] for x in csv.DictReader(src, delimiter="\t")}
    del controls["W17"]
    controls.update(NEW)
    blob = Path(path).read_bytes()
    entries = list(symbols(blob))

    def loc(name, size):
        found = [entry for entry in entries if entry[0] == name.encode("ascii")]
        need(len(found) == 1, name)
        _, off, avail, flags = found[0]
        need(flags & 0xA0000000 == 0x20000000 and avail >= size, "code range")
        return off

    need(len(controls) == 27, "control count")
    need({s[0] for s in entries if s[0].startswith(b"arithmetic_")} ==
         {("arithmetic_" + x).encode("ascii") for x in controls}, "leaf set")
    after = bytes.fromhex("48 89 44 24 28 48 8d 05 00 00 00 00")
    for k, hexdata in controls.items():
        data = bytes.fromhex(hexdata)
        leaf = loc("arithmetic_" + k, len(data))
        call = loc("direct_call_" + k, 5)
        resume = loc("continuation_" + k, len(after))
        caller = loc("observation_" + k, 1)
        # All four symbols must be in .text, so these relative offsets agree
        # in file and mapped layout. This check only targets this test build.
        pe = unpack_from("<I", blob, 60)[0]
        count, = unpack_from("<H", blob, pe + 6)
        opt, = unpack_from("<H", blob, pe + 20)
        sections = [unpack_from("<8s8xII", blob, pe + 24 + opt + 40 * i) for i in range(count)]
        need(sum(n.rstrip(b"\0") == b".text" and off <= caller < call < resume < leaf
                 and leaf + len(data) <= off + size for n, size, off in sections) == 1, k)
        need(blob[call] == 0xe8 and call + 5 == resume, k + " call")
        need(resume + unpack_from("<i", blob, call + 1)[0] == leaf, k + " target")
        need(blob[resume:resume + len(after)] == after, k + " continuation")
        need(blob[leaf:leaf + len(data)] == data, k + " leaf")
    print(len(controls), "linked leaf bodies, direct calls and continuations agree")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: layout.py LOCAL-TEST.exe")
    check(sys.argv[1])
