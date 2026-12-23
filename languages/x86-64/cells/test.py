#!/usr/bin/env python3
"""Tests check.rs on sum.bin and on programs that break one rule each. Then it changes every byte of sum.bin into every other
value. What is still accepted is run in Unicorn from random registers: it has to end, and may only touch its cell.

It needs rustc and Unicorn (pip install unicorn). usage: python3 -BI test.py [ROUNDS]"""
import os, random, subprocess, sys, tempfile
if not __debug__: sys.exit('Run Python without -O.')
from unicorn import *
from unicorn.x86_const import *
HERE = os.path.dirname(os.path.abspath(__file__)); ROUNDS = int(sys.argv[1]) if len(sys.argv) > 1 else 6; good = open(HERE + '/sum.bin', 'rb').read(); R = random.Random(1)
work = tempfile.TemporaryDirectory(); check = work.name + '/check'; subprocess.run(['rustc', '--edition', '2021', '-O', HERE + '/check.rs', '-o', check], check=True)
def accepted(b):
    r = subprocess.run([check], input=b, capture_output=True); assert r.returncode in (0, 1), r; return r.returncode == 0
le = lambda n: (n & 0xffffffff).to_bytes(4, 'little'); h = bytes.fromhex
count = lambda at: h('4983ee01 0f82') + le(-64 - at - 10)
right = {'returns': h('c3'), 'counts and returns': count(0) + h('c3'), 'uses a power': h('40ba01000000') + b'\xe8' + le(-48 - 11) + h('c3'), 'loops and counts': count(0) + b'\xe9' + le(-15), 'the longest way': h('4801c0') * 10666 + h('c3')}
wrong = {
    'nothing': b'', 'an end without a return': h('4801c0'), 'a loop without counting': b'\xe9' + le(-5), 'a call to a place that does not count': b'\xe8' + le(0) + h('c3'),
    'a jump into an instruction': b'\xe9' + le(1) + h('4801c0c3'), 'a jump behind the end': h('0f84') + le(1) + h('c3'), 'a jump to the exit for powers': b'\xe9' + le(-48 - 5), 'a call to the exit that ends it': b'\xe8' + le(-64 - 5) + h('c3'),
    'a count that leads elsewhere': h('4983ee01 0f82') + le(-48 - 10) + h('c3'), 'a count of nothing': h('4983ee00 0f82') + le(-64 - 10) + h('c3'), 'a way that is too long': h('4801c0') * 10667 + h('c3'),
    'a system call': h('0f05c3'), 'an interrupt': h('cd80c3'), 'a jump to a register': h('ffe0'), 'memory from another register': h('488b440800c3'), 'memory from rsp': h('488b442400c3'), 'a second register that is not rcx or rbx': h('498b441700c3'),
    'a segment': h('6448 8b0425 00000000 c3'), 'below the cell': h('498b840f 00ffffff c3'), 'a push': h('50c3'), 'rsp is changed': h('4889c4c3'), 'r15 is changed': h('4989c7c3'), 'r14 is changed': h('4989c6c3'), 'r14 is read': h('4c89f0c3'), 'r15 is read': h('4c89f8c3'),
    'rcx gets 64 bits': h('4889c1c3'), 'rbx gets 64 bits': h('48bb') + bytes(8) + h('c3'), 'bytes behind the end': h('c3cc')}
for name, b in right.items(): assert accepted(b), name
for name, b in wrong.items(): assert not accepted(b), name
print(len(right), 'programs accepted,', len(wrong), 'refused')
CODE, CELL, STACK, SPACE = 0x10000, 0x200000000, 0x600000000, 6 << 30
class Machine:
    def __init__(s):
        s.u = Uc(UC_ARCH_X86, UC_MODE_64); s.u.mem_map(CODE - 4096, 8192); s.u.mem_map(STACK, 65536); s.u.mem_map(CELL, 1 << 16); s.u.mem_map(CELL + 0x10000000, 1 << 16)
        s.u.hook_add(UC_HOOK_MEM_READ | UC_HOOK_MEM_WRITE, s.touched); s.u.hook_add(UC_HOOK_MEM_READ_UNMAPPED | UC_HOOK_MEM_WRITE_UNMAPPED, s.touched); s.u.hook_add(UC_HOOK_INTR, s.fault)
    def touched(s, u, kind, at, size, value, data):
        if not (CELL - 128 <= at and at + size <= CELL + SPACE + 16 or STACK <= at < STACK + 65536): s.bad = hex(at)
        return False
    # 0 is a division that fails
    def fault(s, u, number, data): s.stopped = number in (0, 14) or sys.exit(f'exception {number}'); u.emu_stop()
    def run(s, b, registers, steps):
        """Where it ends: at its caller (-256), at one of the exits (-64, -48), or where the memory or the processor stopped it"""
        s.bad = None; s.stopped = False; s.u.mem_write(CODE - 4096, b'\xf4' * 4096 + b + b'\xf4' * (4096 - len(b))); s.u.ctl_flush_tb()
        for r, v in registers.items(): s.u.reg_write(r, v)
        s.u.reg_write(UC_X86_REG_R15, CELL); s.u.reg_write(UC_X86_REG_R14, steps); s.u.reg_write(UC_X86_REG_RSP, STACK + 65528 - 64); s.u.mem_write(STACK + 65528 - 64, (CODE - 256).to_bytes(8, 'little'))
        try: s.u.emu_start(CODE, CODE - 256, count=(steps + 2) * 200)
        except UcError: s.stopped = True
        at = s.u.reg_read(UC_X86_REG_RIP) - CODE; assert s.bad is None, (b.hex(' '), 'touched', s.bad); return at
free = [UC_X86_REG_RAX, UC_X86_REG_RDX, UC_X86_REG_RSI, UC_X86_REG_RDI, UC_X86_REG_RBP, UC_X86_REG_R8, UC_X86_REG_R9, UC_X86_REG_R10, UC_X86_REG_R11, UC_X86_REG_R12, UC_X86_REG_R13]
def registers():
    v = lambda bits: R.choice([0, 1, 2, 8, 1 << bits - 1, (1 << bits) - 1, 0x10000000, R.getrandbits(bits)]); return {**{r: v(64) for r in free}, UC_X86_REG_RCX: v(32), UC_X86_REG_RBX: v(32), UC_X86_REG_EFLAGS: 2 | R.getrandbits(1)}
m = Machine(); numbers = [R.getrandbits(64) for _ in range(300)]; m.u.mem_write(CELL + 0x10000000, b''.join(n.to_bytes(8, 'little') for n in numbers))
for n in (0, 1, 2, 7, 300): assert m.run(good, {**registers(), UC_X86_REG_RDX: n}, 1000) == -256 and m.u.reg_read(UC_X86_REG_RAX) == sum(numbers[:n]) % 2**64, n
assert m.run(good, {**registers(), UC_X86_REG_RDX: 300}, 300) in (-64, -63), 'it has to stop when its steps are used up'
kept = runs = 0; ends = {'returned': 0, 'left by an exit': 0, 'was stopped by the memory or the processor': 0}
for i in range(len(good)):
    for v in range(256):
        b = good[:i] + bytes([v]) + good[i + 1:]
        if v == good[i] or not accepted(b): continue
        kept += 1
        for _ in range(ROUNDS):
            if m.stopped: m = Machine()                 # the emulator does not forget a fault
            at = m.run(b, registers(), 40); runs += 1; k = 'returned' if at == -256 else 'left by an exit' if -64 <= at < 0 else 'was stopped by the memory or the processor'; ends[k] += 1
            assert k != 'was stopped by the memory or the processor' or m.stopped, (b.hex(' '), 'does not end')
for i in range(len(good)): assert not accepted(good[:i]) or good[:i][-1:] == b'\xc3', i
print(f'{len(good) * 255} changes of one byte: {kept} still accepted, run {runs} times.', ', '.join(f'{v} {k}' for k, v in ends.items())); assert kept > 1000
