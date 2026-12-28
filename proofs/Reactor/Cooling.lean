import Reactor.Basic

/-!
The cooling towers and their basin: `Cooling` and `Burn::soak` in `src/projects/fluids/reactor.rs`, and `Protection::ease` in
`src/projects/fluids/protection.rs`.
-/

namespace Reactor.Cooling

open Lean.Grind

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]
  [DecidableLE α]

/-- `Cooling::over_w`. -/
def over (towers idle each fusion : α) : α := idle + each * fusion - towers

/-- `Cooling::steady_w`, where the towers are enough for a machine that does not fuse. -/
def steady (towers idle each : α) : α := (towers - idle) / each

/-- `Burn::soak`: the basin's heat a step later. It is never colder than it began. -/
def soak (over warmed step : α) : α := if 0 ≤ warmed + over * step then warmed + over * step else 0

/-- And after each of many. -/
def soakAll (over warmed : α) : List α → α
  | [] => warmed
  | step :: rest => soakAll over (soak over warmed step) rest

/-- `Cooling::lasts_s`. -/
def lasts (holds warmed over : α) : α := (holds - warmed) / over

/-- The towers keep up just while the power is no more than the steady one. -/
theorem steady_is_what_the_towers_carry {towers idle each fusion : α} (he : 0 < each) :
    over towers idle each fusion ≤ 0 ↔ fusion ≤ steady towers idle each := by
  have h := lt_div_iff (a := steady towers idle each) (c := 0) he
  have e : steady towers idle each * each = towers - idle := by
    have : each ≠ 0 := by grind
    unfold steady; grind
  have k := div_le_iff (a := fusion * each) (c := steady towers idle each) he
  have e' : fusion * each / each = fusion := by
    have : each ≠ 0 := by grind
    grind
  rw [e'] at k
  unfold over
  grind

/-- **A basin the towers keep up with never fills**: it is never warmer than it was, for any number of steps of any length. -/
theorem never_fills {over warmed : α} (ho : over ≤ 0) (hw : 0 ≤ warmed) (steps : List α) (hs : ∀ s ∈ steps, 0 ≤ s) :
    soakAll over warmed steps ≤ warmed := by
  induction steps generalizing warmed with
  | nil => unfold soakAll; grind
  | cons step rest ih =>
    have h0 : 0 ≤ step := hs step (by simp)
    have h1 : 0 ≤ (-over) * step := OrderedRing.mul_nonneg (by grind) h0
    have a : soak over warmed step ≤ warmed := by unfold soak; grind
    have b : 0 ≤ soak over warmed step := by unfold soak; grind
    have := ih b (fun s h => hs s (by simp [h]))
    unfold soakAll
    grind

/-- One they do not is full after just as long as is said. -/
theorem full_when_said {holds warmed over : α} (ho : 0 < over) : warmed + over * lasts holds warmed over = holds := by
  have : over ≠ 0 := by grind
  unfold lasts
  grind

/-- Turned down to a density whose square is `share` of the steady power over the present one, fusion, which goes as the density squared, is under what can be
cooled for ever. -/
theorem easing_is_enough {fusion steadyPower share density : α}
    (hf : 0 < fusion) (hs : 0 < steadyPower) (h1 : share < 1)
    (hd : density * density = share * steadyPower / fusion) :
    density * density * fusion < steadyPower := by
  have hf' : fusion ≠ 0 := by grind
  have := OrderedRing.mul_pos hs (show 0 < 1 - share by grind)
  have e : share * steadyPower / fusion * fusion = share * steadyPower := by grind
  rw [hd, e]
  grind

end Reactor.Cooling
