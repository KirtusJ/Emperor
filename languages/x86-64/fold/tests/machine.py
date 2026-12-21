"""Exercise only the six fixed EF01 fixtures, never input file contents.

Optional independent decoder and CPU model. Use Python 3.11 or later with
capstone==5.0.7 and unicorn==2.1.4. Works under -O. No network or native JIT API
is exposed by this test. Unicorn itself may use a CPU translation backend.
"""
from pathlib import Path
import random
from capstone import Cs, CS_ARCH_X86, CS_MODE_64
import unicorn as u
from unicorn import x86_const as reg

HERE = Path(__file__).resolve().parent.parent
PAGE = 4096
CODE, RETURN, SP, DATA = 0x100000, 0x101000, 0x210800, 0x1_0000_2000
IMAGES = {
    "pair-windows.bin": "450fb6d031c04531c94139d17326460fb604094589c34180fb0a410f94c34521d34401d84180f80d410f94c241ffc14139d172da49c1e2204c09d0c3",
    "pair-sysv.bin": "4889f9440fb6d289f231c04531c94139d17326460fb604094589c34180fb0a410f94c34521d34401d84180f80d410f94c241ffc14139d172da49c1e2204c09d0c3",
    "mask-windows.bin": "450fb6d031c04531c94139d1732d460fb604094589d34180f00a4180f801410f92c24521da4401d04180f807410f94c241f6da41ffc14139d172d349c1e2204c09d0c3",
    "mask-sysv.bin": "4889f9440fb6d289f231c04531c94139d1732d460fb604094589d34180f00a4180f801410f92c24521da4401d04180f807410f94c241f6da41ffc14139d172d349c1e2204c09d0c3",
    "lost-carry-windows.bin": "450fb6d031c04531c94139d1732d460fb604094589c34180fb0a410f94c34521d34401d84180f2014180f80d410f94c04521c241ffc14139d172d349c1e2204c09d0c3",
    "lost-carry-sysv.bin": "4889f9440fb6d289f231c04531c94139d1732d460fb604094589c34180fb0a410f94c34521d34401d84180f2014180f80d410f94c04521c241ffc14139d172d349c1e2204c09d0c3",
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
    conditional = [x for x in listing if x.mnemonic in ("jae", "jb")]
    reads = [x for x in listing if "[" in x.op_str]
    require(len(reads) == 1 and reads[0].op_str == "r8d, byte ptr [rcx + r9]", reads)
    require(len(conditional) == 2 and int(conditional[0].op_str, 16) == listing[-3].address
            and int(conditional[1].op_str, 16) == reads[0].address, conditional)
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


def reference(style, seed, data):
    prev = seed
    events = 0
    for x in data:
        events += int(bool(prev & 1) and x == 10)
        if style == "lost":
            prev = int(x == 13 and not (prev & 1))
        else:
            prev = (255 if style == "mask" else 1) if x == 13 else 0
    return (prev << 32) | events


def run():
    rng = random.Random(12573)
    cases = [b"", b"\x00", b"\r", b"\n", b"\r\r\n", b"\r\n\r\n\r",
             b"\x00\xff\x80\r\n\x1a", bytes(range(256)), b"\r\n"*(PAGE//2)]
    cases += [rng.randbytes(k) for k in range(2, 48)]
    trials = 0
    observed = set()
    for name, literal in IMAGES.items():
        image = bytes.fromhex(literal)
        require((HERE/"examples"/name).read_bytes() == image, name)
        cpu, accesses = build(name, image)
        style = name.split("-")[0]
        windows = name.endswith("windows.bin")
        ptr, count, phase = ("CX","DX","8") if windows else ("DI","SI","DX")
        for seed in (0, 1, 2, 127, 128, 255):
            for data in cases:
                for right in (False, True):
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
                    cpu.emu_start(CODE, RETURN, count=32+48*len(data))
                    label = (name, seed, len(data), right)
                    require(cpu.reg_read(reg.UC_X86_REG_RIP) == RETURN, label)
                    require(cpu.reg_read(reg.UC_X86_REG_RSP) == SP+8, label)
                    require(all(cpu.reg_read(GPR[n]) == initial[n] for n in PROTECTED),label)
                    value = cpu.reg_read(reg.UC_X86_REG_RAX)
                    require(value == reference(style,seed,data), label)
                    expect = [(u.UC_MEM_READ,origin+i,1) for i in range(len(data))]
                    expect.append((u.UC_MEM_READ,SP,8))
                    require(accesses == expect,label)
                    if seed == 0 and data == b"\r\r\n":
                        observed.add((style,value))
                    trials += 1
    require(observed == {("pair",1),("mask",1),("lost",0)},observed)
    print("CPU model", trials, "trials,",len(IMAGES),"fixed images, both page edges")
    print("CR CR LF counts", sorted(observed))


if __name__ == "__main__":
    run()
