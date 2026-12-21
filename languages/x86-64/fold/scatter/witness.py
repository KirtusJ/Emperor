"""Optional disassembly check using Capstone 5, independent of the two Rust decoders.

This checks instruction and operand layouts. It does not assign meanings to
the variable body or permit executing a supplied file.
"""

from capstone import Cs, CS_ARCH_X86, CS_MODE_64, CS_AC_WRITE
from capstone.x86 import X86_OP_REG, X86_OP_MEM, X86_OP_IMM

LEG = {'eflags': 'rflags'}
for f, ns in {'rax':'rax eax ax al ah', 'rcx':'rcx ecx cx cl ch',
              'rdx':'rdx edx dx dl dh', 'rbx':'rbx ebx bx bl bh',
              'rsp':'rsp esp sp spl', 'rbp':'rbp ebp bp bpl',
              'rsi':'rsi esi si sil', 'rdi':'rdi edi di dil'}.items():
    for n in ns.split(): LEG[n] = f

def fam(n):
    if n in LEG: return LEG[n]
    return n.rstrip('dwb') if n[0] == 'r' and n[1:2].isdigit() else n

VOL = {'rax', 'rcx', 'rdx', 'r8', 'r9', 'r10', 'r11', 'rflags'}
BODY = {'r8', 'r10', 'r11'}
LOGIC = {'mov', 'and', 'or', 'xor', 'neg', 'cmp'}
EMIT = {b'\x44\x01\xc0': 'r8d', b'\x44\x01\xd0': 'r10d', b'\x44\x01\xd8': 'r11d'}
F = lambda disp, size: ('rcx', None, 1, disp, size)      # frame field operand

def sig(i):                      # format-independent instruction signature
    r = [i.mnemonic]
    for o in i.operands:
        if o.type == X86_OP_REG: r.append(i.reg_name(o.reg))
        elif o.type == X86_OP_IMM: r.append(o.imm)
        elif o.type == X86_OP_MEM:
            x = i.reg_name(o.mem.index) if o.mem.index else None
            b = i.reg_name(o.mem.base) if o.mem.base else None
            r.append((b, x, o.mem.scale if x else 1, o.mem.disp, o.size))
            if o.mem.segment: r.append('seg')
        else: r.append('?')
    return tuple(r)

def check(code, sysv, base=0x1000):
    """Return (errs, notes); accept only when errs == []."""
    try: return _check(bytes(code), sysv, base)
    except Exception as x: return [f'witness aborted, fail closed: {x!r}'], []

def _check(code, sysv, base):
    md = Cs(CS_ARCH_X86, CS_MODE_64); md.detail = True
    I = list(md.disasm(code, base)); errs, notes = [], []; E = errs.append
    if not I or sum(i.size for i in I) != len(code): return ['decode gap/desync'], notes
    S = [sig(i) for i in I]; A = [i.address for i in I]
    if code[:4] != b'\xf3\x0f\x1e\xfa' or I[0].size != 4: E('missing ENDBR64')
    h = 2 if sysv else 1                 # xor edx,edx
    P, t = h + 5, len(I) - 14            # pass label, done label
    R = P + 6                            # round label
    adds = [k for k, i in enumerate(I) if i.mnemonic == 'add']
    if len(adds) != 1 or bytes(I[adds[0]].bytes) not in EMIT:
        return errs + ['need exactly one ADD, and it must be a typed emitter'], notes
    a = adds[0]; e = EMIT[bytes(I[a].bytes)]; g = a - 8
    if not (R + 3 <= g and a + 1 <= t - 3):
        return errs + ['layout bounds: guard/emitter not inside round'], notes
    CAP, N = F(16, 4), F(20, 4)
    exp = {h: ('xor', 'edx', 'edx'),
           h + 1: ('mov','eax',N), h + 2: ('cmp','eax', CAP),
           h + 3: ('ja', A[P]), h + 4: ('mov','rdx',F(8,8)),
           P + 4: ('cmp', 'r9d', N), P + 5: ('jae', A[t]),
           R: ('lfence',), R + 1: ('mov', 'r8', F(0, 8)),
           R + 2: ('movzx', 'r8d', ('r8', 'r9', 1, 0, 1)),
           g: ('test', 'rdx', 'rdx'), g + 1: ('je', A[a]),
           g + 2: ('test', e, e), g + 3: ('je', A[a]),
           g + 4: ('cmp', 'eax', CAP), g + 5: ('jae', A[a]),
           g + 6: ('lfence',), g + 7: ('mov', ('rdx', 'rax', 4, 0, 4), 'r9d'),
           a: ('add', 'eax', e),
           t - 3: ('inc', 'r9d'), t - 2: ('cmp', 'r9d', N), t - 1: ('jb', A[R])}
    if sysv: exp[1] = ('mov', 'rcx', 'rdi')
    tail = [('test', 'rdx', 'rdx'), ('jne', A[t + 11]), ('test', 'eax', 'eax'),
            ('je', A[t + 11]), ('cmp', 'eax', CAP), ('ja', A[t + 9]),
            ('mov', 'rdx', F(8, 8)), ('test', 'rdx', 'rdx'), ('jne', A[P]),
            ('bts', 'rax', 63), ('ret',),
            ('shl', 'r10', 32), ('or', 'rax', 'r10'), ('ret',)]
    exp.update({t + j: s for j, s in enumerate(tail)})
    for k, s in sorted(exp.items()):
        if S[k] != s: E(f'{A[k]:#x} expected {s}, got {S[k]}')
    reset = [('xor', 'eax', 'eax'), ('xor', 'r9d', 'r9d'),
             ('movzx', 'r10d', F(24, 1)), ('xor', 'r11d', 'r11d')]
    if sorted(map(repr, S[P:P + 4])) != sorted(map(repr, reset)):
        E(f'per-pass reset block wrong: {S[P:P + 4]}')
    scaf = set(exp) | {0} | set(range(P, P + 4))
    body = [k for k in range(len(I)) if k not in scaf]   # all lie inside the round
    for k in body:
        i, m = I[k], I[k].mnemonic
        if m not in LOGIC and not (m.startswith('set') and len(m) <= 5):
            E(f'{A[k]:#x} body mnemonic {m} not allowed')
        for o in i.operands:
            if o.type == X86_OP_IMM: continue
            if o.type != X86_OP_REG or o.size not in (1, 4) or \
               fam(i.reg_name(o.reg)) not in BODY:
                E(f'{A[k]:#x} body operand not r8/r10/r11 byte|dword: {i.op_str}')
    # independent cross-check from Capstone access data (not from the template)
    seen = {'rdi' if sysv else 'rcx', 'rsp'}
    for k, i in enumerate(I):
        rd, wr = i.regs_access()
        rd = {fam(i.reg_name(r)) for r in rd} - {'rip'}
        wr = {fam(i.reg_name(r)) for r in wr} - {'rip'}
        s = S[k]
        if s[0] in ('xor', 'sub') and len(s) == 3 and s[1] == s[2] and \
           isinstance(s[1], str): rd -= {fam(s[1])}      # zeroing idiom: no true read
        if s[0] != 'ret':
            if wr - VOL: E(f'{A[k]:#x} writes {sorted(wr - VOL)}')
            if {'rsp', 'rbp'} & (rd | wr): E(f'{A[k]:#x} touches stack regs')
        if 'rcx' in wr and not (sysv and k == 1): E(f'{A[k]:#x} rewrites frame ptr')
        if 'rdx' in wr and k not in (h, h + 4, t + 6): E(f'{A[k]:#x} stray rdx write')
        if rd - seen - {'rflags'}:
            E(f'{A[k]:#x} reads {sorted(rd - seen)} with no earlier write')
        seen |= wr
    mw = [k for k, i in enumerate(I) for o in i.operands
          if o.type == X86_OP_MEM and o.access & CS_AC_WRITE]
    if mw != [g + 7]: E(f'memory-writing operands at {mw}, need only the guarded store')
    nb = sum(I[k].size for k in body) + 3
    if not 6 <= nb <= 114: E(f'typed body size {nb} outside 6..114')
    return errs, notes

if __name__ == "__main__":
    import sys
    from pathlib import Path

    if len(sys.argv) != 1:
        raise SystemExit("usage: python witness.py")
    for abi in ("windows", "sysv"):
        for tag in ("lines", "gzip", "pixel"):
            file = Path(__file__).with_name("examples") / f"{tag}-{abi}.ew01"
            data = file.read_bytes()
            errors, notes = check(data, abi == "sysv")
            if errors or notes:
                raise ValueError((file.name, errors, notes))
            # A substitute store width, skipped fence, wrong ABI and interior
            # branch target must all fail this witness, even before execution.
            for old, new in ((b"\x44\x89\x0c\x82", b"\x44\x88\x0c\x82"),
                             (b"\x0f\xae\xe8", b"\x90\x90\x90"),
                             (b"\x73\x07", b"\x73\x08")):
                if not check(data.replace(old, new, 1), abi == "sysv")[0]:
                    raise ValueError((file.name, old))
            if not check(data, abi != "sysv")[0]:
                raise ValueError((file.name, "ABI"))
            print(file.name, "decoded and challenged")
