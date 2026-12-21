import Splendida.Cursor
import Splendida.Representation

/-! A comparative model of one compiler output. The control is not an
    Emperor instruction class. The executable-to-effect reading assumes
    the listed instruction pattern, stack discipline and linked targets. -/
namespace ClassControl
open Splendida Splendida.Traverse Splendida.Representation Splendida.Cursor

/-- Linked Windows code through RET. Branch on carry goes to offset 110.
    The displacements of the two RIP-relative loads of addresses are fixed. -/
def code : Bytes :=
  [0x56,0x48,0x83,0xec,0x20,0x45,0x31,0xc9,0x85,0xd2,0x74,0x4d,0x89,0xd0,0x48,0x8d,
    0x15,0x07,0x1a,0x0b,0x00,0x4c,0x8d,0x15,0x00,0x2b,0x0b,0x00,0x45,0x31,0xdb,0x90,
    0x44,0x89,0xce,0x46,0x0f,0xb6,0x0c,0x19,0x45,0x0f,0xb6,0x0c,0x11,0x41,0x83,0xe1,
    0x03,0x45,0x0f,0xb6,0xc0,0x41,0x83,0xe0,0x0f,0x4f,0x8d,0x04,0x81,0x47,0x0f,0xb6,
    0x04,0x02,0x45,0x89,0xc1,0x41,0xc1,0xe9,0x04,0x41,0x01,0xf1,0x72,0x20,0x49,0xff,
    0xc3,0x4c,0x39,0xd8,0x75,0xca,0x45,0x89,0xc9,0x41,0x80,0xe0,0x0f,0x41,0x0f,0xb6,
    0xc0,0x48,0xc1,0xe0,0x20,0x4c,0x09,0xc8,0x48,0x83,0xc4,0x20,0x5e,0xc3]

def policy : Bytes :=
  [0x46,0x54,0x30,0x31,0x0b,0x7c,0x00,0x00,0x7d,0x06,0x00,0x7e,0x01,0x00,0xff,0x00,
    0x00,0x7c,0x02,0x00,0x7d,0x07,0x00,0x7e,0x01,0x00,0xff,0x02,0x00,0x7c,0x03,0x00,
    0x7d,0x08,0x00,0x7e,0x01,0x00,0xff,0x03,0x00,0x7c,0x04,0x00,0x7d,0x09,0x00,0x7e,
    0x01,0x00,0xff,0x04,0x00,0x7c,0x05,0x00,0x7d,0x0a,0x00,0x7e,0x01,0x00,0xff,0x05,
    0x00,0x7c,0x05,0x00,0x7d,0x0b,0x00,0x7e,0x01,0x01,0xff,0x05,0x00,0x7d,0x00,0x00,
    0x7e,0x01,0x00,0xff,0x00,0x00,0x7d,0x02,0x00,0x7e,0x01,0x00,0xff,0x02,0x00,0x7d,
    0x03,0x00,0x7e,0x01,0x00,0xff,0x03,0x00,0x7d,0x04,0x00,0x7e,0x01,0x00,0xff,0x04,
    0x00,0x7d,0x05,0x00,0x7e,0x01,0x00,0xff,0x05,0x00,0x7d,0x05,0x00,0x7e,0x01,0x00,
    0xff,0x05,0x00]

def representation : Bytes :=
  [0x53,0x46,0x30,0x31,0x02,0x0b,0x00,0x01,0x02,0x03,0x04,0x05,0x08,0x09,0x0a,0x0b,
    0x0c,0x0d]

def t : Spec := (readTable policy).get (by decide +kernel)
def seed : State t → UInt8 :=
  (mapFor .windows t.last representation).get (by decide +kernel)

def cls (b : UInt8) : UInt8 := if b = 125 then 1 else if b = 126 then 2 else 0
def groups : Bytes :=
  [0x00,0x08,0x01,0x00,0x02,0x09,0x01,0x02,0x03,0x0a,0x01,0x03,0x04,0x0b,0x01,0x04,
    0x05,0x0c,0x01,0x05,0x05,0x0d,0x11,0x05,0x05,0x0e,0x01,0x05,0x05,0x0f,0x01,0x05,
    0x00,0x00,0x01,0x00,0x02,0x02,0x01,0x02,0x03,0x03,0x01,0x03,0x04,0x04,0x01,0x04,
    0x05,0x05,0x01,0x05,0x05,0x05,0x01,0x05,0x05,0x05,0x01,0x05,0x05,0x05,0x01,0x05]
def cell (i : Nat) : UInt8 := groups[i]?.getD 0
def key (z : Nat) (c : UInt8) := 4 * (z % 16) + c.toNat % 4
theorem inBounds (z : Nat) (c : UInt8) : key z c < 64 := by
  unfold key
  omega

def entry (s : State t) (b : UInt8) : Bool :=
  let out := t.rule s b
  let z := (cell (key (seed s).toNat (cls b))).toNat
  decide ((seed s).toNat < 16 ∧ z % 16 = (seed out.1).toNat ∧
    z / 16 = Fold.weight out.2)

set_option maxHeartbeats 16000000 in
theorem edges : ∀ (s : State t) (b : UInt8), entry s b = true := by
  have all : every (t.last.toNat+1) (fun s => allBytes (entry s)) = true :=
    by decide +kernel
  intro s
  exact (bytes_iff _).1 ((every_iff _ _).1 all s)

def classBase (pc : Nat) := pc + 21 + 0xb1a07
def groupBase (pc : Nat) := pc + 28 + 0xb2b00

/-- Readable immutable memory at the two targets for the duration of a call. -/
structure Linked (mem : Nat → UInt8) (pc : Nat) : Prop where
  classes : ∀ b : UInt8, mem (classBase pc + b.toNat) = cls b
  cells : ∀ i, i < 64 → mem (groupBase pc + i) = cell i
  fitsC : classBase pc + 256 ≤ W64
  fitsG : groupBase pc + 64 ≤ W64

structure Result where
  low : Nat
  total : Nat
  reads : List (Nat × Nat × Nat)

def finish (z count : Nat) : Result := ⟨z % 16,count,[]⟩
def prepend (a b c : Nat) (r : Result) : Result :=
  { r with reads := (a,b,c) :: r.reads }

/-- From offset 32. EAX holds the zero-extended length, R11 the position,
    R8B the previous packed cell, R9D the count. Failure includes the
    carry branch and insufficient fuel. Only array reads are traced. -/
def loop (mem : Nat → UInt8) (pc p n : Nat) :
    Nat → Nat → Nat → Nat → Option Result
  | 0, _, _, _ => none
  | fuel+1, i, z, count =>
    let a := (p + i) % W64
    let b := (classBase pc + (mem a).toNat) % W64
    let c := (groupBase pc + key z (mem b)) % W64
    let raw := (mem c).toNat
    let sum := count + raw / 16
    let j := (i + 1) % W64
    if W32 ≤ sum then none
    else if j = n then some (prepend a b c (finish raw sum))
    else (loop mem pc p n fuel j raw sum).map (prepend a b c)

def execute (mem : Nat → UInt8) (pc p n z : Nat) : Option Result :=
  if n = 0 then some (finish z 0) else loop mem pc p n n 0 z 0

def safeReads (pc p i size : Nat) : List (Nat × Nat × Nat) → Prop
  | [] => size = 0
  | (u,v,w) :: rest =>
    u = p+i ∧ classBase pc ≤ v ∧ v < classBase pc + 256 ∧
    groupBase pc ≤ w ∧ w < groupBase pc + 64 ∧ 0 < size ∧
    safeReads pc p (i+1) (size-1) rest

def correct (mem : Nat → UInt8) (pc p i size count : Nat)
    (s : State t) (d : Result) : Prop :=
  let result := Fold.run t.rule s (slice mem p i size)
  d.low = (seed result.1).toNat ∧ d.total = count + result.2 ∧
    safeReads pc p i size d.reads

def Matched := ∀ (s : State t) (b : UInt8), entry s b = true

theorem edge_facts (ok : Matched) (s : State t) (b : UInt8) (z : Nat)
    (hz : z % 16 = (seed s).toNat) :
    let x := (cell (key z (cls b))).toNat
    x % 16 = (seed (t.rule s b).1).toNat ∧ x / 16 = Fold.weight (t.rule s b).2 := by
  have e := ok s b
  simp only [entry, decide_eq_true_eq] at e
  have hkey : key z (cls b) = key (seed s).toNat (cls b) := by
    simp only [key, hz, Nat.mod_eq_of_lt e.1]
  rw [hkey]
  exact e.2

theorem trace_cons {pc p i f u v : Nat} {d : Result}
    (c : classBase pc ≤ u ∧ u < classBase pc + 256)
    (g : groupBase pc ≤ v ∧ v < groupBase pc + 64)
    (rest : safeReads pc p (i+1) f d.reads) :
    safeReads pc p i (f+1) (prepend (p+i) u v d).reads := by
  exact ⟨rfl,c.1,c.2,g.1,g.2, Nat.succ_pos f,rest⟩

theorem loop_safe (ok : Matched) (mem : Nat → UInt8) (pc p n : Nat)
    (linked : Linked mem pc) (hn : n < W32) (space : p+n ≤ W64) :
    ∀ fuel i z count (s : State t), fuel > 0 → i + fuel = n → count ≤ i →
    z % 16 = (seed s).toNat →
    ∃ d, loop mem pc p n fuel i z count = some d ∧ correct mem pc p i fuel count s d := by
  intro fuel
  induction fuel with
  | zero => intro i z count s h; omega
  | succ f ih =>
    intro i z count s pos occupied low hz
    let b := mem (p+i)
    let u := classBase pc + b.toNat
    let v := groupBase pc + key z (cls b)
    let x := (cell (key z (cls b))).toNat
    let s' := (t.rule s b).1
    let k := count + x / 16
    have fact : x % 16 = (seed s').toNat ∧ x / 16 = Fold.weight (t.rule s b).2 :=
      edge_facts ok s b z hz
    have h1 : classBase pc ≤ u ∧ u < classBase pc + 256 := by
      have := UInt8.toNat_lt b
      unfold u
      omega
    have h2 : groupBase pc ≤ v ∧ v < groupBase pc + 64 := by
      have := inBounds z (cls b)
      unfold v
      omega
    have ua : u % W64 = u := Nat.mod_eq_of_lt (Nat.lt_of_lt_of_le h1.2 linked.fitsC)
    have va : v % W64 = v := Nat.mod_eq_of_lt (Nat.lt_of_lt_of_le h2.2 linked.fitsG)
    have pa : (p+i) % W64 = p+i := Nat.mod_eq_of_lt (by omega)
    have ja : (i+1) % W64 = i+1 := Nat.mod_eq_of_lt (by unfold W32 at hn; unfold W64; omega)
    have safe : k ≤ i+1 := by
      have := Fold.weight_le_one (t.rule s b).2
      unfold k
      omega
    have carry : ¬ W32 ≤ k := by omega
    have emit : k = count + Fold.weight (t.rule s b).2 := by unfold k; rw [fact.2]
    have current :
        loop mem pc p n (f+1) i z count =
        if i+1 = n then some (prepend (p+i) u v (finish x k))
        else (loop mem pc p n f (i+1) x k).map (prepend (p+i) u v) := by
      have c : (classBase pc + (mem (p+i)).toNat) % W64 = u := ua
      have g : (groupBase pc + key z (cls b)) % W64 = v := va
      have r : mem u = cls b := linked.classes _
      have r' : mem v = cell (key z (cls b)) := linked.cells _ (inBounds _ _)
      rw [loop]
      simp only [pa, c, r, g, r', ja]
      exact if_neg carry
    rw [current]
    cases f with
    | zero =>
      have done : i+1 = n := by omega
      rw [if_pos done]
      refine ⟨_, rfl, ?_⟩
      exact ⟨fact.1, by simpa only [slice,Fold.run,Nat.add_zero] using emit,
             trace_cons (d := finish x k) h1 h2 rfl⟩
    | succ f =>
      rw [if_neg (by omega : i+1 ≠ n)]
      obtain ⟨last,l,fin⟩ := ih (i+1) x k s' (by omega) (by omega) safe fact.1
      rw [l]
      refine ⟨prepend (p+i) u v last, rfl, ?_⟩
      dsimp only [correct] at fin ⊢
      rw [slice, Fold.run]
      refine ⟨fin.1, ?_, trace_cons h1 h2 fin.2.2⟩
      change last.total = count + (Fold.weight (t.rule s b).2 + (Fold.run t.rule s' _).2)
      rw [fin.2.1, emit, Nat.add_assoc]

def result (d : Result) := (d.low * W32 + d.total) % W64

theorem run_safe (ok : Matched) (mem : Nat → UInt8) (pc p n : Nat)
    (linked : Linked mem pc) (hn : n < W32) (space : p+n ≤ W64) (s : State t) :
    let answer := Fold.run t.rule s (slice mem p 0 n)
    ∃ d, execute mem pc p n (seed s).toNat = some d ∧
      d.low = (seed answer.1).toNat ∧ d.total = answer.2 ∧
      safeReads pc p 0 n d.reads ∧ result d % W32 = answer.2 ∧
      result d / W32 % 256 = (seed answer.1).toNat ∧ result d < 1099511627776 := by
  have e := ok s 0
  simp only [entry, decide_eq_true_eq] at e
  have hz := Nat.mod_eq_of_lt e.1
  have done : ∃ d, execute mem pc p n (seed s).toNat = some d ∧ correct mem pc p 0 n 0 s d := by
    unfold execute
    split
    next h =>
      subst n
      exact ⟨_, rfl, hz, rfl, rfl⟩
    next h =>
      exact loop_safe ok mem pc p n linked hn space n 0 _ 0 s
        (by omega) (by omega) (by omega) hz
  obtain ⟨d,run,fin⟩ := done
  simp only [correct, Nat.zero_add] at fin
  dsimp only
  have bound := Fold.count_le_length t.rule s (slice mem p 0 n)
  rw [slice_length] at bound
  have small : d.total < W32 := by omega
  have width : d.low < 256 := by rw [fin.1]; exact UInt8.toNat_lt _
  have pack := pack_facts d.low d.total width small
  exact ⟨d,run,fin.1,fin.2.1,fin.2.2,pack.1.trans fin.2.1,
    pack.2.1.trans fin.1,pack.2.2⟩

/-- This fixed-pattern decoder accepts the complete 110-byte success
    path including control displacements. The carry path is outside the
    pattern. The proof must show that it is never taken. -/
def decode (image : Bytes) :=
  if image = code then some execute else none

theorem literal (mem : Nat → UInt8) (pc p n : Nat)
    (linked : Linked mem pc) (hn : n < W32) (space : p+n ≤ W64) (s : State t) :
    let answer := Fold.run t.rule s (slice mem p 0 n)
    ∃ d, (decode code).bind (fun f => f mem pc p n (seed s).toNat) = some d ∧
      d.low = (seed answer.1).toNat ∧ d.total = answer.2 ∧
      safeReads pc p 0 n d.reads ∧ result d % W32 = answer.2 ∧
      result d / W32 % 256 = (seed answer.1).toNat ∧ result d < 1099511627776 := by
  rw [decode, if_pos rfl]
  exact run_safe edges mem pc p n linked hn space s

theorem image_size : code.length = 110 ∧ groups.length = 64 := by decide +kernel
theorem table_input : readTable policy = some t ∧
    mapFor .windows t.last representation = some seed := by exact ⟨rfl,rfl⟩

def snapshot := code ++ (List.range 256).map (fun j => cls (UInt8.ofNat j)) ++
  groups ++ policy ++ representation

end ClassControl

def main : IO Unit := do
  let out ← IO.getStdout
  out.write ⟨ClassControl.snapshot.toArray⟩
  out.flush
