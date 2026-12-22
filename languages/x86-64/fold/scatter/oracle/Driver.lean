import X86.Program

/- Optional external differential test. A predecoded program follows RIP
   in X86.stepP. Code pages and instruction fetch are not modeled. -/
open X86

def runFuel (p : Program) (store : Val) : Nat → Cpu → Nat → Cpu × Nat
  | 0, s, w => (s, w)
  | fuel + 1, s, w =>
    if s.rip == 8192 || s.stopped then (s,w)
    else runFuel p store fuel (stepP p s) (if s.rip == store then w+1 else w)

def inputBase : Val := 16384
def outputBase : Val := 32768
def frame : Val := 12288
def stack : Val := 65544
def canary : Val := 3735928559

def trial (p : Program) (store : Val) (sys : Bool) (seed : Nat) (bs : List Nat)
    (room : Nat) (indices : List Nat) (carry : Nat) : Bool := Id.run do
  let mut s : Cpu := {rip := 4096}
  for reg in [GPR.rax,.r8,.r9,.r10,.r11,.rdx,.rcx] do
    s := s.setReg .q reg 18446744073709551615
  -- Distinct full-width values expose clearing, truncation and swaps.
  -- The SysV argument below takes precedence over the RDI sentinel.
  let sentinels : List (GPR × Val) :=
    [(.rbx, 0xbbbbbbbbbbbbbbbb), (.rbp, 0xb0b0b0b0b0b0b0b0),
      (.rsi, 0x5151515151515151), (.rdi, 0xd1d1d1d1d1d1d1d1),
      (.r12, 0x1212121212121212), (.r13, 0x1313131313131313),
      (.r14, 0x1414141414141414), (.r15, 0x1515151515151515)]
  for (reg, value) in sentinels do
    s := s.setReg .q reg value
  s := s.setReg .q (if sys then .rdi else .rcx) frame
  s := s.setReg .q .rsp stack
  s := s.writeMem .q stack 8192
  s := s.writeMem .q frame inputBase
  s := s.writeMem .q (frame+8) outputBase
  s := s.writeMem .d (frame+16) (BitVec.ofNat 64 room)
  s := s.writeMem .d (frame+20) (BitVec.ofNat 64 bs.length)
  s := s.writeMem .b (frame+24) (BitVec.ofNat 64 seed)
  for (b,i) in bs.zipIdx do
    s := s.writeMem .b (inputBase + BitVec.ofNat 64 i) (BitVec.ofNat 64 b)
  for i in [:room+2] do
    s := s.writeMem .d (outputBase - 4 + BitVec.ofNat 64 (4*i)) canary
  let (t,w) := runFuel p store (64+100*bs.length) s 0
  let short := decide (indices.length > room)
  let wanted := if short then [] else indices
  let word := (if short then 2^63 else carry*2^32) + indices.length
  if t.stopped || t.rip != 8192 || t.getReg .q .rsp != stack+8 ||
      (t.getReg .q .rax).toNat != word || w != wanted.length then return false
  for reg in [GPR.rbx,.rbp,.rsi,.rdi,.r12,.r13,.r14,.r15] do
    if t.getReg .q reg != s.getReg .q reg then return false
  for i in [:room+2] do
    let a := outputBase - 4 + BitVec.ofNat 64 (4*i)
    let target := if i == 0 then canary else
      match wanted[i-1]? with
      | some j => BitVec.ofNat 64 j
      | none => canary
    if t.readMem .d a != target then return false
  for i in [:25] do
    let a := frame + BitVec.ofNat 64 i
    if t.readMem .b a != s.readMem .b a then return false
  for i in [:bs.length] do
    let a := inputBase + BitVec.ofNat 64 i
    if t.readMem .b a != s.readMem .b a then return false
  return true

-- An empty scan may clear a scratch register. Clearing any preserved
-- register must fail the same trial, even with the right result and stack.
private def zeroReg (r : GPR) : Program :=
  ⟨[(4096, ⟨.mov .q (.reg .rax) (.imm 0), 7⟩),
    (4103, ⟨.mov .q (.reg r) (.imm 0), 7⟩),
    (4110, ⟨.ret, 1⟩)]⟩

private def registerControls : Bool := Id.run do
  for sys in [true, false] do
    unless trial (zeroReg .r8) 0 sys 0 [] 0 [] 0 do return false
    for reg in [GPR.rbx,.rbp,.rsi,.rdi,.r12,.r13,.r14,.r15] do
      if trial (zeroReg reg) 0 sys 0 [] 0 [] 0 then return false
  return true

#guard registerControls
