"""Replay this test's trusted emitter in Unicorn. See Random.md."""

import sys

if not sys.flags.isolated:
    raise SystemExit("run with python -IB in an isolated environment with unicorn==2.1.4")

import hashlib
import io
from pathlib import Path
import subprocess

import unicorn as uc
from unicorn import x86_const as x

LENGTHS = (0, 1, 2, 3, 5, 7, 17, 64, 255, 1000, 4096, 4097, 8192)
PROGRAMS = 8
# Pin the complete deterministic sample, including models, before emulation.
SAMPLE = "28d49e14a088d437417bed08b5b424594e77098c23691c274a6c6059c0855809"
PAGE = 4096
CODE, DATA, STACK = 0x100010000, 0x200020000, 0x300030000
RETURN, SP = CODE + PAGE - 1, STACK + 0x808
ARITHMETIC = 0x8D5  # CF, PF, AF, ZF, SF, OF
MASK = (1 << 64) - 1
PRESERVED = "RBX RBP RDI RSI R12 R13 R14 R15 MXCSR".split() + [
    f"XMM{i}" for i in range(16)
]
SCRATCH = "RAX RCX RDX R8 R9 R10 R11".split()
REG = {
    r: getattr(x, "UC_X86_REG_" + r)
    for r in PRESERVED + SCRATCH + ["RFLAGS", "RSP", "RIP"]
}


def require(ok, message):
    if not ok:
        raise AssertionError(message)


def check(expected, got, reads, events):
    for r, v in expected.items():
        changed = got[r] ^ v
        if r == "RFLAGS":
            changed &= ~ARITHMETIC
        require(not changed, f"{r} expected {v:#x}, got {got[r]:#x}")
    require(reads == events, "wrong access sequence, width, address or kind")


def controls(expected, got, reads, events):
    """Corrupt copies of one real observation. Do not alter any guest code."""
    def reject(regs, access):
        try:
            check(expected, regs, reads, access)
        except AssertionError:
            return
        raise AssertionError("missed a changed observation")

    for r in ("RAX", "RDI", "RBX", "R14", "XMM15", "RIP", "RSP", "RFLAGS"):
        mask = 0x400 if r == "RFLAGS" else 1
        reject({**got, r: got[r] ^ mask}, events)
    reject(got, events[:-1])  # missing return-address read
    reject(got, events[:1] + events)  # duplicate first byte
    _, address, _ = events[0]
    for e in ((uc.UC_MEM_READ, address + 1, 1),
              (uc.UC_MEM_READ, address, 2),
              (uc.UC_MEM_WRITE, address, 1)):
        reject(got, [e] + events[1:])


def replay(abi, image, offset, seed, data, want, number, probe):
    n = len(data)
    # Each call gets fresh guest memory. Alternate the end touching a guard.
    cpu = uc.Uc(uc.UC_ARCH_X86, uc.UC_MODE_64)
    start = CODE + offset
    cpu.mem_map(CODE, PAGE, uc.UC_PROT_READ | uc.UC_PROT_EXEC)
    cpu.mem_write(start, image)
    cpu.mem_map(STACK, PAGE, uc.UC_PROT_READ)
    cpu.mem_write(SP, RETURN.to_bytes(8, "little"))
    size = ((n + PAGE - 1) // PAGE) * PAGE
    ptr = DATA if number & 1 else DATA + size - n
    if n:
        cpu.mem_map(DATA, size, uc.UC_PROT_READ)
        cpu.mem_write(ptr, data)

    initial = {}
    for i, r in enumerate(PRESERVED + SCRATCH):
        v = (((33 * number + i + 1) * 0x9E3779B97F4A7C15) & MASK) | (1 << 63)
        initial[r] = v if not r.startswith("XMM") else v | ((v ^ MASK) << 64)
    initial["MXCSR"] = 0x1F80
    initial["RFLAGS"] = 0x202 | (ARITHMETIC if number & 1 else 0)
    initial["RSP"] = SP
    p, length, state = ("RDI", "RSI", "RDX") if abi == 1 else ("RCX", "RDX", "R8")
    initial[p] = ptr
    initial[length] = (initial[length] & ~0xFFFFFFFF) | n
    initial[state] = (initial[state] & ~255) | seed
    cpu.reg_write_batch([(REG[r], v) for r, v in initial.items()])

    events = []

    def memory(_, kind, address, width, _value, _user):
        require(len(events) <= n, "extra memory access")
        events.append((kind, address, width))

    def block(_, address, width, _user):
        require(
            width > 0 and start <= address and address + width <= start + len(image),
            f"block outside image at {address:#x}",
        )

    cpu.hook_add(uc.UC_HOOK_MEM_READ | uc.UC_HOOK_MEM_WRITE, memory)
    cpu.hook_add(uc.UC_HOOK_BLOCK, block)
    # Each input byte traverses the body once. Entry and exit fit one image.
    cpu.emu_start(start, RETURN, count=(n + 1) * len(image), timeout=5_000_000)
    expected = {r: initial[r] for r in PRESERVED + ["RFLAGS"]}
    expected.update(RAX=want, RIP=RETURN, RSP=SP + 8)
    got = dict(zip(expected, cpu.reg_read_batch([REG[r] for r in expected])))
    reads = [(uc.UC_MEM_READ, ptr + i, 1) for i in range(n)]
    reads.append((uc.UC_MEM_READ, SP, 8))
    check(expected, got, reads, events)
    if probe:
        controls(expected, got, reads, events)


def main():
    if len(sys.argv) != 2:
        raise SystemExit("usage: python -IB cross/random_replay.py PATH_TO_TRUSTED_EMITTER")
    require(
        uc.__version__ == "2.1.4" and uc.uc_version()[2] == 0x020104FF,
        "expected Unicorn 2.1.4 bindings and engine",
    )
    emitter = Path(sys.argv[1]).resolve(strict=True)
    payload = subprocess.check_output([str(emitter)], stdin=subprocess.DEVNULL, timeout=60)
    require(hashlib.sha256(payload).hexdigest() == SAMPLE, "unexpected emitter output")
    stream = io.BytesIO(payload)
    samples = [(stream.read(1)[0], stream.read(n)) for n in LENGTHS]
    count = 0
    for profile in (1, 2):
        for abi in (1, 2):
            varied = False
            for i in range(PROGRAMS + 2):
                tag, convention, offset, length = stream.read(4)
                require((tag, convention) == (profile, abi), "unexpected profile or ABI")
                image = stream.read(length)
                for seed, data in samples:
                    want = int.from_bytes(stream.read(8), "little")
                    if i < 2:
                        # The second control flips SETBE to SETA at the same threshold.
                        events = sum((x <= 127) if i == 0 else (x > 127) for x in data)
                        require(want == ((seed << 32) | events), "wrong control model")
                    elif len(data) == LENGTHS[-1]:
                        varied |= (want >> 32) != seed and 0 < (want & 0xFFFFFFFF) < len(data)
                    try:
                        probe = i == 0 and len(data) == 1
                        replay(abi, image, offset, seed, data, want, count, probe)
                    except (AssertionError, uc.UcError) as e:
                        raise AssertionError(
                            f"profile={profile} abi={abi} image={i} "
                            f"length={len(data)} seed={seed}: {e}"
                        ) from e
                    count += 1
            require(varied, "no generated long run with a changed state and both event values")
    require(not stream.read(1), "unexpected trailing data")
    total = 4 * (PROGRAMS + 2) * sum(LENGTHS)
    print(
        f"Unicorn {uc.__version__}: {count} calls, {total} input bytes, "
        "return words, preserved registers, memory traces and controls passed"
    )


if __name__ == "__main__":
    main()
