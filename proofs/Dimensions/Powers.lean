import Reactor.Basic

/-!
What the rest needs of whole powers: the number of dimensions is an exponent, so that a theorem of any number of them is one of any power.

Proved of any linearly ordered field, like all here, with the facts about quotients in `Reactor/Basic.lean`.
-/

namespace Dimensions

open Lean.Grind

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

theorem pow_pos {a : α} (h : 0 < a) (n : Nat) : 0 < a ^ n := by
  induction n with
  | zero => rw [Semiring.pow_zero]; grind
  | succ n ih =>
    rw [Semiring.pow_succ]
    exact OrderedRing.mul_pos ih h

/-- A larger number has the larger powers. -/
theorem pow_lt_pow {a b : α} (ha : 0 < a) (h : a < b) (n : Nat) : a ^ (n + 1) < b ^ (n + 1) := by
  induction n with
  | zero => simp only [Semiring.pow_succ, Semiring.pow_zero]; grind
  | succ n ih =>
    have p := OrderedRing.mul_pos (pow_pos ha (n + 1)) (show 0 < b - a by grind)
    have q := OrderedRing.mul_pos (show 0 < b ^ (n + 1) - a ^ (n + 1) by grind) (show 0 < b by grind)
    rw [Semiring.pow_succ a (n + 1), Semiring.pow_succ b (n + 1)]
    grind

end Dimensions
