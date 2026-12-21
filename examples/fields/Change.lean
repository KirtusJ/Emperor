/- Unsigned six-bit mode in a single byte of a fixed-length record.
   The receiver must supply the correct field, target and original record.
   The proof does not discover them or check a consumer implementation. -/
namespace Change

abbrev Byte := Fin 256

def put (old : Byte) (target : Fin 64) : Byte :=
  ⟨old.val / 64 * 64 + target.val, by omega⟩

theorem uniqueByte (old new : Byte) (target : Fin 64) :
    (new.val % 64 = target.val ∧ new.val / 64 = old.val / 64) ↔
    new = put old target := by
  rw [Fin.ext_iff]
  unfold put
  simp only
  omega

def revise {n : Nat} (old : Fin n → Byte) (atIndex : Fin n) (target : Fin 64)
    (i : Fin n) : Byte :=
  if i = atIndex then put (old i) target else old i

theorem exactRevision {n : Nat} (old new : Fin n → Byte) (k : Fin n) (target : Fin 64) :
    (((new k).val % 64 = target.val ∧ (new k).val / 64 = (old k).val / 64) ∧
      (∀ i, i ≠ k → new i = old i)) ↔
    new = revise old k target := by
  rw [uniqueByte]
  constructor
  · rintro ⟨h, keep⟩
    funext i
    by_cases hi : i = k
    · subst i
      simp [revise, h]
    · simpa [revise, hi] using keep i hi
  · rintro rfl
    exact ⟨by simp [revise], fun i hi => by simp [revise, hi]⟩

end Change
