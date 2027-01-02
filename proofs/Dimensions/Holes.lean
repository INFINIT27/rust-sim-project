import Dimensions.Powers

/-!
Orbits round a black hole that does not turn, in `d` dimensions of space and time: `src/physics_utils/dimensions/holes.rs`.

Its metric has `f = 1 - x`, with `x = (horizon / r) ^ p` and `p = d - 3` (Tangherlini 1963; Emparan and Reall 2008, eq. 29). What a body with spin moves in is `V = f (1 + l)`, `l` being its spin squared over `r²`.
`steepness` and `curvature` are `r V'` and `r² V''` with `r ^ -p` differentiated by the power rule, which is taken here and not proved; a Rust test holds them to differences of `V`.
That no such circle is stable for `d > 4` is in Cardoso et al. (2009), under eq. 48; this shorter proof is ours.
-/

namespace Dimensions.Holes

open Lean.Grind Reactor

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

/-- `V = (1 - x)(1 + l)`. -/
def height (x l : α) : α := (1 - x) * (1 + l)

/-- `r V'`. -/
def steepness (p x l : α) : α := p * x * (1 + l) - 2 * l * (1 - x)

/-- `r² V''`. -/
def curvature (p x l : α) : α := 6 * l - p * (p + 1) * x - (p + 2) * (p + 3) * x * l

/-- `circle_spin`: the `l` of a circle. -/
def spin (p x : α) : α := p * x / (2 - (p + 2) * x)

/-- With it the slope is nought, so it is a circle. There is one only outside that of light, where `(p + 2) x = 2`. -/
theorem spin_makes_a_circle {p x : α} (h : 0 < 2 - (p + 2) * x) : steepness p x (spin p x) = 0 := by
  have : 2 - (p + 2) * x ≠ 0 := by grind
  unfold steepness spin
  grind

/-- `circle_curvature`: how it curves there. -/
theorem curvature_of_a_circle {p x : α} (h : 0 < 2 - (p + 2) * x) :
    curvature p x (spin p x) = 2 * p * x * ((2 - p) - (p + 2) * x) / (2 - (p + 2) * x) := by
  have : 2 - (p + 2) * x ≠ 0 := by grind
  unfold curvature spin
  grind

/-- **With five dimensions or more no circle is stable**, at any distance: `V` is at a top there and not in a dip. -/
theorem none_stable_above_four {p x : α} (hp : 2 ≤ p) (hx : 0 < x) (h : 0 < 2 - (p + 2) * x) : curvature p x (spin p x) < 0 := by
  rw [curvature_of_a_circle h]
  have a := OrderedRing.mul_pos (show 0 < p + 2 by grind) hx
  have b := OrderedRing.mul_pos (OrderedRing.mul_pos (show 0 < 2 * p by grind) hx) (show 0 < -((2 - p) - (p + 2) * x) by grind)
  have c := div_pos b h
  have : 2 - (p + 2) * x ≠ 0 := by grind
  grind

/-- With four, they are stable just beyond three times the horizon, `6 G M / c²`, which is where discs end. -/
theorem stable_past_three_horizons_in_four {x : α} (hx : 0 < x) (h : 0 < 2 - (1 + 2) * x) : 0 < curvature 1 x (spin 1 x) ↔ x < 1 / 3 := by
  rw [curvature_of_a_circle h]
  constructor
  · intro k
    have c := OrderedRing.mul_pos k h
    have : 2 - (1 + 2) * x ≠ 0 := by grind
    have e : 2 * 1 * x * ((2 - 1) - (1 + 2) * x) / (2 - (1 + 2) * x) * (2 - (1 + 2) * x) = 2 * x * (1 - 3 * x) := by grind
    rw [e] at c
    apply Classical.byContradiction
    intro no
    have := OrderedRing.mul_nonneg (show 0 ≤ 2 * x by grind) (show 0 ≤ -(1 - 3 * x) by grind)
    grind
  · intro k
    exact div_pos (OrderedRing.mul_pos (show 0 < 2 * 1 * x by grind) (by grind)) h

/-- The height for light, which has spin and no mass. -/
def lightHeight (x l : α) : α := (1 - x) * l

/-- `r² V''` for light. -/
def lightCurvature (p x l : α) : α := 6 * l - (p + 2) * (p + 3) * x * l

/-- **Light's own circle never holds, in any number of dimensions**: light nudged off it falls in or gets away, which is why a hole has a sharp shadow. -/
theorem light_never_settles {p x l : α} (hp : 0 < p) (hl : 0 < l) (h : (p + 2) * x = 2) : lightCurvature p x l < 0 := by
  have a := OrderedRing.mul_pos hp hl
  have : lightCurvature p x l = -(2 * (p * l)) := by unfold lightCurvature; grind
  grind

/-- `shadow_radius`: the height at that circle, from which `(p + 2) / p` in it comes. -/
theorem at_lights_circle {p x : α} (hp : 0 < p) (h : (p + 2) * x = 2) : 1 - x = p / (p + 2) := by
  have : p + 2 ≠ 0 := by grind
  grind

/-- `circle_turning`, squared and times `r²`: from the spin and the energy, `(1 - x)² l / V`. -/
def turning (x l : α) : α := (1 - x) * l / (1 + l)

/-- A circle turns as `p x / 2`, by a clock far away. With `p = 1` this is Kepler's third law, to the horizon. -/
theorem turns_as_kepler {p x : α} (hx : x < 1) (h : 0 < 2 - (p + 2) * x) : turning x (spin p x) = p * x / 2 := by
  have : 2 - (p + 2) * x ≠ 0 := by grind
  have : 1 + spin p x = 2 * (1 - x) / (2 - (p + 2) * x) := by unfold spin; grind
  have : 1 - x ≠ 0 := by grind
  unfold turning
  rw [‹1 + spin p x = _›]
  unfold spin
  grind

/-- A place or a velocity in four directions of space: our three, and a hidden one. -/
structure Arrow (α : Type) where
  x : α
  y : α
  z : α
  hidden : α

def dot (v w : Arrow α) : α := v.x * w.x + v.y * w.y + v.z * w.z + v.hidden * w.hidden

/-- `spin`: how fast what is at `x` and goes with `v` goes round the middle, times its distance, squared. -/
def spinSquared (x v : Arrow α) : α := dot x x * dot v v - dot x v * dot x v

/-- `pull`: towards the middle, by any law `g` of the distance squared and the spin squared. -/
def pull (g : α → α → α) (x v : Arrow α) : Arrow α :=
  let k := g (dot x x) (spinSquared x v)
  ⟨-(k * x.x), -(k * x.y), -(k * x.z), -(k * x.hidden)⟩

/-- The arrow `a` along `e` and `b` along `f`. -/
def inPlane (e f : Arrow α) (a b : α) : Arrow α := ⟨a * e.x + b * f.x, a * e.y + b * f.y, a * e.z + b * f.z, a * e.hidden + b * f.hidden⟩

theorem dot_in_plane {e f : Arrow α} (he : dot e e = 1) (hf : dot f f = 1) (h : dot e f = 0) (a b c d : α) :
    dot (inPlane e f a b) (inPlane e f c d) = a * c + b * d := by
  have : dot (inPlane e f a b) (inPlane e f c d) = a * c * dot e e + (a * d + b * c) * dot e f + b * d * dot f f := by
    unfold dot inPlane
    grind
  rw [this, he, hf, h]
  grind

/-- `free_fall_aside`: **what falls stays in the plane of its place and its velocity, and falls there as in any other**, in our space or out of it. So it may be followed on the flat and put back. -/
theorem falls_in_its_plane {e f : Arrow α} (he : dot e e = 1) (hf : dot f f = 1) (h : dot e f = 0) (g : α → α → α) (a b c d : α) :
    let k := g (a * a + b * b) ((a * a + b * b) * (c * c + d * d) - (a * c + b * d) * (a * c + b * d))
    pull g (inPlane e f a b) (inPlane e f c d) = inPlane e f (-(k * a)) (-(k * b)) := by
  unfold pull spinSquared
  simp only [dot_in_plane he hf h]
  unfold inPlane
  simp only [Arrow.mk.injEq]
  grind

/-- `slice_radius`: what our space has of a ball of size `size`, `aside` from its middle, is a ball with `size² - aside²` for its own size squared. -/
theorem slice_of_a_ball {size aside : α} (v : Arrow α) (h : v.hidden = aside) :
    dot v v = size * size ↔ v.x * v.x + v.y * v.y + v.z * v.z = size * size - aside * aside := by
  unfold dot
  grind

theorem square_nonneg (a : α) : 0 ≤ a * a := by
  rcases Std.IsLinearOrder.le_total (0 : α) a with h | h
  · exact OrderedRing.mul_nonneg h h
  · have := OrderedRing.mul_nonneg (show 0 ≤ -a by grind) (show 0 ≤ -a by grind)
    grind

/-- **Beside the hole by more than its size, our space has nothing of it.** -/
theorem nothing_is_left_past_its_size {size : α} (v : Arrow α) (h : size * size < v.hidden * v.hidden) : dot v v ≠ size * size := by
  have a := square_nonneg v.x
  have b := square_nonneg v.y
  have c := square_nonneg v.z
  unfold dot
  grind

/-- Light that goes along our space, `aside` from the middle, has at least that much spin for its speed. -/
theorem light_in_our_space_has_spin (x v : Arrow α) (h : v.hidden = 0) : x.hidden * x.hidden * dot v v ≤ spinSquared x v := by
  have a := square_nonneg (x.x * v.y - x.y * v.x)
  have b := square_nonneg (x.y * v.z - x.z * v.y)
  have c := square_nonneg (x.z * v.x - x.x * v.z)
  have e : spinSquared x v - x.hidden * x.hidden * dot v v =
      (x.x * v.y - x.y * v.x) * (x.x * v.y - x.y * v.x) + (x.y * v.z - x.z * v.y) * (x.y * v.z - x.z * v.y)
        + (x.z * v.x - x.x * v.z) * (x.z * v.x - x.x * v.z) := by
    unfold spinSquared dot
    rw [h]
    grind
  grind

/-- The energy of light squared, times the distance squared: what it has outward, and `1 - depth` of its spin. -/
def energySquared (depth : α) (x v : Arrow α) : α := dot x v * dot x v + (1 - depth) * spinSquared x v

/-- **Light that an eye in our space sees is aimed at least `aside` from the middle**: its spin over its energy is no less. So once `aside` is past the shadow's radius no light the eye would see is caught, and there is no shadow. -/
theorem light_in_our_space_is_aimed_aside {depth : α} (hd : 0 ≤ depth) (x v : Arrow α) (h : v.hidden = 0) :
    x.hidden * x.hidden * energySquared depth x v ≤ spinSquared x v * dot x x := by
  have spin := light_in_our_space_has_spin x v h
  have square := square_nonneg x.hidden
  have fast : 0 ≤ dot v v := by
    have a := square_nonneg v.x
    have b := square_nonneg v.y
    have c := square_nonneg v.z
    unfold dot
    rw [h]
    grind
  have positive : 0 ≤ spinSquared x v := by
    have := OrderedRing.mul_nonneg square fast
    grind
  have far : 0 ≤ dot x x := by
    have a := square_nonneg x.x
    have b := square_nonneg x.y
    have c := square_nonneg x.z
    unfold dot
    grind
  have one := OrderedRing.mul_nonneg (show 0 ≤ spinSquared x v - x.hidden * x.hidden * dot v v by grind) far
  have two := OrderedRing.mul_nonneg square (OrderedRing.mul_nonneg hd positive)
  have : energySquared depth x v = dot x x * dot v v - depth * spinSquared x v := by
    unfold energySquared spinSquared
    grind
  rw [this]
  grind

end Dimensions.Holes
