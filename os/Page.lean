/- Arithmetic model for the declared page, independent of the x86 encoding.
   The correspondence to the instruction listing and BIOS behavior is manual. -/
namespace Monitor
abbrev Byte := Fin 256
abbrev Memory := Nat → Byte

def atCell (i : Byte) : Nat := 0x7e00 + i.val

def advance (i : Byte) : Byte := ⟨(i.val + 1) % 256, by omega⟩

def store (m : Memory) (i v : Byte) (a : Nat) : Byte :=
  if a = atCell i then v else m a

theorem inPage (i : Byte) : 0x7e00 ≤ atCell i ∧ atCell i < 0x7f00 := by
  unfold atCell
  omega

theorem wrap : atCell (advance 255) = 0x7e00 := by decide

theorem isolated (m : Memory) (i v : Byte) :
    store m i v (atCell i) = v ∧
    ∀ a, a ≠ atCell i → store m i v a = m a := by
  exact ⟨by simp [store], fun a h => by simp [store, h]⟩

theorem preservesOtherPages (m : Memory) (i v : Byte) (a : Nat)
    (h : a < 0x7e00 ∨ 0x7f00 ≤ a) : store m i v a = m a := by
  have := inPage i
  exact (isolated m i v).2 a (by omega)

def total (m : Memory) : Nat → Nat
  | 0 => 0
  | n + 1 => total m n + (m (0x7e00 + n)).val

theorem sumBound (m : Memory) (n : Nat) : total m n ≤ 255*n := by
  induction n with
  | zero => simp [total]
  | succ n ih =>
      rw [total]
      have := (m (0x7e00 + n)).isLt
      omega

theorem fits (m : Memory) : total m 256 ≤ 0xff00 := sumBound m 256

end Monitor
