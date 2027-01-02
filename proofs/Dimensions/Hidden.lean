import Dimensions.Powers

/-!
Dimensions rolled up small: `src/physics_utils/dimensions/hidden.rs`.

A field on a circle of radius `R` fits round it a whole number of times, and seems to us a ladder of particles (Particle Data Group, *Extra Dimensions*, eqs. 84.2 to 84.5). Natural units, `ħ = c = 1`.
`fade` stands for `exp(-r / R)`, which is taken as a number between nought and one.
-/

namespace Dimensions.Hidden

open Lean.Grind Reactor

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

/-- `rung_mass_squared`: that of the particle that fits round `rung` times. -/
def massSquared (own radius rung : α) : α := own ^ 2 + (rung / radius) ^ 2

/-- Each rung is heavier than the last. -/
theorem the_ladder_climbs {own radius low high : α} (hr : 0 < radius) (h0 : 0 ≤ low) (h : low < high) :
    massSquared own radius low < massSquared own radius high := by
  have i := inv_pos hr
  have a := OrderedRing.mul_nonneg h0 (Std.le_of_lt i)
  have b := OrderedRing.mul_pos (show 0 < high - low by grind) i
  have c := OrderedRing.mul_pos b (show 0 < high * radius⁻¹ + low * radius⁻¹ by grind)
  unfold massSquared
  grind

/-- **With less than one step's energy to spare nothing but the lowest rung can be made**: the circle cannot be told to be there. -/
theorem unseen_below_a_step {own radius rung energy : α} (hr : 0 < radius) (hn : 1 ≤ rung)
    (h : energy ^ 2 < massSquared own radius 1) : energy ^ 2 < massSquared own radius rung := by
  have k : massSquared own radius 1 ≤ massSquared own radius rung := by
    cases Std.le_iff_lt_or_eq.mp hn with
    | inl l => exact Std.le_of_lt (the_ladder_climbs hr (by grind) l)
    | inr e => rw [e]; exact Std.le_refl _
  grind

/-- A smaller circle has the larger step, so is the harder to find. -/
theorem smaller_is_harder {small large : α} (hs : 0 < small) (h : small < large) : 1 / large < 1 / small := by
  have hl : 0 < large := by grind
  have := div_pos (show 0 < large - small by grind) (OrderedRing.mul_pos hs hl)
  have : small ≠ 0 := by grind
  have : large ≠ 0 := by grind
  have e : (large - small) / (small * large) = 1 / small - 1 / large := by grind
  grind

/-- `own_strength`: gravity over what it would be with no dimension hidden, at a place on the circle, `1 + 2 fade + 2 fade² + …`, a term for each rung (Kehagias and Sfetsos 2000, eq. 9) added up. -/
def stronger (fade : α) : α := (1 + fade) / (1 - fade)

/-- That it is that sum: what is left after any number of rungs is the last one's share of it, which goes to nought. -/
def rungs (fade : α) : Nat → α
  | 0 => 1
  | n + 1 => rungs fade n + 2 * fade ^ (n + 1)

theorem stronger_is_the_ladder {fade : α} (h1 : fade < 1) (n : Nat) : stronger fade - rungs fade n = 2 * fade ^ (n + 1) / (1 - fade) := by
  have : 1 - fade ≠ 0 := by grind
  induction n with
  | zero => unfold stronger rungs; rw [Semiring.pow_succ, Semiring.pow_zero]; grind
  | succ n ih =>
    unfold rungs
    rw [Semiring.pow_succ fade (n + 1)]
    grind

/-- **A hidden dimension only ever makes gravity stronger close by.** -/
theorem never_weaker {fade : α} (h0 : 0 < fade) (h1 : fade < 1) : 1 < stronger fade := by
  have := div_pos (show 0 < 2 * fade by grind) (show 0 < 1 - fade by grind)
  have : 1 - fade ≠ 0 := by grind
  unfold stronger
  grind

/-- And by twice `fade` or a little more: what searches look for as a Yukawa term of strength two. -/
theorem two_and_a_little {fade : α} (h1 : fade < 1) : stronger fade = 1 + 2 * fade + 2 * fade ^ 2 / (1 - fade) := by
  have : 1 - fade ≠ 0 := by grind
  unfold stronger
  grind

/-- `planck_mass_power`: the square of the strength of gravity we see, from the room in `extra` hidden dimensions and gravity's own scale (eq. 84.10). -/
def planckSquared (room scale : α) (extra : Nat) : α := room * scale ^ (2 + extra)

/-- **For the gravity we see, more hidden room means a lower scale of its own**: so gravity may only look weak. -/
theorem more_room_lower_scale {room more scale other : α} {extra : Nat} (hr : 0 < room) (h : room < more) (hs : 0 < scale) (ho : 0 < other)
    (same : planckSquared room scale extra = planckSquared more other extra) : other < scale := by
  apply Classical.byContradiction
  intro no
  have p := pow_pos ho (2 + extra)
  have q : scale ^ (2 + extra) ≤ other ^ (2 + extra) := by
    cases Std.le_iff_lt_or_eq.mp (show scale ≤ other by grind) with
    | inl l =>
      have := pow_lt_pow hs l (1 + extra)
      rw [show 1 + extra + 1 = 2 + extra by omega] at this
      exact Std.le_of_lt this
    | inr e => rw [e]; exact Std.le_refl _
  have a := OrderedRing.mul_nonneg (Std.le_of_lt hr) (show 0 ≤ other ^ (2 + extra) - scale ^ (2 + extra) by grind)
  have b := OrderedRing.mul_pos (show 0 < more - room by grind) p
  unfold planckSquared at same
  grind

end Dimensions.Hidden
