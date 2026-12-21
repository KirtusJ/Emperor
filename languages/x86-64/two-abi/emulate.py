"""Run hand-listed controls only, in an isolated x86-64 emulator.

No submitted body, object file or compiler output is executed. A TSV label is
an expectation about the whole contract, not a parser decision. This script
fails if the local bytes or the observed truth values disagree with the table.
"""
from pathlib import Path
from itertools import product
from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from unicorn import (Uc, UC_ARCH_X86, UC_MODE_64, UC_MEM_READ, UC_HOOK_MEM_READ,
                     UC_HOOK_MEM_WRITE, UC_PROT_READ, UC_PROT_WRITE, UC_PROT_EXEC)
from unicorn import x86_const as regs

# Keep the list literal. Do not substitute code parsed from an artifact.
EXAMPLES = (
    ("31c083ff0b0f92c0c3", "xor cmp setb ret"),
    ("31c083f90b0f92c0c3", "xor cmp setb ret"),
    ("31c083ff0a0f96c0c3", "xor cmp setbe ret"),
    ("31c083f90a0f96c0c3", "xor cmp setbe ret"),
    ("83ff0b19c0f7d8c3", "cmp sbb neg ret"),
    ("83f90b19c0f7d8c3", "cmp sbb neg ret"),
    ("31c081ff0a0000000f96c0c3", "xor cmp setbe ret"),
    ("31c081f90a0000000f96c0c3", "xor cmp setbe ret"),
    ("83ff0b19c083e001c3", "cmp sbb and ret"),
    ("b80a00000039c80f93c0c3", "mov cmp setae ret"),
    ("31c083ff0a0f92c0c3", "xor cmp setb ret"),
    ("31c083f90a0f9ec0c3", "xor cmp setle ret"),
    ("83ff0b0f92c0c3", "cmp setb ret"),
    ("31c04883f90a0f96c0c3", "xor cmp setbe ret"),
    ("83ff0b19c0c3", "cmp sbb ret"),
    ("31d231c083f90a0f96c0c3", "xor xor cmp setbe ret"),
    ("31c083ff0a0f96c0c20800", "xor cmp setbe ret"),
    ("89ff31c083ff0a0f96c0c3", "mov xor cmp setbe ret"),
)
PRESERVED = ("RBX RCX RDX RDI RSI RBP R8 R9 R10 R11 R12 R13 R14 R15").split()
ID = {r: getattr(regs, "UC_X86_REG_" + r) for r in PRESERVED + ["RSP", "RAX", "RIP"]}
CODE = 0x140000000
STOP = CODE + 2048
PAGE = 0x230000000
TOP = PAGE + 2040  # 8 mod 16, home slots mapped
STACK = b"\xa5" * 2040 + STOP.to_bytes(8, "little") + b"\x5a" * 2048
ARGS = (0, 1, 9, 10, 11, 12, 0x7fffffff, 0x80000000, 0xffffffff)
HIGH = (0, 0x8000c0de00000000)


def require(ok, why):
    if not ok:
        raise ValueError(why)


def observe(hexcode, mnemonic, limit):
    raw = bytes.fromhex(hexcode)
    dis = list(Cs(CS_ARCH_X86, CS_MODE_64).disasm(raw, CODE))
    require(sum(op.size for op in dis) == len(raw), hexcode)
    require(" ".join(op.mnemonic for op in dis) == mnemonic, dis)
    cpu = Uc(UC_ARCH_X86, UC_MODE_64)
    cpu.mem_map(CODE, 4096, UC_PROT_READ | UC_PROT_WRITE)
    cpu.mem_write(CODE, raw)
    cpu.mem_protect(CODE, 4096, UC_PROT_READ | UC_PROT_EXEC)
    cpu.mem_map(PAGE, 4096, UC_PROT_READ | UC_PROT_WRITE)
    cpu.mem_write(PAGE, STACK)
    accessed = []

    def trace(_, kind, addr, size, *rest):
        accessed.append((kind, addr, size))

    cpu.hook_add(UC_HOOK_MEM_READ | UC_HOOK_MEM_WRITE, trace)
    failures = [set(), set()]
    count = 0
    for di, cx, hi_di, hi_cx, old, flags in product(
            ARGS, ARGS, HIGH, HIGH, (0, 0xf0ff0001ab0000ef), (2, 0x8d7)):
        state = {name: 0x8811223344556600 + i for i, name in enumerate(PRESERVED)}
        state.update(RCX=cx | hi_cx, RDI=di | hi_di, RSP=TOP, RAX=old)
        for reg, value in state.items():
            cpu.reg_write(ID[reg], value)
        cpu.reg_write(regs.UC_X86_REG_EFLAGS, flags)
        accessed.clear()
        cpu.emu_start(CODE, STOP, count=8)
        count += 1
        require(cpu.reg_read(ID["RIP"]) == STOP, "return target")
        require(accessed == [(UC_MEM_READ, TOP, 8)], accessed)
        require(cpu.mem_read(PAGE, 4096) == STACK, "stack")
        changes = {r for r in PRESERVED if cpu.reg_read(ID[r]) != state[r]}
        if cpu.reg_read(ID["RSP"]) != TOP + 8:
            changes.add("RSP")
        result = cpu.reg_read(ID["RAX"])
        for arg, bad in zip((di, cx), failures):
            bad.update(changes)
            if result != int(arg <= limit):
                bad.add("RAX")
    return failures, count


def main():
    lines = Path(__file__).with_name("controls.tsv").read_text(encoding="ascii").splitlines()
    require(lines[0] == "id\tbytes\tsysv\twin64" and len(lines) == 19, "table")
    calls, positive = 0, 0
    for i, ((code, names), row) in enumerate(zip(EXAMPLES, lines[1:]), 1):
        parts = row.split("\t")
        require(parts[:2] == [f"W{i:02}", code], parts)
        failures, count = observe(code, names, 10)
        require(parts[2:] == ["N" if s else "Y" for s in failures], (parts, failures))
        positive += failures.count(set())
        calls += count
        print(parts[0], *(" ".join(sorted(s)) or "-" for s in failures), sep="\t")
    require(positive == 10 and calls == 18 * 1296, (calls, positive))
    print(f"18 examples, {calls} calls, {positive} of 36 convention claims survived")
    # Constant true, same returned value whichever register holds the argument.
    # A wrong-convention refusal still follows from the structural requirement.
    for r in ("f9", "ff"):
        bad, n = observe(f"31c083{r}ff0f96c0c3", "xor cmp setbe ret", 0xffffffff)
        require(bad == [set(), set()] and n == 1296, bad)
    print("Two constant controls, 2592 calls, no distinguishing result")


if __name__ == "__main__":
    main()
