"""Controlled QEMU comparison on the same reviewed sector. No firmware downloads."""
from pathlib import Path
import argparse
import hashlib
import os
import struct
import time

from machine import Machine
from model import Model
from receipt import require


# Exact inputs used in this experiment. Source package references in Firmware.md.
SEA = "bios-256k.bin"
BOCHS = "BIOS-bochs-latest"
VGA = "vgabios.bin"
SEAVGA = "vgabios-stdvga.bin"
HASH = {
    SEA: "fc6d2ea888862e6b26d53fb877ab712324726eb8f44eb6baf076c64a31f1c3fb",
    BOCHS: "a40f2454f2a09374425482b09bf01c8e87aeedc48ee443c67e9f89d882201f27",
    SEAVGA: "88277c3ebff60fe83696d99d44b7eee4426112ee1763c87347c30a5b75781932",
    VGA: "76af53f14955df3edd6365daa64393e91fafe55241c2c00384ff05b740431da1",
    "kvmvapic.bin": "8bbe341af0ab06c3008d65b29fb961f21f63a1419297dd4db80632261046cd98",
    "linuxboot_dma.bin": "08e33c5b398f5115bcce1312a7144f6b52cd140a4300de9b9a115d243f195983",
    "linuxboot.bin": "1ecfb26c19da9dc00cdec0d0d738db69aeea4f1231c0c0ffc483ff69b3cda6ce",
}
FLOPPY = 1440 * 1024


def pinned(path, name):
    with (path/name).open("rb") as f:
        data = f.read(262145)
    require(hashlib.sha256(data).hexdigest() == HASH[name], "changed input " + name)
    return data


def stage(aux, bios, video, size, apic=False, preload=True):
    """Only these firmware pairs, two floppy geometries and our known sector."""
    require(bios in (SEA, BOCHS) and video in (VGA, SEAVGA), "pair")
    require(size in (512, FLOPPY), "floppy size")
    folder = os.environ.get("QEMU_ROM")
    require(folder, "QEMU_ROM is required")
    root = Path(folder)
    system = pinned(aux if bios == BOCHS else root, bios)
    option = pinned(aux if video == VGA else root, video)
    support = {name: pinned(root, name) for name in ("linuxboot.bin", "linuxboot_dma.bin", "kvmvapic.bin")}
    with Machine().staging() as m:
        for name, data in support.items():
            (m.base / name).write_bytes(data)
        (m.base / "main.rom").write_bytes(system)
        (m.base / SEAVGA).write_bytes(option)
        (m.base / "vgabios.bin").write_bytes(option)
        (m.base / "pbos.bin").write_bytes(m.image.ljust(size, b"\0"))
        a = m.args
        a[a.index("-L")+1] = str(m.base)
        a[a.index("VGA")] = "isa-vga"
        a.extend(["-bios", "main.rom"])
        if preload:
            a.extend(["-device", "loader,file=vgabios.bin,addr=0xc0000,force-raw=on"])
        if not apic:
            a[a.index("qemu64")] = "qemu64,-apic"
        return m


def vectors(data):
    return tuple(struct.unpack_from("<HH", data, v*4) for v in (0x10, 0x16))


def screen(m, data):
    return m.text(data).replace("\0", " ").rstrip()


def probe(aux, bios, video, size, apic=False, preload=True):
    print(bios, video, size, "APIC" if apic else "no-APIC", "load" if preload else "auto", flush=True)
    with stage(aux, bios, video, size, apic, preload) as m:
        deadline = time.monotonic() + 11
        while True:
            time.sleep(.14)
            start = m.dump()
            display = screen(m, start)
            same = start[0x7c00:0x7e00] == m.image
            if same and display.endswith(">"):
                break
            if not same and "Boot failed: could not read the boot disk" in display:
                print("disk-read-failure", start[0x7c00:0x7c04].hex())
                return "disk-read-failure"
            if time.monotonic() >= deadline:
                print("timeout", same, start[0xc0000:0xc0005].hex(), repr(" ".join(display.split())[-175:]))
                if same:
                    # An absent screen does not establish a failed sector load.
                    model = Model()
                    if start[0x7e00:0x7f00] != model.page:
                        print("initial page differs")
                        return "sector-only"
                    for group in ("FF:AA.", "BB.", "FF:CC."):
                        for key in group:
                            model.key(ord(key))
                            m.key(key)
                        time.sleep(.20)
                        sample = m.dump()
                        if (sample[0x7c00:0x7e00] != m.image or
                                sample[0x7e00:0x7f00] != model.page):
                            print("page divergence", group)
                            return "sector-only"
                    print("three page observations agree despite missing prompt")
                    return "page-only"
                return "timeout"
        offset = display.rindex(">")
        ivt = vectors(start)
        print("ready", m.version["qemu"], offset, "10h,16h", ivt, "C000",
              start[0xc0000:0xc0005].hex(), flush=True)
        require(start[0x7e00:0x7f00] == bytes(256), "initial page")
        model = Model()
        for command in ("=", "FF:AA.BB.FF://=", "00:41.42.=", "00:42.41.=", "00://", "12ab.01:/"):
            for c in command:
                m.key(c)
                model.key(ord(c))
            until = time.monotonic()+2
            while True:
                time.sleep(.085)
                data = m.dump()
                tail = screen(m, data)[offset:]
                if tail == model.text.rstrip():
                    break
                require(time.monotonic() < until, ("screen", tail, model.text))
            require(data[0x7e00:0x7f00] == model.page, ("page", command))
            require(data[0x7c00:0x7e00] == m.image, "sector change")
            require(vectors(data) == ivt, "vector change")
        print("final", repr(tail), hashlib.sha256(model.page).hexdigest())
        return "reached"


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("roms", type=Path, help="directory containing the pinned Bochs and LGPL VGA ROMs")
    args.add_argument("--controls", action="store_true", help="vary APIC and video loading separately")
    opts = args.parse_args()
    folder = opts.roms
    table = []
    if opts.controls:
        for bios in (BOCHS, SEA):
            for apic, preload in [(True, True), (False, False)]:
                table.append(probe(folder, bios, VGA, FLOPPY, apic, preload))
        print("controls", table)
        require(table == ["timeout", "page-only", "reached", "reached"], "different control observations")
        raise SystemExit(0)
    for system in (SEA, BOCHS):
        for option in (VGA, SEAVGA):
            for length in (512, FLOPPY):
                table.append(probe(folder, system, option, length))
    print("outcomes", table)
    wanted = ["reached"]*4 + ["disk-read-failure", "reached"]*2
    require(table == wanted, "different compatibility observations")
