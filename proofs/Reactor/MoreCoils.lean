import Reactor.Structure

/-!
What it costs to make a tokamak's field with more coils, each as much narrower: `src/projects/fluids/reactor_frame.rs`, `coil_wide_m`.

`n` coils share what the whole field pulls and bends them with, and the room there is for them side by side at their inner legs. That each gets an `n`th of all three is what is taken here. Then pulled and bent in its own
plane each is strained as before, but bent over sideways `n` times as much, and together they have more skin for heat to come in by. So our fourth's are only as narrow as they must be where they stand side by side.
-/

namespace Reactor.MoreCoils

open Lean.Grind
open Reactor.Structure

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

/-- `Section::bent_over_pa`: what bending one over sideways strains it. -/
def bentOver (bend wide deep : α) : α := 6 * bend / (deep * wide * wide)

/-- The skin of `n` coils to a metre of their way, that share a width of `wide`. -/
def skin (n wide deep : α) : α := n * (2 * (wide / n + deep))

/-- As many coils as one likes: in its own plane each is strained the same. -/
theorem in_its_plane_it_is_the_same {n pull bend wide deep : α} (hn : 0 < n) (hw : 0 < wide) (hd : 0 < deep) :
    strained (pull / n) (bend / n) (wide / n) deep = strained pull bend wide deep := by
  have a := OrderedRing.mul_pos hw hd
  have b := OrderedRing.mul_pos a hd
  unfold strained
  grind

/-- Sideways each is strained as many times more as there are coils. -/
theorem sideways_it_is_worse {n bend wide deep : α} (hn : 0 < n) (hw : 0 < wide) (hd : 0 < deep) :
    bentOver (bend / n) (wide / n) deep = n * bentOver bend wide deep := by
  have a := OrderedRing.mul_pos (OrderedRing.mul_pos hd hw) hw
  unfold bentOver
  grind

/-- Made `by` times as wide as its share, it is strained that much squared less: so by the root of their number none is worse off. -/
theorem wider_by_the_root_undoes_it {n by_ bend wide deep : α} (hn : 0 < n) (hw : 0 < wide) (hd : 0 < deep)
    (root : by_ * by_ = n) : bentOver (bend / n) (by_ * (wide / n)) deep = bentOver bend wide deep := by
  have a := OrderedRing.mul_pos (OrderedRing.mul_pos hd hw) hw
  unfold bentOver
  grind

/-- More coils have more skin between them, by twice their depth for each. -/
theorem more_have_more_skin {n more wide deep : α} (hn : 0 < n) (h : n < more) (hd : 0 < deep) :
    skin n wide deep < skin more wide deep := by
  have hm : 0 < more := by grind
  have := OrderedRing.mul_pos (show 0 < more - n by grind) hd
  have e1 : skin n wide deep = 2 * wide + 2 * (n * deep) := by unfold skin; grind
  have e2 : skin more wide deep = 2 * wide + 2 * (more * deep) := by unfold skin; grind
  rw [e1, e2]
  grind

end Reactor.MoreCoils
