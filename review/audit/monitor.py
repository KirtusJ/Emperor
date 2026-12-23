"""The boot monitor in Unicorn with random keys. After every call the firmware leaves anything in all registers it may change.
usage: python3 -I monitor.py KEYS"""
import os,random,sys
from unicorn import *; from unicorn.x86_const import *
code=open(os.path.dirname(os.path.abspath(__file__))+'/../../os/pbos.bin','rb').read(); r=random.Random(3); N=int(sys.argv[1])
class M:  # my own reading of the key table
    def __init__(s): s.a=s.v=0; s.m=[0]*256; s.t='>'
    def key(s,k):
        if k==13: s.t+='\r\n'; return
        if k<32 or k>126: return
        c=chr(k); s.t+=c
        if c in '0123456789ABCDEF': s.v=(s.v<<4|int(c,16))&255
        elif c==':': s.a=s.v
        elif c=='.': s.m[s.a]=s.v; s.a=s.a+1&255
        elif c=='/': s.t+='%02X '%s.m[s.a]; s.a=s.a+1&255
        elif c=='=': s.t+='%04X '%sum(s.m)
for cs,ip in((0,0x7c00),(0x7c0,0)):
    u=Uc(UC_ARCH_X86,UC_MODE_16); u.mem_map(0,1<<20); u.mem_write(0,bytes(r.randrange(256) for _ in range(1<<16))); u.mem_write(0x7c00,code); before=bytes(u.mem_read(0,1<<16)); m=M(); out=[]; keys=[]; low=[0x7c00]; bad=[]; n=[0]
    regs=[UC_X86_REG_BX,UC_X86_REG_CX,UC_X86_REG_SI,UC_X86_REG_DI,UC_X86_REG_BP,UC_X86_REG_ES]
    def intr(u,no,_):
        ax=u.reg_read(UC_X86_REG_AX); sp=u.reg_read(UC_X86_REG_SP); low[0]=min(low[0],sp)
        for x in regs: u.reg_write(x,r.randrange(65536))
        if no==0x16:
            assert ax>>8==0
            if bytes(u.mem_read(0x7e00,256))!=bytes(m.m) or ''.join(out)!=m.t: bad.append((list(keys[-5:]),''.join(out)[-30:],m.t[-30:])); u.emu_stop(); return
            if len(m.t)>5000: m.t=''; out.clear()
            if n[0]>=N: u.emu_stop(); return
            n[0]+=1; k=r.choice([r.randrange(256),ord(r.choice('0123456789ABCDEF:./=\r')),ord(r.choice('0123456789ABCDEF:./'))]); keys.append(k); m.key(k); u.reg_write(UC_X86_REG_AX,r.randrange(256)<<8|k)
        elif no==0x10: assert ax>>8==14; out.append(chr(ax&255)); u.reg_write(UC_X86_REG_AX,r.randrange(65536))
        else: raise SystemExit('int %x'%no)
        # carry and other flags are whatever the firmware leaves
        u.reg_write(UC_X86_REG_EFLAGS,0x202|r.choice([0,1,0x40,0x80,0x10,0xd5]))
    def wr(u,t,a,s,v,_):
        if not(0x7e00<=a<0x7f00 or 0x7b00<=a<0x7c00): bad.append(('write',hex(a)))
    u.hook_add(UC_HOOK_INTR,intr); u.hook_add(UC_HOOK_MEM_WRITE,wr)
    for x in regs+[UC_X86_REG_AX,UC_X86_REG_DX,UC_X86_REG_SP]: u.reg_write(x,r.randrange(65536))
    u.reg_write(UC_X86_REG_SS,0x1000); u.reg_write(UC_X86_REG_DS,0x2345); u.reg_write(UC_X86_REG_CS,cs)
    try: u.emu_start(cs*16+ip,0)
    except UcError as e: bad.append(str(e))
    a=bytes(u.mem_read(0,1<<16)); ch=[i for i in range(1<<16) if a[i]!=before[i] and not 0x7e00<=i<0x7f00]
    print(f'entry {cs:x}:{ip:x}: {n[0]} keys, problems {bad[:3]}, lowest stack {low[0]:x}, changed outside the page {min(ch,default=0):x}..{max(ch,default=0):x}')
    if bad: sys.exit(1)
