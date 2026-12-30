# `src/physics_utils/plasma/` — plasma and fusion

> **Purpose:** The physics of a fusion reactor, in `f64`: how often nuclei fuse, the magnetic field
> that holds a tokamak's plasma, an ion's path in it, the plasma's power balance and gain, and what it is
> made of as it burns.
> **Edit here to:** add or fix a reaction, a machine, a field, an orbit's step or a loss of heat.
> **Not here:** neutral air and its lattice Boltzmann solver are in [`fluid/`](../../fluid/README.md).
> Many ions at once run on the GPU, in [`compute/plasma_ions.rs`](../../compute/README.md). The
> reactor made of this, `experiment_14`, is [`projects/fluids/reactor.rs`](../../projects/fluids/README.md).

A plasma this hot hardly collides, so it is not a gas like the fluids project's. A magnetic field
holds it, and this directory starts from the force on a charge.

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | Declares the layer; units, axes, and what is left out. |
| `fusion.rs` | `Reaction` (D-T, both D-D branches, D-³He): `reactivity_m3_s` (Bosch & Hale's fit), the products' energies, the share that stays in the plasma. |
| `machine.rs` | `Tokamak`: size, shape, field, current; Greenwald's density limit and the normalised beta. |
| `equilibrium.rs` | `Equilibrium`: an exact solution of the Grad–Shafranov equation for a D-shaped plasma with an X-point under it: the field anywhere in it and just outside, its surfaces, pressure, volume and safety factor, and its field lines (`field_line_m`, and `open_line_m` outside, down to the divertor). |
| `orbit.rs` | `Species`, `Particle` and Boris's step; the gyroradius and gyrofrequency. |
| `collisions.rs` | How electrons, ions and a fast helium nucleus share their heat: the time between collisions, how long the nucleus takes to slow, and what share the ions get. |
| `coils.rs` | How thick the toroidal coils' inner leg must be for a field, a current density and a stress (`CoilDesign::inner_leg`), what room that leaves, and the flux a solenoid gives and what it bears. |
| `bent.rs` | `BentCoil`, a coil bent every way: its field, what it pushes on others and itself, the energy a set of them holds, the least steel that takes, and the most field on a winding. |
| `traced.rs` | `Traced`: follows field lines round a machine that is not the same all the way round, finds the middle of its surfaces, and how far a line winds and whether it keeps to a surface. |
| `strikes.rs` | Where what leaks out of a plasma with bent coils meets the wall round it: `strikes` follows field lines that wander, `Landed` counts them on the wall's cells. |
| `stellarator.rs` | A published stellarator's plasma edge, and the coils found here for it (`coils`); `Inside`, its surfaces, a table of its field and where its ions are born; `Wall`, a wall so far off its edge. |
| `cage.rs` | How coils bent every way are held: `cage`, their cases, the shell between them and the hub as beams in space, and how hard each is strained. |
| `twisters.rs` | Coils that twist a tokamak's field: `Mains`, its main coils bent along the ring; `Evened`, their field without what is alike all round; `surfaces` and `twist_at`, which field lines close and how fast they wind; and why coils beside its own cannot be built (`pushed_n`, `between_legs_n`, `solid_m`). |
| `structure.rs` | Whether what holds the machine together bears its loads: `borne`, a bent bar carrying a current across the coils' field, held at its ends (`Ends`), by least work; `unbent`, the shape of coil its own pull does not bend; the plasma's current that takes a way through the steel when it is lost (`halo_a`, `halo_pressure_pa`), and what a wall round the axis bears of it (`hoop_pa`). |
| `sideways.rs` | How the toroidal coils bear being pushed out of their planes: `wrung`, a closed coil as a beam bent and twisted, with braces (`Brace`) between it and its neighbours; `twists`, how stiff a square bar is to twisting; `together_pa`, a pull and a shear at once. |
| `rings.rs` | The coils round the axis: a ring's field (`ring_field`), what each has to carry to hold a plasma where it is (`Rings::holding`), the field of all of them, and what pushes on each. |
| `endurance.rs` | What wears out over years of burning: `Wear`, the wall's years under neutrons, the plates' under the plasma, and how long until the tritium it began with is bred again. |
| `confinement.rs` | `Fit`, `Discharge::held_by_s`: how long the plasma would hold its heat by six other fits to experiments (Kaye et al. 2006; Butt et al. 2026); `BentFit`, a stellarator by three (Murari et al. 2022). Only to see how far the one used can be trusted. |
| `edge.rs` | `OuterLeg`: what a long leg to the divertor spares. What streams along the field to the divertor's plates, and how much neon it would take to cool it, held against another machine's: the formula's own figures are far too high. |
| `conversion.rs` | What carries the heat out (water, helium or molten salt), what a turbine makes of it by its temperature, what the pumps take, and the room the blanket needs. |
| `current.rs` | What drives the plasma's current: its resistance, the share its own pressure drives and the share beams and waves from outside do, the volts and so the coils' flux it takes, its inductance, and the heat it makes. |
| `instabilities.rs` | What it lives through: `Sawteeth`, the core's crashes, and `Bursts`, the edge's (ELMs): how the core stands between two, and how much heat a burst takes. `Lifecycle::crashed` and `burst` apply them. |
| `disruption.rs` | `Disruption`: how a plasma past a `Limit` ends, its heat first and then its current, and how long each takes; `mitigated`, one made gentler. |
| `power.rs` | `Heat`, the electrons' temperature, the ions' and the energy of the helium still slowing down. `Discharge`: fusion power, radiation, the heat leaking out (IPB98(y,2)), the heating needed, and `Q`, at one moment. |
| `particles.rs` | `Lifecycle`: the plasma as it changes, after Vitela (2004). Fuel comes in as pellets (`fire`) and gas (`Supply`), burns to helium, and all of it leaks out with the heat, to be pumped from under the divertor (`Exhaust`); `advance` moves it all on by one step, and its `Tally` counts every ion in and out. `Torque`, what turns the ring. `Contents`, the ions and their masses; `mass_lost_kg`, what a reaction turns to energy. |
| `pellet.rs` | `Pellet`, a piece of frozen fuel; how fast the plasma boils it away (neutral gas shielding: `ablation_per_s`), and how far in it gets (`track`). |
| `plant.rs` | What a plant round the plasma would give and use up: `Plant::yields`, the heat (its blanket's too), the electricity, what is left for the grid, and the tritium burned and bred. |
| `superconductor.rs` | How much current a strand of niobium-tin carries in a field, at a temperature, squeezed so much; `Cable::margin_k`, how much warmer a coil could be before it quenches. |
| `vessel.rs` | What it does to the machine: how hot a surface gets over water or with none, and how hard a field pushes on its coil. |
| `water.rs` | `boils_c`: at what temperature water boils under pressure (IAPWS R7-97, eq. 31). |
| `tables.rs` | `FieldTable`, the field on a grid in `(R, Z)`, and `births`, places drawn from the plasma as a density says: what the GPU's ions need. `volume_inside`, the share of the volume within each surface. |
| `constants.rs` | Particles (CODATA 2018), `ITER` and `SPARC`, and the solver's resolution. |

## Constants

| Constant | Value | Why |
| --- | --- | --- |
| `ITER`, `SPARC` | `6.2 m`, `5.3 T`, `15 MA`; `1.85 m`, `12.2 T`, `8.7 MA` | Creely et al. (2020), Table 1. |
| `MIN_REACTIVITY_KEV`, `MAX_REACTIVITY_KEV` | `0.2`, `100 keV` | The range of the D-T fit. |
| `HALO_SHARE`, `HALO_SHAKES`; `CARRIER_MAY_PA`, `VESSEL_WALL_MAY_PA`, `COIL_CASE_MAY_PA` | `0.58`, `1.2`; `240`, `176`, `867 MPa` | ITER's loads and what its steel may bear: its *Plant Description Document* (2001), chapters 2.1, 2.2 and 2.4. |
| `BREMSSTRAHLUNG_W_M3_KEV` | `5.34e-37` | Wurzel & Hsu (2022), after eq. (7). |
| `HELIUM_HOLD`, `FUEL_HOLD` | `4.5`, `0.6` | Helium stays `4.5` times as long as heat, fuel `0.6` of that: Vitela (2004), arXiv:physics/0410118. |
| `SOLID_FUEL_ATOMS_M3`, `PELLET_ABLATION_G_S` | `6.1e28`, `39` | Solid deuterium's `204 kg/m³` (arXiv:2412.15824); Parks's law as in arXiv:2009.02856, eq. (17). |
| `PELLET_ARRIVES` | `0.9` | A tenth is lost in a curved guide tube at `300 m/s`: Combs et al. (2005), abstract. |
| `GAS_REACHES` | `0.01` | **Chosen**: sources say only that next to no gas gets into a plasma of ITER's size. |
| `INTERNAL_INDUCTANCE`, `EJIMA` | `0.85`, `0.4` | Sips et al. (2014); PROCESS's default, after Ejima et al. (1982). |
| `H_MODE_KEPT`, `MOST_LOOP_V` | `0.5`, `5 V` | **Chosen**: within the `35` to `70%` of DIII-D's; no plasma but a cold one takes more. |
| `THERMAL_QUENCH_S_M`, `CURRENT_QUENCH_S_M2` | `0.75 ms/m`, `1.67 ms/m²` | How long a disruption takes: Hollmann et al. (2015); Sweeney et al. (2020), eq. (3.1), the quickest seen. |
| `DISRUPTED_KEV`, `DISRUPTED_LEFT` | `15 eV`, `1e-6` | What it leaves: Sweeney et al. (2020); **chosen**. |
| `CRASH_DEPTH`, `MOST_MIXED` | `1`, `0.8` | SPARC's fusion varies by `9%` over a sawtooth, for about `10%` in Rodriguez-Fernandez et al. (2020); **chosen**. |
| `BURST_POWER`, `EDGE_STEP_KEV` | `0.3`, `4.5 keV` | **Chosen** within the `20` to `40%` of Leonard et al. (1997), and between SPARC's and ITER's. |
| `ATOMIC_MASS_KG` | `1.66053906660e-27` | CODATA 2018. |
| `GAS_K`, `BOLTZMANN_J_K` | `273.15 K`; `1.380649e-23` | The temperature gas flows in `Pa m³/s` are counted at; exact. |
| `LONGEST_HEAT_HOLD_S`, `THINNEST_M3` | `10 s`, `5e17` | **Chosen**: a dead plasma still empties, and stops when it is no plasma. |
| `EQUILIBRIUM_ANGLES`, `EQUILIBRIUM_RADII`, `EQUILIBRIUM_BISECTIONS` | `128`, `32`, `50` | The volume to `5e-4`: the edge has a corner at the X-point. |
| `PRESSURE_TOLERANCE` | `1e-9` | How near the pressure asked for. |
| `PROFILE_NODES` | `8` | Gauss and Legendre's places in each smooth stretch of the plasma: its averages to `0.02%`. |
| `WAVES_UNTRAPPED` | `0.8` | What trapped electrons leave of the current lower hybrid waves would drive: ARC's `0.4` over `0.5`. |
| `STEEL_DPA_MW_YEAR`, `STEEL_BEARS_DPA` | `10`; `20` and `50` | Stork et al. (2014): DEMO's first blanket and its second. |
| `PLATES_LOSE_M_YEAR`, `PLATES_THICK_M` | `1` and `10 mm`; `3.5 mm` | Stork et al. (2014); Todd (2013) for the worse. |
| `TRITIUM_TO_BEGIN_KG_W` | `1 kg` for `100 MW` | Abdou et al. (2021), abstract. |
| `SHORT_LEG`, `LONG_LEG` | `0.6` and `0.3`; `1.33` and `0.71` | How long and how far out, in half widths of the plasma: ITER's in this sandbox's field; ARC's, Kuang et al. (2018). |
| `EDGE_DENSITY` | `0.4` | Muraca et al. (2026) for ARC; that it is of the average is **chosen**. |
| `ROUTE_WATER`, `ROUTE_HELIUM`, `ROUTE_SALT` | `299`, `480`, `607 °C`; pumps `1.5`, `4.7`, `1.5%`; `1.82`, `1.82`, `0.89 m` | Barucca et al. (2022), Kovari et al. (2016), ARC. What salt's pumps take was not found: water's is taken. |
| `FIELD_TABLE_COLUMNS`, `FIELD_TABLE_ROWS` | `256`, `512` | The field between nodes to `1e-4`. |
| `BIRTH_GRID` | `200` | The volume inside a place to a part in a thousand. |
| `STEPS_PER_TURN` | `20` | An ion's circle to about `1%`. |

## Rules and invariants

- **Temperature is in keV**, and its name says so. Everything else is SI.
- **`+Y` is the machine's axis**, and `(R, φ, Z)` is right-handed. `Ψ` is positive in the plasma and `0`
  at its edge.
- **No answer is `None`**: a shape with no balance, or a plasma hotter than the reactivity is known
  for.
- **ITER's volume here is `782 m³`**, `7%` under its published `840`: the exact solution's edge is slimmer above
  the X-point than ITER's.
- **What was not read is said to be not read.** Bosch & Hale (1992) and Cerfon & Freidberg (2010) are
  behind paywalls; the tests hold what came from them second-hand to something independent.
- `DVec3` is the only thing taken from Bevy, as in `relativity/`.
- Not re-exported at the crate root: reach it by path.

## Where the tests are

[`tst/physics_utils/plasma/`](../../../tst/physics_utils/plasma/README.md), `#[path]`-included at the
end of each source file (`machine.rs` is tested in `power_tests.rs`).

## Adding a file here

Pure functions in SI and keV, a source for every formula, and a test against something the formula
was not made from.
