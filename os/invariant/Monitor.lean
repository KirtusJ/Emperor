/- The exact post-entry image, checked under a small real-mode model.
   The Rust implementation is not linked into this replay. -/
import Splendida.Invariant
import Instance

namespace Monitor
open Splendida.Invariant

-- Keep the two comparison lists as data in Instance.lean.
-- The startup establishes SS = DS = 0, SP = 7C00h, AH = 0. Code is immutable.
def entry : List Nat := [0x31, 0xc0, 0x8e, 0xd8, 0x8e, 0xd0, 0xbc, 0x00, 0x7c, 0xfb]
def initial : State := ⟨10, 0, 1, 0⟩

-- BX facts: 0 unknown, 1 BH = 7Eh, 2 BX = 7. AH facts: 0 unknown,
-- 1 keyboard, 2 teletype. Stack is empty at zero. Push adds a low byte,
-- 1 for saved AX, or a code offset of at least 10 for a return address.
inductive Op where
  | same | bxPage | bl | console | key | video | loseAh
  | load | store | push | pop | ret | waitKey | display
  | call (rel : Nat)
  | branch (rel : Nat)
  | jump (rel : Nat)

-- Narrower than the survey decoder. Only the forms used here are required.
private def decodeForm : List Nat → Option (Nat × Op)
  | 0xbb :: 0 :: 0x7e :: _ => some (3, .bxPage)
  | 0xb7 :: 0x7e :: _ => some (2, .bxPage)
  | 0xbb :: 7 :: 0 :: _ => some (3, .console)
  | 0xc6 :: 7 :: _ :: _ => some (3, .store)
  | 0x88 :: 0x17 :: _ => some (2, .store)
  | 0x8a :: 7 :: _ => some (2, .load)
  | 0xfe :: 0xc3 :: _ | 0x88 :: 0xf3 :: _ => some (2, .bl)
  | 0x30 :: 0xe4 :: _ => some (2, .key)
  | 0xb4 :: 0x0e :: _ => some (2, .video)
  | 0x89 :: 0xf0 :: _ => some (2, .loseAh)
  | 0xcd :: 0x10 :: _ => some (2, .display)
  | 0xcd :: 0x16 :: _ => some (2, .waitKey)
  | 0x50 :: _ => some (1, .push)
  | 0x58 :: _ => some (1, .pop)
  | 0xc3 :: _ => some (1, .ret)
  | 0xe8 :: l :: h :: _ => some (3, .call (l + 256 * h))
  | 0xeb :: b :: _ => some (2, .jump b)
  | 0x72 :: b :: _ | 0x74 :: b :: _ | 0x75 :: b :: _
  | 0x76 :: b :: _ | 0x77 :: b :: _ => some (2, .branch b)
  | 0x31 :: 0xd2 :: _ | 0x31 :: 0xf6 :: _
  | 0x88 :: 0xd6 :: _ | 0x88 :: 0xe0 :: _ | 0xfe :: 0xc6 :: _
  | 0xd2 :: 0xe2 :: _ | 0xd2 :: 0xe8 :: _ | 0x08 :: 0xc2 :: _
  | 0x01 :: 0xc6 :: _ | 0xb0 :: _ :: _ | 0xb1 :: _ :: _
  | 0x3c :: _ :: _ | 0x2c :: _ :: _ | 0x24 :: _ :: _ | 0x1c :: _ :: _ =>
      some (2, .same)
  | 0x2f :: _ => some (1, .same)
  | _ => none

-- Instance data uses Nat. Check all bytes consumed by this instruction,
-- including immediate values and both bytes of a near call displacement.
def fetch (code : List Nat) : Option (Nat × Op) := do
  let (width, op) ← decodeForm code
  if (code.take width).all (fun b => b < 256) then some (width, op) else none

-- A linear partition of the code, separate from paths through that code.
def layout : Nat → Nat → List Nat → Option (List Nat)
  | _, _, [] => some []
  | 0, _, _ :: _ => none
  | fuel+1, pos, b :: bs => do
    let (n, _) ← fetch (b :: bs)
    let rest ← layout fuel (pos+n) ((b :: bs).drop n)
    return pos :: rest

def table (code : List Nat) : List Nat :=
  if code.length = 183 ∧ code.take 10 = entry then
    (layout 173 10 (code.drop 10)).getD []
  else []

-- Out-of-range negative offsets map to zero, which is never a valid site.
def relative (pc delta radix : Nat) : Nat :=
  if delta < radix / 2 then pc + delta else pc + delta - radix

def action (sites : List Nat) (s : State) (next : Nat) (op : Op) : Outcome State :=
  let t := {s with pc := next}
  let saved := {t with stack := s.stack / 256}
  let service := {t with ah := 0, bx := 0}
  match op with
  | .same => .one t
  | .bxPage => .one {t with bx := 1}
  | .bl => .one {t with bx := if s.bx = 1 then 1 else 0}
  | .console => .one {t with bx := 2}
  | .key => .one {t with ah := 1}
  | .video => .one {t with ah := 2}
  | .loseAh => .one {t with ah := 0}
  | .load | .store => if s.bx = 1 then .one t else .error
  | .push => .one {t with stack := s.stack * 256 + 1}
  | .pop => if s.stack % 256 = 1 then .one {saved with ah := 0} else .error
  | .ret =>
    let dest := s.stack % 256
    if 10 ≤ dest then .one {saved with pc := dest} else .error
  | .waitKey => if s.ah = 1 ∧ s.stack = 0 then .one service else .error
  | .display => if s.ah = 2 ∧ s.bx = 2 then .one service else .error
  | .call d =>
    -- The callee may never return. Check the saved continuation now.
    if next ∈ sites then
      .one {s with pc := relative next d 65536, stack := s.stack * 256 + next}
    else .error
  | .jump d => .one {s with pc := relative next d 256}
  | .branch d => .both t {s with pc := relative next d 256}

def step (code : List Nat) (s : State) : Outcome State :=
  let sites := table code
  if s.pc ∈ sites ∧ s.stack < 256^5 then
    match fetch (code.drop s.pc) with
    | none => .error
    | some (width, op) =>
      let result := action sites s (s.pc + width) op
      -- Reject an invalid target or a sixth word on the offending step.
      if (targets result).all (fun t => decide (t.pc ∈ sites ∧ t.stack < 256^5)) then
        result
      else .error
  else .error

-- These local properties hold for any input to the model. They do not
-- require the particular candidate or the identity of the checked sector.
theorem fetchBytes {code : List Nat} {width : Nat} {op : Op}
    (h : fetch code = some (width, op)) : ∀ b ∈ code.take width, b < 256 := by
  cases got : decodeForm code with
  | none => simp [fetch, got] at h
  | some pair =>
    rcases pair with ⟨n, raw⟩
    simp [fetch, got] at h
    exact h.2.1 ▸ h.1

theorem savedSite {sites : List Nat} {s : State} {next d : Nat}
    (ok : action sites s next (.call d) ≠ .error) : next ∈ sites := by
  by_cases h : next ∈ sites
  · exact h
  · exact False.elim (ok (by simp [action, h]))

theorem validSuccessor {code : List Nat} {s t : State} (h : Edge (step code) s t) :
    t.pc ∈ table code ∧ t.stack < 256^5 := by
  unfold Edge step at h
  dsimp only at h
  split at h
  · split at h
    · simp [targets] at h
    · split at h
      · rename_i ok
        exact of_decide_eq_true ((List.all_eq_true.mp ok) t h)
      · simp [targets] at h
  · simp [targets] at h

set_option maxRecDepth 12000
set_option maxHeartbeats 2000000

theorem accepted : check (step image) initial candidate = true := by decide +kernel

def Reached (s : State) := Reach (Edge (step image)) initial s

theorem closed {s : State} (h : Reached s) : s ∈ candidate ∧ step image s ≠ .error :=
  sound accepted h

-- Reachability is stronger than membership in a closed set. Check the
-- order independently, ruling out any disconnected cycles in candidate.
theorem actual (s : State) : s ∈ candidate ↔ Reached s :=
  exactReach accepted (by decide +kernel) s

-- A second observation function, separate from the successor checks.
def pageSite (s : State) : Bool :=
  match fetch (image.drop s.pc) with
  | some (_, .load) | some (_, .store) => true
  | _ => false

def depth (n : Nat) : Nat :=
  if n = 0 then 0 else if n < 256 then 1 else if n < 256^2 then 2
  else if n < 256^3 then 3 else if n < 256^4 then 4 else if n < 256^5 then 5 else 6

-- Number of bytes below 7C00h needed for the instruction's own stack use,
-- including the software interrupt's 16-bit return frame, excluding firmware.
def demand (s : State) : Nat :=
  2 * depth s.stack + match fetch (image.drop s.pc) with
  | some (_, .display) | some (_, .waitKey) => 6
  | some (_, .call _) | some (_, .push) => 2
  | _ => 0

def good (s : State) : Bool :=
  decide (10 ≤ s.pc ∧ s.pc < 183 ∧ demand s ≤ 16 ∧ (pageSite s = true → s.bx = 1))

theorem bounds {s : State} (h : Reached s) :
    10 ≤ s.pc ∧ s.pc < 183 ∧ demand s ≤ 16 ∧ (pageSite s = true → s.bx = 1) := by
  have ok : candidate.all good = true := by decide +kernel
  exact of_decide_eq_true ((List.all_eq_true.mp ok) s (closed h).1)

-- At the upper digit of the high byte of the checksum, the tags are
-- saved AX, call return 97h, saved AX, call return A5h, saved AX.
theorem peak : ∃ s, Reached s ∧ demand s = 16 := by
  refine ⟨⟨0xb3, 2, 2, 0x19701a501⟩, ?_, by decide +kernel⟩
  exact (actual _).mp (by decide +kernel)

/-- Correspondence of the high-byte tag to the actual register is a premise.
    Neither the firmware nor physical segment translation is proved here. -/
theorem page {s : State} (h : Reached s) (access : pageSite s = true)
    (bx : Nat) (rep : s.bx = 1 → bx / 256 = 0x7e) :
    0x7e00 ≤ bx ∧ bx < 0x7f00 := by
  have high := rep ((bounds h).2.2.2 access)
  constructor
  · exact (Nat.le_div_iff_mul_le (by decide : 0 < 256)).mp
      (show 126 ≤ bx / 256 by rw [high]; exact Nat.le_refl _)
  · exact (Nat.div_lt_iff_lt_mul (by decide : 0 < 256)).mp
      (show bx / 256 < 127 by rw [high]; decide)

example : check (step (image.set 0x47 0x7c)) initial candidate = false := by decide +kernel
example : check (step (image.set 0x55 0x7f)) initial candidate = false := by decide +kernel
example : check (step image) initial candidate.tail = false := by decide +kernel

example : fetch [0xc6, 7, 256] = none := by rfl
example : fetch [0x74, 256] = none := by rfl
example : fetch [0xe8, 256, 0] = none := by rfl
example : fetch [0xe8, 0, 256] = none := by rfl
example : fetch [0xb0, 255, 256] = some (2, .same) := by rfl

-- A final call to itself has a valid target and no valid continuation.
example : step (entry ++ List.replicate 170 0x2f ++ [0xe8, 0xfd, 0xff])
    {initial with pc := 180} = .error := by rfl
example : step image {initial with pc := 0x18, stack := 256^4} = .error := by rfl

#print axioms Monitor.closed
#print axioms Monitor.bounds
#print axioms Monitor.page
#print axioms Monitor.actual
#print axioms Monitor.peak
end Monitor
