"""Observe stores for three reviewed test constants in an emulator."""
from pathlib import Path
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_64, UC_HOOK_MEM_WRITE
from unicorn.x86_const import UC_X86_REG_RSP, UC_X86_REG_RCX, UC_X86_REG_RIP, UC_X86_REG_RAX

sys.path.insert(0, str(Path(__file__).resolve().parent))
from layout import NEW, need

BODY = 0x1000
NEXT = 0x1800
STACK = 0x2808
INITIAL = b"\xa5" * 32


def observe(name, want, final):
    visits = []
    def trace(cpu, access, addr, size, value, context):
        visits.append((addr - STACK, size, value))

    cpu = Uc(UC_ARCH_X86, UC_MODE_64)
    cpu.mem_map(BODY, 0x2000)
    cpu.mem_write(BODY, bytes.fromhex(NEW[name]))
    cpu.mem_write(STACK, NEXT.to_bytes(8, "little") + INITIAL)
    cpu.reg_write(UC_X86_REG_RSP, STACK)
    cpu.reg_write(UC_X86_REG_RCX, 10)
    cpu.hook_add(UC_HOOK_MEM_WRITE, trace)
    cpu.emu_start(BODY, NEXT, count=12)
    need(cpu.reg_read(UC_X86_REG_RIP) == NEXT, "continuation")
    need(cpu.reg_read(UC_X86_REG_RSP) == STACK + 8, "return")
    need(cpu.reg_read(UC_X86_REG_RAX) == 1, "answer")
    need(cpu.mem_read(STACK + 8, 32) == final, "snapshot")
    need(visits == want, "writes")
    print(name, visits, "same scratch" if final == INITIAL else "different scratch")


if __name__ == "__main__":
    observe("X02", [], INITIAL)
    observe("X09", [(8, 1, 0x43)], b"\x43" + INITIAL[1:])
    observe("X10", [(8, 1, 0x43), (8, 1, 0xa5)], INITIAL)
