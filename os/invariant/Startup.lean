/- A separate exact prefix calculation. No change to the loop invariant. -/
import Instance

namespace Monitor.Startup

inductive Result where
  | outside
  | limit
  | exit (cells : List Nat) (value : Nat)
  deriving DecidableEq

-- The high byte of BX stays at 7Eh. BL selects the cell. INC sets ZF
-- exactly when its 8-bit result is zero. Track AL too for the adverse case.
def clear : Nat → Nat → Nat → Nat → Bool → Bool → List Nat → Result
  | 0, _, _, _, _, _, _ => .limit
  | n+1, bl, al, value, useBL, repeatAlways, seen =>
    let next := ((if useBL then bl else al) + 1) % 256
    let written := bl :: seen
    if !repeatAlways && next == 0 then .exit written.reverse value
    else clear n (if useBL then next else bl) (if useBL then al else next)
      value useBL repeatAlways written

-- No call, input, data read or variable branch displacement is allowed
-- before offset 14h. Both supported branches return to the store at 0Dh.
def run : List Nat → Result
  | 0x31 :: 0xc0 :: 0x8e :: 0xd8 :: 0x8e :: 0xd0 :: 0xbc :: 0 :: 0x7c :: 0xfb ::
    0xbb :: start :: 0x7e :: 0xc6 :: 7 :: value :: 0xfe :: reg :: j :: 0xf9 :: _ =>
      if start < 256 ∧ value < 256 ∧ (reg = 0xc3 ∨ reg = 0xc0) ∧ (j = 0x75 ∨ j = 0xeb)
      then clear 256 start 0 value (reg == 0xc3) (j == 0xeb) []
      else .outside
  | _ => .outside

set_option maxRecDepth 12000
set_option maxHeartbeats 1000000

theorem writes : run image = .exit (List.range 256) 0 := by decide +kernel

def update (before : Nat → Nat) (value : Nat) (cells : List Nat) : Nat → Nat :=
  cells.foldl (fun mem i j => if i = j then value else mem j) before

theorem effect (before : Nat → Nat) (value : Nat) (cells : List Nat) (cell : Nat) :
    update before value cells cell = if cell ∈ cells then value else before cell := by
  unfold update
  induction cells generalizing before with
  | nil => simp
  | cons i rest ih =>
    rw [List.foldl_cons, ih]
    by_cases hit : cell ∈ rest
    · simp [hit]
    · simp [hit, eq_comm]

theorem zeroed (before : Nat → Nat) (cell : Nat) :
    match run image with
    | .exit cells v => update before v cells cell = if cell < 256 then 0 else before cell
    | _ => False := by
  rw [writes]
  exact (effect before 0 (List.range 256) cell).trans (by simp)

example : run (image.set 0x11 0xc0) = .exit (List.replicate 256 0) 0 := by decide +kernel
example : run (image.set 0x0b 0x80) = .exit (List.range' 128 128) 0 := by decide +kernel
example : run (image.set 0x0f 1) = .exit (List.range 256) 1 := by decide +kernel
example : run (image.set 0x12 0xeb) = .limit := by decide +kernel
example : run (image.set 0x17 0x23) = .exit (List.range 256) 0 := by decide +kernel

#print axioms Monitor.Startup.writes
#print axioms Monitor.Startup.zeroed
end Monitor.Startup
