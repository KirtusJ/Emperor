import Splendida.Representation

/-! One application-level theorem, independent of native execution and of
    the policy checker. A line is supplied in reverse order, without LF.
    The finite table claims are facts about the literal files below. -/
namespace Whitespace
open Splendida Representation Traverse

def events : Bytes :=
  [70,84,48,49,4,8,3,0,9,2,0,10,0,0,12,3,0,13,
   4,0,31,3,0,32,1,0,255,3,0,8,3,0,9,2,1,10,
   0,1,12,3,0,13,4,0,31,3,0,32,1,0,255,3,0,8,
   3,0,9,2,0,10,0,1,12,3,0,13,4,0,31,3,0,32,
   1,0,255,3,0,8,3,0,9,4,0,10,0,0,12,3,0,13,
   4,0,31,3,0,32,4,0,255,3,0,8,3,0,9,4,0,10,
   0,1,12,3,0,13,4,0,31,3,0,32,4,0,255,3,0]

def diagnostics : Bytes :=
  [70,84,48,49,5,8,3,0,9,2,0,10,0,0,12,3,0,13,
   4,0,31,3,0,32,1,0,255,3,0,8,3,0,9,5,0,10,
   0,1,12,3,0,13,4,0,31,3,0,32,1,0,255,3,0,8,
   3,0,9,2,0,10,0,1,12,3,0,13,4,0,31,3,0,32,
   1,0,255,3,0,8,3,0,9,4,0,10,0,0,12,3,0,13,
   4,0,31,3,0,32,4,0,255,3,0,8,3,0,9,4,0,10,
   0,1,12,3,0,13,4,0,31,3,0,32,4,0,255,3,0,8,
   3,1,9,5,0,10,0,1,12,3,1,13,5,0,31,3,1,32,
   5,0,255,3,1]

def a := (readTable events).get (by decide)
def d := (readTable diagnostics).get (by decide)

theorem tables : readTable events = some a ∧ readTable diagnostics = some d :=
  ⟨rfl,rfl⟩

def blank (x : UInt8) : Bool := x == 32 || x == 9 || x == 13
def indent (x : UInt8) : Bool := x == 32 || x == 9

def last (r : Bytes) (p : UInt8 → Bool) : Bool :=
  match r with | [] => false | x::_ => p x

def pair (init space : Bool) (x : UInt8) : Bool :=
  init && space && (x == 9)

/-- Number of space-to-tab edges in the initial run of spaces and tabs. -/
def hits : Bytes → Nat
  | [] => 0
  | x::r => hits r + Fold.weight (pair (r.all indent) (last r (· == 32)) x)

/-- The second policy counts just one indentation flag, after removing the
    trailing whitespace. The first policy counts each occurrence immediately. -/
def visible (r : Bytes) := decide (hits (r.dropWhile blank) > 0)
def trailing (r : Bytes) := last r blank

def iState (init space white : Bool) : Fin 5 :=
  if init then if space then 1 else if white then 2 else 0
  else if white then 4 else 3

def gState (init space white hit seen : Bool) : Fin 6 :=
  if hit && !seen then 5 else (iState init space white).castSucc

def OK (init space white hit seen : Bool) : Prop :=
  (space = true → white = true) ∧
  (seen = true → hit = true ∧ init = false) ∧
  (hit = true → seen = false → white = true)

def law (x : UInt8) (i p w h f : Bool) : Prop :=
  let I := iState i p w
  let D := gState i p w h f
  let evt := pair i p x
  let i' := i && indent x
  let p' := x == 32
  let w' := blank x
  let h' := h || evt
  let f' := if blank x then f else h
  OK i p w h f →
    (if x = 10 then
       a.rule I x = (0,w) ∧ d.rule D x = (0,w)
     else
       a.rule I x = (iState i' p' w',evt) ∧
       (d.rule D x).1 = gState i' p' w' h' f' ∧
       Fold.weight f + Fold.weight (d.rule D x).2 = Fold.weight f' ∧
       OK i' p' w' h' f')

instance (i p w h f : Bool) : Decidable (OK i p w h f) := by unfold OK; infer_instance
instance (x : UInt8) (i p w h f : Bool) : Decidable (law x i p w h f) := by
  unfold law
  dsimp only
  infer_instance

def key (x : UInt8) :=
  if x == 9 || x == 10 || x == 13 || x == 32 then x else 0

set_option maxRecDepth 8192 in
set_option maxHeartbeats 3000000 in
theorem letters (x : UInt8) :
    (∀ s, a.rule s x = a.rule s (key x)) ∧
    (∀ s, d.rule s x = d.rule s (key x)) ∧
    indent x = indent (key x) ∧ blank x = blank (key x) ∧
    (x == 32) = (key x == 32) ∧ (x == 9) = (key x == 9) ∧ (x = 10 ↔ key x = 10) := by
  have h : allBytes (fun y =>
      every 5 (fun q => decide (a.rule q y = a.rule q (key y))) &&
      every 6 (fun q => decide (d.rule q y = d.rule q (key y))) &&
      decide (indent y = indent (key y) ∧ blank y = blank (key y) ∧
       (y == 32) = (key y == 32) ∧ (y == 9) = (key y == 9) ∧
       (y = 10 ↔ key y = 10))) = true := by decide
  have t := (bytes_iff _).mp h x
  simp only [Bool.and_eq_true, every_iff, decide_eq_true_eq] at t
  exact ⟨t.1.1,t.1.2,t.2⟩

set_option maxRecDepth 8192 in
set_option maxHeartbeats 3000000 in
theorem rules (x : UInt8) (i p w h f : Bool) : law x i p w h f := by
  have e : law (key x) i p w h f := by
    have small : ∀ i p w h f, law 9 i p w h f ∧ law 10 i p w h f ∧
        law 13 i p w h f ∧ law 32 i p w h f ∧ law 0 i p w h f := by decide
    obtain ⟨s,t,u,v,z⟩ := small i p w h f
    unfold key
    split
    next r => simp only [Bool.or_eq_true, beq_iff_eq] at r
              rcases r with ((r|r)|r)|r <;> subst x <;> assumption
    next => exact z
  obtain ⟨ai,di,s,b,v,u,j⟩ := letters x
  simp only [law, pair, ai, di, s, b, v, u, j]
  exact e

end Whitespace
