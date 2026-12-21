/- One silent x86 short jump as a path transformer. The instruction
   correspondence and absence of timing effects are explicit premises. -/
namespace Detour

-- A state is a code offset and all other modeled state. The list on an edge
-- is its observation. Common can include memory and output effects.
abbrev Site (σ : Type) := Nat × σ

variable {σ ε : Type}
variable (common : Site σ → List ε → Site σ → Prop)
variable (taken : Site σ → Prop)

inductive Step (dst : Nat) : Site σ → List ε → Site σ → Prop where
  | unchanged {s t e} : s.1 ≠ 43 → common s e t → Step dst s e t
  | redirect {s} : s.1 ≠ 43 → taken s → Step dst s [] (dst, s.2)
  | silent {v} : Step dst (43, v) [] (27, v)

inductive Path (dst : Nat) : Site σ → List ε → Site σ → Prop where
  | done {s} : Path dst s [] s
  | more {s t u a b} : Step common taken dst s a t → Path dst t b u →
        Path dst s (a ++ b) u

theorem expand {s e t} (p : Path common taken 27 s e t) : Path common taken 43 s e t := by
  induction p with
  | done => exact .done
  | more step _ ih =>
    cases step with
    | unchanged h relation => exact .more (.unchanged h relation) ih
    | redirect h k => exact .more (.redirect h k) (.more .silent ih)
    | silent => exact .more .silent ih

-- Strengthen the induction by identifying 43 with 27 at the start.
def skip (s : Site σ) : Site σ := if s.1 = 43 then (27, s.2) else s

theorem contract {s e t} (p : Path common taken 43 s e t) (ht : t.1 ≠ 43) :
    Path common taken 27 (skip s) e t := by
  induction p with
  | done =>
    simp only [skip, if_neg ht]
    exact .done
  | @more s u t a b step _ ih =>
    have next := ih ht
    have full : Path common taken 27 u b t := by
      by_cases h : u.1 = 43
      · rcases u with ⟨pc, v⟩
        change pc = 43 at h
        subst pc
        exact .more .silent next
      · simpa only [skip, if_neg h] using next
    cases step with
    | unchanged h relation =>
      simp only [skip, if_neg h]
      exact .more (.unchanged h relation) full
    | redirect h k =>
      simp only [skip, if_neg h]
      exact .more (.redirect h k) next
    | silent => exact full

theorem same {s e t} (hs : s.1 ≠ 43) (ht : t.1 ≠ 43) :
    Path common taken 27 s e t ↔ Path common taken 43 s e t := by
  constructor
  · exact expand common taken
  · intro p
    simpa only [skip, if_neg hs] using contract common taken p ht

-- Arithmetic only. These are offsets relative to the beginning of the sector.
def rel8 (pc byte : Int) : Int :=
  pc + 2 + (if byte < 128 then byte else byte - 256)

theorem targets :
    rel8 43 0xee = 27 ∧
    rel8 130 0x97 = 27 ∧ rel8 130 0xa7 = 43 ∧
    rel8 134 0x93 = 27 ∧ rel8 134 0xa3 = 43 ∧
    rel8 142 0x8b = 27 ∧ rel8 142 0x9b = 43 := by decide

#print axioms same
#print axioms targets
end Detour
