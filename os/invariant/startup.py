"""Test the fixed first 20 bytes under Unicorn, including wrong initial states.

The CPU emulates the reviewed prefix only. No sector is booted. No guest
code runs on the host. The endpoint is offset 14h, before any service call.
"""
from pathlib import Path
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_16, UC_HOOK_MEM_WRITE, UC_HOOK_MEM_READ
from unicorn.x86_const import (UC_X86_REG_CS, UC_X86_REG_DS, UC_X86_REG_SS, UC_X86_REG_SP,
                              UC_X86_REG_IP, UC_X86_REG_AX, UC_X86_REG_BX, UC_X86_REG_EFLAGS)

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from receipt import sector, require

BASE, PAGE = 0x7c00, 0x7e00
PREFIX = bytes.fromhex("31c08ed88ed0bc007cfbbb007ec60700fec375f9")


def observe(program, cs, fill):
    cpu = Uc(UC_ARCH_X86, UC_MODE_16)
    cpu.mem_map(0, 0x10000)
    cpu.mem_write(BASE, program)
    cpu.mem_write(PAGE, bytes([fill]) * 256)
    for reg, val in [(UC_X86_REG_CS, cs), (UC_X86_REG_DS, 2), (UC_X86_REG_SS, 1),
                     (UC_X86_REG_AX, 0x59ab), (UC_X86_REG_BX, 0x9090),
                     (UC_X86_REG_SP, 0x1200), (UC_X86_REG_EFLAGS, 0x403)]:
        cpu.reg_write(reg, val)
    writes = []
    reads = []

    def store(vm, action, addr, size, value, arg):
        require(PAGE <= addr < PAGE + 256 and size == 1, "unexpected store")
        writes.append((addr - PAGE, value))

    def read(vm, action, addr, size, value, arg):
        reads.append(addr)

    cpu.hook_add(UC_HOOK_MEM_WRITE, store)
    cpu.hook_add(UC_HOOK_MEM_READ, read)
    # 6 instructions to enter the loop, 3 per iteration. Stop even on a cycle.
    cpu.emu_start(BASE, BASE + len(PREFIX), count=6 + 3 * 256, timeout=2_000_000)
    end = 16 * cpu.reg_read(UC_X86_REG_CS) + cpu.reg_read(UC_X86_REG_IP)
    require(cpu.reg_read(UC_X86_REG_SP) == BASE and cpu.reg_read(UC_X86_REG_DS)
            == cpu.reg_read(UC_X86_REG_SS) == 0 and not reads, "entry or read")
    return end - BASE, writes, bytes(cpu.mem_read(PAGE, 256))


def main():
    require(sector()[:20] == PREFIX, "subject")
    full = list(range(256))
    tests = [
        (None, None, full, 0, 0x14),
        (0x11, 0xc0, [0] * 256, 0, 0x14),
        (0x0b, 0x80, full[128:], 0, 0x14),
        (0x0f, 1, full, 1, 0x14),
        (0x12, 0xeb, full, 0, 0x0d),
    ]
    count = 0
    for cs in [0, 0x7c0]:
        for fill in [0, 0xa5]:
            for pos, val, indexes, byte, stop in tests:
                program = bytearray(PREFIX)
                if pos is not None:
                    program[pos] = val
                end, writes, page = observe(bytes(program), cs, fill)
                require(end == stop and writes == [(i, byte) for i in indexes],
                        f"event history {cs:x} {fill:x} {pos} {end:x} {len(writes)}")
                expected = bytes(byte if i in indexes else fill for i in full)
                require(page == expected, "contents")
                if pos == 0x11:
                    require(page.count(0) == (1 if fill else 256), "masked omission")
                count += 1
    print(count, "prefix cases; INC AL left 255 stale cells, invisible on a zero page")


if __name__ == "__main__":
    main()
