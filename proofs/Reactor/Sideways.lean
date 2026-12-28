import Reactor.Basic

/-!
A closed coil pushed out of its own plane by the field of what goes round the axis: `src/physics_utils/plasma/sideways.rs`, `src/projects/fluids/reactor_frame.rs`.

The push on a stretch of it, times how far that is from the axis, is the coil's current times how much less flux there is within a ring through its one end than through its other: that step is taken here, in
`torque`, and not proved. `flux k` is that flux at the coil's joint `k`; a coil of `n` stretches is closed if its joint `n` is its joint `0`.
-/

namespace Reactor.Sideways

open Lean.Grind

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

/-- What turns the stretch from joint `k` to the next round the axis. -/
def torque (current : α) (flux : Nat → α) (k : Nat) : α := -(current * (flux (k + 1) - flux k))

/-- What turns the `n` stretches from joint `a` on, together. -/
def torques (current : α) (flux : Nat → α) (a : Nat) : Nat → α
  | 0 => 0
  | n + 1 => torques current flux a n + torque current flux (a + n)

/-- The torque on any part of the coil depends on nothing but the flux at its two ends. What two braces have to pass on between them is that, whatever the coil's shape is there. -/
theorem a_part_is_turned_by_the_flux_between_its_ends (current : α) (flux : Nat → α) (a n : Nat) :
    torques current flux a n = current * (flux a - flux (a + n)) := by
  induction n with
  | zero => simp only [torques, Nat.add_zero]; grind
  | succ n ih =>
    simp only [torques, torque, ih, Nat.add_assoc]
    grind

/-- Round the whole closed coil it comes to nothing, whatever the plasma and the rings do: the machine is wrung, and not turned. -/
theorem a_closed_coil_is_not_turned (current : α) (flux : Nat → α) (n : Nat) (closed : flux n = flux 0) :
    torques current flux 0 n = 0 := by
  rw [a_part_is_turned_by_the_flux_between_its_ends, Nat.zero_add, closed]
  grind

/-- The square of `together_pa`, Tresca's measure of a pull and a shear at once. -/
def togetherSquared (pull shear : α) : α := pull * pull + 4 * (shear * shear)

/-- It is no less than the pull alone, nor than twice the shear alone. -/
theorem together_is_no_less_than_either (pull shear : α) :
    pull * pull ≤ togetherSquared pull shear ∧ (2 * shear) * (2 * shear) ≤ togetherSquared pull shear := by
  have square (a : α) : 0 ≤ a * a := by
    rcases Std.le_total (a := 0) (b := a) with h | h
    · exact OrderedRing.mul_nonneg h h
    · have := OrderedRing.mul_nonneg (show 0 ≤ -a by grind) (show 0 ≤ -a by grind)
      grind
  have := square pull
  have := square shear
  unfold togetherSquared
  constructor <;> grind

end Reactor.Sideways
