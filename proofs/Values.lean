import Reactor

/-!
The definitions the theorems are about, worked out exactly at the numbers of our own reactor: `values.csv`, which the Rust tests hold the Rust to.
So the formulas proved of here and the ones that are run are the same.
-/

open Reactor

/-- `x` to eighteen places after the point, cut off. -/
def places (x : Rat) : String :=
  let scale := 10 ^ 18
  let whole := (x.num.natAbs * scale) / x.den
  let digits := toString (whole % scale)
  let sign := if x.num < 0 then "-" else ""
  s!"{sign}{whole / scale}.{"".pushn '0' (18 - digits.length)}{digits}"

def rows : List (String × Rat) :=
  let face := Coils.faceField 6 7 (7 * 2 / (62 / 10) + 11 / 10)
  [ ("face_field", face),
    ("pressure", Coils.pressure (1 / 800000) face),
    ("winding", Coils.winding (1 / 800000) 35000000 face),
    ("steel", Coils.steel 50000000 (34 / 10) 660000000 (3 / 2)),
    ("solenoid_over_pi", Coils.solenoid 13 (26 / 10) (185 / 100)),
    ("cooling_over", Cooling.over 720 (367 / 10) (2467 / 1000) 251),
    ("cooling_steady", Cooling.steady 720 (367 / 10) (2467 / 1000)),
    ("cooling_lasts", Cooling.lasts 1350000 90000 (Cooling.over 450 (367 / 10) (2467 / 1000) 251)),
    ("waves", Wear.wavesGive (4 / 5) (31 / 17) (3 / 2) (3 / 2)),
    ("wall_years", Wear.years 20 (Wear.rate 10 (6 / 5) (236 / 1000))),
    ("pairs", Energy.pairs (3 / 10)),
    ("overlap", Energy.overlap (133 / 100) (5 / 2)),
    ("left", Energy.left (44 / 100) (147 / 10000) 404),
    ("leg_spreads", Leg.spreads (7 / 10) (24 / 10) (884 / 100)),
    ("leg_room", Leg.room 40 (84 / 100) 150),
    ("needs", Needs.needs (267 / 10) (55 / 10) (99 / 10) 2 2),
    ("bent_over", MoreCoils.bentOver (25 / 10) (3 / 10) (8 / 10)),
    ("bent_over_more", MoreCoils.bentOver (25 / 10 * (3 / 4)) (3 / 10 * (3 / 4)) (8 / 10)),
    ("strained", Structure.strained (25 / 10) (3 / 10) (8 / 10) (3 / 10)),
    ("bending", Structure.bending 3 4 (7 / 2) 1 (-1 / 2)),
    ("halo_pressure", Structure.haloPressure (58 / 100) 15 (53 / 10) (62 / 10) (34 / 10)),
    ("push_out", (Twist.push 23 (117 / 10) (3 / 10) (5 / 10) (12 / 10)).1),
    ("push_up", (Twist.push 23 (117 / 10) (3 / 10) (5 / 10) (12 / 10)).2.2),
    ("between_legs", Twist.betweenLegs 238 (11 / 1) (73 / 10)),
    ("solid_squared", Twist.solidSquared 4777 600),
    ("safety_with", Twist.safetyWith 4 (5 / 100)) ]

def main : IO Unit := do
  IO.println "name,value"
  for (name, value) in rows do
    IO.println s!"{name},{places value}"
