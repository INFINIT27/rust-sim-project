import Reactor.Basic

/-!
The energy a plasma makes, shares and gives: `src/physics_utils/plasma/power.rs`, `particles.rs` and `plant.rs`.
-/

namespace Reactor.Energy

open Lean.Grind

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

/-- The pairs that can fuse, with `tritium` of the fuel tritium: a factor of `Discharge::fusion_w`. -/
def pairs (tritium : α) : α := tritium * (1 - tritium)

/-- `Discharge::overlap`: the mean of density times temperature over the product of their means. -/
def overlap (density temperature : α) : α := density * temperature / (density + temperature - 1)

/-- No mix of fuels fuses more than an even one. -/
theorem an_even_mix_is_best (tritium : α) : pairs tritium ≤ pairs (1 / 2) := by
  have := OrderedRing.sq_nonneg (a := tritium - 1 / 2)
  unfold pairs
  grind

/-- A plasma peaked in both holds more heat than its averages say, never less. -/
theorem peaked_holds_no_less {density temperature : α} (hd : 1 ≤ density) (ht : 1 ≤ temperature) :
    1 ≤ overlap density temperature := by
  have h : 0 < density + temperature - 1 := by grind
  have := OrderedRing.mul_nonneg (show 0 ≤ density - 1 by grind) (show 0 ≤ temperature - 1 by grind)
  have k := lt_div_iff (a := overlap density temperature) (c := density + temperature - 1) h
  have e : overlap density temperature * (density + temperature - 1) = density * temperature := by
    have : density + temperature - 1 ≠ 0 := by grind
    unfold overlap; grind
  have e' : (density + temperature - 1) / (density + temperature - 1) = 1 := by
    have : density + temperature - 1 ≠ 0 := by grind
    grind
  rw [e', e] at k
  grind

/-- `Lifecycle::shared`: heat given up by the fast helium goes to the electrons and the ions, and some of theirs from one to the other. None is made or lost. -/
theorem sharing_makes_no_heat (electrons ions fast given toIons passed : α) :
    (electrons + given * (1 - toIons) - passed) + (ions + given * toIons + passed) + (fast - given) =
      electrons + ions + fast := by
  grind

/-- What passes between them brings their temperatures together by just the share `gone` of what they were apart. -/
theorem sharing_closes_the_gap {electrons ions capE capI gone : α} (he : 0 < capE) (hi : 0 < capI) :
    let apart := electrons / capE - ions / capI
    let passed := capE * capI / (capE + capI) * apart * gone
    (electrons - passed) / capE - (ions + passed) / capI = (1 - gone) * apart := by
  have h1 : capE ≠ 0 := by grind
  have h2 : capI ≠ 0 := by grind
  have h3 : capE + capI ≠ 0 := by grind
  intro apart passed
  grind

/-- With a fifth of fusion's power in helium, a gain of `5/2` heats a plasma from inside half as much as from outside: the least that `REACTOR_ENDLESS` asks. -/
theorem gain_and_helium {heating gain : α} (hh : 0 < heating) :
    heating / 2 ≤ gain * heating / 5 ↔ 5 / 2 ≤ gain := by
  have n : heating ≠ 0 := by grind
  have k := div_le_iff (a := 5 / 2 * heating) (c := gain) hh
  have e : 5 / 2 * heating / heating = 5 / 2 := by grind
  rw [e] at k
  grind

/-- `Yield::grid_w`, by the gain: `made` joules of heat for each of fusion's, and all the heating comes out again. -/
def grid (turbine made source heating gain own : α) : α :=
  turbine * (made * gain * heating + heating) - heating / source - own

/-- A plant gives power to the grid just when its gain is over this. -/
theorem gain_for_the_grid {turbine made source heating gain own : α}
    (ht : 0 < turbine) (hm : 0 < made) (hh : 0 < heating) :
    0 < grid turbine made source heating gain own ↔
      (heating / source + own - turbine * heating) / (turbine * made * heating) < gain := by
  have hp : 0 < turbine * made * heating := OrderedRing.mul_pos (OrderedRing.mul_pos ht hm) hh
  have k := div_le_iff (a := gain * (turbine * made * heating)) (c := (heating / source + own - turbine * heating) / (turbine * made * heating)) hp
  have n : turbine * made * heating ≠ 0 := by grind
  have e : gain * (turbine * made * heating) / (turbine * made * heating) = gain := by grind
  have e' : (heating / source + own - turbine * heating) / (turbine * made * heating) * (turbine * made * heating)
      = heating / source + own - turbine * heating := by grind
  rw [e, e'] at k
  unfold grid
  grind

/-- What is left for all else of `heat` once a turbine has made electricity of its share and the pumps have had theirs. -/
def left (turbine pumps heat : α) : α := turbine * heat - pumps * heat

/-- Of two ways to take the heat out, the better is the one with more left between turbine and pumps, however much heat there is: a better turbine alone does not settle it. -/
theorem better_way_out {turbine pumps turbine' pumps' heat : α} (hh : 0 < heat) :
    left turbine pumps heat < left turbine' pumps' heat ↔ turbine - pumps < turbine' - pumps' := by
  unfold left
  constructor
  · intro h
    have p := div_pos (show 0 < (turbine' - pumps' - (turbine - pumps)) * heat by grind) hh
    have n : heat ≠ 0 := by grind
    have e : (turbine' - pumps' - (turbine - pumps)) * heat / heat = turbine' - pumps' - (turbine - pumps) := by grind
    rw [e] at p
    grind
  · intro h
    have := OrderedRing.mul_pos (show 0 < turbine' - pumps' - (turbine - pumps) by grind) hh
    grind

/-- Nothing is lost: what the grid gets, what the plant takes and what is thrown away are the heat. -/
theorem all_of_it_goes_somewhere {turbine pumps heat heating own : α} :
    (left turbine pumps heat - heating - own) + pumps * heat + heating + own + (heat - turbine * heat) = heat := by
  unfold left
  grind

end Reactor.Energy
