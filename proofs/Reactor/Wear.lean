import Reactor.Basic

/-!
What wears out over years, and what lower hybrid waves give. `src/physics_utils/plasma/endurance.rs` and `current.rs` run these.
-/

namespace Reactor.Wear

open Lean.Grind

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

/-- Damage a year: so much for each megawatt-year, where there are `peak` times as many neutrons, at an average `load`. -/
def rate (each peak load : α) : α := each * peak * load

/-- Years until what bears `bears` has had it. -/
def years (bears rate : α) : α := bears / rate

/-- After any time short of that, the damage is within what it bears; and only then. -/
theorem lasts_so_long {bears r t : α} (hr : 0 < r) : t < years bears r ↔ t * r < bears := by
  unfold years
  exact lt_div_iff hr

/-- A gentler burn makes the same energy before the wall is spent: power times years is the wall's own, whatever the power. -/
theorem energy_is_the_walls {bears r : α} (hr : 0 < r) : r * years bears r = bears := by
  have : r ≠ 0 := by grind
  unfold years
  grind

/-- A stock of tritium `dt` later: `over` is bred beyond what is burned, and the share `decays` of it is lost, each a unit of time. -/
def later (over decays dt stock : α) : α := stock + dt * (over - decays * stock)

/-- A stock never falls while no more of it decays than is bred, and that stays so: for any number of steps, each short beside the decay. -/
theorem stock_never_falls {over decays dt stock : α} (ht : 0 ≤ dt) (short : dt * decays ≤ 1)
    (h : decays * stock ≤ over) :
    stock ≤ later over decays dt stock ∧ decays * later over decays dt stock ≤ over := by
  have a : 0 ≤ over - decays * stock := by grind
  have b : 0 ≤ 1 - dt * decays := by grind
  have gains := OrderedRing.mul_nonneg ht a
  have left := OrderedRing.mul_nonneg b a
  unfold later
  constructor <;> grind

/-- So a plant can begin with no more than `over / decays` and hope to have it again. -/
theorem most_stock {over decays stock : α} (hd : 0 < decays) : stock ≤ over / decays ↔ decays * stock ≤ over := by
  have := lt_div_iff (a := over / decays) (b := 1) (c := stock) (by grind)
  have e : over / decays * decays = over := by
    have : decays ≠ 0 := by grind
    grind
  constructor
  · intro h
    have := OrderedRing.mul_le_mul_of_nonneg_left h (Std.le_of_lt hd)
    grind
  · intro h
    have := OrderedRing.mul_le_mul_of_nonneg_left h (Std.le_of_lt (inv_pos hd))
    grind

/-- What waves `slower` than light give in a plasma of effective charge `charge`. -/
def wavesGive (untrapped scale charge slower : α) : α := untrapped * scale * 4 / (5 + charge) / (slower * slower)

/-- It takes less to drive a current in a cleaner plasma. -/
theorem cleaner_is_cheaper {k charge cleaner : α} (hk : 0 ≤ k) (h0 : 0 ≤ cleaner) (h : cleaner ≤ charge) :
    k / (5 + charge) ≤ k / (5 + cleaner) := by
  have p : 0 < 5 + charge := by grind
  have q : 0 < 5 + cleaner := by grind
  rw [div_le_iff p]
  have less := OrderedRing.mul_le_mul_of_nonneg_left h (OrderedRing.mul_nonneg hk (Std.le_of_lt (inv_pos q)))
  have e : k / (5 + cleaner) * (5 + cleaner) = k := by
    have : 5 + cleaner ≠ 0 := by grind
    grind
  grind

end Reactor.Wear
