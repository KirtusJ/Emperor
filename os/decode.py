"""Decode only the previously reviewed monitor reference after a complete match."""
from capstone import Cs, CS_ARCH_X86, CS_MODE_16, CS_GRP_CALL, CS_GRP_JUMP
from capstone import CS_AC_WRITE
from capstone.x86 import X86_OP_IMM, X86_OP_MEM
from receipt import END, require, sector


def audit(blob):
    Cs16 = Cs(CS_ARCH_X86, CS_MODE_16)
    Cs16.detail = True
    instructions = list(Cs16.disasm(blob[:END], 0))
    addresses = {i.address: i for i in instructions}
    require(sum(i.size for i in instructions) == END, "incomplete decode")
    pending, seen, bios = [0], set(), []
    stores = []
    while pending:
        at = pending.pop()
        if at in seen:
            continue
        seen.add(at)
        require(at in addresses, f"transfer outside instruction boundaries at {at:x}")
        ins = addresses[at]
        if ins.group(CS_GRP_JUMP) or ins.group(CS_GRP_CALL):
            require(ins.operands[0].type == X86_OP_IMM, "indirect transfer")
            pending.append(ins.operands[0].imm)
        if ins.mnemonic not in {"ret", "jmp"}:
            pending.append(at + ins.size)
        if ins.mnemonic == "int":
            bios.append((at, ins.operands[0].imm))
        if at > 4:
            require(not set(ins.reg_name(x) for x in ins.regs_access()[1])
                    .intersection({"ss", "cs", "ds", "es", "fs", "gs"}), "segment write")
        for op in ins.operands:
            if op.type == X86_OP_MEM:
                require(ins.reg_name(op.mem.base) == "bx" and op.mem.disp == op.mem.index == 0,
                        "unexpected explicit address")
                if op.access & CS_AC_WRITE:
                    stores.append(at)
    require(seen == set(addresses), "unreachable in static graph")
    require(sorted(bios) == [(0x1d, 0x16), (0xb3, 0x10)], "unexpected firmware sites")
    require(sorted(stores) == [0x0d, 0x48], "unexpected store sites")
    require({i.mnemonic for i in instructions} <= set(
        "xor mov sti inc jne call int cmp jmp jb ja je sub jbe shl or add push pop shr and sbb das ret".split()
    ), "unexpected instruction")
    print("static", len(instructions), "instructions,", END, "bytes, direct branches and calls")
    return instructions


if __name__ == "__main__":
    for item in audit(sector()):
        print(f"{item.address:04x}  {item.bytes.hex():8} {item.mnemonic:5} {item.op_str}".rstrip())
