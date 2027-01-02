import Dimensions.Powers

/-!
How many dimensions a place has, told by wandering in it: `src/physics_utils/dimensions/walks.rs`.

On a flat space of `d` dimensions a wanderer is back where it set out, after a time `s`, with a chance that goes as `1 / s ^ (d / 2)` (Carlip 2017, eq. 2.6). `root` here is the square root of `s`, so that the power is whole.
That law is taken and not proved.
-/

namespace Dimensions.Walks

open Lean.Grind Reactor

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

def back (share root : α) (d : Nat) : α := share / root ^ d

/-- **Each dimension halves the chance when the time is four times as long**, so the chance tells how many there are, with no need to look at the place from outside. -/
theorem four_times_as_long {share root : α} (hr : 0 < root) (d : Nat) : back share (2 * root) d * 2 ^ d = back share root d := by
  have : root ^ d ≠ 0 := by have := pow_pos hr d; grind
  have : (2 : α) ^ d ≠ 0 := by have := pow_pos (show (0 : α) < 2 by grind) d; grind
  unfold back
  rw [CommSemiring.mul_pow]
  grind

/-- Where one can wander two ways at once, each heedless of the other, the chances multiply and **the dimensions add**. -/
theorem dimensions_add {one other root : α} (hr : 0 < root) (d e : Nat) : back one root d * back other root e = back (one * other) root (d + e) := by
  have : root ^ d ≠ 0 := by have := pow_pos hr d; grind
  have : root ^ e ≠ 0 := by have := pow_pos hr e; grind
  unfold back
  rw [Semiring.pow_add]
  grind

end Dimensions.Walks
