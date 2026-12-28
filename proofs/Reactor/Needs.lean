import Reactor.Basic

/-!
What a plant takes itself, by its size: `own_needs_w` in `src/projects/fluids/reactor_design.rs`. `round` and `across` are how much larger the machine is than ITER, round the ring and across it;
`cold`, `buildings` and `rest` are what ITER's take. That they grow so is chosen, and not proved: what is proved is what follows from it.
-/

namespace Reactor.Needs

open Lean.Grind

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

/-- `own_needs_w`: the cold by the coils' surface, the buildings by the ground, the rest whatever the size. -/
def needs (cold buildings rest round across : α) : α :=
  cold * round * across + buildings * round * round + rest

/-- A larger machine takes more. -/
theorem larger_takes_more {cold buildings rest small large across : α} (hc : 0 < cold) (hb : 0 < buildings)
    (ha : 0 < across) (hs : 0 < small) (h : small < large) :
    needs cold buildings rest small across < needs cold buildings rest large across := by
  have d : 0 < large - small := by grind
  have a := OrderedRing.mul_pos (OrderedRing.mul_pos hc ha) d
  have b := OrderedRing.mul_pos hb (OrderedRing.mul_pos d (show 0 < large + small by grind))
  unfold needs
  grind

/-- But less for its size: of two machines of one shape, whose power goes as their volume, the larger takes the smaller share of it. -/
theorem larger_takes_a_smaller_share {cold buildings rest small large : α} (hc : 0 < cold) (hb : 0 < buildings)
    (hr : 0 ≤ rest) (hs : 0 < small) (h : small < large) :
    needs cold buildings rest large large * (small * small * small)
      < needs cold buildings rest small small * (large * large * large) := by
  have hl : 0 < large := by grind
  have d : 0 < large - small := by grind
  have ss := OrderedRing.mul_pos hs hs
  have ll := OrderedRing.mul_pos hl hl
  have sl := OrderedRing.mul_pos hs hl
  have a := OrderedRing.mul_pos (show 0 < cold + buildings by grind) (OrderedRing.mul_pos (OrderedRing.mul_pos ss ll) d)
  have b := OrderedRing.mul_nonneg hr
    (Std.le_of_lt (OrderedRing.mul_pos d (show 0 < small * small + small * large + large * large by grind)))
  unfold needs
  grind

end Reactor.Needs
