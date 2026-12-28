import Reactor.Basic

/-!
When a burn ends for want of flux, and when it never does: `Discharge::driving` in `src/physics_utils/plasma/current.rs`, `Pulse::advance` and
`Pulse::lasts_s` in `src/projects/fluids/pulse.rs`.
-/

namespace Reactor.Burn

open Lean.Grind

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]
  [DecidableLE α]

/-- The share of the current that waves drive: what they could, but no more than the plasma's own pressure leaves to drive. -/
def driven (could bootstrap : α) : α := if could ≤ 1 - bootstrap then could else 1 - bootstrap

/-- `Driving::loop_v`: the volts the solenoid has to give, for a current and a resistance. -/
def loopVolts (could bootstrap current resistance : α) : α :=
  (1 - bootstrap - driven could bootstrap) * current * resistance

/-- The flux used after each of `steps` at `volts`, with `used` gone before. -/
def usedAfter (volts used : α) : List α → α
  | [] => used
  | step :: rest => usedAfter volts (used + volts * step) rest

/-- If the plasma and the waves drive all the current, the solenoid need not. -/
theorem no_volts_if_all_is_driven {could bootstrap current resistance : α} (h : 1 ≤ bootstrap + could) :
    loopVolts could bootstrap current resistance = 0 := by
  have : driven could bootstrap = 1 - bootstrap := by unfold driven; grind
  unfold loopVolts
  rw [this]
  grind

/-- And only then: whatever is short of it takes volts. -/
theorem volts_if_not_all_is_driven {could bootstrap current resistance : α}
    (h : bootstrap + could < 1) (hi : 0 < current) (hr : 0 < resistance) :
    0 < loopVolts could bootstrap current resistance := by
  have e : driven could bootstrap = could := by unfold driven; grind
  have : 0 < 1 - bootstrap - could := by grind
  unfold loopVolts
  rw [e]
  exact OrderedRing.mul_pos (OrderedRing.mul_pos this hi) hr

/-- **A burn whose current is all driven never runs out of flux**: however many steps there are, and however long, no more is used. -/
theorem burns_without_end {could bootstrap current resistance used : α} (h : 1 ≤ bootstrap + could) (steps : List α) :
    usedAfter (loopVolts could bootstrap current resistance) used steps = used := by
  rw [no_volts_if_all_is_driven h]
  induction steps generalizing used with
  | nil => rfl
  | cons step rest ih =>
    unfold usedAfter
    have : used + 0 * step = used := by grind
    rw [this]
    exact ih

/-- Any other lasts `left / volts`: before that there is flux left, and from then on none. -/
theorem lasts_what_is_left_over_the_volts {left volts time : α} (hv : 0 < volts) :
    0 < left - volts * time ↔ time < left / volts := by
  rw [lt_div_iff hv]
  grind

end Reactor.Burn
