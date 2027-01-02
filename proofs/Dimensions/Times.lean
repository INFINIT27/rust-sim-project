import Dimensions.Powers

/-!
Why more than one dimension of time is trouble: `src/physics_utils/dimensions/times.rs`.

A plain wave with `k` waves to the metre in space and `q` along a second time goes round in the first time with `w²` as below, by putting it into the wave equation. Where `w²` is under nought it does not go round but grows, as `exp(√(-w²) t)`.
The setting is Tegmark's (1997, section III), who goes by a theorem of Asgeirsson's; this way of showing it is a common one and ours here. It is of waves given at one moment of the first time. Craig and Weinstein (2009) show
that starts kept to a further rule do have one future, so it is not said that nothing could be foretold.
-/

namespace Dimensions.Times

open Lean.Grind Reactor

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

/-- `turning_squared`. -/
def turning (k q : α) : α := k ^ 2 - q ^ 2

/-- With one time every wave goes round and round, and none grows. -/
theorem none_grows_with_one (k : α) : 0 ≤ turning k 0 := by
  have := OrderedRing.sq_nonneg (a := k)
  unfold turning
  grind

/-- **With two there is no fastest growth**: for any rate there is a wave that grows faster. So the least fault in what is known of now is, however soon, as large as can be. -/
theorem no_fastest_growth (k rate : α) : ∃ q, rate ^ 2 < -turning k q := by
  have a := OrderedRing.sq_nonneg (a := k)
  have b := OrderedRing.sq_nonneg (a := rate)
  refine ⟨k ^ 2 + rate ^ 2 + 1, ?_⟩
  have c := OrderedRing.mul_nonneg (show 0 ≤ k ^ 2 + rate ^ 2 by grind) (show 0 ≤ k ^ 2 + rate ^ 2 + 1 by grind)
  unfold turning
  grind

end Dimensions.Times
