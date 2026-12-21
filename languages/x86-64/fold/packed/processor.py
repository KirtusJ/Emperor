"""Independent instruction and exact data-access checks for the four fixed leaves.

Optional test with Python 3.11+, Unicorn and Capstone. No user programs.
"""

from pathlib import Path
from random import Random

import capstone as cs
import unicorn as uc
from unicorn import x86_const as r


BASE = Path(__file__).resolve().parent
TEXT, STOP = 0x10_0000, 0x10_0800
# Just beyond 4 GiB and 8 GiB. Keeping them separate detects truncation.
INPUT, TABLE = 0x1_0000_1000, 0x2_0000_1000
STACK = 0x21_0808
PAGE = 4096
IMAGES = {
    "p32-sysv.bin": (
        "4989cb4989f90fb6ca89f231c085d27429c1e102450fb601478b048341d3e84489"
        "c1c1e102410fbae00383d00049ffc1ffca75e04489c183e10748c1e1204809c8c3"
    ),
    "p64-sysv.bin": (
        "4989cb4989f90fb6ca89f231c085d27426c1e103450fb6014f8b04c349d3e84489"
        "c1410fbae00683d00049ffc1ffca75e3c1e90383e10748c1e1204809c8c3"
    ),
    "p32-windows.bin": (
        "4d89cb4989c9410fb6c831c085d27429c1e102450fb601478b048341d3e84489c1"
        "c1e102410fbae00383d00049ffc1ffca75e04489c183e10748c1e1204809c8c3"
    ),
    "p64-windows.bin": (
        "4d89cb4989c9410fb6c831c085d27426c1e103450fb6014f8b04c349d3e84489c1"
        "410fbae00683d00049ffc1ffca75e3c1e90383e10748c1e1204809c8c3"
    ),
}
GPRS = {s: getattr(r, "UC_X86_REG_R" + s) for s in
        "AX BX CX DX SI DI BP 8 9 10 11 12 13 14 15".split()}


def require(value, note):
    if not value:
        raise RuntimeError(note)


def machine(name, width):
    code = (BASE / name).read_bytes()
    require(code == bytes.fromhex(IMAGES[name]), name)
    ins = list(cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64).disasm(code, TEXT))
    require(b"".join(op.bytes for op in ins) == code, "layout")
    jumps = [op for op in ins if op.mnemonic.startswith("j")]
    loads = [op for op in ins if "[" in op.op_str]
    require([op.mnemonic for op in jumps] == ["je", "jne"], "branches")
    require([int(j.op_str, 16) for j in jumps] ==
            [ins[-3].address, loads[0].address], "branch targets")
    expected = "r8d, dword ptr [r11 + r8*4]" if width == 4 else "r8, qword ptr [r11 + r8*8]"
    require([op.op_str for op in loads] == ["r8d, byte ptr [r9]", expected], "reads")
    require(ins[-1].mnemonic == "ret", "return")
    return machine_for_fixed_bytes(code)


def machine_for_fixed_bytes(code, model=None):
    cpu = uc.Uc(uc.UC_ARCH_X86, uc.UC_MODE_64)
    if model is not None:
        cpu.ctl_set_cpu_model(model)
    cpu.mem_map(TEXT, PAGE, uc.UC_PROT_READ | uc.UC_PROT_EXEC)
    cpu.mem_write(TEXT, code)
    for addr in [STACK - 0x808, INPUT, TABLE]:
        cpu.mem_map(addr, PAGE, uc.UC_PROT_READ)
    cpu.mem_write(STACK, STOP.to_bytes(8, "little"))
    trace = []

    def watch(_, kind, address, size, value, context):
        trace.append((kind, address, size))

    cpu.hook_add(uc.UC_HOOK_MEM_READ | uc.UC_HOOK_MEM_WRITE, watch)
    return cpu, trace


def trial(cpu, trace, rng, width, win, seed, p, payload, base, actions):
    if not payload:
        p = base = 0
    args = ("CX", "DX", "8", "9") if win else ("DI", "SI", "DX", "CX")
    before = {s: rng.getrandbits(64) for s in GPRS}
    before[args[0]] = p
    before[args[1]] = (before[args[1]] & ~0xffffffff) | len(payload)
    before[args[2]] = (before[args[2]] & ~0xff) | seed
    before[args[3]] = base
    for reg, value in before.items():
        cpu.reg_write(GPRS[reg], value)
    cpu.reg_write(r.UC_X86_REG_EFLAGS, rng.choice([2, 0x8d7]))
    cpu.reg_write(r.UC_X86_REG_RSP, STACK)
    trace.clear()
    cpu.emu_start(TEXT, STOP, count=20 + 14*len(payload))
    require(cpu.reg_read(r.UC_X86_REG_RIP) == STOP, "control flow")
    require(cpu.reg_read(r.UC_X86_REG_RSP) == STACK+8, "stack")
    for reg in "BX SI DI BP 12 13 14 15".split():
        require(cpu.reg_read(GPRS[reg]) == before[reg], reg)
    count, state = 0, seed
    want = []
    for i, b in enumerate(payload):
        want.append((uc.UC_MEM_READ, p+i, 1))
        want.append((uc.UC_MEM_READ, base+b*width, width))
        action = actions[b][state & 7]
        count += action >> 3
        state = action & 7
    want.append((uc.UC_MEM_READ, STACK, 8))
    where = (width, win, seed, p, len(payload))
    require(trace == want, ("trace", where, len(want), len(trace)))
    require(cpu.reg_read(r.UC_X86_REG_RAX) == (state << 32) + count, ("answer", where))


def packed(width, actions):
    # No FT01 producer in the loop. Cover arbitrary edges, including
    # transitions that generate carry with high bits left in the shift word.
    return b"".join(sum((value if width == 4 else value * 8) << (q*width)
                        for q, value in enumerate(row)).to_bytes(width, "little")
                    for row in actions)


def main():
    print("capstone", cs.__version__, "unicorn", uc.__version__)
    for name in sorted(IMAGES):
        rng = Random(0xA11CE)
        w = 4 if name.startswith("p32") else 8
        win = "windows" in name
        cpu, trace = machine(name, w)
        count = 0
        for case in range(6):
            if case == 0:
                acts = [[(b+q*7) % 16 for q in range(8)] for b in range(256)]
            elif case == 1:
                acts = [[15]*8 for _ in range(256)]
            else:
                acts = [[rng.randrange(16) for _ in range(8)] for _ in range(256)]
            table = packed(w, acts)
            base = TABLE if case % 2 == 0 else TABLE+PAGE-len(table)
            cpu.mem_write(base, table)
            for q in range(8):
                trial(cpu, trace, rng, w, win, q, 0, b"", base, acts)
                count += 1
                for b in range(256):
                    p = INPUT if (b+q) % 2 else INPUT+PAGE-1
                    raw = bytes([b])
                    cpu.mem_write(p, raw)
                    trial(cpu, trace, rng, w, win, q, p, raw, base, acts)
                    count += 1
                for n in [2, 9, 32, 257, PAGE]:
                    raw = rng.randbytes(n)
                    p = INPUT+PAGE-n
                    cpu.mem_write(p, raw)
                    trial(cpu, trace, rng, w, win, q, p, raw, base, acts)
                    count += 1
                # Immutable alias. The input is the packed table itself.
                trial(cpu, trace, rng, w, win, q, base, table, base, acts)
                count += 1
        print(name, count, "emulations with exact ordered memory traces", flush=True)


if __name__ == "__main__":
    main()
