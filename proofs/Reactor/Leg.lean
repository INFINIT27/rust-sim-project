import Reactor.Basic

/-!
A long outer leg to the divertor: `src/physics_utils/plasma/edge.rs`. Lengths are in metres; `b` is the field at the plate over that at the leg's start.

The density at which the plasma turns cool before the plate goes as `b · room^(−2/7)`, and the impurity it takes as the square of that. Powers of sevenths are not to be had here, so what is proved is of
`b` and `room`: both push the same way.
-/

namespace Reactor.Leg

open Lean.Grind

variable {α : Type} [Field α] [LE α] [LT α] [Std.LawfulOrderLT α] [Std.IsLinearOrder α] [OrderedRing α]

/-- `OuterLeg::spreads`: how much larger round its end is than its start. -/
def spreads (outwards minor start : α) : α := 1 + outwards * minor / start

/-- `room_m`: the way along the field in which the heat can be given up, `leg` of it in the leg and `up` above. -/
def room (leg b up : α) : α := 2 * leg / 3 * (1 + b + b * b) + up

/-- A leg that ends further out ends in a weaker field. -/
theorem further_out_spreads {outwards minor start : α} (ho : 0 < outwards) (hm : 0 < minor) (hs : 0 < start) :
    1 < spreads outwards minor start := by
  have := div_pos (OrderedRing.mul_pos ho hm) hs
  unfold spreads
  grind

/-- A longer leg has more room. -/
theorem longer_has_more_room {short long b up : α} (hb : 0 < b) (h : short < long) :
    room short b up < room long b up := by
  have hbb := OrderedRing.mul_pos hb hb
  have := OrderedRing.mul_pos (show 0 < long - short by grind) (show 0 < 1 + b + b * b by grind)
  unfold room
  grind

/-- The weaker field takes some of that room away again, but less than it helps: `b / room` still falls, and with it what the leg asks for. -/
theorem weaker_asks_less {leg near far up : α} (hl : 0 < leg) (hu : 0 < up) (hf : 0 < far)
    (h : far < near) (h1 : near ≤ 1) : far * room leg near up < near * room leg far up := by
  have hn : 0 < near := by grind
  have a := OrderedRing.mul_nonneg (Std.le_of_lt hn) (show 0 ≤ 1 - far by grind)
  have b : 0 ≤ 1 - near * far := by grind
  have c := OrderedRing.mul_nonneg (Std.le_of_lt hl) b
  have d := OrderedRing.mul_pos (show 0 < near - far by grind) (show 0 < 2 * (leg * (1 - near * far)) / 3 + up by grind)
  unfold room
  grind

/-- The same heat on a plate that is longer round is less on each metre of it. -/
theorem longer_round_bears_less {heat round more : α} (hh : 0 < heat) (hr : 0 < round) (hm : 0 < more) :
    heat / (round + more) < heat / round := by
  have hs : 0 < round + more := by grind
  have a := (lt_div_iff (a := heat / (round + more)) (c := heat) hr).mpr
  have q := div_pos hh hs
  have e : heat / (round + more) * (round + more) = heat := by
    have : round + more ≠ 0 := by grind
    grind
  have p := OrderedRing.mul_pos q hm
  apply a
  grind

end Reactor.Leg
