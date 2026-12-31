#!/usr/bin/env python3
"""Tests check.rs in five ways: programs that follow the rules or break one, random jumps judged a second time by another method,
every byte of sum.bin changed into every other value, what a chain of returns costs, and processor.rs, where the processor judges
every accepted instruction. What is still accepted after a change is run in Unicorn from random registers: it has to end, and may
only touch its cell. In the end faults are put into check.rs, and each has to be noticed.

It needs rustc and Unicorn (pip install unicorn), and for processor.rs Linux on x86-64. usage: python3 -BI test.py [ROUNDS]"""
import os, platform, random, subprocess, sys, tempfile
if not __debug__: sys.exit('Run Python without -O.')
from unicorn import *
from unicorn.x86_const import *
HERE = os.path.dirname(os.path.abspath(__file__)); ROUNDS = int(sys.argv[1]) if len(sys.argv) > 1 else 6; good = open(HERE + '/sum.bin', 'rb').read(); R = random.Random(1)
work = tempfile.TemporaryDirectory(); LINUX = (platform.system(), platform.machine()) == ('Linux', 'x86_64')
def build(name, text):
    """check.rs, or another text in its place, and processor.rs with it"""
    d = f'{work.name}/{name}'; os.mkdir(d); open(d + '/check.rs', 'w').write(text); open(d + '/processor.rs', 'w').write(open(HERE + '/processor.rs').read())
    for f in ('check', 'processor')[:1 + LINUX]: subprocess.run(['rustc', '--edition', '2021', '-O', '-Awarnings', f'{d}/{f}.rs', '-o', f'{d}/{f}'], check=True)
    return d
rust = open(HERE + '/check.rs').read(); own = build('own', rust)
def accepted(b, d=None):
    r = subprocess.run([(d or own) + '/check'], input=b, capture_output=True); assert r.returncode in (0, 1), r; return r.returncode == 0
le = lambda n: (n & 0xffffffff).to_bytes(4, 'little'); h = bytes.fromhex
count = lambda at: h('4983ee01 0f82') + le(-64 - at - 10)
right = {'returns': h('c3'), 'counts and returns': count(0) + h('c3'), 'uses a power': h('40ba01000000') + b'\xe8' + le(-48 - 11) + h('c3'), 'loops and counts': count(0) + b'\xe9' + le(-15), 'the longest way': h('4801c0') * 10666 + h('c3'), 'a way of exactly 32,000 bytes': h('4801c0') * 10665 + h('4083c108') + h('c3'), 'the longest way with a call at its end': h('4801c0') * 10664 + b'\xe8' + le(1) + h('c3') + h('4983ee01 0f82') + le(-64 - 31998 - 10) + h('c3')}
far = (h('4801c0') * 10000 + h('c3')) * 3; right['jumps over 90,003 bytes'] = count(0) + b'\xe9' + le(len(far)) + far + count(15 + len(far)) + b'\xe9' + le(-(30 + len(far)))
wrong = {
    'nothing': b'', 'an end without a return': h('4801c0'), 'a loop without counting': b'\xe9' + le(-5), 'a call to a place that does not count': b'\xe8' + le(0) + h('c3'),
    'a jump into an instruction': b'\xe9' + le(1) + h('4801c0c3'), 'a jump behind the end': h('0f84') + le(1) + h('c3'), 'a jump to the exit for powers': b'\xe9' + le(-48 - 5), 'a call to the exit that ends it': b'\xe8' + le(-64 - 5) + h('c3'),
    'a count that leads elsewhere': h('4983ee01 0f82') + le(-48 - 10) + h('c3'), 'a count that goes on without steps': h('4983ee01 0f82') + le(0) + h('c3'), 'a count that starts again without steps': h('4983ee01 0f82') + le(-10) + h('c3'), 'a count of nothing': h('4983ee00 0f82') + le(-64 - 10) + h('c3'), 'a way that is too long': h('4801c0') * 10667 + h('c3'),
    'a way of 32,001 bytes': h('4801c0') * 10664 + h('4083c108') * 2 + h('c3'), 'a long way and then a short one to the same place': h('4801c0') * 6667 + h('0f84') + le(8) + h('c3') + h('0f84') + le(1) + h('c3') + h('4801c0') * 4000 + h('c3'), 'a jump at the very end of the longest way': h('4801c0') * 10665 + b'\xe9' + le(1) + h('c3') + h('4801c0c3'), 'a system call': h('0f05c3'), 'an interrupt': h('cd80c3'), 'a jump to a register': h('ffe0'), 'memory from another register': h('488b440800c3'), 'memory from rsp': h('488b442400c3'), 'a second register that is not rcx or rbx': h('498b441700c3'),
    'a segment': h('6448 8b0425 00000000 c3'), 'below the cell': h('498b840f 00ffffff c3'), 'a push': h('50c3'), 'rsp is changed': h('4889c4c3'), 'r15 is changed': h('4989c7c3'), 'r14 is changed': h('4989c6c3'), 'r14 is read': h('4c89f0c3'), 'r15 is read': h('4c89f8c3'),
    'rcx gets 64 bits': h('4889c1c3'), 'rbx gets 64 bits': h('48bb') + bytes(8) + h('c3'), 'bytes behind the end': h('c3cc'), 'an instruction that is not in the list': h('4883d801c3')}
def rules(d):
    for name, b in right.items(): assert accepted(b, d), name
    for name, b in wrong.items(): assert not accepted(b, d), name
    for k in range(256):
        for first in ('', '40b801000000'): c = h(first + '4983ee%02x 0f82' % k); assert accepted(c + le(-64 - len(c) - 4) + b'\xe9' + le(-len(c) - 9), d) == (1 <= k <= 127), ('a loop with a count of', k)
        assert accepted(bytes([0x0f, k]) + le(0) + h('c3'), d) == (0x80 <= k <= 0x8f), ('a jump with', hex(k))
rules(own); print(len(right), 'programs accepted,', len(wrong), 'refused')
# ---- Jumps and ways, judged again. The receiver goes through the code once, forward. This looks back from the end for the longest way.
def judge(items):
    """items: (kind, bytes, target). A target is the number of an item, 'inside' one, or an exit"""
    ok = bool(items) and items[-1][0] in ('ret', 'jmp'); longest = [0] * (len(items) + 1)
    for i in reversed(range(len(items))):
        kind, n, to = items[i]; after = 0 if kind in ('ret', 'jmp', 'count') else longest[i + 1]
        if to in ('stop', 'power'): ok &= (to == 'power') == (kind == 'call')
        elif to is not None:
            lands = to != 'inside' and to < len(items); ok &= lands
            if lands and (to <= i or kind == 'call'): ok &= items[to][0] == 'count'
            elif lands: after = max(after, longest[to])
        longest[i] = n + after
    return ok and max(longest) <= 32000
def draw(size):
    items = []
    for i in range(size):
        k = R.choice(['plain'] * 4 + ['count', 'count', 'jmp', 'jcc', 'jcc', 'call', 'ret']) if i < size - 1 else R.choice(['ret', 'ret', 'jmp', 'jcc'])
        n = {'plain': 3 * R.choice([1, 1, 2, R.randrange(1, 3000), 32000 // 3 // R.randrange(1, 5) - R.randrange(8)]), 'count': R.choice([10, 16]), 'jmp': 5, 'jcc': 6, 'call': 5, 'ret': 1}[k]; to = None
        if k in ('jmp', 'jcc', 'call'):
            counts = [j for j in range(i) if items[j][0] == 'count']
            to = R.choice([None] * 6 + ['stop' if k != 'call' else 'power'] * 2 + ['stop', 'power', 'inside', 'any', 'any']) or (R.choice(counts) if counts and R.random() < .5 else 'later')
            if to == 'any': to = R.randrange(size + 1)
        items.append([k, n, to])
    for i, x in enumerate(items):                       # calls need a count and jumps a place further on
        if x[2] == 'later': c = [j for j in range(i + 1, size) if x[0] != 'call' or items[j][0] == 'count']; x[2] = R.choice(c) if c else ('power' if x[0] == 'call' else 'stop')
    return items
def code(items):
    at = [0]
    for x in items: at.append(at[-1] + x[1])
    b = b''
    for i, (k, n, to) in enumerate(items):
        t = {'stop': -64, 'power': -48}.get(to, at[to] if isinstance(to, int) else at[i] + R.randrange(1, n) if to == 'inside' else None)
        b += {'plain': lambda: h('4801c0') * (n // 3), 'ret': lambda: h('c3'), 'count': lambda: h('40b801000000' if n == 16 else '') + h('4983ee01 0f82') + le(-64 - at[i + 1]),
              'jmp': lambda: b'\xe9' + le(t - at[i + 1]), 'jcc': lambda: h('0f84') + le(t - at[i + 1]), 'call': lambda: b'\xe8' + le(t - at[i + 1])}[k]()
    return b
def ways(d, times):
    seen = [0, 0]
    for _ in range(times): p = draw(R.randrange(1, 14)); v = judge(p); assert accepted(code(p), d) == v, (p, 'the second judge says', v); seen[v] += 1
    assert min(seen) > times // 10, seen; return seen
seen = ways(own, 6000); print(sum(seen), 'programs of random jumps judged a second time:', seen[1], 'accepted,', seen[0], 'refused')
CODE, CELL, STACK, SPACE = 0x10000, 0x200000000, 0x600000000, 6 << 30
class Machine:
    def __init__(s):
        s.u = Uc(UC_ARCH_X86, UC_MODE_64); s.u.mem_map(CODE - 4096, 45056); s.u.mem_map(STACK, 65536); s.u.mem_map(CELL, 1 << 16); s.u.mem_map(CELL + 0x10000000, 1 << 16)
        s.u.hook_add(UC_HOOK_MEM_READ | UC_HOOK_MEM_WRITE, s.touched); s.u.hook_add(UC_HOOK_MEM_READ_UNMAPPED | UC_HOOK_MEM_WRITE_UNMAPPED, s.touched); s.u.hook_add(UC_HOOK_INTR, s.fault)
    def touched(s, u, kind, at, size, value, data):
        if not (CELL - 128 <= at and at + size <= CELL + SPACE + 16 or STACK <= at < STACK + 65536): s.bad = hex(at)
        return False
    # 0 is a division that fails
    def fault(s, u, number, data): s.stopped = number in (0, 14) or sys.exit(f'exception {number}'); u.emu_stop()
    def run(s, b, registers, steps, most=None):
        """Where it ends: at its caller (-256), at one of the exits (-64, -48), or where the memory or the processor stopped it"""
        s.bad = None; s.stopped = False; s.u.mem_write(CODE - 4096, b'\xf4' * 4096 + b + b'\xf4' * ((4096 if len(b) < 4096 else 40960) - len(b))); s.u.ctl_flush_tb()
        for r, v in registers.items(): s.u.reg_write(r, v)
        s.u.reg_write(UC_X86_REG_R15, CELL); s.u.reg_write(UC_X86_REG_R14, steps); s.u.reg_write(UC_X86_REG_RSP, STACK + 65528 - 64); s.u.mem_write(STACK + 65528 - 64, (CODE - 256).to_bytes(8, 'little'))
        try: s.u.emu_start(CODE, CODE - 256, count=most or (steps + 2) * 200)
        except UcError: s.stopped = True
        at = s.u.reg_read(UC_X86_REG_RIP) - CODE; assert s.bad is None, (b.hex(' '), 'touched', s.bad); return at
free = [UC_X86_REG_RAX, UC_X86_REG_RDX, UC_X86_REG_RSI, UC_X86_REG_RDI, UC_X86_REG_RBP, UC_X86_REG_R8, UC_X86_REG_R9, UC_X86_REG_R10, UC_X86_REG_R11, UC_X86_REG_R12, UC_X86_REG_R13]
def registers():
    v = lambda bits: R.choice([0, 1, 2, 8, 1 << bits - 1, (1 << bits) - 1, 0x10000000, R.getrandbits(bits)]); return {**{r: v(64) for r in free}, UC_X86_REG_RCX: v(32), UC_X86_REG_RBX: v(32), UC_X86_REG_EFLAGS: 2 | R.getrandbits(1)}
m = Machine(); numbers = [R.getrandbits(64) for _ in range(300)]; m.u.mem_write(CELL + 0x10000000, b''.join(n.to_bytes(8, 'little') for n in numbers))
for n in (0, 1, 2, 7, 300): assert m.run(good, {**registers(), UC_X86_REG_RDX: n}, 1000) == -256 and m.u.reg_read(UC_X86_REG_RAX) == sum(numbers[:n]) % 2**64, n
assert m.run(good, {**registers(), UC_X86_REG_RDX: 300}, 300) in (-64, -63), 'it has to stop when its steps are used up'
# Between two counts can lie more than 32,000 bytes: here 50 calls have counted, and then each runs its rest.
body = h('4801c0') * 10661; f = h('41b832000000') + b'\xe8' + le(1) + h('c3'); f += h('4983ee01 0f82') + le(-64 - 22) + h('4983e801 0f8405000000') + b'\xe8' + le(-25) + body + h('c3')
assert accepted(f); bytes_ = [0, 0]
def block(u, at, size, data): bytes_[u.reg_read(UC_X86_REG_R14) == 950] += size
long = Machine(); long.u.hook_add(UC_HOOK_BLOCK, block); assert long.run(f, registers(), 1000, 1 << 20) == -256
assert long.u.reg_read(UC_X86_REG_R14) == 950 and 32000 * 49 < bytes_[1] and sum(bytes_) <= 51 * 32016, bytes_
print(f'a chain of returns: 50 steps, then {bytes_[1]:,} bytes without one. {sum(bytes_):,} in all, and 51 * 32,016 are the limit')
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
def processor(d, *a):
    if LINUX: r = subprocess.run([d + '/processor', *a], capture_output=True, text=True); assert r.returncode == 0, r; return r.stdout.strip()
processor(own, '3', 'any'); print(processor(own, '3'))
# ---- Would these tests notice a mistake in the receiver?
faults = [('!(wide && (r == RCX || r == RBX))', '!(wide && r == RCX)'), ('r != RSP && r != R14 && r != R15', 'r != RSP && r != R14'), ('0x0f | 0x1f | 0x27)', '0x0f | 0x1f | 0x27 | 0x2f)'), ('rex & 1 == 0 || !matches', '!matches'),
          (' || m >> 6 == 2 && imm(at + 2)? < 0', ''), ("(0, false, 0xc1) => plain(end + 1,", "(0, false, 0xc1) => plain(end,"), ('0x44 => 3, 0x84 => 6', '0x44 => 3, 0x84 => 5'), ('free(base) &&', ''), ('(0, false, 0x89) => plain(end, free(r)),', '(0, false, 0x89) => plain(end, true),'), ('(0x66, true, 0x6e) => plain(end, !wide && free(b))', '(0x66, true, 0x6e) => plain(end, !wide)'), ('matches!(g, 0 | 1 | 4..=6)', 'matches!(g, 0 | 1 | 3..=6)'),
          ('0xee, 1..=127, 0x0f, 0x82, ..] => return Some((10', '0xee, 0..=127, 0x0f, 0x82, ..] => return Some((10'), ('_ if kind == Kind::Charge => false,', ''), ('if last != Kind::End', 'if last == Kind::Charge'), ('*m = (*m).max(base + way);', '*m = base + way;'), ('if way > LONGEST', 'if way > LONGEST + 1'),
          ('|| *m >= COUNT', '|| *m != 0'), ('if forward && !call && *m != 0', 'if forward && *m != 0'), ('to == STOP && !call || to == POWER && call', 'to == STOP || to == POWER'), ('if kind != Kind::Plain {\n            way = 0;', 'if kind != Kind::Plain || target.is_some() {\n            way = 0;')]
by = {}
for i, (old, new) in enumerate(faults):
    assert rust.count(old) == 1, old; d = build(f'fault{i}', rust.replace(old, new)); found = None
    for name, test in (('rules', lambda: rules(d)), ('ways', lambda: ways(d, 3000)), ('processor', lambda: processor(d, '3', 'any'))):
        try: test()
        except AssertionError: found = name; break
    if found is None and LINUX: sys.exit(f'nothing notices this fault: {old} -> {new}')
    by[found] = by.get(found, 0) + 1
print(len(faults), 'faults put into the receiver, noticed by', by)
