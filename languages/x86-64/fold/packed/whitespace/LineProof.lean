import Lines

namespace Whitespace
open Splendida Representation Traverse

def live (r : Bytes) := decide (hits r > 0)
def inside (r : Bytes) := r.all indent
def space (r : Bytes) := last r (· == 32)
def qa (r : Bytes) := iState (inside r) (space r) (trailing r)
def qd (r : Bytes) := gState (inside r) (space r) (trailing r) (live r) (visible r)
def valid (r : Bytes) := OK (inside r) (space r) (trailing r) (live r) (visible r)

theorem observed (x : UInt8) (r : Bytes) :
    visible (x::r) = if blank x then visible r else live r := by
  by_cases b : blank x = true
  · simp [visible,List.dropWhile,b]
  have neq : (x == 9) = false := by simp [blank] at b; simp [b.1.2]
  simp [visible,live,List.dropWhile,b,hits,pair,neq,Fold.weight]

theorem remains (x : UInt8) (r : Bytes) :
    live (x::r) = (live r || pair (inside r) (space r) x) := by
  unfold inside space live
  rw [hits]
  cases pair (r.all indent) (last r (· == 32)) x <;> simp [Fold.weight]

theorem prefix_law (r : Bytes) (line : 10 ∉ r) : valid r ∧
    Fold.run a.rule 0 r.reverse = (qa r, hits r) ∧
    Fold.run d.rule 0 r.reverse = (qd r, Fold.weight (visible r)) := by
  induction r with
  | nil => unfold valid; decide
  | cons x r ih =>
    simp only [List.mem_cons,not_or] at line
    obtain ⟨xne,h⟩ := line
    obtain ⟨v,prevA,prevD⟩ := ih h
    have step := rules x (inside r) (space r) (trailing r) (live r) (visible r) v
    rw [if_neg (Ne.symm xne)] at step
    obtain ⟨a1,d1,w1,ok⟩ := step
    have ins : inside (x::r) = (inside r && indent x) := by simp [inside, Bool.and_comm]
    have spa : space (x::r) = (x == 32) := rfl
    have ws : trailing (x::r) = blank x := rfl
    have ev : hits (x::r) = hits r + Fold.weight (pair (inside r) (space r) x) := rfl
    rw [List.reverse_cons,Fold.run_append,Fold.run_append,prevA,prevD]
    change valid (x::r) ∧
      ((a.rule (qa r) x).1, hits r + (Fold.weight (a.rule (qa r) x).2 + 0)) = _ ∧
      ((d.rule (qd r) x).1, Fold.weight (visible r) + (Fold.weight (d.rule (qd r) x).2 + 0)) = _
    unfold valid qa qd
    simp only [ins,spa,ws,remains,observed,ev, a1,d1,w1,Nat.add_zero,ok,true_and]

theorem complete_reversed (r : Bytes) (line : 10 ∉ r) :
    Fold.run a.rule 0 (r.reverse ++ [10]) =
      (0, hits r + Fold.weight (trailing r)) ∧
    Fold.run d.rule 0 (r.reverse ++ [10]) =
      (0, Fold.weight (visible r) + Fold.weight (trailing r)) := by
  obtain ⟨v,ra,rd⟩ := prefix_law r line
  have h := rules 10 (inside r) (space r) (trailing r) (live r) (visible r) v
  rw [if_pos rfl] at h
  simp only [Fold.run_append,ra,rd,qa,qd,Fold.run,h.1,h.2,Nat.add_zero,and_self]

theorem same_decision (line : Bytes) (h : 10 ∉ line) :
    (Fold.run a.rule 0 (line ++ [10])).2 = 0 ↔
    (Fold.run d.rule 0 (line ++ [10])).2 = 0 := by
  have hs := complete_reversed line.reverse (by simpa)
  rw [List.reverse_reverse] at hs
  rw [hs.1,hs.2]
  generalize line.reverse = r
  by_cases t : trailing r = true
  · simp [t,Fold.weight]
  have drop : r.dropWhile blank = r := by
    cases r with
    | nil => rfl
    | cons x xs =>
      change ¬blank x = true at t
      simp [List.dropWhile,t]
  by_cases k : hits r > 0 <;> simp [visible,drop,t,k,Fold.weight] <;> omega

/-- A family with a single flag and arbitrarily many immediate occurrences. -/
def pairs : Nat → Bytes
  | 0 => []
  | n+1 => 9 :: 32 :: pairs n

theorem pair_facts (n : Nat) : 10 ∉ pairs n ∧ (pairs n).all indent = true ∧
    (pairs n).dropWhile blank = [] ∧ hits (pairs n) = n := by
  induction n with
  | zero => decide
  | succ n ih =>
    obtain ⟨line,inside',trim,k⟩ := ih
    simp only [pairs,List.mem_cons,List.all_cons,List.dropWhile_cons,hits]
    simp [line,inside',trim,k,pair,last,
      show indent 32 = true from rfl, show indent 9 = true from rfl,
      show blank 32 = true from rfl, show blank 9 = true from rfl, Fold.weight]

theorem gap (n : Nat) : ∃ line : Bytes, 10 ∉ line ∧
    Fold.run a.rule 0 (line ++ [10]) = (0,n+2) ∧
    Fold.run d.rule 0 (line ++ [10]) = (0,1) := by
  obtain ⟨line,_,trim,k⟩ := pair_facts (n+1)
  have h := complete_reversed _ line
  refine ⟨(pairs (n+1)).reverse, by simpa, ?_⟩
  have w : trailing (pairs (n+1)) = true := rfl
  rw [h.1,h.2,k,w,visible,trim]
  exact ⟨rfl,rfl⟩

#print axioms gap
#print axioms complete_reversed
#print axioms same_decision
end Whitespace
