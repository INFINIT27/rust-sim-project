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
| `current_tests.rs` | SPARC's own heat against Table 2, a quarter to a third over; the flux ITER's rise and burn take against the published. |
| `disruption_tests.rs` | SPARC's and ITER's times against the published ones; heat before current. |
| `pellet_tests.rs` | The ablation law at the point it is written for and its three powers; how far a pellet goes in an even plasma, by hand; nothing lost outside one. |
| `vessel_tests.rs` | A cooled surface by hand; an uncooled one against the heat equation solved step by step; the push of `13 T`. |

Each is compiled into its source file by `#[path]`. Run them with
`cargo test --no-default-features --lib plasma::`.
