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
  for reg in [GPR.rax,.r8,.r9,.r10,.r11,.rdx,.rcx,.rdi,.rbx,.rsi] do
    s := s.setReg .q reg 18446744073709551615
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
