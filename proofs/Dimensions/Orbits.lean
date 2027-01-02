import Dimensions.Powers

/-!
Orbits in any number of dimensions of space: `src/physics_utils/dimensions/orbits.rs`.

In `n` dimensions a pull that spreads evenly over a sphere falls as `1 / r ^ (n - 1)` (Gauss's law; Tegmark 1997, section II). An orbit keeps its spin, which pushes outward as `1 / r ^ 3` in any number of them,
since it lies in a plane. `m` here is `n - 1`, the power the pull falls by. Ehrenfest (1917) has the result; the proof is ours.
-/

namespace Dimensions.Orbits

open Lean.Grind Reactor

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

/-- `pull`: how hard a body is drawn in at `r`, for each kilogram of it. -/
def pull (strength r : α) (m : Nat) : α := strength / r ^ m

/-- The spin squared of a circle at `at_`: what makes the outward push there the same as the pull. -/
def spin (strength at_ : α) (m : Nat) : α := pull strength at_ m * at_ ^ 3

/-- `net_outward`: the outward push less the pull at `r`, for a body with the spin of the circle at `at_`. -/
def net (strength at_ r : α) (m : Nat) : α := spin strength at_ m / r ^ 3 - pull strength r m

/-- Over what is always positive, it is the difference of two products of powers. -/
theorem net_is {strength at_ r : α} (ha : 0 < at_) (hr : 0 < r) (m : Nat) :
    net strength at_ r m = strength * (at_ ^ 3 * r ^ m - r ^ 3 * at_ ^ m) / (at_ ^ m * r ^ 3 * r ^ m) := by
  have a := pow_pos ha m
  have b := pow_pos hr m
  have c := pow_pos hr 3
  have : at_ ^ m ≠ 0 := by grind
  have : r ^ m ≠ 0 := by grind
  have : r ^ 3 ≠ 0 := by grind
  unfold net spin pull
  grind

/-- On the circle itself the two are equal, in any number of dimensions: circles there are always. -/
theorem circles_exist {strength at_ : α} (ha : 0 < at_) (m : Nat) : net strength at_ at_ m = 0 := by
  rw [net_is ha ha]
  grind

private theorem sign {strength at_ r : α} (hk : 0 < strength) (ha : 0 < at_) (hr : 0 < r) (m : Nat) :
    (0 < at_ ^ 3 * r ^ m - r ^ 3 * at_ ^ m → 0 < net strength at_ r m) ∧
      (at_ ^ 3 * r ^ m - r ^ 3 * at_ ^ m < 0 → net strength at_ r m < 0) := by
  have d := OrderedRing.mul_pos (OrderedRing.mul_pos (pow_pos ha m) (pow_pos hr 3)) (pow_pos hr m)
  rw [net_is ha hr]
  constructor
  · intro h
    exact div_pos (OrderedRing.mul_pos hk h) d
  · intro h
    have := div_pos (OrderedRing.mul_pos hk (show 0 < -(at_ ^ 3 * r ^ m - r ^ 3 * at_ ^ m) by grind)) d
    have : at_ ^ m * r ^ 3 * r ^ m ≠ 0 := by grind
    grind

/-- A larger number stays the larger when both are multiplied by what is positive. -/
private theorem scaled {a b low high : α} (ha : 0 < a) (hb : 0 < b) (h : low < high) : a * low * b < b * high * a := by
  have := OrderedRing.mul_pos (OrderedRing.mul_pos ha hb) (show 0 < high - low by grind)
  grind

/-- What the sign hangs on, where the pull falls more slowly than the push: `m + j + 1 = 3`. -/
private theorem slower {a b : α} (ha : 0 < a) (h : a < b) (m j : Nat) (e : m + (j + 1) = 3) :
    a ^ 3 * b ^ m < b ^ 3 * a ^ m := by
  rw [← e, Semiring.pow_add a m (j + 1), Semiring.pow_add b m (j + 1)]
  exact scaled (pow_pos ha m) (pow_pos (show 0 < b by grind) m) (pow_lt_pow ha h j)

/-- And where it falls faster: `m = 3 + j + 1`. -/
private theorem faster {a b : α} (ha : 0 < a) (h : a < b) (j : Nat) :
    b ^ 3 * a ^ (3 + (j + 1)) < a ^ 3 * b ^ (3 + (j + 1)) := by
  have := scaled (pow_pos ha 3) (pow_pos (show 0 < b by grind) 3) (pow_lt_pow ha h j)
  rw [Semiring.pow_add a 3 (j + 1), Semiring.pow_add b 3 (j + 1), CommSemiring.mul_comm (b ^ 3), CommSemiring.mul_comm (a ^ 3) (b ^ 3 * _)]
  exact this

/-- **In three dimensions or fewer an orbit is held**: put further out it is drawn in, and put further in it is pushed out, however far it was put. -/
theorem held_below_four {strength at_ r : α} (hk : 0 < strength) (ha : 0 < at_) (hr : 0 < r) {m : Nat} (hm : m < 3) :
    (at_ < r → net strength at_ r m < 0) ∧ (r < at_ → 0 < net strength at_ r m) := by
  have e : m + ((2 - m) + 1) = 3 := by omega
  have s := sign hk ha hr m
  constructor
  · intro h
    exact s.2 (by have := slower ha h m (2 - m) e; grind)
  · intro h
    exact s.1 (by have := slower hr h m (2 - m) e; grind)

/-- **In four, nothing holds it**: with a circle's spin the push and the pull are equal everywhere, so the least speed in or out is kept. -/
theorem adrift_in_four {strength at_ r : α} (ha : 0 < at_) (hr : 0 < r) : net strength at_ r 3 = 0 := by
  rw [net_is ha hr]
  grind

/-- **In five or more it is lost**: put further out it is pushed further, and put further in it is drawn further. -/
theorem lost_above_four {strength at_ r : α} (hk : 0 < strength) (ha : 0 < at_) (hr : 0 < r) {m : Nat} (hm : 3 < m) :
    (at_ < r → 0 < net strength at_ r m) ∧ (r < at_ → net strength at_ r m < 0) := by
  obtain ⟨j, rfl⟩ : ∃ j, m = 3 + (j + 1) := ⟨m - 4, by omega⟩
  have s := sign hk ha hr (3 + (j + 1))
  constructor
  · intro h
    exact s.1 (by have := faster ha h j; grind)
  · intro h
    exact s.2 (by have := faster hr h j; grind)

/-- `circle_energy`: a circle's energy over the size `strength / r ^ (n - 2)`, in `n` dimensions, `n` over two: half of it in motion, less what it takes to leave, `1 / (n - 2)`. -/
def energy (n : α) : α := 1 / 2 - 1 / (n - 2)

/-- **Only in under four dimensions is a circle short of the energy to leave.** In four it has just enough, and in more it has some to spare. -/
theorem bound_only_below_four {n : α} (hn : 2 < n) : energy n < 0 ↔ n < 4 := by
  have h : 0 < n - 2 := by grind
  have k := lt_div_iff (a := (1 : α) / 2) (c := 1) h
  unfold energy
  grind

theorem just_leaves_in_four : energy (4 : α) = 0 := by
  unfold energy
  grind

end Dimensions.Orbits
