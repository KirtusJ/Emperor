"""Decode and emulate only the two fixed, reviewed register examples.

Optional check using Capstone and Unicorn. No input files supplied by users.
Run with Python 3.11+ and the packages described in README.md.
"""
from pathlib import Path
import random
from capstone import Cs, CS_ARCH_X86, CS_MODE_64
import unicorn as u
from unicorn import x86_const as reg

HERE = Path(__file__).resolve().parent
PAGE = 4096
CODE, RETURN, SP, DATA = 0x100000, 0x101000, 0x210800, 0x1_0000_2000
IMAGES = {
    "windows": (
        "4989c9450fb6d031c085d20f84ae000000450fb60141bb000000004180f8c248b9"
        "11111111111111114c0f43d94180f8e048b924222222222252224c0f43d94180f8"
        "f048b936330700000000004c0f43d94489c1c1e10249d3eb4183e30f4489c181e9"
        "8000000081f9400000004519c04181e0ae6e5e5ec1e904c1e10341d3e84489d183"
        "e107410fa3c8410f93c0450fb6c04401c04489d1c1e10241ba0021112241d3ea41"
        "83e20f4531d341f6d84521c34531da49ffc1ffca0f8552ffffff49c1e2204c09d0"
        "c3"
    ),
    "sysv": (
        "4989f9440fb6d289f231c085d20f84ae000000450fb60141bb000000004180f8c2"
        "48b911111111111111114c0f43d94180f8e048b924222222222252224c0f43d941"
        "80f8f048b936330700000000004c0f43d94489c1c1e10249d3eb4183e30f4489c1"
        "81e98000000081f9400000004519c04181e0ae6e5e5ec1e904c1e10341d3e84489"
        "d183e107410fa3c8410f93c0450fb6c04401c04489d1c1e10241ba0021112241d3"
        "ea4183e20f4531d341f6d84521c34531da49ffc1ffca0f8552ffffff49c1e2204c"
        "09d0c3"
    ),
}
GPR = {n: getattr(reg, "UC_X86_REG_R"+n) for n in
       "AX BX CX DX BP SI DI 8 9 10 11 12 13 14 15".split()}
PROTECTED = "BX BP SI DI 12 13 14 15".split()


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def build(name, image):
    listing = list(Cs(CS_ARCH_X86, CS_MODE_64).disasm(image, CODE))
    require(b"".join(x.bytes for x in listing) == image, name)
    edges = [x for x in listing if x.mnemonic.startswith("j")]
    reads = [x for x in listing if "[" in x.op_str]
    require(len(reads) == 1 and reads[0].op_str == "r8d, byte ptr [r9]", reads)
    require([x.mnemonic for x in edges] == ["je", "jne"], edges)
    require(int(edges[0].op_str, 16) == listing[-3].address
            and int(edges[1].op_str, 16) == reads[0].address, edges)
    cpu = u.Uc(u.UC_ARCH_X86, u.UC_MODE_64)
    cpu.mem_map(CODE, 2*PAGE, u.UC_PROT_READ | u.UC_PROT_EXEC)
    cpu.mem_write(CODE, image)
    cpu.mem_map(SP-2048, PAGE, u.UC_PROT_READ)
    cpu.mem_write(SP, RETURN.to_bytes(8, "little"))
    cpu.mem_map(DATA, PAGE, u.UC_PROT_READ)
    accesses = []
    def remember(_, kind, address, size, value, context):
        accesses.append((kind, address, size))
    cpu.hook_add(u.UC_HOOK_MEM_READ | u.UC_HOOK_MEM_WRITE, remember)
    return cpu, accesses

def columns():
    raw = (HERE / "scalars.ft01").read_bytes()
    require(raw[:5] == b"FT01\7", "table")
    i, rows = 5, []
    for _ in range(8):
        row = []
        while len(row) < 256:
            last, state, event = raw[i:i+3]
            i += 3
            require(last >= len(row) and state < 8 and event <= 1, "run")
            row.extend([(state, event)] * (last + 1 - len(row)))
        rows.append(row)
    require(i == len(raw), "extra bytes")
    return rows


def trial(cpu, accesses, rng, abi, seed, data, right, want):
    ptr, count, phase = ("CX","DX","8") if abi == "windows" else ("DI","SI","DX")
    origin = (DATA+PAGE-len(data) if right else DATA) if data else 0
    if data:
        cpu.mem_write(origin,data)
    initial = {n:rng.getrandbits(64) for n in GPR}
    initial[ptr] = origin
    initial[count] = (initial[count] & ~0xffffffff) | len(data)
    initial[phase] = (initial[phase] & ~0xff) | seed
    for n, val in initial.items():
        cpu.reg_write(GPR[n], val)
    cpu.reg_write(reg.UC_X86_REG_RSP, SP)
    cpu.reg_write(reg.UC_X86_REG_EFLAGS, rng.choice((2,0x8d7)))
    accesses.clear()
    cpu.emu_start(CODE, RETURN, count=32+56*len(data))
    label = (abi, seed, data[:8], right)
    require(cpu.reg_read(reg.UC_X86_REG_RIP) == RETURN, label)
    require(cpu.reg_read(reg.UC_X86_REG_RSP) == SP+8, label)
    require(all(cpu.reg_read(GPR[n]) == initial[n] for n in PROTECTED),label)
    value = cpu.reg_read(reg.UC_X86_REG_RAX)
    require(value == want, label)
    expect = [(u.UC_MEM_READ,origin+i,1) for i in range(len(data))]
    expect.append((u.UC_MEM_READ,SP,8))
    require(accesses == expect,label)


def run():
    rng = random.Random(278167)
    table = columns()
    for abi, hexstring in IMAGES.items():
        image = bytes.fromhex(hexstring)
        require((HERE / (abi + ".bin")).read_bytes() == image, abi)
        cpu, accesses = build(abi, image)
        count = 0
        for seed in range(256):
            trial(cpu, accesses, rng, abi, seed, b"", False, seed << 32)
            count += 1
            for b in range(256):
                state, event = table[seed % 8][b]
                trial(cpu, accesses, rng, abi, seed, bytes([b]), (b ^ seed) % 2, (state << 32) | event)
                count += 1
        for length in [2, 3, 4, 7, 8, 15, 16, 31, 32, 127, 513, PAGE]:
            data = rng.randbytes(length)
            for seed in range(8):
                state, tally = seed, 0
                for byte in data:
                    state, event = table[state][byte]
                    tally += event
                for right in (True, False):
                    trial(cpu, accesses, rng, abi, seed, data, right, (state << 32) | tally)
                    count += 1
        print(abi, count, "emulated calls with exact read traces")


if __name__ == "__main__":
    run()
