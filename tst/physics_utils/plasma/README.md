# `tst/physics_utils/plasma/` — tests for `src/physics_utils/plasma/`

> **Purpose:** Tests of the plasma and fusion physics, mostly against figures and calculations it was
> not made from.
> **Edit here to:** add or fix a test of a reactivity, a field, an orbit or a power balance.
> **Not here:** the formulas, in [`src/physics_utils/plasma/`](../../../src/physics_utils/plasma/README.md).

## What lives here

| File | What it holds the code to |
| --- | --- |
| `fusion_tests.rs` | Reactivities worked out from the ENDF/B-VIII.1 nuclear data; the products' momenta cancel; where the fit ends. |
| `equilibrium_tests.rs` | Each term solves the equation; `J × B = ∇p` and `∇·B = 0` from the field itself; the current recovered round the edge; `q` by following a field line, and a long one staying on its surface; ITER's published volume within `8%`, and `q₉₅`; the D-shape; no field across the X-point; a line just outside the edge ends down one leg or the other. |
| `orbit_tests.rs` | The gyroradius, the `E × B` drift; `3.5 MeV` alphas stay in ITER's field, keeping their toroidal momentum, and are lost without the plasma's current. |
| `tables_tests.rs` | The table between its nodes against the exact field, for ITER and SPARC; places fill the plasma as the density says; the volume inside a surface is the surface's own. |
| `power_tests.rs` | SPARC's published power balance and limits (Creely et al. 2020, Table 2); the confinement fit solved; its L-mode, whose heat is held a quarter less long than theirs; what H-mode takes in SPARC (Hughes et al. 2020) and what keeps it; an even mix of the fuels burns best; the pressure from place to place averages to the mean. |
| `particles_tests.rs` | Every nucleus and gram accounted for, in the plasma, the tube, the divertor and the pumps; a reaction's lost mass is its `17.6 MeV`; Vitela's ITER held steady within his limits; a cold plasma drains at its rate, slower with less pumping and not at all with none; a pellet cools, and is shot only when half of one is missing; the divertor's pressure is the gas flow over the pumps' speed; heating holds the heat; no helium from one fuel alone. |
| `collisions_tests.rs` | The ions' share against its definition summed; an alpha slows in Vitela's ITER in about the time he gives. |
| `structure_tests.rs` | A bar is stretched on the side it is pushed to; a straight bar bends as the textbooks have it, a hoop is only pulled, an unbent coil is not bent; finer steps change nothing; ITER's published loads; the formulas are the ones proved of. |
| `sideways_tests.rs` | How a square bar twists; a coil between stiff braces bends as a clamped beam; braced all round, the braces bear the torque; a pull and a shear together. |
| `rings_tests.rs` | Cut twice as fine, the plasma's field is the same; at the plasma's edge the field of all of them is within a tenth of its own; a ring's field is Biot and Savart's, and a winding's has no end within it; the fit gives the plasma's edge back, with currents ITER's coils can carry; what pushes on them. |
| `coils_tests.rs` | Published coils (ITER, EU-DEMO, ARC) are up to two fifths thicker than the simple model; ITER's solenoid gives its flux; what a solenoid bears is its field's push, summed; the steel is at just the stress allowed. |
| `bent_tests.rs` | A ring's field and push are the exact ones; what coils push on each other adds up to nothing; their energy is what moving one takes; twice as many pieces change nothing. |
| `traced_tests.rs` | A tokamak's middle and twist, by following its lines, are what its flux has; half the steps change nothing; a line that leaves is said to. |
| `strikes_tests.rs` | Three are heavy. What leaks out lands on stripes that do not mind where the wall is, wider if it wanders further, the same in steps half as long; the wall is as far off as asked, and its cells cover it. |
| `stellarator_tests.rs` | The coils make the published shape: hardly any field through its edge, its twist, whole surfaces past it. Room between the coils and before them; what they push; its inner surfaces and its table of the field. |
| `cage_tests.rs` | A beam bends and twists as in textbooks; one part with its likeness bears what the whole ring does; without a shell the coils are not held. |
| `twisters_tests.rs` | What coils beside a tokamak's own are pushed with, and that weaker ones are no way out, as proved in Lean; bent coils' even field is taken off; the twist at an area is read between surfaces. |
| `endurance_tests.rs` | DEMO's wall wears as published; a gentler burn spares the wall and not the plates; the first tritium comes back only if enough is left over. |
| `confinement_tests.rs` | SPARC's time by Butt et al. is theirs; all the fits have ITER hold its heat for some seconds; Murari et al.'s give their own table of reactors. |
| `edge_tests.rs` | ARC's leg spreads its heat as published; what a long leg spares, and that it is what is proved in Lean. ITER's edge is as thin as reckoned elsewhere; the neon goes as the simulations do. |
| `conversion_tests.rs` | The EU's DEMO makes what is published, with water and with helium; helium gives back at its pumps what it gains at the turbine. |
| `proved.rs` | No tests: `holds` compares a value with what Lean makes of the same formula (`proofs/values.csv`). |
| `current_tests.rs` | Lower hybrid waves drive in ARC what its paper says, and as a second review's formula has it; SPARC's own heat against Table 2, a quarter to a third over; the flux ITER's rise and burn take against the published; beams and waves drive what they should, and spare the coil. |
| `instabilities_tests.rs` | An edge burst's size for SPARC and ITER against the published; the core flat after a crash, peaked before one, as usual half way. |
| `plant_tests.rs` | ARC's heat and electricity as published; what a plant takes comes off what it makes; the tritium a gigawatt burns, and the stock it could build up. |
| `superconductor_tests.rs` | A strand's current against what ITER's carry; the margin of its toroidal coils, and the field at which it is gone. |
| `disruption_tests.rs` | SPARC's and ITER's times against the published ones; heat before current. |
| `pellet_tests.rs` | The ablation law at the point it is written for and its three powers; how far a pellet goes in an even plasma, by hand; nothing lost outside one. |
| `vessel_tests.rs` | A cooled surface by hand; an uncooled one against the heat equation solved step by step; the push of `13 T`. |
| `water_tests.rs` | Where water boils, against the release's own check values; none in a vacuum. |

Each is compiled into its source file by `#[path]`. Run them with
`cargo test --no-default-features --lib plasma::`.
