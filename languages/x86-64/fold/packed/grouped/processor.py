"""Exact addresses for fixed grouped images under Unicorn's Haswell CPU."""
from pathlib import Path
from random import Random
import runpy
import sys

root = Path(__file__).resolve().parents[1]
common = runpy.run_path(str(root / "processor.py"))
cs, uc, r, start, page, data, buf, require, trial, packed, vm = (
    common[key] for key in ("cs", "uc", "r", "TEXT", "PAGE", "TABLE", "INPUT",
                            "require", "trial", "packed", "machine_for_fixed_bytes"))


def decode(abi, k, directory):
    raw = (directory / f"{abi}-{k}.bin").read_bytes()
    pre = bytes.fromhex("4d89cb4989c9410fb6c8" if abi == "windows" else "4989cb4989f90fb6ca89f2")
    size = k * 18 + 16
    byte = bytes([k])
    def one(j):
        return b"\x45\x0f\xb6\x41"+bytes([j])+bytes.fromhex("c482f3f70cc30fbae10683d000")
    code = (pre + bytes.fromhex("31c0c1e10383fa") + byte + b"\x0f\x82"
            + size.to_bytes(4, "little") + b"".join(one(j) for j in range(k))
            + b"\x49\x83\xc1"+byte+b"\x83\xea"+byte+b"\x83\xfa"+byte+b"\x0f\x83"
            + (-size).to_bytes(4, "little", signed=True) + bytes.fromhex("85d27419")
            + one(0) + bytes.fromhex("49ffc1ffca75e7c1e90383e10748c1e1204809c8c3"))
    require(raw == code, "unrecognized bytes")
    ops = list(cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64).disasm(raw, start))
    require(b"".join(op.bytes for op in ops) == raw, "coverage")
    jumps = [op for op in ops if op.mnemonic.startswith("j")]
    require([op.mnemonic for op in jumps] == ["jb", "jae", "je", "jne"], "branch set")
    loads = [op for op in ops if "[" in op.op_str]
    require(len(loads) == 2*(k+1), "operand count")
    for j, off in enumerate([*range(k), 0]):
        b, row = loads[2*j:2*j+2]
        d = f" + {off}" if off else ""
        require(b.mnemonic == "movzx" and b.op_str == f"r8d, byte ptr [r9{d}]", "unsigned")
        require(row.mnemonic == "shrx" and row.op_str == "rcx, qword ptr [r11 + r8*8], rcx", "row")
    test = next(i for i in ops if i.mnemonic == "test")
    require([int(op.op_str, 16) for op in jumps] ==
            [test.address, loads[0].address, next(i.address for i in ops if i.mnemonic == "shr"), loads[-2].address], "branch endpoints")
    return vm(raw, r.UC_CPU_X86_HASWELL)


def run(abi, k, directory):
    cpu, trace = decode(abi, k, directory)
    rng = Random(10001+k)
    count = 0
    for ncase in range(3):
        actions = [[rng.randrange(16) for _ in range(8)] for _ in range(256)]
        if ncase == 1:
            actions = [[15]*8 for _ in range(256)]
        table = packed(8, actions)
        ptr = data if ncase == 0 else data + page - len(table)
        cpu.mem_write(ptr, table)
        for s in range(8):
            def read(raw, p):
                nonlocal count
                trial(cpu, trace, rng, 8, abi == "windows", s, p, raw, ptr, actions)
                count += 1
            for n in [*range(3*k+3), 33, 257, page]:
                raw = rng.randbytes(n)
                if raw:
                    raw = raw[:-1]+b"\xff"
                    cpu.mem_write(buf+page-n, raw)
                read(raw, buf+page-n)
            read(table, ptr)
            raw = bytes(range(256))*2
            cpu.mem_write(buf, raw)
            read(raw, buf)
    print(abi, k, count, "exact traces", flush=True)
    return count


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise ValueError("use the fixed Splendida examples/grouped directory")
    print(cs.__version__, uc.__version__)
    print("total", sum(run(a, k, Path(sys.argv[1]))
                       for a in ("windows", "sysv") for k in range(2, 9)))
