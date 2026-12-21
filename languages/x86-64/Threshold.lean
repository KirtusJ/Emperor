/-
  Arithmetic after decoding one of the three complete instruction shapes.
  No trusted link from the Rust parser, CPU or ABI to this model is asserted.
-/
import Std
namespace Threshold

abbrev Word := BitVec 32

inductive Form where
  | below | inclusive | borrowNegate

def shortImmediate (x : BitVec 8) : Word := x.signExtend 32

theorem negativeShort (x : BitVec 8) :
    shortImmediate x =
      if x.getLsbD 7 then (x.zeroExtend 32 ||| 0xffffff00) else x.zeroExtend 32 := by
  revert x
  decide +kernel

-- CMP overwrites the incoming carry. The abstract processor supplies the
-- same previous EAX to both operands of SBB.
def borrow (x c : Word) : Word := if x.toNat < c.toNat then 1 else 0

def response (f : Form) (c x old : Word) : Word :=
  match f with
  | .below => borrow x c
  | .inclusive => if x.toNat < c.toNat ∨ x = c then 1 else 0
  | .borrowNegate => -(old - old - borrow x c)

def cutoff (f : Form) (c : Word) : Nat :=
  match f with
  | .inclusive => c.toNat + 1
  | _ => c.toNat

theorem cancel (old carry : Word) :
    -(old - old - carry) = carry := by
  rw [BitVec.sub_self, BitVec.zero_sub, BitVec.neg_neg]

theorem normalized (f : Form) (c x old : Word) :
    response f c x old = if x.toNat < cutoff f c then 1 else 0 := by
  cases f with
  | below => rfl
  | borrowNegate => exact cancel old (borrow x c)
  | inclusive =>
    simp only [response, cutoff]
    have eq : x = c ↔ x.toNat = c.toNat := ⟨congrArg BitVec.toNat, BitVec.eq_of_toNat_eq⟩
    simp only [eq, show (x.toNat < c.toNat ∨ x.toNat = c.toNat) ↔ x.toNat < c.toNat + 1 by omega]

theorem bounded (f : Form) (c : Word) : cutoff f c ≤ 2^32 := by
  have h := c.isLt
  cases f <;> simp only [cutoff] <;> omega

-- Two thresholds with the same action on all inputs have equal cutoffs.
-- If they differ, the smaller cutoff is a 32-bit counterexample.
theorem identify (a b : Nat) (ha : a ≤ 2^32) (hb : b ≤ 2^32)
    (same : ∀ x : Word, (x.toNat < a) ↔ (x.toNat < b)) : a = b := by
  by_cases h : a = b
  · exact h
  let m := min a b
  have small : m < 2^32 := by unfold m; omega
  have actual := same (BitVec.ofNat 32 m)
  rw [BitVec.toNat_ofNat, Nat.mod_eq_of_lt small] at actual
  unfold m at actual
  omega

theorem exact (f : Form) (c k : Word) :
    cutoff f c = k.toNat + 1 ↔
      ∀ x old : Word, response f c x old = (if x.toNat ≤ k.toNat then 1 else 0) := by
  constructor
  · intro ok x old
    simp only [normalized, ok, Nat.lt_succ_iff]
  · intro same
    apply identify _ _ (bounded f c) k.isLt
    intro x
    have out := same x 0
    rw [normalized] at out
    rw [Nat.lt_succ_iff]
    split at out <;> split at out <;> first | omega | contradiction

theorem eightByteExample (x old : Word) :
    response .borrowNegate 11 x old = if x.toNat ≤ 10 then 1 else 0 :=
  (exact .borrowNegate 11 10).mp rfl x old

#print axioms negativeShort
#print axioms exact
#print axioms eightByteExample
end Threshold
