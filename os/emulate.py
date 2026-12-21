"""Instruction emulation with explicit firmware stubs. No BIOS in this test."""
import random
from unicorn import Uc, UC_ARCH_X86, UC_MODE_16, UC_HOOK_INTR, UC_HOOK_MEM_WRITE, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_AX, UC_X86_REG_BX, UC_X86_REG_CX, UC_X86_REG_CS,
    UC_X86_REG_DI, UC_X86_REG_DS, UC_X86_REG_DX, UC_X86_REG_SI, UC_X86_REG_SP,
    UC_X86_REG_SS, UC_X86_REG_EFLAGS)

from oracle import Oracle as Model
from receipt import require, sector

BASE, PAGE = 0x7c00, 0x7e00


def exercise(image, keys, cs=0, observe=None):
    cpu = Uc(UC_ARCH_X86, UC_MODE_16)
    cpu.mem_map(0, 0x100000)
    cpu.mem_write(0, b"\xa5" * 65536)
    cpu.mem_write(BASE, image)
    cpu.reg_write(UC_X86_REG_CS, cs)
    cpu.reg_write(UC_X86_REG_DS, 0x123)
    cpu.reg_write(UC_X86_REG_DX, 0xdead)
    cpu.reg_write(UC_X86_REG_EFLAGS, 0x403)
    model = Model()
    actual = []
    taken = 0
    waits = 0
    stores = 0
    bottom = BASE

    def memory(_, access, address, size, value, user):
        nonlocal stores, bottom
        if PAGE <= address < PAGE + 256 and size == 1:
            stores += 1
        elif BASE - 10 <= address <= BASE - 2 and size == 2 and not address % 2:
            bottom = min(bottom, address)
        else:
            raise ValueError(f"unexpected write at {address:x}")

    def service(machine, number, user):
        nonlocal taken, waits
        reg, write = machine.reg_read, machine.reg_write
        ax = reg(UC_X86_REG_AX)
        require(reg(UC_X86_REG_DS) == reg(UC_X86_REG_SS) == 0, "segments")
        if number == 0x10:
            require(ax >> 8 == 14 and reg(UC_X86_REG_BX) == 7, "video function")
            c = ax & 255
            require(32 <= c <= 126 or c in (10, 13), "non-printable")
            actual.append(chr(c))
            write(UC_X86_REG_AX, 0xfefe)
        else:
            require(number == 0x16 and ax >> 8 == 0, "keyboard function")
            require(reg(UC_X86_REG_SP) == BASE, "unbalanced stack")
            waits += 1
            require(reg(UC_X86_REG_DX) == 256*model.i + model.v, "index or value")
            require(cpu.mem_read(PAGE, 256) == model.page, "page")
            require("".join(actual) == model.text, "output")
            actual.clear()
            model.text = ""
            if taken == len(keys):
                machine.emu_stop()
                return
            key = keys[taken]
            taken += 1
            write(UC_X86_REG_AX, (taken % 256)*256 + key)
            model.key(key)
        # Do not rely on these registers retaining their values across calls.
        for r in (UC_X86_REG_BX, UC_X86_REG_CX, UC_X86_REG_DI, UC_X86_REG_SI):
            write(r, 0xdead)

    if observe is not None:
        cpu.hook_add(UC_HOOK_CODE, observe)
    cpu.hook_add(UC_HOOK_MEM_WRITE, memory)
    cpu.hook_add(UC_HOOK_INTR, service)
    cpu.emu_start(BASE, 0x10000, timeout=10_000_000,
                  count=2000 + 80*len(keys) + 1600*keys.count(b"="))
    require(waits == len(keys)+1, "did not reach all wait points")
    require(stores == 256 + keys.count(b"."), "write count")
    require(cpu.mem_read(BASE, 512) == image, "code changed")
    require(cpu.mem_read(0, BASE - 10) == b"\xa5" * (BASE - 10), "low memory")
    require(cpu.mem_read(PAGE + 256, 256) == b"\xa5" * 256, "high guard")
    return BASE - bottom


if __name__ == "__main__":
    binary = sector()
    for c in range(256):
        exercise(binary, b"FF:55" + bytes([c]))
    print("256 key codes from fixed state")
    rng = random.Random(5601)
    streams = [
        b"=", b"41.42.00://=", b"FF:AA.BB.FF://=", b"12ab.00:/",
        b"FF" + b"."*256 + b"=",
        b"".join(f"{i:02X}.".encode() for i in range(256)) + b"/"*256 + b"=",
        rng.randbytes(4096),
        bytes(rng.choices(b"0123456789ABCDEF./:==\rxy", k=4096))
    ]
    for cs in (0, 0x7c0):
        peak = max(exercise(binary, keys, cs) for keys in streams)
        print("CS", hex(cs), "keys", sum(map(len, streams)), "stack bytes outside firmware", peak)
    for offset, before, after, keys, reason in [
        (0x47, 0x7e, 0x7c, b"FF:AA.", "unexpected write at 7cff"),
        (0x55, 0x7e, 0x7f, b"00:/", "output"),
        (0x75, 15, 14, b"F", "index or value"),
    ]:
        require(binary[offset] == before, "stale mutation")
        changed = binary[:offset] + bytes([after]) + binary[offset+1:]
        try:
            exercise(changed, keys)
        except ValueError as error:
            require(str(error) == reason, str(error))
            print(f"model caught control at {offset:02x}", reason)
        else:
            raise AssertionError("missed control")
