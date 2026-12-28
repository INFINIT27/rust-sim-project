import Reactor.Basic

/-!
A bar pushed sideways by a magnetic field: `src/physics_utils/plasma/structure.rs`.

What is proved is of a bar between two hinges `span` apart, pushed square to itself by the same `push` on every metre, whatever its shape. `x` and `y` are how far along the line between the hinges a
place in it is, and how far off that line. That the push on what lies between a hinge and that place is `push` times the line between them, and square to it at its middle, is what makes the
bending there depend on nothing but where it is: that step is taken here, in `bending`, and not proved. The Rust sums the push piece by piece, and is held to this one.
-/

namespace Reactor.Structure

open Lean.Grind

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

/-- The bending at `(x, y)`: the hinge's half of the push, less the push up to there, and what the `thrust` between the hinges undoes. -/
def bending (push span thrust x y : α) : α := push / 2 * (x * (span - x) - y * y) - thrust * y

/-- `Section::strained_pa`. -/
def strained (pull bend wide deep : α) : α := pull / (wide * deep) + 6 * bend / (wide * deep * deep)

/-- `halo_pressure_pa`, without the `2π`. -/
def haloPressure (share current field major radius : α) : α := share * current * (field * major) / (radius * radius)

private theorem square_is_no_less_than_nought (a : α) : 0 ≤ a * a := by
  rcases Std.le_total (a := 0) (b := a) with h | h
  · exact OrderedRing.mul_nonneg h h
  · have := OrderedRing.mul_nonneg (show 0 ≤ -a by grind) (show 0 ≤ -a by grind)
    grind

/-- A straight bar is bent most in its middle, by `push · span² / 8`. -/
theorem straight_is_bent_most_in_the_middle {push span thrust x : α} (hp : 0 < push) :
    bending push span thrust x 0 ≤ push * (span * span) / 8 := by
  have s : 0 ≤ (x - span / 2) * (x - span / 2) := square_is_no_less_than_nought _
  have := OrderedRing.mul_nonneg (Std.le_of_lt hp) s
  unfold bending
  grind

/-- A bar that is part of a circle through both hinges, whose middle is `off` from the line between them, is not bent at all if they hold it with a thrust of `push · off`: it is only pulled. Why what carries the divertor is
curved as the vessel is, and why it has to be pinned at both ends. -/
theorem a_hoop_is_not_bent {push span off x y : α}
    (on_circle : x * (span - x) - y * y = 2 * off * y) : bending push span (push * off) x y = 0 := by
  unfold bending
  grind

/-- Free to slide, it has no thrust, and over the middle is bent by `push / 2 · (y² − span² / 4)`: past half its span from the line, the more the further it is, and the deeper the vessel, the more it matters that both ends are pinned. -/
theorem sliding_a_deeper_bar_is_bent_more {push span y z : α} (hp : 0 < push) (hy : 0 < y) (h : y < z) :
    -(bending push span 0 (span / 2) y) < -(bending push span 0 (span / 2) z) := by
  have := OrderedRing.mul_pos hp (OrderedRing.mul_pos (show 0 < z - y by grind) (show 0 < z + y by grind))
  unfold bending
  grind

/-- A deeper section is strained less by the same pull and bending. -/
theorem deeper_is_strained_less {pull bend wide deep more : α} (hn : 0 < pull) (hm : 0 < bend) (hw : 0 < wide)
    (hd : 0 < deep) (h : deep < more) : strained pull bend wide more < strained pull bend wide deep := by
  have hm' : 0 < more := by grind
  have a1 := OrderedRing.mul_pos hw hd
  have b1 := OrderedRing.mul_pos hw hm'
  have a2 := OrderedRing.mul_pos a1 hd
  have b2 := OrderedRing.mul_pos b1 hm'
  have one : pull / (wide * more) < pull / (wide * deep) := by
    rw [lt_div_iff a1]
    have e : pull / (wide * more) * (wide * deep) = pull - pull / (wide * more) * (wide * (more - deep)) := by grind
    have := OrderedRing.mul_pos (div_pos hn b1) (OrderedRing.mul_pos hw (show 0 < more - deep by grind))
    rw [e]
    grind
  have two : 6 * bend / (wide * more * more) < 6 * bend / (wide * deep * deep) := by
    rw [lt_div_iff a2]
    have e : 6 * bend / (wide * more * more) * (wide * deep * deep)
        = 6 * bend - 6 * bend / (wide * more * more) * (wide * ((more - deep) * (more + deep))) := by grind
    have := OrderedRing.mul_pos (div_pos (show 0 < 6 * bend by grind) b2)
      (OrderedRing.mul_pos hw (OrderedRing.mul_pos (show 0 < more - deep by grind) (show 0 < more + deep by grind)))
    rw [e]
    grind
  unfold strained
  grind

/-- The same halo current pushes less hard on a wall further from the axis. -/
theorem further_out_is_pushed_less {share current field major near far : α} (hs : 0 < share) (hi : 0 < current)
    (hb : 0 < field) (hr : 0 < major) (hn : 0 < near) (h : near < far) :
    haloPressure share current field major far < haloPressure share current field major near := by
  have hf : 0 < far := by grind
  have load := OrderedRing.mul_pos (OrderedRing.mul_pos hs hi) (OrderedRing.mul_pos hb hr)
  have nn := OrderedRing.mul_pos hn hn
  have ff := OrderedRing.mul_pos hf hf
  unfold haloPressure
  rw [lt_div_iff nn]
  have q := OrderedRing.mul_pos (div_pos load ff)
    (OrderedRing.mul_pos (show 0 < far - near by grind) (show 0 < far + near by grind))
  have e : share * current * (field * major) / (far * far) * (near * near)
      = share * current * (field * major)
        - share * current * (field * major) / (far * far) * ((far - near) * (far + near)) := by grind
  rw [e]
  grind

end Reactor.Structure
