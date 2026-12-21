import Splendida.RegisterProof
import Splendida.ReplayIndex
import Splendida.Runs
import Splendida.Parity
/-! Member counts for a permissive syntax of serialized documents.
    The structural count is separate from the machine state.
    The contract counts syntactic name/value pairs, including duplicate keys. -/
namespace Members
open Splendida Splendida.Fold Splendida.Traverse Splendida.Representation

inductive Phase where
  | outside | inside | escaped

open Phase

def lexer : Step Phase
  | outside, b => (if b = 34 then inside else outside, b == 58)
  | inside, b => (if b = 34 then outside else if b = 92 then escaped else inside, false)
  | escaped, _ => (inside, false)

/-- Loose primitive tokens and inter-token padding. Every valid whitespace
    run, numeral, boolean and null satisfies this condition. -/
def Plain (w : Bytes) := ∀ b ∈ w, b ≠ 34 ∧ b ≠ 58

/-- A string body can contain a colon. A backslash protects exactly one
    following byte. Hex digits following an escaped u are ordinary bytes. -/
inductive Body : Bytes → Prop
  | nil : Body []
  | data {b w} : b ≠ 34 → b ≠ 92 → Body w → Body (b :: w)
  | escape (b : UInt8) {w} : Body w → Body (92 :: b :: w)

def quoted (w : Bytes) : Bytes := [34] ++ w ++ [34]

inductive Kind where
  | value | fields | elements

/-- Each member constructor adds one to the structural count. Each
    concatenation adds its subcounts. Containers contribute no members. -/
inductive Form : Kind → Bytes → Nat → Prop
  | atom {w} : Plain w → Form .value w 0
  | str {w} : Body w → Form .value (quoted w) 0
  | member {k gap v n} : Body k → Plain gap → Form .value v n →
      Form .fields (quoted k ++ gap ++ [58] ++ v) (n+1)
  | item {w n} : Form .value w n → Form .elements w n
  | empty (j) : j ≠ Kind.value → Form j [] 0
  | more {j x y n m} : j ≠ Kind.value → Form j x n → Form j y m →
      Form j (x ++ [44] ++ y) (n+m)
  | pad {j l x r n} : Plain l → Form j x n → Plain r → Form j (l ++ x ++ r) n
  | object {x n} : Form .fields x n → Form .value ([123] ++ x ++ [125]) n
  | array {x n} : Form .elements x n → Form .value ([91] ++ x ++ [93]) n

def Counts (w : Bytes) (n : Nat) := run lexer outside w = (outside,n)

theorem plain_count {w} (p : Plain w) : Counts w 0 := by
  unfold Counts
  induction w with
  | nil => rfl
  | cons b bs ih =>
    obtain ⟨nq,nc⟩ := p b (.head _)
    have rest := ih (fun z hz => p z (.tail _ hz))
    have ne : (b == 58) = false := by simp [nc]
    simp [run,lexer,nq,ne,rest,weight]

theorem body_count {w} (p : Body w) : run lexer inside w = (inside,0) := by
  induction p with
  | nil => rfl
  | data nq nb _ ih => simp [run,lexer,nq,nb,ih,weight]
  | escape b _ ih =>
    have step : lexer inside 92 = (escaped,false) := by rfl
    simp only [run, step, show lexer escaped b = (inside,false) from rfl, ih]
    rfl

theorem quote_count {w} (p : Body w) : Counts (quoted w) 0 := by
  unfold Counts quoted
  rw [run_append, run_append]
  have h : run lexer outside [34] = (inside,0) := by rfl
  simp only [h,body_count p]
  rfl

theorem append {x y n m} (p : Counts x n) (q : Counts y m) : Counts (x ++ y) (n+m) := by
  unfold Counts at *
  rw [run_append,p]
  simp [q]

theorem structure_count {j x n} (p : Form j x n) : Counts x n := by
  induction p with
  | atom h => exact plain_count h
  | str h => exact quote_count h
  | member h gap _ ih =>
    have colon : Counts [58] 1 := by rfl
    simpa [Nat.add_comm] using append (append (append (quote_count h) (plain_count gap)) colon) ih
  | item _ ih => exact ih
  | empty => rfl
  | more _ _ _ left right =>
    exact append (append left (show Counts [44] 0 from rfl)) right
  | pad a _ b ih => simpa only [Nat.zero_add,Nat.add_zero] using append (append (plain_count a) ih) (plain_count b)
  | object _ ih => simpa only [Nat.zero_add,Nat.add_zero] using append (append (show Counts [123] 0 from rfl) ih) (show Counts [125] 0 from rfl)
  | array _ ih => simpa only [Nat.zero_add,Nat.add_zero] using append (append (show Counts [91] 0 from rfl) ih) (show Counts [93] 0 from rfl)

def source : Bytes :=
  [70,84,48,49,2, 33,0,0, 34,1,0, 57,0,0, 58,0,1, 255,0,0,
   33,1,0, 34,0,0, 91,1,0, 92,2,0, 255,1,0, 255,1,0]


def table : Spec := (readTable source).get (by decide +kernel)
theorem decoded : readTable source = some table := by rfl

def phase : Phase → State table
  | outside => ⟨0, by decide +kernel⟩
  | inside => ⟨1, by decide +kernel⟩
  | escaped => ⟨2, by decide +kernel⟩

set_option maxHeartbeats 4000000 in
theorem transitions : Agrees lexer table.rule phase := by
  intro s b
  have check : ∀ q, allBytes (fun x => decide (table.rule (phase q) x =
      (phase (lexer q x).1, (lexer q x).2))) = true := by
    intro q
    cases q <;> decide +kernel
  exact of_decide_eq_true ((bytes_iff _).1 (check s) b)

/-- The fast branch has no backslash in the active lanes.
    A pending escape must suppress lane zero, including a quote. -/
def active : Phase → BitVec 64
  | escaped => ~~~1#64
  | _ => BitVec.allOnes 64

def initial : Phase → Bool
  | outside => false
  | _ => true

def stable (insideNow : Bool) : Phase := if insideNow then inside else outside

def block (p : Phase) (q c : BitVec 64) (len : Nat) :=
  Parity.summary stable p (initial p) (q &&& active p) (c &&& active p) len

theorem ordinary_step (x : UInt8) (s : Bool) (safe : x ≠ 92) :
    lexer (stable s) x = Parity.lane stable s (x == 34) (x == 58) := by
  by_cases b : x = 34
  · subst x; cases s <;> rfl
  have eq : (x == 34) = false := by simpa using b
  cases s <;> simp [stable,lexer,Parity.lane,b,safe,eq]

theorem all_later (p : Phase) (i : Nat) (h : i+1 < 64) :
    (active p).getLsbD (i+1) = true := by
  cases p <;> simp only [active,BitVec.getLsbD_allOnes,BitVec.getLsbD_not,
    h,decide_true] <;> simp [h]

theorem word_count (p : Phase) (xs : List UInt8) (q c : BitVec 64)
    (cap : xs.length ≤ 64)
    (safe : ∀ i (h : i < xs.length), xs[i] ≠ 92)
    (quotes : ∀ i (h : i < xs.length), q.getLsbD i = (xs[i] == 34))
    (colons : ∀ i (h : i < xs.length), c.getLsbD i = (xs[i] == 58)) :
    run lexer p xs = block p q c xs.length := by
  apply Parity.exact lexer stable p (initial p) xs _ _ cap
  · intro h
    rw [BitVec.getLsbD_and,BitVec.getLsbD_and,quotes _ h,colons _ h]
    cases p with
    | outside => simpa [active,stable] using ordinary_step xs[0] false (safe _ h)
    | inside => simpa [active,stable] using ordinary_step xs[0] true (safe _ h)
    | escaped => simp [lexer,active,Parity.lane,initial,stable]
  · intro i h b
    rw [BitVec.getLsbD_and,BitVec.getLsbD_and,quotes _ h,colons _ h,
        all_later p i (by omega),Bool.and_true,Bool.and_true]
    exact ordinary_step _ _ (safe _ h)

/-- A word may instead be processed scalarly, including any backslash,
    any tail and even the empty slice. This is a semantic interface. -/
inductive Path : List UInt8 → (Phase → Phase × Nat) → Prop
  | scalar (xs) : Path xs (fun s => run lexer s xs)
  | fast (xs : List UInt8) (q c : BitVec 64)
      (cap : xs.length ≤ 64)
      (safe : ∀ i (h : i < xs.length), xs[i] ≠ 92)
      (quotes : ∀ i (h : i < xs.length), q.getLsbD i = (xs[i] == 34))
      (colons : ∀ i (h : i < xs.length), c.getLsbD i = (xs[i] == 58)) :
      Path xs (fun s => block s q c xs.length)
  | join {xs ys a b} (first : Path xs a) (second : Path ys b) :
      Path (xs ++ ys) (fun s => ((b (a s).1).1, (a s).2 + (b (a s).1).2))

theorem path_exact {xs t} (h : Path xs t) (s : Phase) :
    t s = run lexer s xs := by
  induction h generalizing s with
  | scalar => rfl
  | fast xs q c cap safe quotes colons =>
    exact (word_count s xs q c cap safe quotes colons).symm
  | join _ _ first second => simp only [run_append,first,second]

theorem path_count {xs t n} (form : Form .value xs n) (h : Path xs t) :
    t outside = (outside,n) := by
  rw [path_exact h]
  exact structure_count form

theorem counted {j x n} (p : Form j x n) :
    run table.rule (phase outside) x = (phase outside,n) := by
  rw [run_encode _ _ _ transitions]
  have h := structure_count p
  unfold Counts at h
  rw [h]

/-- These are the *necessary* protected bytes under the all-seed,
    all-input obligation. Restricting to valid documents alone could
    change necessity. A first ordinary byte still consumes an escape. -/
def mark (b : UInt8) : Bool := b == 34 || b == 58 || b == 92

theorem required (m : UInt8 → Bool) :
    Runs.Preserves lexer m ↔ m 34 = true ∧ m 58 = true ∧ m 92 = true := by
  rw [← Runs.stable_iff]
  constructor
  · intro h
    refine ⟨?_,?_,?_⟩
    · apply Classical.byContradiction
      intro bad
      have f : m 34 = false := by simpa using bad
      have impossible := h outside 34 f 34 f
      simp [lexer] at impossible
    · apply Classical.byContradiction
      intro bad
      have f : m 58 = false := by simpa using bad
      have impossible := h outside 58 f 58 f
      simp [lexer] at impossible
    · apply Classical.byContradiction
      intro bad
      have f : m 92 = false := by simpa using bad
      have impossible := h inside 92 f 92 f
      simp [lexer] at impossible
  · rintro ⟨h₁,h₂,h₃⟩ s x hx y hy
    have no : ∀ z, m z = false → z ≠ 34 ∧ z ≠ 58 ∧ z ≠ 92 := by
      intro z hz
      exact ⟨fun e => by rw [e,h₁] at hz; contradiction,
        fun e => by rw [e,h₂] at hz; contradiction,
        fun e => by rw [e,h₃] at hz; contradiction⟩
    obtain ⟨a,_,c⟩ := no x hx
    obtain ⟨u,v,w⟩ := no y hy
    cases s <;> simp [lexer,a,c,u,v,w]

theorem ordinary_run {j x y n} (f : Form j x n)
    (pieces : Runs.Segments mark x y) :
    run table.rule (phase outside) y = (phase outside,n) := by
  have st := (Runs.stable_iff lexer mark).mpr ((required mark).mpr (by decide))
  rw [run_encode _ _ _ transitions, Runs.segments_sound lexer mark st pieces]
  have h := structure_count f
  unfold Counts at h
  rw [h]

/-- The decoded countdown operates on the actual shortened slice. Its trace
    concerns that slice only. The original document supplies the count. -/
def ShortCount (a : Abi) (code : Bytes) : Prop :=
  ∃ instructions, RegisterImage.decode a code = some instructions ∧
    ∀ (mem : Nat → UInt8) (base len n : Nat) (original : Bytes),
      len < Cursor.W32 → base + len ≤ Cursor.W64 →
      Form .value original n →
      Runs.Segments mark original (Cursor.slice mem base 0 len) →
      ∃ d, Countdown.run (RegisterRule.step instructions) mem base len 0 = some d ∧
        d.st = 0 ∧ d.count = n ∧ d.left = 0 ∧
        d.trace = (List.range len).map (fun j => base+j)

theorem shortened_count {a : Abi} {code cert : Bytes}
    (ok : RegisterProof.Claim a code source cert) : ShortCount a code := by
  obtain ⟨program,t,e,h,read,_,_,zero,_,_,call⟩ := ok
  have same := Option.some.inj (read.symm.trans decoded)
  subst t
  refine ⟨program,h,?_⟩
  intro mem base len n original small space form cuts
  have k := call mem base len (phase outside)
  dsimp only at k
  have reset : e (phase outside) = 0 := zero
  rw [Nat.mod_eq_of_lt small, ordinary_run form cuts, reset] at k
  obtain ⟨d,r,_,left,_,trace,st,total,_⟩ := k space
  exact ⟨d,r,st,total,left,trace⟩

/-- The machine contract is for a single call from reset on a complete
    derivation. Other chunks follow the transition theorem without an
    assumption that they end outside a string. -/
def MachineCount (a : Abi) (code : Bytes) : Prop :=
  ∃ instructions, RegisterImage.decode a code = some instructions ∧
  ∀ (mem : Nat → UInt8) (base len n : Nat),
    len < Cursor.W32 → base + len ≤ Cursor.W64 →
    Form .value (Cursor.slice mem base 0 len) n →
    ∃ d, Countdown.run (RegisterRule.step instructions) mem base len 0 = some d ∧
      d.st = 0 ∧ d.count = n ∧ d.left = 0 ∧
      d.trace = (List.range len).map (fun j => base+j)

theorem decoded_count {a : Abi} {code cert : Bytes}
    (ok : RegisterProof.Claim a code source cert) : MachineCount a code := by
  obtain ⟨program,t,e,h,read,_,_,zero,_,_,call⟩ := ok
  have same := Option.some.inj (read.symm.trans decoded)
  subst t
  refine ⟨program,h,?_⟩
  intro mem base len n small space form
  have k := call mem base len (phase outside)
  dsimp only at k
  have reset : e (phase outside) = 0 := zero
  rw [Nat.mod_eq_of_lt small, counted form, reset] at k
  obtain ⟨d,r,_,left,_,trace,st,total,_⟩ := k space
  exact ⟨d,r,st,total,left,trace⟩

theorem indexed_count {l : ReplayIndex.Layout} {w n}
    (ok : ReplayIndex.Claim source l) (form : Form .value w n) :
    let out := run (ReplayIndex.step l) 0 w
    (out.1 >>> 4) = 0 ∧ out.2 = n := by
  obtain ⟨t,read,_,_,valid⟩ := ok
  have same := Option.some.inj (read.symm.trans decoded)
  subst t
  have v := valid (phase outside) w
  dsimp only at v
  rw [counted form] at v
  have h : ((run (ReplayIndex.step l) 0 w).1 >>> 4).toNat = 0 := v.1
  exact ⟨UInt8.toNat_inj.mp h,v.2.1⟩

def windows : Bytes :=
  [0x49,0x89,0xc9,0x45,0x0f,0xb6,0xd0,0x31,0xc0,0x85,0xd2,0x0f,0x84,0x66,0x00,0x00,
   0x00,0x45,0x0f,0xb6,0x01,0x45,0x89,0xc3,0x41,0x80,0xf3,0x3a,0x45,0x09,0xd3,0x41,
   0x80,0xfb,0x00,0x41,0x0f,0x94,0xc3,0x44,0x01,0xd8,0x41,0x80,0xf0,0x5c,0x41,0x80,
   0xf2,0x01,0x45,0x89,0xc3,0x45,0x09,0xd3,0x41,0x80,0xfb,0x00,0x41,0x0f,0x94,0xc3,
   0x41,0xf6,0xdb,0x41,0x80,0xe3,0x04,0x41,0x80,0xf2,0x01,0x45,0x09,0xda,0x41,0x80,
   0xf8,0x7e,0x41,0x0f,0x94,0xc0,0x45,0x31,0xc2,0x44,0x89,0xd1,0xc1,0xe1,0x02,0x41,
   0xba,0x10,0x11,0x30,0x00,0x41,0xd3,0xea,0x41,0x83,0xe2,0x0f,0x49,0xff,0xc1,0xff,
   0xca,0x0f,0x85,0x9a,0xff,0xff,0xff,0x49,0xc1,0xe2,0x20,0x4c,0x09,0xd0,0xc3]

def winState : Bytes :=
  [0x53,0x46,0x30,0x31,0x02,0x02,0x00,0x01,0x03]

def system : Bytes :=
  [0x49,0x89,0xf9,0x44,0x0f,0xb6,0xd2,0x89,0xf2,0x31,0xc0,0x85,0xd2,0x0f,0x84,0x66,
   0x00,0x00,0x00,0x45,0x0f,0xb6,0x01,0x45,0x89,0xc3,0x41,0x80,0xf3,0x3a,0x45,0x09,
   0xd3,0x41,0x80,0xfb,0x00,0x41,0x0f,0x94,0xc3,0x44,0x01,0xd8,0x41,0x80,0xf0,0x5c,
   0x41,0x80,0xf2,0x01,0x45,0x89,0xc3,0x45,0x09,0xd3,0x41,0x80,0xfb,0x00,0x41,0x0f,
   0x94,0xc3,0x41,0xf6,0xdb,0x41,0x80,0xe3,0x04,0x41,0x80,0xf2,0x01,0x45,0x09,0xda,
   0x41,0x80,0xf8,0x7e,0x41,0x0f,0x94,0xc0,0x45,0x31,0xc2,0x44,0x89,0xd1,0xc1,0xe1,
   0x02,0x41,0xba,0x10,0x11,0x30,0x00,0x41,0xd3,0xea,0x41,0x83,0xe2,0x0f,0x49,0xff,
   0xc1,0xff,0xca,0x0f,0x85,0x9a,0xff,0xff,0xff,0x49,0xc1,0xe2,0x20,0x4c,0x09,0xd0,
   0xc3]

def sysState : Bytes :=
  [0x53,0x46,0x30,0x31,0x01,0x02,0x00,0x01,0x03]

set_option maxHeartbeats 30000000 in
theorem windows_claim : RegisterProof.Claim .windows windows source winState :=
  RegisterProof.sound .windows windows source winState (by decide +kernel)

theorem windows_count : MachineCount .windows windows :=
  decoded_count windows_claim

theorem windows_short : ShortCount .windows windows :=
  shortened_count windows_claim


set_option maxHeartbeats 30000000 in
theorem system_claim : RegisterProof.Claim .sysv system source sysState :=
  RegisterProof.sound .sysv system source sysState (by decide +kernel)

theorem system_count : MachineCount .sysv system :=
  decoded_count system_claim

theorem system_short : ShortCount .sysv system :=
  shortened_count system_claim


end Members

/-- Only a test comparison. The caller must require success and exact
    equality with the five named files in this order. -/
def main : IO Unit := do
  let out ← IO.getStdout
  let data := Members.source ++ Members.windows ++ Members.winState ++
    Members.system ++ Members.sysState
  out.write ⟨data.toArray⟩
  out.flush
