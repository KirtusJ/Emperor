/- Transparent interrupt activity interleaved with monitor steps.
   Budget accounting only: no hardware, firmware or IF claims. -/
import Monitor

namespace Splendida.Invariant
variable {S : Type}

/-- A state paired with the bytes currently held by interrupt activity.
    `run`: an ordinary step, only while no interrupt bytes are held.
    `irq`: entry, nesting, partial or full return; the projected state
    stutters. The premise `k' ≤ h` is the nested-use ASSUMPTION. -/
inductive Stutter (r : S → S → Prop) (h : Nat) : S × Nat → S × Nat → Prop where
  | run {x y : S} : r x y → Stutter r h (x, 0) (y, 0)
  | irq {x : S} {k k' : Nat} : k' ≤ h → Stutter r h (x, k) (x, k')

/-- Stuttering adds no machine states and never holds more than `h`. -/
theorem stutterReach {r : S → S → Prop} {h : Nat} {start : S} {p : S × Nat}
    (hp : Reach (Stutter r h) (start, 0) p) : Reach r start p.1 ∧ p.2 ≤ h := by
  induction hp with
  | here => exact ⟨Reach.here, Nat.zero_le _⟩
  | advance _ e ih =>
    cases e with
    | run e => exact ⟨Reach.advance ih.1 e, Nat.zero_le _⟩
    | irq e => exact ⟨ih.1, e⟩

/-- Non-vacuity. every plain run is also a stuttering run. -/
theorem stutterLift {r : S → S → Prop} {h : Nat} {start s : S}
    (hs : Reach r start s) : Reach (Stutter r h) (start, 0) (s, 0) := by
  induction hs with
  | here => exact Reach.here
  | advance _ e ih => exact Reach.advance ih (Stutter.run e)

end Splendida.Invariant

namespace Monitor
open Splendida.Invariant

/-- Monitor runs with transparent interrupts holding at most `h` bytes. -/
def Interrupted (h : Nat) (p : State × Nat) : Prop :=
  Reach (Stutter (Edge (step image)) h) (initial, 0) p

/-- At a monitor boundary only saved words are live. The interrupt
    budget includes its entry frame, handler and all further nesting.
    During a synchronous instruction we instead charge its own demand. -/
def charged (p : State × Nat) : Nat :=
  if p.2 = 0 then demand p.1 else 2 * depth p.1.stack + p.2

set_option maxRecDepth 12000
set_option maxHeartbeats 2000000

theorem live {s : State} (h : Reached s) : depth s.stack ≤ 5 := by
  have ok : candidate.all (fun t => decide (depth t.stack ≤ 5)) = true := by decide +kernel
  exact of_decide_eq_true ((List.all_eq_true.mp ok) s (closed h).1)

theorem boundaryBudget {h : Nat} {p : State × Nat} (hp : Interrupted h p) :
    Reached p.1 ∧ charged p ≤ max 16 (10 + h) := by
  obtain ⟨r, k⟩ := stutterReach hp
  refine ⟨r, ?_⟩
  have d := live r
  have b := (bounds r).2.2.1
  unfold charged
  split <;> omega

/-- Tight for the abstract relation. It allows any k at any boundary.
    There is no assertion that a particular interrupt handler exists. -/
theorem abstractPeak (h : Nat) : ∃ p, Interrupted h p ∧ charged p = max 16 (10+h) := by
  let s : State := ⟨0xb3, 2, 2, 0x19701a501⟩
  have r : Reached s := (actual s).mp (by decide +kernel)
  have d : depth s.stack = 5 := by decide +kernel
  have b : demand s = 16 := by decide +kernel
  have ready : Interrupted h (s,0) := stutterLift r
  by_cases small : h ≤ 6
  · refine ⟨(s,0), ready, ?_⟩
    change demand s = _
    omega
  · refine ⟨(s,h), Reach.advance ready (Stutter.irq (Nat.le_refl h)), ?_⟩
    simp only [charged, if_neg (show h ≠ 0 by omega), d]
    omega

#print axioms boundaryBudget
#print axioms abstractPeak

end Monitor
