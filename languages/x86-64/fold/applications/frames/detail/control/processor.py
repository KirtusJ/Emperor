"""Replay the pinned compiler control under Unicorn on a synthetic Windows stack."""
from random import Random
import unicorn as uc
from unicorn import x86_const as reg
from compare import HERE, fixed, policy, require


def run():
    code, classes, groups = fixed((HERE / "layout.bin").read_bytes())
    states, table, _ = policy()
    pc, ret, sp, page = 0x14000a0f0, 0x14000a800, 0x30000808, 0x100002000
    cbase, gbase = pc + 21 + 0xb1a07, pc + 28 + 0xb2b00
    cpu = uc.Uc(uc.UC_ARCH_X86, uc.UC_MODE_64)
    read, write = uc.UC_MEM_READ, uc.UC_MEM_WRITE
    for addr, data, rights in [
        (pc, code, uc.UC_PROT_EXEC), (cbase, classes, 0), (gbase, groups, 0),
        (sp, ret.to_bytes(8, "little"), uc.UC_PROT_WRITE), (page, b"", 0)
    ]:
        cpu.mem_map(addr & ~4095, 4096, uc.UC_PROT_READ | rights)
        if data:
            cpu.mem_write(addr, data)
    trace = []

    def record(_, op, addr, size, value, arg):
        trace.append((op, addr, size))

    cpu.hook_add(uc.UC_HOOK_MEM_READ | uc.UC_HOOK_MEM_WRITE, record)
    rng = Random(731)
    cases = [b"", *(bytes([b]) for b in range(256)), b"~123}}~", b"~1234}~",
               bytes(range(256)), rng.randbytes(4095), b"~1234~"*682]
    preserved = [getattr(reg, "UC_X86_REG_" + name)
                 for name in ("RBX", "RSI", "RDI", "RBP", "R12", "R13", "R14", "R15")]
    total = 0
    for right in (False, True):
        for buf in cases:
            ptr = page + (4096 - len(buf) if right else 0)
            if buf:
                cpu.mem_write(ptr, buf)
            for start in states:
                init = {r: rng.getrandbits(64) for r in preserved}
                for r, value in init.items():
                    cpu.reg_write(r, value)
                cpu.reg_write(reg.UC_X86_REG_RSP, sp)
                cpu.reg_write(reg.UC_X86_REG_RCX, ptr)
                cpu.reg_write(reg.UC_X86_REG_RDX, rng.getrandbits(32) << 32 | len(buf))
                cpu.reg_write(reg.UC_X86_REG_R8, rng.getrandbits(56) << 8 | start)
                cpu.reg_write(reg.UC_X86_REG_EFLAGS, 0x8d7 if right else 2)
                state, events = start, 0
                wanted = [(write, sp-8, 8)]
                for i, b in enumerate(buf):
                    wanted.extend([(read, ptr+i, 1), (read, cbase+b, 1),
                                   (read, gbase+4*state+(classes[b] & 3), 1)])
                    state, emitted = table[state, b]
                    events += emitted
                wanted.extend([(read, sp-8, 8), (read, sp, 8)])
                trace.clear()
                cpu.emu_start(pc, ret, count=100+24*len(buf))
                require(cpu.reg_read(reg.UC_X86_REG_RIP) == ret, "return")
                require(cpu.reg_read(reg.UC_X86_REG_RSP) == sp+8, "stack")
                require(cpu.reg_read(reg.UC_X86_REG_RAX) == state << 32 | events, "packed")
                require(all(cpu.reg_read(k) == v for k, v in init.items()), "nonvolatile GPR")
                require(trace == wanted, ("accesses", total, trace[:8], wanted[:8]))
                total += 1
    print(total, "calls matched, including memory traces, Unicorn", uc.__version__)


if __name__ == "__main__":
    run()
