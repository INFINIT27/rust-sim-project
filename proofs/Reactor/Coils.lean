import Reactor.Basic

/-!
The coils' inner leg and the solenoid: `src/physics_utils/plasma/coils.rs`.

The formulas are Auclair et al. (2026), arXiv:2606.07201, eqs. (1), (4) to (7) and (12). That they describe a coil is theirs to argue and the tests'
to check. What is proved here is what follows from them. `pull` stands for `1 + ½ ln (R_outer / R_inner)`, of which only its sign is used.
-/

namespace Reactor.Coils

open Lean.Grind

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

/-- The field at the coils' face, `half` in from the plasma's middle at `major`: `InnerLeg::field_t`. -/
def faceField (field major half : α) : α := field * major / (major - half)

/-- `B² / 2μ₀`. -/
def pressure (mu field : α) : α := field * field / (2 * mu)

/-- `InnerLeg::winding_m`. -/
def winding (mu density field : α) : α := field / (mu * density)

/-- `InnerLeg::steel_m`. -/
def steel (p radius allowed pull : α) : α := p * radius / allowed * pull

/-- The stress in steel `thick` metres thick: squeezed by `P R / Δ`, and stretched by `pull − 1` times that. -/
def stress (p radius pull thick : α) : α := p * radius / thick + (pull - 1) * (p * radius / thick)

/-- `solenoid_wb`, over `π`. -/
def solenoid (field outer inner : α) : α := 2 * field / 3 * (outer * outer + outer * inner + inner * inner)

/-- The field at the coils is stronger than in the plasma. -/
theorem face_field_is_stronger {field major half : α} (hb : 0 < field) (hh : 0 < half) (hr : half < major) :
    field < faceField field major half := by
  have hd : 0 < major - half := by grind
  have := OrderedRing.mul_pos hb hh
  unfold faceField
  rw [lt_div_iff hd]
  grind

/-- A thicker blanket pushes the coils in, to a stronger field: why the way heat is taken out bears on the reactor's shape. -/
theorem thicker_blanket_is_a_stronger_field {field major half more : α} (hb : 0 < field) (hh : 0 < half)
    (hm : half < more) (hr : more < major) : faceField field major half < faceField field major more := by
  have hd : 0 < major - half := by grind
  have hd' : 0 < major - more := by grind
  have p := OrderedRing.mul_pos (OrderedRing.mul_pos hb (show 0 < major by grind)) (show 0 < more - half by grind)
  unfold faceField
  rw [lt_div_iff hd']
  have e : field * major / (major - half) * (major - more)
      = field * major - field * major * (more - half) / (major - half) := by grind
  have q := div_pos p hd
  rw [e]
  grind

/-- Steel as thick as reckoned is under exactly the stress it may be under. -/
theorem steel_bears_what_it_may {p radius allowed pull : α}
    (hp : 0 < p) (hr : 0 < radius) (ha : 0 < allowed) (hk : 0 < pull) :
    stress p radius pull (steel p radius allowed pull) = allowed := by
  have h1 : p ≠ 0 := by grind
  have h2 : radius ≠ 0 := by grind
  have h3 : allowed ≠ 0 := by grind
  have h4 : pull ≠ 0 := by grind
  unfold stress steel
  grind

/-- Any thicker, and it is under less: the margin added for real coils is on the safe side. -/
theorem thicker_steel_bears_less {p radius allowed pull thick : α}
    (hp : 0 < p) (hr : 0 < radius) (ha : 0 < allowed) (hk : 0 < pull)
    (h : steel p radius allowed pull ≤ thick) : stress p radius pull thick ≤ allowed := by
  have hs : 0 < steel p radius allowed pull :=
    OrderedRing.mul_pos (div_pos (OrderedRing.mul_pos hp hr) ha) hk
  have ht : 0 < thick := by grind
  have e : stress p radius pull thick = p * radius * pull / thick := by unfold stress; grind
  rw [e, div_le_iff ht]
  have := OrderedRing.mul_le_mul_of_nonneg_left h (Std.le_of_lt ha)
  have h3 : allowed ≠ 0 := by grind
  unfold steel at this
  grind

/-- The force goes as the field squared: what `reactor_parts::pushed` takes it to do. -/
theorem force_goes_as_the_field_squared {mu field share : α} (hm : 0 < mu) :
    pressure mu (share * field) = share * share * pressure mu field := by
  have : mu ≠ 0 := by grind
  unfold pressure
  grind

/-- So coils built for `field` bear `share` of it, with `margin` times the stress to spare, just while `share² ≤ margin`. -/
theorem margin_is_in_the_square {p radius pull thick share margin : α}
    (hp : 0 < stress p radius pull thick) :
    stress (share * share * p) radius pull thick ≤ margin * stress p radius pull thick ↔ share * share ≤ margin := by
  have e : stress (share * share * p) radius pull thick = share * share * stress p radius pull thick := by
    unfold stress; grind
  rw [e]
  constructor
  · intro h
    have h' := OrderedRing.mul_le_mul_of_nonneg_left h (Std.le_of_lt (inv_pos hp))
    have : stress p radius pull thick ≠ 0 := by grind
    grind
  · intro h
    have := OrderedRing.mul_le_mul_of_nonneg_left h (Std.le_of_lt hp)
    grind

/-- A solenoid gives no more than if its field filled it to the outside, and no less than what is inside its winding does. -/
theorem solenoid_is_between {field outer inner : α} (hb : 0 < field) (hi : 0 ≤ inner) (ho : inner ≤ outer) :
    2 * field * (inner * inner) ≤ solenoid field outer inner ∧
      solenoid field outer inner ≤ 2 * field * (outer * outer) := by
  have ho' : 0 ≤ outer := by grind
  have h1 := OrderedRing.mul_le_mul_of_nonneg_left ho hi
  have h2 := OrderedRing.mul_le_mul_of_nonneg_left ho ho'
  have a : 0 ≤ outer * outer + outer * inner - 2 * (inner * inner) := by grind
  have b : 0 ≤ 2 * (outer * outer) - outer * inner - inner * inner := by grind
  have hb' : 0 ≤ field := by grind
  have a' := OrderedRing.mul_nonneg hb' a
  have b' := OrderedRing.mul_nonneg hb' b
  unfold solenoid
  constructor <;> grind

end Reactor.Coils
