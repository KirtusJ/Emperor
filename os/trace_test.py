"""Optional instrumented reproduction. Build your own trusted trace library first."""
import collections
from pathlib import Path
import shutil
import sys
import time

from machine import Machine
from receipt import require


def analyze(lines):
    events = [(int(pc, 16), int(addr, 16), 1 << int(shift))
              for pc, addr, shift in map(str.split, lines)]
    require(0 < len(events) < 200_000, "empty or clipped trace")
    require(events[0] == (0x7c0d, 0x7e00, 1), "first store")
    stores = []
    upper = collections.defaultdict(list)
    for pc, address, size in events:
        end = address + size
        if 0x7c00 <= pc < 0x7cb7:
            if 0x7e00 <= address and end <= 0x7f00:
                stores.append((pc, address, size))
            else:
                require(0x7bf6 <= address and end <= 0x7c00 and size == 2, "monitor store")
        else:
            require(0xc0000 <= pc < 0x100000, f"unclassified instruction {pc:x}")
            if address >= 0xc0000:
                require(end <= 0x100000, "firmware range")
                upper[address & ~255].append(pc)
            else:
                require((0x400 <= address and end <= 0x500) or
                        (0x7000 <= address and end <= 0x7c00) or
                        (0xb8000 <= address and end <= 0xb8000+4000), "firmware store")
    require(stores == [(0x7c0d, 0x7e00 + i, 1) for i in range(256)] +
                      [(0x7c48, 0x7e00 + i, 1) for i in (0, 1, 255, 0)], "page history")
    print(len(events), "stores reported,", len(stores), "in the monitor workspace")
    for page, pcs in sorted(upper.items()):
        print(f"{page:x}  {len(pcs)} firmware stores  PC range {min(pcs):x}..{max(pcs):x}")


def run(plugin):
    vm = Machine()
    suffix = ".dll" if sys.platform == "win32" else ".so"
    name = "trace" + suffix
    shutil.copyfile(plugin, vm.base / name)
    vm.args.extend(["-plugin", "file=./" + name, "-d", "plugin", "-D", "writes.txt"])
    with vm:
        vm.ready()
        for c in "00:41.42.00://=FF:AA.BB.FF://=":
            vm.key(c)
        time.sleep(.25)
        data = vm.dump()
        print(vm.text(data).rstrip()[-56:])
        require(data[0x7e00:0x7f00] == bytes([0xbb, 0x42])+bytes(253)+bytes([0xaa]),
                "page contents")
        require(vm.text(data).rstrip().endswith("=01A7"), "display")
        vm.qmp("quit")
        vm.p.wait(timeout=6)
        analyze((vm.base / "writes.txt").read_text().splitlines())


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: python trace_test.py PATH_TO_LOCALLY_BUILT_PLUGIN")
    run(Path(sys.argv[1]))
