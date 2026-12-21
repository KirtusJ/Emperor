/-!
Run `lean Bounds.lean` to check the arithmetic transcribed from the three examples.
Matching file bytes identifies this source. It does not check the proofs.
The statements below do not verify the CSV files, paired.py or the inventory checker.

For any positive integer d, record readings in units of 1/d. The mean has
numerator n and denominator 3*d, so no integer division or rounding is needed.
Here x is B₁, y is A₃ and b is B₃, all in scaled units.
-/

namespace Observations

def Reading (d x : Int) : Prop := 0 ≤ x ∧ x ≤ 10 * d

def numerator (d x y b : Int) : Int :=
  (4 * d - x) + (7 * d - 3 * d) + (y - b)

def PartialMean (d n : Int) : Prop :=
  ∃ x y, Reading d x ∧ Reading d y ∧ n = numerator d x y (9 * d)

/-- partial.csv admits every numerator on the grid from −11/3 to 3. -/
theorem partial_range (d n : Int) (hd : 0 < d) :
    PartialMean d n ↔ -11 * d ≤ n ∧ n ≤ 3 * (3 * d) := by
  unfold PartialMean Reading numerator
  constructor
  · rintro ⟨x, y, hx, hy, rfl⟩
    omega
  · intro h
    by_cases hn : n ≤ -d
    · exact ⟨-d - n, 0, by omega⟩
    · exact ⟨0, n + d, by omega⟩

theorem partial_endpoints (d : Int) (hd : 0 < d) :
    PartialMean d (-11 * d) ∧ PartialMean d (3 * (3 * d)) := by
  unfold PartialMean Reading numerator
  exact ⟨⟨10 * d, 0, by omega⟩, ⟨0, 10 * d, by omega⟩⟩

theorem partial_excludes_four (d : Int) (hd : 0 < d) :
    ¬ PartialMean d (4 * (3 * d)) := by
  rw [partial_range d _ hd]
  omega

/-- two.csv has B₁ = 0 and B₃ = 6. Its mean reaches 4 exactly when A₃ = 10. -/
theorem two_bounds (d y : Int) (hy : Reading d y) :
    2 * d ≤ numerator d 0 y (6 * d) ∧
    numerator d 0 y (6 * d) ≤ 4 * (3 * d) ∧
    (numerator d 0 y (6 * d) = 4 * (3 * d) ↔ y = 10 * d) := by
  unfold Reading at hy
  unfold numerator
  omega

theorem complete_eq_four (d : Int) (hd : 0 < d) :
    numerator d 0 (10 * d) (6 * d) = 4 * (3 * d) :=
  (two_bounds d (10 * d) (by unfold Reading; omega)).2.2.mpr rfl

end Observations
