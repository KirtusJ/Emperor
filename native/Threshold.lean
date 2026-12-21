/-
  Receiver's arithmetic specification. The manual correspondence to native
  instructions is a separate obligation. No external libraries.
-/
namespace Threshold

abbrev U32 := BitVec 32

def accepts (x : U32) : Prop := x.toNat ≤ 10

-- CMP sets carry for unsigned borrow, zero for equality.
def borrow (x k : U32) : Prop := x.toNat < k.toNat
def zeroFlag (x k : U32) : Prop := x.toNat = k.toNat

-- Zero EAX and then set AL to the value of the selected condition.
def eax (p : Prop) [Decidable p] : U32 := if p then 1 else 0

theorem inclusive (x : U32) :
    (borrow x 10 ∨ zeroFlag x 10) ↔ accepts x := by
  unfold borrow zeroFlag accepts
  change (x.toNat < 10 ∨ x.toNat = 10) ↔ x.toNat ≤ 10
  omega

theorem below (x : U32) : borrow x 11 ↔ accepts x := by
  unfold borrow accepts
  change x.toNat < 11 ↔ x.toNat ≤ 10
  omega

theorem result (x : U32) :
    eax (x.toNat < 10 ∨ x.toNat = 10) = eax (x.toNat < 11) ∧
    eax (x.toNat < 11) = (if x.toNat ≤ 10 then 1 else 0) := by
  unfold eax
  have h₁ : (x.toNat < 10 ∨ x.toNat = 10) ↔ x.toNat ≤ 10 := inclusive x
  have h₂ : x.toNat < 11 ↔ x.toNat ≤ 10 := below x
  simp only [h₁, h₂, and_self]

theorem old_misses_endpoint : ¬ borrow 10 10 ∧ accepts 10 := by
  unfold borrow accepts
  decide

theorem signed_substitution :
    (0xFFFFFFFF : U32).toInt ≤ 10 ∧ ¬ accepts 0xFFFFFFFF := by
  unfold accepts
  decide

-- Admitting the two comparison immediates and the two condition codes
-- independently would also admit these two unwanted combinations.
theorem mixed_above :
    (borrow 11 11 ∨ zeroFlag 11 11) ∧ ¬ accepts 11 := by
  unfold borrow zeroFlag accepts
  decide

end Threshold
