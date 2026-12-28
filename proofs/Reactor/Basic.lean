/-!
What the rest builds on: the few facts about products and quotients that `grind` is not given.

Everything here is proved of any linearly ordered field `α`: the rationals, which `Values.lean` computes with, and the real numbers alike.
-/

namespace Reactor

open Lean.Grind

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

theorem inv_pos {a : α} (h : 0 < a) : 0 < a⁻¹ := Field.IsOrdered.inv_pos_iff.mpr h

theorem div_pos {a b : α} (ha : 0 < a) (hb : 0 < b) : 0 < a / b := by
  have := OrderedRing.mul_pos ha (inv_pos hb)
  grind

/-- `a / b ≤ c` is `a ≤ c b`. -/
theorem div_le_iff {a b c : α} (hb : 0 < b) : a / b ≤ c ↔ a ≤ c * b := by
  constructor
  · intro h
    have := OrderedRing.mul_le_mul_of_nonneg_left h (Std.le_of_lt hb)
    grind
  · intro h
    have := OrderedRing.mul_le_mul_of_nonneg_left h (Std.le_of_lt (inv_pos hb))
    grind

/-- `a < c / b` is `a b < c`. -/
theorem lt_div_iff {a b c : α} (hb : 0 < b) : a < c / b ↔ a * b < c := by
  have := div_le_iff (a := c) (c := a) hb
  grind

end Reactor
