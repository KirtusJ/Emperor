"""Emulate locally constructed controls only. No file input, host calls or received bytes."""
import random
from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from unicorn import (Uc, UC_ARCH_X86, UC_MODE_64, UC_HOOK_MEM_READ,
                     UC_HOOK_MEM_WRITE, UC_PROT_EXEC, UC_PROT_READ, UC_PROT_WRITE)
from unicorn.x86_const import (UC_X86_REG_EFLAGS, UC_X86_REG_RAX, UC_X86_REG_RSP,
                               UC_X86_REG_RIP)
from unicorn import x86_const as regs

PRESERVED = "RBX RCX RDX RBP RSI RDI R8 R9 R10 R11 R12 R13 R14 R15".split()
IDS = {r: getattr(regs, "UC_X86_REG_" + r) for r in PRESERVED}

CODE, STACK, STOP = 0x10000, 0x20ff8, 0x10800
MASK = 2**32 - 1
DECODER = Cs(CS_ARCH_X86, CS_MODE_64)


def require(ok, text):
    if not ok:
        raise ValueError(text)


def exercise(raw, expected, cases):
    instructions = list(DECODER.disasm(raw, CODE))
    require(sum(i.size for i in instructions) == len(raw), "incomplete decoding")
    require([i.mnemonic for i in instructions] == expected.split(), "mnemonic mismatch")
    cpu = Uc(UC_ARCH_X86, UC_MODE_64)
    cpu.mem_map(CODE, 4096, UC_PROT_READ | UC_PROT_WRITE)
    cpu.mem_write(CODE, raw)
    cpu.mem_protect(CODE, 4096, UC_PROT_READ | UC_PROT_EXEC)
    cpu.mem_map(0x20000, 4096, UC_PROT_READ | UC_PROT_WRITE)
    cpu.mem_write(STACK, STOP.to_bytes(8, "little"))
    accesses = []

    def memory(_, kind, address, width, *args):
        accesses.append((kind, address, width))

    from unicorn import UC_MEM_READ
    cpu.hook_add(UC_HOOK_MEM_WRITE | UC_HOOK_MEM_READ, memory)
    out = []
    for rdi, rcx, old, flags in cases:
        accesses.clear()
        # Reset all 14, using distinct high halves for the 12 non-input canaries.
        before = {r: (0x9175bd0000000001 + i * 0x100000001) ^ (old & MASK)
                  for i, r in enumerate(PRESERVED)}
        before.update(RDI=rdi, RCX=rcx)
        for r, value in before.items():
            cpu.reg_write(IDS[r], value)
        cpu.reg_write(UC_X86_REG_RAX, old)
        cpu.reg_write(UC_X86_REG_EFLAGS, flags)
        cpu.reg_write(UC_X86_REG_RSP, STACK)
        cpu.emu_start(CODE, STOP, count=len(instructions)+1)
        require(cpu.reg_read(UC_X86_REG_RIP) == STOP, "return target")
        require(cpu.reg_read(UC_X86_REG_RSP) == STACK + 8, "stack imbalance")
        require(accesses == [(UC_MEM_READ, STACK, 8)], "unexpected data access")
        for r, original in before.items():
            require(cpu.reg_read(IDS[r]) == original, f"register changed: {r}")
        out.append(cpu.reg_read(UC_X86_REG_RAX))
    return out


def main():
    rng = random.Random(470)
    count = 0
    for byte in range(256):
        c = int.from_bytes(bytes([byte]), "little", signed=True) & MASK
        xs = [0, 10, 11, MASK, (c-1) & MASK, c, (c+1) & MASK, rng.getrandbits(32)]
        cases = [((rng.getrandbits(32) << 32) | x, rng.getrandbits(64), old, flags)
                 for x in xs for old, flags in [(0, 2), (rng.getrandbits(64), 0x8d7)]]
        for cmp in [bytes([0x83, 0xff, byte]), b"\x81\xff" + c.to_bytes(4, "little")]:
            for head, tail, words, threshold in [
                ("31c0", "0f92c0c3", "xor cmp setb ret", c),
                ("31c0", "0f96c0c3", "xor cmp setbe ret", c+1),
                ("", "19c0f7d8c3", "cmp sbb neg ret", c),
                # A legal CPU spelling outside the experiment's literal grammar.
                ("", "1bc0f7d8c3", "cmp sbb neg ret", c),
            ]:
                actual = exercise(bytes.fromhex(head)+cmp+bytes.fromhex(tail), words, cases)
                require(actual == [int((rdi & MASK) < threshold) for rdi, *_ in cases],
                        f"wrong result at {byte}")
                count += len(cases)
    print("machine-model cases including alternate SBB", count)

    # Change exactly one non-result GPR and retain the correct predicate.
    # The validator must reject each control for that precise reason.
    controls = {
        "RBX": "31db", "RCX": "31c9", "RDX": "31d2", "RBP": "31ed",
        "RSI": "31f6", "RDI": "31ff", "R8": "4531c0", "R9": "4531c9",
        "R10": "4531d2", "R11": "4531db", "R12": "4531e4", "R13": "4531ed",
        "R14": "4531f6", "R15": "4531ff",
    }
    require(set(controls) == set(PRESERVED) and len(controls) == 14, "incomplete controls")
    for changed, encoding in controls.items():
        try:
            exercise(bytes.fromhex("83ff0b19c0f7d8" + encoding + "c3"),
                     "cmp sbb neg xor ret", [(0x70000000a, 0x800000001, 0, 2)])
        except ValueError as e:
            require(str(e) == "register changed: " + changed, (changed, str(e)))
        else:
            raise ValueError(f"undetected change to {changed}")
    print("detected separate non-result register changes", len(controls))

    # Locally specified compiler controls. Deliberately disagree on the first argument.
    arguments = [(11, 10, 0, 2), (10, 11, 0, 2)]
    for modrm, expected in [(0xff, [0, 1]), (0xf9, [1, 0])]:
        insns = bytes([0x31, 0xc0, 0x83, modrm, 0x0b, 0x0f, 0x92, 0xc0, 0xc3])
        got = exercise(insns, "xor cmp setb ret", arguments)
        require(got == expected, "ABI control")
        print(f"ModRM {modrm:02x}, (EDI,ECX) = (11,10), (10,11):", got)


if __name__ == "__main__":
    main()
