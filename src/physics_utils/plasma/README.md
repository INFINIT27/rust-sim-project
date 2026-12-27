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
| `current.rs` | What drives the plasma's current: its resistance, the share its own pressure drives, the volts and so the coils' flux it takes, its inductance, and the heat it makes. |
| `disruption.rs` | `Disruption`: how a plasma past a `Limit` ends, its heat first and then its current, and how long each takes. |
| `power.rs` | `Heat`, the electrons' temperature, the ions' and the energy of the helium still slowing down. `Discharge`: fusion power, radiation, the heat leaking out (IPB98(y,2)), the heating needed, and `Q`, at one moment. |
| `particles.rs` | `Lifecycle`: the plasma as it changes, after Vitela (2004). Fuel comes in as pellets (`fire`) and gas (`Supply`), burns to helium, and all of it leaks out with the heat, to be pumped from under the divertor (`Exhaust`); `advance` moves it all on by one step, and its `Tally` counts every ion in and out. `Torque`, what turns the ring. `Contents`, the ions and their masses; `mass_lost_kg`, what a reaction turns to energy. |
| `pellet.rs` | `Pellet`, a piece of frozen fuel; how fast the plasma boils it away (neutral gas shielding: `ablation_per_s`), and how far in it gets (`track`). |
| `vessel.rs` | What it does to the machine: how hot a surface gets over water or with none, and how hard a field pushes on its coil. |
| `tables.rs` | `FieldTable`, the field on a grid in `(R, Z)`, and `births`, places drawn from the plasma as a density says: what the GPU's ions need. `volume_inside`, the share of the volume within each surface. |
| `constants.rs` | Particles (CODATA 2018), `ITER` and `SPARC`, and the solver's resolution. |

## Constants

| Constant | Value | Why |
| --- | --- | --- |
| `ITER`, `SPARC` | `6.2 m`, `5.3 T`, `15 MA`; `1.85 m`, `12.2 T`, `8.7 MA` | Creely et al. (2020), Table 1. |
| `MIN_REACTIVITY_KEV`, `MAX_REACTIVITY_KEV` | `0.2`, `100 keV` | The range of the D-T fit. |
| `BREMSSTRAHLUNG_W_M3_KEV` | `5.34e-37` | Wurzel & Hsu (2022), after eq. (7). |
| `HELIUM_HOLD`, `FUEL_HOLD` | `4.5`, `0.6` | Helium stays `4.5` times as long as heat, fuel `0.6` of that: Vitela (2004), arXiv:physics/0410118. |
| `SOLID_FUEL_ATOMS_M3`, `PELLET_ABLATION_G_S` | `6.1e28`, `39` | Solid deuterium's `204 kg/m³` (arXiv:2412.15824); Parks's law as in arXiv:2009.02856, eq. (17). |
| `PELLET_ARRIVES` | `0.9` | A tenth is lost in a curved guide tube at `300 m/s`: Combs et al. (2005), abstract. |
| `GAS_REACHES` | `0.01` | **Chosen**: sources say only that next to no gas gets into a plasma of ITER's size. |
| `INTERNAL_INDUCTANCE`, `EJIMA` | `0.85`, `0.4` | Sips et al. (2014); PROCESS's default, after Ejima et al. (1982). |
| `H_MODE_KEPT`, `MOST_LOOP_V` | `0.5`, `5 V` | **Chosen**: within the `35` to `70%` of DIII-D's; no plasma but a cold one takes more. |
| `THERMAL_QUENCH_S_M`, `CURRENT_QUENCH_S_M2` | `0.75 ms/m`, `1.67 ms/m²` | How long a disruption takes: Hollmann et al. (2015); Sweeney et al. (2020), eq. (3.1), the quickest seen. |
| `DISRUPTED_KEV`, `DISRUPTED_LEFT` | `15 eV`, `1e-6` | What it leaves: Sweeney et al. (2020); **chosen**. |
| `ATOMIC_MASS_KG` | `1.66053906660e-27` | CODATA 2018. |
| `GAS_K`, `BOLTZMANN_J_K` | `273.15 K`; `1.380649e-23` | The temperature gas flows in `Pa m³/s` are counted at; exact. |
| `LONGEST_HEAT_HOLD_S`, `THINNEST_M3` | `10 s`, `5e17` | **Chosen**: a dead plasma still empties, and stops when it is no plasma. |
| `EQUILIBRIUM_ANGLES`, `EQUILIBRIUM_RADII`, `EQUILIBRIUM_BISECTIONS` | `128`, `32`, `50` | The volume to `5e-4`: the edge has a corner at the X-point. |
| `PRESSURE_TOLERANCE` | `1e-9` | How near the pressure asked for. |
| `PROFILE_STEPS` | `200` | The power to `0.1%`. |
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
