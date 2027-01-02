import Dimensions.Powers

/-!
Where the `26` and the `10` of string theory come from: `src/physics_utils/dimensions/strings.rs`. After Tong, *Lectures on String Theory* (2009); sections are his.

These say what follows **if** things are made of strings. Nothing measured says that they are. The charges of the ghosts, `-26` and `+11`, are taken from him and not proved.
-/

namespace Dimensions.Strings

open Lean.Grind Reactor

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

/-! ### The sum of all whole numbers, and what is left of it -/

attribute [local instance] Semiring.natCast

/-- The first `n` of `1 x - 2 x² + 3 x³ - …`, as `x · Σ (k + 1) (-x) ^ k`. -/
def alternating (x : α) : Nat → α
  | 0 => 0
  | n + 1 => alternating x n + ((n + 1 : Nat) : α) * (x * (-x) ^ n)

/-- That sum in closed form, with what the terms not yet added come to. For `x` under one that goes to nought. -/
theorem alternating_is (x : α) (n : Nat) :
    (1 + x) ^ 2 * alternating x n = x - x * (-x) ^ n * (((n + 1 : Nat) : α) + ((n : Nat) : α) * x) := by
  induction n with
  | zero => unfold alternating; rw [Semiring.pow_zero]; grind
  | succ n ih =>
    unfold alternating
    rw [Semiring.pow_succ (-x) n, Semiring.natCast_succ (n + 1), Semiring.natCast_succ n]
    rw [Semiring.natCast_succ n] at ih
    grind

/-- So with `x` brought to one, `1 - 2 + 3 - 4 + …` is a quarter. -/
def quarter : α := 1 / (1 + 1) ^ 2

/-- **If `1 + 2 + 3 + …` is to have a value at all, it is `-1/12`**: taking four times it away from it leaves `1 - 2 + 3 - …`. That it is to have one is the physics: what is infinite in it is a constant that is put elsewhere (section 2.2.2). -/
theorem minus_a_twelfth {whole : α} (h : whole - 4 * whole = quarter) : whole = -1 / 12 := by
  unfold quarter at h
  grind

/-! ### The first way: the photon and graviton of a string must have no mass (section 2.3) -/

/-- `mass_squared`: of a closed string with `level` waves each way round, over `4 / α'`, in `d` dimensions (eq. 2.26). `d - 2` ways to shake, each with half of `1 + 2 + 3 + …`. -/
def massSquared (level d : α) : α := level + (d - 2) / 2 * (-1 / 12)

/-- **The first shaken state is without mass in `26` dimensions, and in no other number.** -/
theorem twenty_six {d : α} : massSquared 1 d = 0 ↔ d = 26 := by
  unfold massSquared
  grind

/-- Unshaken, it has less than none in more than two: this string's empty space does not last. -/
theorem tachyon {d : α} (h : 2 < d) : massSquared 0 d < 0 := by
  unfold massSquared
  grind

/-! ### The second way: what is left of a symmetry must cancel (section 5.3) -/

/-- `left_over`: `d` dimensions that each bring `each`, and ghosts that bring `ghosts`. -/
def leftOver (d each ghosts : α) : α := d * each + ghosts

/-- **`26` again**, by a way that has nothing in it of the first. -/
theorem twenty_six_again {d : α} : leftOver d 1 (-26) = 0 ↔ d = 26 := by
  unfold leftOver
  grind

/-- **`10` for the superstring**: each dimension brings half as much again, and the new ghosts take `11` back (section 5.3.1). -/
theorem ten {d : α} : leftOver d (1 + 1 / 2) (-26 + 11) = 0 ↔ d = 10 := by
  unfold leftOver
  grind

/-- Of the `26`, four can be the ones we know, and `22` anything that brings as much: it need not be places to go. -/
theorem the_rest_need_not_be_places {inner : α} : leftOver 4 1 (-26) + inner = 0 ↔ inner = 22 := by
  unfold leftOver
  grind

/-! ### Small circles and large ones are the same (section 8) -/

/-- `circle_mass_squared`: that of a string that goes round a circle with `turns` of movement and is wound round it `wound` times; `size` is `α'`, and `shaken` the rest of eq. 8.6. -/
def onCircle (turns wound radius size shaken : α) : α := (turns / radius) ^ 2 + (wound * radius / size) ^ 2 + shaken

/-- **Movement and winding changed about, a circle of `α' / R` is one of `R`.** -/
theorem small_is_large {turns wound radius size shaken : α} (hr : 0 < radius) (hs : 0 < size) :
    onCircle turns wound radius size shaken = onCircle wound turns (size / radius) size shaken := by
  have : radius ≠ 0 := by grind
  have : size ≠ 0 := by grind
  unfold onCircle
  grind

/-- A string that does both is never lighter than this, on a circle of any size. -/
theorem least_on_any_circle {turns wound radius size shaken : α} (hr : 0 < radius) (hs : 0 < size) :
    2 * turns * wound / size + shaken ≤ onCircle turns wound radius size shaken := by
  have : radius ≠ 0 := by grind
  have : size ≠ 0 := by grind
  have e : (turns / radius) * (wound * radius / size) = turns * wound / size := by grind
  have k := OrderedRing.sq_nonneg (a := turns / radius - wound * radius / size)
  unfold onCircle
  grind

end Dimensions.Strings
