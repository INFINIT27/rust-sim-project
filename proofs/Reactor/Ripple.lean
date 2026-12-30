import Reactor.Basic

/-!
How uneven separate coils leave a tokamak's field between them: `src/projects/fluids/uneven.rs`.

Where no current runs the field is the slope of a potential, and what `n` alike coils add to an even field between long straight legs goes as `rⁿ cos nφ`. Over the even field, which goes as `1/r`, it is therefore `share ^ n`
times what it is at the coils, `share` being how far out a place is over how far out they are. That form is taken here and not proved: a Rust test holds the field of real coils to what follows from it.
-/

namespace Reactor.Ripple

open Lean.Grind

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

/-- The ripple of `n` coils at a place `share` as far out as they are, `at_coils` being what it would be there. -/
def ripple (at_coils share : α) (n : Nat) : α := at_coils * share ^ n

/-- It is never nought within the coils: no number of them makes the field even. -/
theorem never_nought {at_coils share : α} (hc : 0 < at_coils) (hs : 0 < share) (n : Nat) : 0 < ripple at_coils share n := by
  induction n with
  | zero => unfold ripple; grind
  | succ n ih =>
    have := OrderedRing.mul_pos ih hs
    unfold ripple at *
    rw [Semiring.pow_succ]
    grind

/-- One coil more, and it is less everywhere within them. -/
theorem one_more_and_it_is_less {at_coils share : α} (hc : 0 < at_coils) (hs : 0 < share) (h : share < 1) (n : Nat) :
    ripple at_coils share (n + 1) < ripple at_coils share n := by
  have := OrderedRing.mul_pos (never_nought hc hs n) (show 0 < 1 - share by grind)
  unfold ripple at *
  rw [Semiring.pow_succ]
  grind

/-- As many coils more take the same part of it away again: what it is with some, and with twice as many added, multiply to the square of what is between. So two numbers of coils tell what any other gives. -/
theorem as_many_more_take_the_same_part (at_coils share : α) (n more : Nat) :
    ripple at_coils share n * ripple at_coils share (n + more + more) =
      ripple at_coils share (n + more) * ripple at_coils share (n + more) := by
  unfold ripple
  rw [Semiring.pow_add share (n + more) more, Semiring.pow_add share n more]
  grind

end Reactor.Ripple
