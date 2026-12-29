import Reactor.Basic

/-!
A tokamak whose coils twist its field beside its current, our hybrid: `src/physics_utils/plasma/twisters.rs`.

That the twist of such coils goes as the square of their current, and adds to that of the plasma's, is taken here and not proved: Rust tests follow field lines for it.
-/

namespace Reactor.Twist

open Lean.Grind

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

/-- The push on a stretch of a coil that runs `out` from the axis, `along` the ring and `up`, in a `field` along the ring: outwards, along the ring and up. `pushed_n`: `I dl × B`. -/
def push (current field out along up : α) : α × α × α :=
  (current * (along * 0 - up * field), current * (up * 0 - out * 0), current * (out * field - along * 0))

/-- However far a stretch is led aside along the ring, the ring's own field pushes it neither more nor less, nor another way. So a main coil can be bent that way at no cost but what the coils do to each other,
where a coil that is added brings a push of its own. -/
theorem led_aside_it_is_pushed_the_same (current field out along aside up : α) :
    push current field out (along + aside) up = push current field out along up := by
  unfold push
  refine Prod.ext ?_ (Prod.ext ?_ ?_) <;> grind

/-- And never along the ring. -/
theorem never_pushed_along_the_ring (current field out along up : α) :
    (push current field out along up).2.1 = 0 := by
  unfold push
  grind

/-- The most bending in what holds the two legs of an added coil, `apart` from each other and pushed opposite ways, for each metre up them: `between_legs_n`. -/
def betweenLegs (current field apart : α) : α := current * field * apart / 4

/-- The square of how thick solid steel has to be that bears `bend` a metre at `may`: `solid_m`. -/
def solidSquared (bend may : α) : α := 6 * bend / may

/-- Added coils with `share` of their current keep `share²` of their twist but have to be held with `share` of the steel's thickness squared: less than whole, the twist goes first. Why weaker ones do not save such a design. -/
theorem weaker_they_lose_twist_before_load {gives current field apart may share : α} (hg : 0 < gives) (hc : 0 < current)
    (hs : 0 < share) (h : share < 1) :
    gives * (share * current) * (share * current) < share * (gives * current * current) ∧
      solidSquared (betweenLegs (share * current) field apart) may = share * solidSquared (betweenLegs current field apart) may := by
  constructor
  · have whole := OrderedRing.mul_pos (OrderedRing.mul_pos hg hc) hc
    have := OrderedRing.mul_pos (OrderedRing.mul_pos hs (show 0 < 1 - share by grind)) whole
    grind
  · unfold solidSquared betweenLegs
    grind

/-- The safety factor of a plasma whose own current would give it `q`, with `twist` from its coils beside: `safety_with`. -/
def safetyWith (q twist : α) : α := 1 / (1 / q + twist)

/-- It stays at `least` or over just while the coils' twist is no more than what is between the two. -/
theorem how_much_twist_there_is_room_for {q twist least : α} (hq : 0 < q) (ht : 0 ≤ twist) (hl : 0 < least) :
    least ≤ safetyWith q twist ↔ twist ≤ 1 / least - 1 / q := by
  have p : 0 < 1 / q := div_pos (show (0 : α) < 1 by grind) hq
  have s : 0 < 1 / q + twist := by grind
  have key : least ≤ safetyWith q twist ↔ least * (1 / q + twist) ≤ 1 := by
    have under := div_le_iff (a := 1) (c := least) s
    unfold safetyWith
    constructor
    · intro h
      have := OrderedRing.mul_le_mul_of_nonneg_right h (Std.le_of_lt s)
      have e : 1 / (1 / q + twist) * (1 / q + twist) = 1 := by
        generalize 1 / q + twist = x at s ⊢
        grind
      grind
    · intro h
      rcases Std.le_total (a := least) (b := 1 / (1 / q + twist)) with g | g
      · exact g
      · have := (under.mp g)
        have same : least * (1 / q + twist) = 1 := by grind
        have e : least = 1 / (1 / q + twist) := by
          generalize 1 / q + twist = x at s same ⊢
          grind
        exact Std.le_of_eq e
  have turned := div_le_iff (a := 1) (b := least) (c := 1 / q + twist) hl
  have e : 1 / least * least = 1 := by grind
  rw [key]
  constructor
  · intro h
    rcases Std.le_total (a := 1 / q + twist) (b := 1 / least) with g | g
    · grind
    · have := turned.mp g
      have same : (1 / q + twist) * least = 1 := by grind
      have : 1 / q + twist = 1 / least := by
        generalize 1 / q + twist = x at same ⊢
        grind
      grind
  · intro h
    have h1 : 1 / q + twist ≤ 1 / least := by grind
    have := OrderedRing.mul_le_mul_of_nonneg_right h1 (Std.le_of_lt hl)
    grind

/-- However much of its current a plasma loses, down to all of it, its field is twisted by no less than its coils do. A tokamak's, with none, comes to nothing. -/
theorem without_its_current_it_is_still_twisted {of_current coils left : α} (hc : 0 ≤ of_current) (hl : 0 ≤ left) :
    coils ≤ left * of_current + coils := by
  have := OrderedRing.mul_nonneg hl hc
  grind

end Reactor.Twist
