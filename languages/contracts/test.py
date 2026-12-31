#!/usr/bin/env python3
"""The receiver against damaged and changed modules. Needs rustc and `pip install unicorn`. usage: python3 -BI test.py
1. The two examples are accepted. 2. Turning over any bit of the file is noticed. 3. Every byte of the machine code becomes every
other value, with a new fingerprint. What is still accepted runs in Unicorn: it must stay inside its array and end."""
import hashlib, os, subprocess, sys, tempfile
here = os.path.dirname(os.path.abspath(__file__)); d = tempfile.mkdtemp()
subprocess.check_call(["rustc", "--edition", "2021", "-O", here + "/receiver.rs", "-o", d + "/receiver"])
def ask(b): return subprocess.run([d + "/receiver"], input=b, stderr=subprocess.DEVNULL).returncode
for name in ("sum", "sum-arm64"):
    b = open(f"{here}/{name}.canary", "rb").read()
    assert ask(b) == 0, name
    for i in range(len(b)):
        for k in range(8):
            c = bytearray(b); c[i] ^= 1 << k
            assert ask(bytes(c)) == 1, (name, i, k)
print("two examples accepted, every single changed bit refused")
b = open(here + "/sum.canary", "rb").read()
# The code: the longest run that starts with the bytes the notes in README.md show.
at = b.index(bytes.fromhex("4885f6")); n = b[at - 2] & 127 | b[at - 1] << 7
code = b[at:at + n]
from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_64, UC_HOOK_MEM_READ, UC_HOOK_MEM_WRITE
import unicorn.x86_const as X
taken = runs = 0
def run(code, count):
    u = Uc(UC_ARCH_X86, UC_MODE_64)
    for page in (0x100000, 0x200000, 0x300000): u.mem_map(page, 0x2000)
    a, sp = 0x202000 - 4 * count, 0x301000
    u.mem_write(0x100000, code); u.mem_write(a, bytes(range(1, 256)) [:4 * count] if count < 60 else os.urandom(4 * count)); u.mem_write(sp, (0x101000).to_bytes(8, "little"))
    for i in range(16): u.reg_write([X.UC_X86_REG_RAX, X.UC_X86_REG_RCX, X.UC_X86_REG_RDX, X.UC_X86_REG_RBX, X.UC_X86_REG_RBP, X.UC_X86_REG_R8, X.UC_X86_REG_R9, X.UC_X86_REG_R10, X.UC_X86_REG_R11, X.UC_X86_REG_R12, X.UC_X86_REG_R13, X.UC_X86_REG_R14, X.UC_X86_REG_R15][i % 13], 0x1111111111111111 * (i % 13 + 1))
    u.reg_write(X.UC_X86_REG_RDI, a); u.reg_write(X.UC_X86_REG_RSI, count); u.reg_write(X.UC_X86_REG_RSP, sp)
    out = []
    def seen(u, kind, where, size, value, _):
        inside = a <= where and where + size <= a + 4 * count and kind == 16 or sp - 128 <= where and where + size <= sp + 8
        if not inside: out.append((hex(where), size))
    u.hook_add(UC_HOOK_MEM_READ | UC_HOOK_MEM_WRITE, seen)
    u.emu_start(0x100000, 0x101000, count=100000)
    assert not out, out
    assert u.reg_read(X.UC_X86_REG_RIP) == 0x101000 and u.reg_read(X.UC_X86_REG_RSP) == sp + 8, "did not come back"
    return u.reg_read(X.UC_X86_REG_RAX)
assert run(code, 3) == sum(int.from_bytes(bytes(range(1, 256))[4 * i:4 * i + 4], "little") for i in range(3))
for i in range(n):
    for v in range(256):
        if v == code[i]: continue
        c = bytearray(b[:-32]); c[at + i] = v
        c = bytes(c) + hashlib.sha256(bytes(c)).digest()
        if ask(c) != 0: continue
        taken += 1
        for count in (0, 1, 7, 8, 9, 33, 100):
            try: run(c[at:at + n], count)
            except (UcError, AssertionError) as e: sys.exit(f"byte {i} = {v:02x}, {count} numbers: {e}")
            runs += 1
print(f"{n * 255} changed programs, {taken} still accepted, {runs} runs in Unicorn, all inside their memory")
