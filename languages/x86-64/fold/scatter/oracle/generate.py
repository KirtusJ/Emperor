"""Translate six fixed disassemblies to X86.Program for optional testing.
Write the generated Lean file outside the source tree.
"""
from pathlib import Path
import sys

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_REG, X86_OP_IMM, X86_OP_MEM

BASE = Path(__file__).resolve().parent
SIZE = {8: "q", 4: "d", 1: "b"}


def reg(i, r):
    name = i.reg_name(r)
    mapping = {"eax": "rax", "edx": "rdx", "esi": "rsi", "ecx": "rcx"}
    name = mapping.get(name, name)
    if name in ("r8d", "r8b", "r9d", "r10d", "r10b", "r11d", "r11b"):
        name = name[:-1]
    if name not in "rax rcx rdx rdi rsi r8 r9 r10 r11".split():
        raise ValueError(name)
    return "." + name


def operand(i, o):
    if o.type == X86_OP_REG:
        return "(.reg " + reg(i, o.reg) + ")"
    if o.type == X86_OP_IMM:
        return f"(.imm {o.imm % 2**64})"
    if o.type != X86_OP_MEM or o.mem.segment:
        raise ValueError(i.address)
    addr = "base := some " + reg(i, o.mem.base)
    if o.mem.index:
        addr += ", index := some " + reg(i, o.mem.index)
    return f"(.mem {{ {addr}, scale := .s{o.mem.scale}, disp := {o.mem.disp} }})"


def op(i):
    m = i.mnemonic
    a = i.operands
    if m in ("endbr64", "ret"):
        return "." + m
    if m == "lfence":
        return ".hintop .lfence"
    if m in ("jae", "jb", "je", "jne", "ja"):
        return f".jcc .{m[1:]} {(a[0].imm - i.address - i.size) % 2**64}"
    if m in ("sete", "setne"):
        return f".setcc .{m[3:]} {operand(i,a[0])}"
    if m == "movzx":
        return (f".movx .zero .{SIZE[a[0].size]} .{SIZE[a[1].size]} "
                + reg(i, a[0].reg) + " " + operand(i, a[1]))
    if m == "shl":
        return f".shift .shl .q {operand(i,a[0])} (.imm8 {a[1].imm})"
    if m == "inc":
        return f".un .inc .{SIZE[a[0].size]} {operand(i,a[0])}"
    category = {"mov": ".mov", "bts": ".bit .bts"}
    for k in ("xor", "cmp", "test", "or", "and", "add"):
        category[k] = ".bin ." + k
    return f"{category[m]} .{SIZE[a[0].size]} {operand(i,a[0])} {operand(i,a[1])}"


# Expected results hand-set, independently of the machine trace and table.
CASES = {
    "gzip": [(0, [31,139,31,139,31], [1,3], 1), (1, [139,31], [0], 1)],
    "pixel": [(0,[8,1,0,9,2],[0,3],0), (1,[9,4,8],[2],1)],
    "lines": [(0,[10,13,10],[0,2],0), (0,[255,0,10],[2],0)],
}


def make():
    src = [(BASE / "Driver.lean").read_text(encoding="utf8")]
    check = []
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    md.detail = True
    for case, rows in CASES.items():
        for abi in ("sysv", "windows"):
            raw = (BASE.parent / "examples" / f"{case}-{abi}.ew01").read_bytes()
            body = list(md.disasm(raw, 4096))
            if sum(i.size for i in body) != len(raw):
                raise ValueError("undecoded bytes")
            name = f"p_{case}_{abi}"
            store, = [i.address for i in body if i.mnemonic == "mov"
                      and i.operands[0].type == X86_OP_MEM]
            insns = [f"({i.address}, ⟨{op(i)}, {i.size}⟩)" for i in body]
            src.append(f"def {name} : Program := ⟨["
                       + ",\n  ".join(insns) + "]⟩")
            for seed, bs, indices, carry in rows + [(0, [], [], 0), (0, [0], [], 0)]:
                for n in sorted({0,len(indices),len(indices)+2}):
                    call = (f"trial {name} {store} {str(abi == 'sysv').lower()} "
                            f"{seed} {bs} {n} {indices} {carry}")
                    check.append(f'  unless {call} do throw (IO.userError "{call}")')
            # Same count but wrong offset. A witness that sees only RAX fails here.
            seed, bs, indices, carry = rows[0]
            check.append(f"  if trial {name} {store} {str(abi == 'sysv').lower()} "
                         f"{seed} {bs} 4 [0,0] {carry} then "
                         'throw (IO.userError "accepted wrong offsets")')
    src.append("def main : IO Unit := do\n" + "\n".join(check)
               + f'\n  IO.println "X86.Program · {len(check)-6} matches and 6 wrong-list controls"\n')
    return "\n\n".join(src)


if __name__ == "__main__":
    with open(sys.argv[1], "x", encoding="utf8", newline="\n") as f:
        f.write(make())
