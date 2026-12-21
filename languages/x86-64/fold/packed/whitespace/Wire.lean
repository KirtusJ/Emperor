import LineProof
import Splendida.PackedProof

/- Link the policy property and the literal-byte theorem. The model of
   instruction effects and the delivery of the actual memory are premises. -/
namespace Whitespace
open Splendida Representation Traverse Packed Cursor

/-- All low bits are the count and the upper bits are zero on a complete line.
    Bytes in the slice are ordinary input, including the terminating LF. -/
def Reports (l : Layout) (image data : Bytes) (abi : Abi) (line : Bytes) (k : Nat) : Prop :=
  image = literal l abi ∧ data.length = bytes l ∧
  ∀ (mem : Nat → UInt8) (ptr len p : Nat), let n := len % W32
  ptr + n ≤ W64 → p + bytes l ≤ W64 → slice mem p 0 (bytes l) = data →
  slice mem ptr 0 n = line ++ [10] →
  ∃ d, Countdown.run (step l mem p) mem ptr len (init l 0) = some d ∧
    d.ptr = (ptr+n)%W64 ∧ d.left = 0 ∧ d.count = k ∧ k ≤ n ∧
    result l d.st d.count = k

theorem bind {l abi image data policy} {t : Spec} {line : Bytes} {k : Nat}
    (ok : Packed.check l abi image policy data = true)
    (parsed : readTable policy = some t)
    (e : Fold.run t.rule (⟨0, by omega⟩ : State t) (line ++ [10]) = (⟨0, by omega⟩, k)) :
    Reports l image data abi line k := by
  obtain ⟨u,h,_,lit,_,size,exec⟩ := Packed.sound _ _ _ _ _ ok
  rw [parsed] at h
  cases Option.some.inj h
  refine ⟨lit,size,?_⟩
  intro mem ptr len p n fit fits table arg
  obtain ⟨out,ran,a,b,bound,_,_,_,_,ct,lo,hi,_⟩ :=
    exec mem ptr len p ⟨0, by omega⟩ fit fits table
  rw [arg,e] at ct lo hi
  change out.count = k at ct
  change result l out.st out.count % W32 = k at lo
  change result l out.st out.count / W32 = 0 at hi
  refine ⟨out,ran,a,b,ct,ct ▸ bound,?_⟩
  have ht := Nat.mod_add_div (result l out.st out.count) W32
  simpa [lo,hi] using ht.symm

theorem counts {l abi image data} (line : Bytes) (h : 10 ∉ line) :
    (Packed.check l abi image events data = true →
       Reports l image data abi line (hits line.reverse + Fold.weight (trailing line.reverse))) ∧
    (Packed.check l abi image diagnostics data = true →
       Reports l image data abi line
          (Fold.weight (visible line.reverse) + Fold.weight (trailing line.reverse))) := by
  have hs := complete_reversed line.reverse (by simpa)
  rw [List.reverse_reverse] at hs
  exact ⟨fun he => bind he tables.1 hs.1, fun hd => bind hd tables.2 hs.2⟩

#print axioms counts
end Whitespace
