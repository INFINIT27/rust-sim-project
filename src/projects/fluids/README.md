# `src/projects/fluids/` — water, air and a plasma, at the scale you could stand in

> **Purpose:** The fluid experiments: their catalog, and each one's world. `experiment_11`,
> water in a stream; `experiment_12`, a shallow creek; `experiment_13`, gas past a shape;
> `experiment_14`, a fusion reactor.
> **Edit here to:** change a stream's shape, flow or rocks, or the gas's air, wind, shape or box,
> in code (its shipped values), or add a fluid experiment.
> **Not here:** the solvers are in [`src/fluid/`](../../fluid/README.md), the gas's GPU kernels in
> [`src/compute/`](../../compute/README.md). Drawing and stepping the water are in
> `render/stream.rs` (on the GPU, `render/stream_gpu.rs`), the gas in `render/gas.rs`; their
> panels in `ui/stream_hud.rs` and `ui/gas_hud.rs`; the settings files are `config/stream.toml`,
> `config/creek.toml`, `config/gas.toml` and `config/reactor.toml`. The reactor's physics is in
> [`src/physics_utils/plasma/`](../../physics_utils/plasma/README.md), its ions in `compute/`, its view in
> `render/reactor.rs` and its panels in `ui/reactor_hud.rs` and `ui/reactor_cutaway.rs`; our stellarator's in `render/stellarator.rs` and `ui/stellarator_hud.rs`. Picking an experiment from the command line is in
> `projects/launch.rs`.

A fluid experiment is not a `Scene`: the scene's unit is `10⁹ m`, and a stream is metres across.
The water is a [`ShallowWater`](../../fluid/shallow_water.rs) grid, with metres for its units; the
gas a lattice Boltzmann box in lattice units, which `gas.rs` scales to metres. The reactor's plasma is
no grid: each ion is followed on its own. `main.rs` runs all four in the in-place app (`run_in_place`), which also holds the experiment picker and switches
between them without a restart (`render/showing.rs`): the window, the free-fly camera,
`StreamViewPlugin`, `StreamGpuPlugin`, `StreamHudPlugin`, `GasViewPlugin`, `GasHudPlugin`,
`ReactorViewPlugin`, `ReactorHudPlugin`, the picker, and the menu every experiment shares, where `Esc` > Settings > Stream, Creek, Gas and Reactor edit
their files. None of the space experiments' plugins are added. `StreamSettings::check`,
`CreekSettings::check`, `GasSettings::check` and `ReactorSettings::check` are the rules their files must meet; the menu
checks an edit with them before applying it. The gas and the reactor run on the GPU only (they share the
water's device, `StreamDevice`); without one their panels say so.

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | Declares the project. |
| `catalog.rs` | `FluidExperimentId`: the fluid experiments, numbered after the interstellar ones (`experiment_11`, aliases `11`, `stream`, `water`; `experiment_12`, aliases `12`, `creek`, `brook`; `experiment_13`, aliases `13`, `gas`, `wind`; `experiment_14`, aliases `14`, `reactor`, `fusion`, `tokamak`). |
| `stream.rs` | `StreamSettings` (`config/stream.toml`), `Rock`, and `build_stream`, which turns them into a grid with the water already running: the inflow, the outlet held at the normal depth, the pool behind the sill filled. Also the normal depth and the level the sill holds the pool to. `stream_setup` adds its colours, banks and camera. |
| `creek.rs` | `CreekSettings` (`config/creek.toml`), `Step`, and `build_creek`: a valley `100 m` long carved into terrain (not walled), its gravel channel winding on a sine eased straight at both ends, riffles between the bends and pools at them, a point bar inside each bend, pebbles (smooth seeded noise), a waterfall (its face a smoothstep across the whole valley, bare dark rock, a plunge pool scoured at its foot, no boulders on it), a rock step with a pool below, a narrows between rock walls, and seeded boulders (SplitMix64, as `interstellar::random::Rng` has it). The water comes in across the channel's mouth (an inflow over part of the west side, widened to whole cells) and starts level at Manning's normal depth over the even bed. `creek_setup` adds its colours and camera, the camera below the waterfall looking back up at it. |
| `gas.rs` | `experiment_13`, gas past a shape. `GasSettings` (`config/gas.toml`: the air's temperature and pressure, the wind, the shape and its size, the wing's NACA digits, angle and span, the car's slant, the rocket's or the airliner's pitch, a model's file, axes and footing, the box in shape sizes, tunnel walls or open sides, the resolution, the lattice speed, Smagorinsky's `C`, the outlet's viscous layer, the views), with `check` (the box at least twice the shape's `extent` across and up, half a size of gas before and behind it); `GasShapeKind` (cylinder, sphere, block, wing, car; the Saturn V, an airliner, a saloon and an open-wheel racing car, a wind turbine; the CAARC building and the BARC bridge deck, sharp blocks; a model file). Each built-in one is a Blender model in `assets/models/` (`models_dir`, `tools/blender/`), which `GasRun::drawn` holds placed for the renderer; the gas flows past the same model (`fluid::gas_mesh`), or past the formula where there is an exact one (cylinder, sphere, block, wing, building, deck). The wing's section and the car's slant move the model's corners. Each has its `fit` (`ShapeFit`: a box, a distance from the inlet and nodes across that hold it, which the menu sets on choosing it and `gas.toml` assumes when they are left out). `SliceQuantity` is speed, pressure or vorticity. `build_gas` (or `try_build_gas`, which says why a model cannot be read) turns them into a `GasRun`: the lattice's `GasSetup3d` with the shape placed, the `Air` (`fluid::air`), the `LatticeUnits` that turn lattice numbers into metres, seconds, newtons and pascals, the Reynolds and Mach numbers, and the start (the wind everywhere, with a nudge across the wake so a symmetric shape starts shedding). `shedding_frequency` reads the strongest peak of the lift's spectrum (block-averaged, Hann-windowed, refined between bins), if it stands `PEAK_OVER_MEDIAN` above the band's median, so a turbulent wake's many crossings of its mean are not periods; `mach_warning` cautions past `COMPRESSIBLE_MACH` (`0.3`), giving the air's `stagnation_density_rise`; `roshko_strouhal` is Roshko's (NACA Report 1191, Eqs. 2a and 2b); `naca_digits` reads a four-digit section. The rocket's five engines are jets (`Posed::engines`), blowing at `exhaust_winds` times the wind, off at `0`. |
| `reactor.rs` | `experiment_14`, a fusion reactor. `ReactorSettings` (`config/reactor.toml`), `ReactorMachine` (ITER, SPARC or our own, and how each is run), `Scenario` (full power, or a longer pulse, and the heating that drives its current), `SectionQuantity`. `Burn`: what is in the plasma, how hot its ions and electrons are, its power and how fast it turns, moved on by `particles::Lifecycle`, and all that has gone in and out. `History`: what it held, made and took since the start, a `Moment` at a time, for the panel's charts. `ions_drawn`: how many ions to draw of what is there. `hold`: the field in balance with the plasma at a temperature, and what is drawn from it (`HeldPlasma`: the ions' table, where fuel lies and fuses, field lines, surfaces, the ways out to the pumps, the edge's safety factor); it takes most of a second, so the view calls it off the frame. `section_values`, `fuel_births`, `product_speeds_m_s`; `starved` and `choked`, for what the panel cautions of; `limits_passed`, for what would end a real plasma; `limit_passed` and `Burn::watch`, for what ends this one. |
| `reactor_design.rs` | Choosing our own reactor. `appraise` runs a machine of a given size, field, current, density and heating until it is settled, and says whether it could burn without end. |
| `reactor_compare.rs` | Our designs held against each other. `Figures`: what a reactor comes to as it burns, in the figures it was chosen for. The first design's are kept in `REACTOR_FIRST`. |
| `reactor_run.rs` | `Run`: a tokamak run from cold with no window, its pulse, its guard and its plasma stepped as the view steps them. For tests and recordings. |
| `reactor_record.rs` | What a reactor of either kind does over time: `Running::record` does something to it (`Happening`) and notes the same `Sample` each second. For comparing them; the app does not use it. |
| `protection.rs` | `Protection`: the guard. `nearness` to every limit; `hold_back` of fuel and heating, `ease` (the plasma turned down by its fuel), then the `Order` to shut down, then to mitigate. |
| `pulse.rs` | `Pulse`: a run from beginning to end. The current is brought up, the fuel burns, the current is brought down and what is left is let go (`Stage`), and it counts the coils' flux that takes. `run` gives the settings of the moment; `quickened` how much faster a ramp is shown. |
| `reactor_frame.rs` | Whether a machine's steel bears what pulls and pushes on it: `checks`, its coils, the braces between them, its vessel's inner wall, and what carries a long-legged divertor, each beside what it may bear. `sway`: what the plasma and the rings push the coils sideways with, and how coils and braces bear it. The shapes are the model's (`coil`, `carrier`, `braced`, `windings`). |
| `reactor_flow.rs` | The way into its plasma and out. `Divertor`: where a machine's plates and ducts are, with a short outer leg or a long one. `exhaust_paths`: along open field lines to a divertor plate, then as gas past the dome, round under the outer plates and through a duct to the next pump the way it was going; `gas_paths`, from the valves at the top; `legs_m`, the plasma's two legs, the long one led on past the plasma's own field. `pellet_track`, a pellet's way in from the inner wall and what is left of it; `Flight`, one as it is drawn; `streaks`, what flows along the paths, drawn, and slower once it is gas. |
| `reactor_water.rs` | What cools the reactor, water and the salt of our own ones' blanket (`courses`, `channels`, `water_pipes`, `water_streaks`, `salt_kg_s`): which way each circuit's goes, how much, how warm it is on the way and at what temperature it would boil. |
| `reactor_magnets.rs` | The magnetic field the reactor's coils make, and how strong it is: `toroidal_t` and `tubes`, the large coils'; `loops`, that of the solenoid, the ring coils and the plasma's current; `field_squares`, the map of both over the cut through the machine, and `edges`, the outlines drawn over it. |
| `reactor_strain.rs` | How hard each place of what holds the machine together is strained, over the cut through it, as a share of what its steel may bear (`strained_squares`): the panel's picture by stress. |
| `reactor_parts.rs` | Its machine's parts. `VesselCut`: which is where in a cut through the Blender model. `loads`: how hot each is and what presses on it as the plasma burns, from ITER's own design figures; what was not found of SPARC is `None`. `criticals`: what of all that, and of the plasma's limits, would end a real shot or machine, the worst first, for the banner; `machine_failed` and `harms`: what of it ends the plasma, and what it leaves harmed. A burst's (`burst_j_m2`) and a disruption's heat are in it. |
| `stellarator.rs` | Our stellarator chosen: its volume, what holds it (`Holding`) and what that weighs, what it needs for itself, and `settled`, what it comes to at a density and heating. |
| `stellarator_parts.rs` | What goes into it and out of it: `Divertor`, its plates where what leaks out lands; `fittings`, the ducts and pipes between its coils (heating, pellets, gas, pumps, salt); the ways of pellets, gas, exhaust and salt. |
| `stellarator_run.rs` | `Run`: it as it runs, from being lit to being let go, its limits (Sudo's density, its pressure, its steel, a wall or plate melting, the towers' basin), and its guard. |
| `stellarator_shape.rs` | `Shape`: what is drawn of it, worked out once: the coils, how hard each piece of steel is strained, the plates of the shell, field lines, where ions are born, and the two cuts. |
| `hybrid.rs` | Our hybrid, the slim tokamak with its main coils bent: those coils and the gaps between them (`gap_near`), the steel that holds them (`cage_of`), the tokamak's model fitted to them (`refit`, `recut`), the field its ions fly in (`table`), and which field lines close (`closed`). |
| `uneven.rs` | What single coils make uneven round a ring: a tokamak's main coils as lines, as many as asked (`flat_coils`), how much their field ripples (`ripple`), and the field its ions then fly in (`Uneven`, `table`, `rippled`). |
| `setup.rs` | `FluidSetup`, what the view needs of any fluid experiment (water, the brink it falls from if any, bed colours, banks, inlet, camera, tracers); `cell_within`, the coarsest cell that keeps a grid under a cell limit (the CPU's fallback); `mix_colour`. |
| `constants.rs` | The shipped stream, creek, gas and reactor: their size, slope, flow, roughness and features, and the cell limits. The module docs work through the depths these give. |

## Constants

| Constant | Value | Why |
| --- | --- | --- |
| `STREAM_LENGTH_M`, `STREAM_WIDTH_M` | `60 m`, `8 m` | A small river, long enough for the flow to settle between features. |
| `STREAM_CELL_M` | `0.1 m` | `600 × 80` cells: `12 µs` a step on the GPU; where there is none, real time at a quarter of one core. |
| `STREAM_SLOPE` | `0.002` | A lowland stream. Its normal flow is subcritical (`Fr ≈ 0.4`). |
| `STREAM_DISCHARGE_M3_S` | `4 m³/s` | `0.5 m²/s` per metre of width. The normal depth is `0.55 m`. |
| `STREAM_MANNING` | `0.033` | SWASHES's natural channel (Delestre et al. 2013, §3.2.1). |
| `STREAM_SILL_*` | `0.6 m` high at `40 m`, `3 m` long | Chokes the flow: a pool about `1 m` deep upstream, supercritical down its face, a hydraulic jump below. |
| `STREAM_ROCKS` | Three, `1.5` to `1.8 m` tall | They stand above the pool, so the water parts round them. |
| `STREAM_MAX_CELLS` | `4 000 000` | The most cells `stream.toml` or `creek.toml` may ask for: the creek's `720 000` take `94 µs` a step on an RTX 4070 SUPER, `1.5` million `77 µs`. |
| `STREAM_CPU_MAX_CELLS` | `100 000` | Without a GPU, a finer grid is coarsened to this: the creek at `0.134 m` cells, `4.3 ms` a step on one Ryzen 7 7800X3D core, real time. |
| `CREEK_LENGTH_M`, `CREEK_VALLEY_WIDTH_M`, `CREEK_CELL_M` | `100 m`, `18 m`, `0.05 m` | `2000 × 360` cells: two and a half bends, a step and a narrows; a hand-sized stone six cells across. |
| `CREEK_DISCHARGE_M3_S`, `CREEK_SLOPE`, `CREEK_MANNING` | `0.8 m³/s`, `0.01`, `0.033` | Ankle to knee deep: normal depth `0.15 m`, `Fr ≈ 0.7`, with under a centimetre of spare energy, so every riffle chokes it. |
| `CREEK_CHANNEL_WIDTH_M`, `CREEK_BANK_HEIGHT_M` | `6 m`, `0.6 m` | Broad and shallow, forty depths wide; banks four depths high. |
| `CREEK_MEANDER_*` | `2.5 m` swing, `45 m` wavelength | A bend every `22.5 m`, a pool at each and a riffle between. |
| `CREEK_RIFFLE_HEIGHT_M`, `CREEK_BAR_HEIGHT_M`, `CREEK_PEBBLES` | `0.08 m`; `0.3 m`; `0.02 m` over `0.35 m` | Riffles that choke the flow; bars that dry out inside the bends; pebbles that ruffle the surface. |
| `CREEK_WATERFALL` | `1.5 m` at `45 m` | A waterfall into a plunge pool `0.6 m` deep. The equations have no free-falling sheet, so on the GPU the water falls as parcels (`fluid/jet.rs`) and lands at `5.7 m/s`; on the CPU it runs down the face, held to `3.0 m/s` by friction. |
| `CREEK_STEPS`, `CREEK_NARROWS*` | `0.3 m` at `58 m`; `76–84 m`, `3 m` wide, `1 m` walls | A spill and a jump below it; a narrows that deepens and quickens the water. |
| `CREEK_BOULDERS` | `80`, seed `7` | A hand across to a knee high, about half standing out of the water. |
| `GAS_WIND_M_S`, `GAS_SHAPE_SIZE_M`, `GAS_TEMPERATURE_C` | `0.1 m/s` past `2 cm` of air at `15 °C` | `Re 137`, inside Roshko's stable range: a clean Kármán street, `St ≈ 0.18`. |
| `GAS_CELLS_ACROSS`, `GAS_BOX_SIZES`, `GAS_UPSTREAM_SIZES` | `16`; `20 × 8 × 3` sizes; `5` upstream | `320 × 128 × 48` nodes (`1.97` million), `0.9 ms` a step on an RTX 4070 SUPER; fifteen sizes of wake. |
| `GAS_LATTICE_SPEED`, `GAS_SMAGORINSKY`, `GAS_SPONGE_SIZES` | `0.05`; `0.02`; `2` sizes | The solver tests' speed (lattice Mach `0.087`); the model that keeps a fast wind bounded (it raises the cylinder's St by about `7 %` at this resolution); a viscous layer the street dies in before the outlet. |
| `GAS_STEPS_PER_FRAME`, `GAS_MAX_NODES` | `16`; `16 000 000` | `0.6×` real time at sixty frames a second (`0.35×` measured, drawing at about 35); the most a box may have, `2.4 GB` of populations. |
| `GAS_SMOKE`, `GAS_WING`, `GAS_CAR_SLANT_DEG` | `40 000` particles, `48` lines; a NACA 0012 at `6°`, `4` chords across; `25°` | Dense streaklines; the symmetric test section; one of the two slants ERCOFTAC's case AC1-05 measured. |
| `REACTOR_ITER_RUN`, `REACTOR_SPARC_RUN` | `0.69e20 /m³`, `50 MW`; `3.1e20`, `11.1 MW` | ITER's heating is published; its density is **chosen** to give its `500 MW`. SPARC's are Creely et al.'s. |
| `REACTOR_OWN`, `REACTOR_OWN_RUN` | `7 m`, `6 T`, `11 MA`; `0.43e20 /m³`, `90 MW` | **Chosen** by `reactor_design`, below. |
| `REACTOR_LARGE`, `REACTOR_LARGE_RUN` | `10 m` by `2.4`, `7.5 T`, `10.5 MA`; `0.435e20 /m³`, `100 MW` | **Chosen** by `reactor_design`, below. |
| `REACTOR_LARGEST`, `REACTOR_LARGEST_RUN` | `12 m` by `2.5`, `8 T`, `10 MA`; `0.383e20 /m³`, `130 MW` | **Chosen** by `reactor_design`, below. |
| `REACTOR_SLIM`, `REACTOR_SLIM_RUN` | `13 m` by `2.3`, `7.65 T`, `9.5 MA`, twenty-four coils; `0.431e20 /m³`, `135 MW` | **Chosen** by `reactor_design`, below. |
| `REACTOR_STELLARATOR`, `REACTOR_STELLARATOR_RUN` | `13 m` by `2.2`, `8.28 T`, no current; `1.1e20 /m³`, `80 MW` | **Chosen**, below. |
| `REACTOR_HYBRID`, `REACTOR_HYBRID_MAINS`, `REACTOR_HYBRID_HOLDING` | `REACTOR_SLIM` with a twist of `0.036` from sixteen bent coils and `40%` of its helium's energy lost; a shell of `1.5 m` between their cases | The coils were searched for, the steel **chosen** and checked: below. |
| `REACTOR_WAVES_MEASURED_A_W_M2` | `0.35e20 A/(W m²)` | The best measured of lower hybrid waves, in JT-60U: Ushigusa (1999), JAERI 1339. |
| `REACTOR_LARGE_FLUX_WB` | `400 Wb` | What its solenoid gives at `2.9 T`: **chosen**, to leave enough for a minute without waves. |
| `REACTOR_LARGEST_FLUX_WB` | `600 Wb` | What the solenoid drawn gives at `2.26 T`, a sixth of ITER's field: ITER's flux would not bring its current up. |
| `REACTOR_COIL_FOR` | `11 m` by `2.5` | The machine the long-legged coils are shaped for, between our two. **Chosen**. |
| `REACTOR_FIRST`, `REACTOR_SECOND` | `249 MW` of fusion, `57 MW` from the grid, and six more; `489`, `33` to it | What `REACTOR_OWN` and `REACTOR_LARGE` came to on 2026-12-27. A test says when one parts from that by `3%`. |
| `REACTOR_NEEDS_W` | `26.7`, `5.5` and `9.9 MW` | What ITER takes for cold, buildings and the rest: its *Plant Description Document*, chapter 3.4, table 3.4.4-1. How they grow with a machine (`own_needs_w`) is **chosen**. |
| `REACTOR_SALT_C`, `REACTOR_SALT_J_KG_K` | `527` in, `627 °C` out; `2400` | ARC's salt: Sorbom et al. (2015), §5.4.2 and Table 5. |
| `REACTOR_MODULES_DEG`, `REACTOR_CASSETTES` | `9°` apart from `54.27°`; `54`, and `48` for 13-T | As modelled: where what cools them may be. |
| `REACTOR_SHORT_DIVERTOR`, `REACTOR_LONG_DIVERTOR`, `REACTOR_SLIM_DIVERTOR` | the plates, the gas's ways, the ducts and the model of each | ITER's; the long one is `LONG_LEG`, its walls **chosen**. `tools/blender/reactor.py` has the same, and tests hold them together. |
| `REACTOR_ENDLESS` | a tenth more current driven than needed, plates at `0.9` of `10 MW/m²`, `β_N` under `2`, a gain of `2.5`, `11.85 T` at the coils | What it had to keep to. **Chosen**. |
| `REACTOR_OWN_COILS`, `REACTOR_STRONG_COILS` | `11.85 T`; `20 T` | ITER's, and ARC's: Auclair et al. (2026), Table 2. |
| `REACTOR_ITER_NEON` | `13.5` | This sandbox's ITER, by a formula good for comparing only. |
| `REACTOR_WAVES_HZ` | `8 GHz` | ARC's: slower waves lose their power to the helium. |
| `REACTOR_DISCHARGE_STEP`, `REACTOR_DISCHARGE_STEPS_S` | `1/40` of the time the heat is held; `0.02` to `0.0625 s` | Mean power within some `1%` of far finer steps. |
| `REACTOR_ITER_FUEL`, `REACTOR_SPARC_FUEL` | `92 mm³`, `4` a second, `100 Pa m³/s`; `10`, `16`, `9` | US ITER's pellets and their usual rate; the gas, and all of SPARC's, **chosen**. |
| `REACTOR_PUMP_M3_S`, `REACTOR_DIVERTOR_SHARE` | `50 m³/s`; `0.08` of the plasma's volume | Parisi et al. (2024), arXiv:2410.05238, for six pumps (SPARC by its wall's area, **chosen**); **chosen**. |
| `REACTOR_PLATES`, `REACTOR_DUCT_M`, `REACTOR_TUBE_MOUTH_M`, `REACTOR_GAS_MOUTH_M` and their angles | the ports, in ITER's metres | **Chosen**; `tools/blender/reactor.py` has the same, and a test holds them together. |
| `REACTOR_PELLET_M_S`, `REACTOR_PELLET_DRAWN_M_S`, `REACTOR_STREAK_M_S` | `300`; `1.5`, `12 m/s` | US ITER's; how fast they are drawn, to be seen. |
| `REACTOR_PLASMA` | SPARC's shares, peaking and radiation | Used for ITER too, whose own were not found in the open. |
| `REACTOR_ITER_FLUX_WB`, `REACTOR_SPARC_FLUX_WB` | `252 Wb`, `20` of them to begin; `42`, `3.3` | Sips et al. (2014); Creely et al. (2020), what begins it **chosen**. |
| `REACTOR_ITER_RAMPS_MA_S`, `REACTOR_SPARC_RAMPS_MA_S` | `80 s` up, `200 s` down; `1 MA/s` | Sips et al. (2014); **chosen**. |
| The heating installed (`Machine::installed_mw`, the sum of its drivers') | ITER `73`, SPARC `25 MW` | Creely et al. (2020), Table 1. |
| `REACTOR_PULSE_STARTS`, `REACTOR_PULSE_ENDS`, `REACTOR_PULSE_HEATS`, `REACTOR_RAMP_HEATING` | `4/15`, `1/8` and `1/2` of the current; `0.2` of the heating | Sips et al. (2014), for ITER. |
| `REACTOR_PULSE_WATCHED_S`, `REACTOR_LIT_DENSITY`, `REACTOR_LIT_MARGIN` | `15 s`; `0.9`; `1.3` | **Chosen**. |
| `REACTOR_IMPURITIES` | `3%` of the electrons, of charge `8` | What SPARC's published fuel and helium leave. |
| `REACTOR_START_FILL` | `0.2` | **Chosen**: thin enough at the start to watch the fuel go in. |
| `REACTOR_START_KEV`, `REACTOR_COLDEST_KEV` | `2`, `0.1 keV` | ITER catches in some six seconds; the floor stands in for the current's own heat. |
| `REACTOR_FUEL_IONS`, `REACTOR_REACTIONS`, `REACTOR_STEPS_PER_FRAME` | `60 000`; `500` at `1 GW`; `64` | The ring filled evenly; few enough helium nuclei to follow one; `50 ns` a frame. |
| `REACTOR_PRODUCT_LIFE_S` | `10 µs` | A few turns. A real helium nucleus flies a hundred thousand times longer. |

Each experiment's time scale, tracer count and camera speed are here too. Each constant's docs say
why it has its value, what uses it, and what changing it does.

## Rules and invariants

- **No Bevy at all, not even `bevy::math`.** Only `crate::fluid` and `physics_utils`, and no
  other project.
- **The shipped values work together.** The sill must be tall enough to choke the flow, the jump
  must stand free below it, and the rocks must clear the pool. Change one and check the depths in
  `constants.rs`'s module docs; the tests in `tst/projects/fluids/` hold each of them.
- **The stream starts near steady.** `build_stream` fills the pool and starts the water moving, so
  the run opens on a stream and settles within a minute of simulated time.
- **The creek starts flowing** level at its normal depth over its even bed (or dry, with
  `start_dry`). The bars and riffles hold back more than that, so it fills for about three minutes
  before its outflow matches its inflow (measured: `0.78` of `0.8 m³/s` at `180 s`, `0.7975` at
  `240 s`). Its bends ease out at both ends so it meets its inlet and outlet square: an outlet
  crossed at a slant stood an eddy across the outflow side.
- **A setup, not a view.** Each water experiment returns a `FluidSetup`; the view draws any of
  them. The gas returns a `GasRun`, which `render::gas` draws.
- **The reactor has two clocks.** Its ions run slowed (`64` steps, `50 ns`, a frame) and its
  temperature at about real time. The panel gives both, and how many real nuclei each one drawn
  stands for.
- **ITER's `500 MW` is fitted, not predicted**: the density was chosen for it. SPARC, whose density is
  published, settles at `120 MW` for its published `140`.
- **How long a pulse lasts is worked out, not set.** The coils' flux, the ramps' rates and the heating are published (SPARC's rates and
  what makes its plasma are **chosen**); that ITER then burns for some `480 s` and SPARC for `15` follows. They are designed for `400` and `10`.
- **The longer pulses rest on assumptions.** ITER's are published scenarios: a plasma that holds its heat `1.3` times as well as usual, or `1.35`, at less current. That is seen in today's machines
  and not proven in ITER; at the usual confinement they fuse less. The beams are taken to drive less than there. What the heating pushes the current with does not
  depend on the temperature. SPARC's runs are **chosen**: they need lower hybrid waves (ARC's) and water behind its tiles, and it is built with neither. As built, its tiles come near melting after
  some `45 s` of the long run. ITER's long runs need bigger cooling towers than it has.
- **The cooling plant is one basin and its towers.** What the towers cannot release warms the basin. How much it takes is worked out from the longest pulse ITER's was checked for, so it is the
  least it takes. A new discharge starts with it cool. Nothing between the plasma and the basin takes time.
- **H-mode is by experiment.** The heating it takes is a fit, and that it is kept on half as much is **chosen** within what was
  measured. SPARC's `11 MW` do not get it in, nor its `25` as dense as it burns: a pulse puts in all `25`, and holds the fuel at some
  `1.9e20 /m³` until it is in, as it is planned to (Hughes et al. 2020). Out of a pulse (`pulse = false`) nothing does, and it
  stays in L-mode until the heating is turned up.
- **The plasma's mass is counted, not set.** It fills with fuel from a fifth of its density; helium gathers
  and, as the density is held, takes the place of twice as many ions of fuel, so the power peaks and then
  falls for most of a minute. The ions drawn are in proportion: each fuel or spent helium ion stands for as many.
- **Nothing appears or vanishes.** Fuel comes in pellets from the inner wall, each a tenth of ITER's plasma, so
  density and power saw up and down; a tenth of each is lost in the tube. What leaves becomes gas
  under the divertor and is pumped. With the pumps off it all comes back, and helium chokes the burn.
- **Pellets and streaks are drawn far slower than they go**, and the streaks are not simulated: where they go and
  how many there are is worked out, how fast is not.
- **Bursts of the edge do not end a run.** Left to themselves they melt the divertor's plates, which the banner and the panel say. They take what would have
  leaked meanwhile, so that how long heat is held on the whole stays the published fit's.
- **Our own reactors are the Perenna series**, after Anna Perenna, a Roman goddess of the ring of the year whose name is read as everlasting. The number is the major radius in metres: `own` is Perenna 7, `own_large` 10, `own_largest` 12, `own_slim` 13-T (tokamak) and
  `own_stellarator` 13-S, `own_hybrid` 13-H. The keys in `reactor.toml` are older than the names, and were kept so that saved settings still load.
- **Our own first reactor is made to burn without end, and for nothing else.** Of `4500` machines of ITER's shape, `1898` drive all their own current, and `60` also keep their plates cool, their coils
  at a field ITER's bear, and gain `2.5`. The one chosen is `7 m`, `6 T`, `11 MA`, driven by `90 MW` of waves: `11.5 T` at the coils, about `250 MW` of fusion, no flux used. It takes more electricity than it
  would make. How well its waves drive follows from its field, its density and how clean it is (`Discharge::waves_drive_a_w_m2`): `0.41e20 A/(W m²)`, as well as ARC's. **What it hangs on:** that four times ARC's power of them can be let in, and a clean plasma: at an effective charge of `2.5`, where it has some `1.4`, they and the plasma would drive `4%` more than it needs on average (`19%` as it is) and at moments less, and the
  impurities that would cool its plates do that.
  `cargo test --release -- --ignored the_search --nocapture` does the search again. What follows from its formulas is proved in [`proofs/`](../../../proofs/README.md).
- **What would stop it is wear** (`plasma::endurance`), in years of burning without a break: its wall lasts some `7` in today's steel and `18` in the steel hoped for; its plates `3.5` if the plasma before them is
  kept cool and clean, and `4` months if not, which is not reckoned. The first `2.5 kg` of tritium are bred again in some `2`. The coils' ageing and the time it takes to change a wall or a plate are left out.
- **A quick pace is cut in slices.** Limits are looked at every third of a second of the discharge, twenty times a frame at most. Past that (a ramp at a pace over some `50`, or few frames a second) it falls behind the pace asked for.
- **How the heat is taken out decides the shape.** A blanket as the EU's DEMO has, cooled by water or helium, needs `1.82 m` between the plasma and the coils; ours has ITER's `1.1`. With `1.82` its coils would be at `14.4 T`, where
  ITER's are known at `11.8`. Molten salt, as in ARC, fits, and is hotter: `44%` of the heat becomes electricity, not `34`. So that is our own's plant. With coils like ARC's it could have either.
- **To feed the grid it would have to be larger.** Of `1350` machines asked for each blanket and each kind of coil (`the_wider_search`), what gives most within every margin:

  | Blanket | Coils | Endless | Best for the grid | Size, field | Fusion |
  | --- | --- | --- | --- | --- | --- |
  | Salt | ITER's | `23` | `+16 MW` | `10 m`, `7 T` | `435 MW` |
  | Salt | ARC's | `30` | `+23 MW` | `9 m`, `8 T` | `436 MW` |
  | Water | ITER's | `12` | `−90 MW` | `9 m`, `6 T` | `313 MW` |
  | Water | ARC's | `30` | `−42 MW` | `9 m`, `8 T` | `436 MW` |
  | Helium | ITER's | `12` | `−118 MW` | `9 m`, `6 T` | `313 MW` |
  | Helium | ARC's | `30` | `−68 MW` | `9 m`, `8 T` | `436 MW` |

  What holds it back is the divertor: plates that bore half as much again would allow `+94 MW` with salt and ITER's coils, `+158` with ARC's.
- **What a plant takes itself grows with it** (`own_needs_w`): the cold as the coils' surface, the buildings as their ground, the rest not. From ITER's `42 MW` without its cooling water that is `51` at `7 m`, `76` at `10 m`, `127` at `14 m`. That they grow so is **chosen**. Carrying the waste heat to the towers is left out, as is what the plant draws to start.
- **Our second reactor feeds the grid** (`machine = "own_large"`). A finer search round the first line of that table (`the_finer_search`: `6400` asked, `1075` endless) found better in a slimmer plasma: `10 m` by `2.4`, `7.5 T`, `10.5 MA`, `100 MW` of
  waves. As shipped and settled, beside the first as it was kept (`REACTOR_FIRST`; the panel shows the two side by side):

  | | First, `7 m` | Second, `10 m` |
  | --- | --- | --- |
  | Fusion, gain | `249 MW`, `2.8` | `489 MW`, `4.9` |
  | To the grid | `−57 MW` | `+33 MW` |
  | Current driven | `118%` | `118%` |
  | On the plates | `9.0 MW/m²` | `8.1 MW/m²` |
  | Neon to cool what goes there, over ITER's | `2.5` | `2.2` |
  | Wall, in today's steel | `7.3` years | `5.7` years |
  | Nearest to the density limit | `73%` | `89%` |

  - **Its divertor has a long outer leg** (`Tokamak::leg`, `plasma::edge::OuterLeg`), as ARC's has for its size, carved into the salt. It spreads the heat over a longer ring and gives it more way to cool: `8.1` and not `8.6 MW/m²`, `2.2` times ITER's neon and
    not `2.9`, for a little less tritium bred (`1.08`, was `1.1`). A slim plasma gains less from it than ARC does. Measured and simulated long legs do better than these formulas; that is not counted on. It is drawn, with a vessel and coils of its own (`reactor_long.obj`):
    in ITER's shape there is no room for it, so they go `1.9 m` deeper and `1.3 m` further out there than ITER's would at this size. What that asks of the coils is not reckoned. The plasma's own field does not lead the leg there; coils that would are not modelled, and it is drawn where it is meant to go.
  - **If it holds its heat worse.** The fit used is from plasmas mostly rounder than this one (`R/a` of `4.1`, ITER's `3.1`). Other fits to such data (`plasma::confinement`; the panel shows their range) say from `0.8` to `1.2` times as long. At `0.8` it still
    burns without end (`109%` of its current driven, a test holds it), but takes `62 MW` from the grid; it breaks even at about `0.93`. So that it lasts is sound, and that it pays is not certain.
  - **Better past the edge of that search** (`the_search_past_the_edge`, with the long leg: `4800` asked, `626` endless). What the best of each size gives the grid, and what it would if it held its heat less well:

    | | `1` | `0.9` | `0.8` |
    | --- | --- | --- | --- |
    | `10 m` by `2.1`, `8 T` | `+76 MW` | `+31` | `−17` |
    | `11 m` by `2.3`, `8 T` | `+96 MW` | `+44` | `−15` |
    | `12 m` by `2.5`, `8 T` | `+150 MW` | `+89` | `+17` |
    | `14 m` by `2.9`, `8 T` | `+205 MW` | `+129` | `+62` |

    (Quick figures, without crashes or bursts; ours by them is `+40`.) Each still drives all its current at `0.8`, some by no more than `1%`. `12 m` is the least of these sizes that pays even then. They are further still from what the fits were made of, and take up to `4.6` times ITER's neon.
- **Our third reactor is that one of `12 m`** (`machine = "own_largest"`; the finer search is `the_search_at_twelve_metres`: `900` asked, `109` endless), **run so that it burns without end on waves no better than have been measured** (2026-12-28). `12 m` by `2.5`, `8 T`, `10 MA`, `130 MW` of waves. As shipped and settled, and as
  it was run before, at `11.1 MA`, `0.425e20 /m³` and `110 MW`, which it still can be by those three settings:

  | | Second, `10 m` | Third, `12 m` | Third, run harder |
  | --- | --- | --- | --- |
  | Fusion, gain | `489 MW`, `4.9` | `569 MW`, `4.4` | `712 MW`, `6.5` |
  | To the grid | `+33 MW` | `+10 MW` | `+119 MW` |
  | Current driven, by waves as reckoned | `118%` | `157%` | `112%` |
  | **By waves as measured** | `92%` | `115%` | `86%` |
  | On the plates | `8.2 MW/m²` | `8.1 MW/m²` | `8.0 MW/m²` |
  | Neon to cool what goes there, over ITER's | `2.2` | `3.2` | `2.5` |
  | Wall, in today's steel | `5.7` years | `6.2` years | `4.9` years |

  - **How the run was chosen** (`the_search_with_waves_as_measured`: `7200` machines asked, `314` endless with waves held to `0.35e20 A/(W m²)`): the best of those of its own shape and field, so that it is the same machine, with a tenth less current and a sixth launcher. What others would give the grid, by quick figures, without crashes or bursts (ours by
    them is `+30 MW`): its shape at `7 T` and `11 MA`, `+37`; slimmer, `2.1 m` across its half, `+50`; slimmer and of `13 m`, `+63`. The last two need a model of their own, and are further from what the fits were made of.
  - **What it costs is the grid**: more power goes in, and less is fused. At `120 MW` it gave `+27 MW`, when no helium was counted as lost, and drives `109%` on waves as measured, a little under the tenth to spare asked for.
  - **If it holds its heat only `0.8` times as well**, it still needs no flux, even on waves as measured, but takes `86 MW` from the grid; at `0.9`, `36`.
  - **It needs a solenoid of its own** (`REACTOR_LARGEST_FLUX_WB`): with ITER's flux its pulse ended before it was up.
- **Our fourth reactor is larger round and slimmer** (`machine = "own_slim"`, 2026-12-28; twenty-four coils since 2026-12-30): `13 m` by `2.3`, `7.65 T`, `9.5 MA`, `135 MW` of waves. Of `1008` machines asked about, `157` were endless on waves as measured; its size, shape and field are those of the one that gave the grid most
  should it hold its heat a tenth worse, with every part of its steel under nine tenths of what it may bear. In the full simulation, crashes and bursts and all:

  | | Third, `12 m` | Fourth, `13 m` |
  | --- | --- | --- |
  | Fusion, gain | `569 MW`, `4.4` | `720 MW`, `5.3` |
  | To the grid | `+10 MW` | `+69 MW` |
  | …if it holds its heat `0.9` times as well; `0.8` | `−36 MW`; `−86` | `+14 MW`; `−46` |
  | Current driven, by waves as measured | `115%` | `112%` |
  | On the plates | `8.1 MW/m²` | `8.8 MW/m²` |
  | Neon to cool what goes there, over ITER's | `3.2` | `2.6` |

  - **It has twenty-four coils, not eighteen.** With eighteen it let `28%` of its helium's energy out between them, which was not known when it was chosen: it gave `615 MW` and `+32 MW`, was short of a margin and may have been over what its wall bears. With these it loses `5%` (*How sure any of this is*, below). Our third loses `12%`.
    - **What it costs**: some `8 MW` to keep more coils cold, and the least of the ways between them for a duct or a port is `0.45 m` (in the model's metres), for `0.95` with eighteen.
    - **Each is three quarters as wide at its inner leg**, as that is the room there is, and `0.86` elsewhere (`REACTOR_SLIM_COIL_WIDE_M`). In its own plane each is strained as before, but sideways the more, the more there are (`proofs/Reactor/MoreCoils.lean`): three quarters all round they would be at `93%` of what they may bear, and are at `81%`.
    - **All that goes between them is placed anew**: six ducts, four gas pipes, ports, the pellets' tube, the braces, and the water and the salt. Its divertor is of `48` blocks, two to a coil, not `54`: with those, ducts would go through what carries one.
    - **Was it still the right size?** The same search with these coils finds one that would give some `4 MW` more if it held its heat a tenth worse, slimmer (`2.2 m`) and with its inner legs at `89%`. It was not worth another machine.
  - **Its coils set its field.** At `8.25 T` its coils' inner legs would be at `99%` of what they may bear; with eighteen, whose cases were narrower for what they bore, the cases were over it.
  - **What it gives up**: its safety factor is `3.9` at the edge, not `5`, so it is nearer to where a plasma breaks up; and its `R/a` of `5.6` is further than any of ours from the machines the fits were made of.
- **Our stellarator needs no current** (`machine = "own_stellarator"`, 2026-12-28): `13 m`, as the fourth, so that the two can be compared. Twenty-four coils of six kinds, bent every way, twist the field by themselves, so there is nothing to drive, no solenoid, and nothing that runs out. The plasma's shape is published (Landreman and Paul, arXiv:2108.03711); the coils were found here for it.

  | | Fourth, slim tokamak | Stellarator |
  | --- | --- | --- |
  | Field, fusion, gain | `7.65 T`, `720 MW`, `5.3` | `8.28 T`, `935 MW`, `11.7` |
  | To the grid | `+69 MW` | `+220 MW` |
  | …if it holds its heat `0.9` times as well | `+14 MW` | `+148 MW`, run denser and on `110 MW` |
  | …`0.8` | `−46 MW` | `+12 MW`, on `143 MW` and at `0.98` of its density limit |
  | Its steel at its worst | `84%` of what it may bear | `89%` |
  | On its plates where most lands | `8.8 MW/m²` | `7.4 MW/m²`, by a simulation of another's |

  - **What it is run within**: `0.84` of Sudo's density limit, `1%` of its field's pressure of a chosen `3.5`, `18.5 MW` for each metre of its ring of the `21` a divertor is taken to bear.
  - **Its helium.** The field is not quite even, and a tenth of the helium's energy gets out before it has warmed the plasma (followed on the GPU, ion by ion). One part in a hundred more or less moves what the grid gets by some `12 MW`. Coils found for an evener field brought it down from `17%`.
  - **Its divertor.** Field lines just outside the plasma wander out to the wall on stripes that wind round with it, in the same places wherever the wall stands. Plates stand along those: `289 m²`, a fifth of the wall, catch four fifths of what lands. How hot they get is reckoned from a published simulation of a stellarator as large (Garcia et al. 2026, arXiv:2610.23107), ten times as narrow as the lines followed here have it: `7.4 MW/m²` with half of it radiated first, of the `10` they bear. At least `32%` has to be radiated.
  - **What goes through between its coils**: four launchers, four pellets' tubes, four gas pipes, eight pumps' ducts and eight salt pipes, all clear of the coils' cases and the shell, which a test holds.
  - **What holds it**: `30,000 t` of cases, `13,000` of shell between them, `14,000` of hub.
  - **Not designed**: the water that cools its plates, what stops the neutrons that come out by its ducts, how much tritium its blanket breeds with a fifth of the wall plates, and how it is put together or taken apart. Its pellets go in from the outside, where there is room; that they go less deep there is not reckoned. It is by a fit made of far smaller machines, and none has shown that it holds its heat so at this size.
- **Whether the third really burns without end hangs on its waves, and not on its solenoid** (`protection_tests`, 2026-12-28). `307` of its `600 Wb` are left once its current is up: what is not driven any more comes out of
  those. `wave_drive` sets how well the waves drive, over what is reckoned (`1`):

  | The waves | The plasma | Its solenoid lasts |
  | --- | --- | --- |
  | drive `0.68` times as well: as measured | as it was | for ever |
  | `0.6` | as it was | for ever |
  | `0.55` | as it was | some `220` hours |
  | `0.4` | as it was | `13` hours |
  | only heat | as it was | `3.6` hours |
  | are off for `5 s` | as it was | less than a weber gone |
  | are off for a minute | goes out; back once they are | `59 Wb` gone |
  | stay off | cold, and takes some `1 V` | over `4` minutes, and the pulse ends |

  - A shortfall is slow to tell, and losing the heat is not. A plasma that has gone cold resists some fifty times as much as one that is only not driven.
  - **What it needs and what is known** (`only_the_third_burns_without_end_on_waves_no_better_than_measured`), in `1e20 A/(W m²)`: it needs `0.29`, or `0.26` with its spare launcher on. The best measured is `0.35`, in JT-60U (Ushigusa 1999, JAERI 1339, abstract and §3.3); reckoned for ARC by following the waves, `0.40` (Sorbom et al. 2015, §3.4); reckoned here, `0.51`.
    Run harder it needs `0.43`: on waves as measured its solenoid would last some `18` hours.

    Plasmas in tests are far colder, and waves were measured to drive better the hotter the plasma (Ushigusa, §3.3), so more is not ruled out; but why they do is an open question there, and its own words are that a reactor would take several hundred megawatts at the best efficiency measured.
    Against it: for ITER's steady run `20 MW` were reckoned to drive `0.54 MA`, less than half of what had been taken (Oikawa 2006, IAEA-CN-149 IT/P1-4; abstract read only, which gives no density to compare by), and in several machines waves stopped driving at densities well under a reactor's
    (Chen et al. 2024, arXiv:2411.19004, who reckon that a reactor's hotter edge lets them through). Neither is simulated.
  - **The second has a solenoid of its own** (`REACTOR_LARGE_FLUX_WB`, 2026-12-28): `400 Wb`, of which `157` are left once it is up; with ITER's `252` there were `9`. It gets over a minute without waves (`65 Wb`), where `20 s` ended it. It is swung from `2.9 T`, and strained far less than ITER's.
  - **All five stop gently when asked to**: the pellets and the gas stop with the heating, at half the current. With them still coming in, the density of our later two passed its limit at some `2 MA`, and the plasma had to be ended on purpose.
  - **The solenoid itself is hardly strained** (`solenoid_bears`, `plasma::coils::solenoid_hoop_pa`; in the panel). Swung all the way before there is a plasma, it is pulled round by `19 MPa`, spread over all of its winding, where ITER's is by `136`. In the burn it is in `3.0 T`
    at most and bears `38 MPa`; ITER's, by the same sum, `8.8 T` and `71`. What it may bear, how much of it is steel, what holds its modules against each other and how it wears are not known here. Its current is brought up once for each start, not for each pulse of minutes.
  - **Not simulated**: charging the solenoid up again in the burn, which waves with some to spare can do; where in the plasma the current is driven, and what that does to its stability.
- **What holds it together is reckoned** (`reactor_frame`; in the panel, "What holds it together"), beside what ITER's own steel may bear:

  | At its worst, of what it may (MPa) | ITER | `7 m` | `10 m` | `12 m` | `13 m` |
  | --- | --- | --- | --- | --- | --- |
  | Toroidal coils' cases, of `867` | `806` | `934` | `630` | `709` | `704` |
  | …by their own pull alone | `535` | `734` | `408` | `508` | `528` |
  | Their inner legs, of `667` | `520` | `392` | `489` | `568` | `558` |
  | Braces between them, of `867` | `185` | `147` | `167` | `162` | `165` |
  | Vessel's inner wall, of `176` | `133` | `106` | `105` | `100` | `86` |
  | Divertor's carriers, of `240` | | | `104` | `82` | `64` |
  | Struts under its blocks, of `240` | | | `197` | `156` | `124` |

  - **ITER's coils stretched down for the long leg would have broken**: `2384 MPa` at `10 m`, `2991` at `12`, by their own pull alone. They are drawn anew in the shape their own pull does not bend (`plasma::structure::unbent`), which one model has for both sizes.
  - **The divertor's struts are at `82%` of what they may bear in the second and `65%` in the third**, near their tops, where they are thinnest. Until 2026-12-28 they were looked at only at their feet, which gave a third.
  - **The divertor stands on something**: each cassette's blocks on struts, those on a carrier, that on two rails on the vessel, as ITER's do. Its carriers must be pinned at both ends, as ITER found of its own: with one end free to slide they are at `236 MPa` and `188`, next to the most they may. Each millimetre the rails move apart adds some `7`.
  - The method gives ITER's published pull on half a coil within `1%` (`207 MN` for `205`), and the pressure on its vessel (`3.9 MPa`).
  - **The coils are pushed sideways too** (`plasma::sideways`, `plasma::rings`): the field of the plasma, the rings and the solenoid pushes each along the ring, one way above and the other below. Wedged inner legs, keys above and below them and four plates between each two neighbours hold them, after ITER's; without the plates they would move `9 cm` in ITER and `22` in our later two, not `1.5` to `2`. Where the plates go, and how thick ours are, is **chosen**.
  - **The first machine's coils are over their limit**: at `108%` of what they may bear, at the lower shoulder of ITER's shape, where the case is thin; ITER's own by the same sum are at `93%`, the second's at `73%`, the third's at `82%`, the fourth's at `81%`. Until 2026-12-28 the case was taken for up to a seventh thicker there than it is drawn, which gave `94%`. It is kept as it was, to compare with.
  - **Against ITER's own figures** for the same moment (*Plant Description Document*, ch. 2.1): the keys bear `59` and `83 MN` a side, where it has `60` to `76`; the plates above and below the middle bear `14` and `18`, where it has `22.7` and `25.6`. Ours are too soft there, so that the coils bear more by this sum than they would.
  - **What the rings and the solenoid carry** is the least that holds the plasma where it is: a fit, and not a machine's own programme.
  - **It is shown** as a third picture in the panel with the cut through the machine (`reactor_strain`), beside temperature and pressure: along each coil and through it, by how much of what its own steel may bear. The vessel and the divertor are as they would be if the plasma were lost now. Grey is not worked out.
  - **The inner legs of our later two are deeper than ITER's** (`inner_leg_pa`, `REACTOR_COIL_DEEP_M`), by `0.25 m` in the model's metres, towards the axis. As deep as ITER's they bore `695 MPa` at `10 m` and `802` at `12`, of `667`. The solenoid beside them is slimmer for it, and has to be swung from `2.26 T` at `12 m`, not `2.15`, for the same flux. The formula gives half of what is published for ITER (`265 MPa`, not `520`, which is what is shown for it), and so may flatter ours.
  - **Left out**: wear from load after load, buckling, eddy currents, earthquakes, welds and bolts, steel under neutrons, and the vessel's and the coils' own feet, which are not drawn. The sections of what is ours are **chosen**. It is a first check that nothing is far off, not a design.
- **The vessel is ITER's, fitted to the plasma** (`reactor_flow::Vessel`): moved out to its radius, and as much larger across as the plasma is. Between the plasma and the coils on the inner side it is as thick as the machine has it (`Tokamak::gap_m`), so the coils stand where the design
  has them: the second's are in `11.6 T`, the first's in `11.5`, SPARC's in `20.5`. That is at the case's face; the winding begins some `0.3 m` behind it, as drawn, where it is `11.4 T` in ITER (its published most is `11.8`), `12.4` in our first, `12.3` in our second and `12.0` in our third. So by the machines as drawn, ours are in somewhat more field than ITER's.
- **What is drawn is what is reckoned**, and tests hold it so ([`tst/ACCURACY.md`](../../../tst/ACCURACY.md) has what is held and what is not): on both models and all five sizes the ring coils and the solenoid are within `2 cm` of where their field is reckoned from, the large coils' cases within `5%` of the thickness their stress is reckoned with and `4 cm` of its middle line; what braces the coils, the vessel's inner wall and what carries the divertor within `3%`; every corner of the plasma's surfaces, of its field lines and of the coils' field is on its flux. **Where the two differ**: outside the plasma the field is that of the currents found for the coils, which cannot make so sharp a corner as the plasma's own formula has. At the plasma's edge the two are some `7` to `10%` apart, and the point where the field is nought is `0.1 m` (SPARC) to `1 m` (our later two) from the plasma's own.
- **Cooling what goes to the plates is harder than in ITER** (`plasma::edge`), as the plasma is thinner, so that waves can drive its current. The formula is good for comparing only.
- **The coils' field can be drawn** (`reactor_magnets`, `show_magnetic_field`; off as shipped), as surfaces it runs along: tubes that each hold the same flux for the large coils', `B₀R₀/R` by Ampère's law, and for that of the solenoid, the rings and the plasma's current its lines turned about the axis, followed from what `plasma::rings` finds they carry now. The same two are mapped over the cut through the machine (`cut_page = "field"`), in the plasma as its own equilibrium has it. Left out: the ripple of eighteen coils, what leaks between them, and, but on the map, what the plasma adds to their field. The two are shown apart, not summed. SPARC's rings are not known, nor any machine's once its plasma is lost: then only the large coils' is.
- **The water that cools it is drawn** (`reactor_water`, `show_water`), as much as flows, blue as it comes and red as it warms. ITER's has three circuits, with the flows, the temperatures and the order of the parts that its *Plant Description Document* gives: `950 kg/s` up between the vessel's shells, `734` through the divertor's outer plate, its inner and what is between, `3378` down the wall and through the blanket. Our own have the first two, **taken** to be as ITER's; their blanket is salt, green as it comes and orange as it goes. SPARC's is not known, and none is drawn. Where the pipes run is **chosen**, and tested to be clear of all that is modelled. What the vessel's takes up is ITER's `10 MW` whatever the plasma does.
- **Nothing that cools is in the plasma's chamber.** On the models, every place of the blanket's and the divertor's is tested to be in a solid part or against the wall behind one, and the vessel's between its shells. Water that did get in would boil at once, the chamber being a vacuum, and end the plasma: ITER's *Plant Description Document* (2001), ch. 5, counts on that ("passively terminated by the ingress of impurities"), and has a tank to condense the steam so that the vessel stays under `0.2 MPa` (ch. 2.8, §2.8.2.2). Such a leak is **not simulated**.
- **It stays liquid by its pressure**: at `1.1`, `3.0` and `4.2 MPa` water boils at `184`, `234` and `253 °C` (`plasma::water`, IAPWS R7-97), and it is at `150` at most as a whole. Whether bubbles form on the plates' hot channels, where most heat goes in, is not reckoned.
- **The salt of our own reactors' blanket** goes the way ITER's water does, which is **chosen**, and ends at two flanges: no power plant is drawn. It is given all the plasma's heat, though the divertor's water takes some.
- **ITER and SPARC have no power plant.** Neither has a turbine or breeds its tritium. The panel reckons what a plant round the same plasma would
  make and take at that moment (`REACTOR_ITER_PLANT`, `REACTOR_SPARC_PLANT`), not over whole pulses and the gaps between them. What SPARC's
  own cooling and cold would take was not found.
- **What ends a run** is a limit of the plasma (density, beta, the edge's twist) or the machine failing (`machine_failed`: a coil that stops
  superconducting or whose steel gives way, a wall that melts), held for a second, unless `disruptions` is off. The guard (`protection`) acts first: it sees every danger at once and rightly,
  which a real one does not, and the time its injected ice takes to arrive is left out. What is harmed (`Harm`) stays so
  until another plasma is started, which mends it. ITER's coils quench at about `1.06` times their field, well before their steel yields at
  `1.22`. SPARC's margin was not found, and is not guessed.
- **The gas's shipped run sheds.** At `Re 137` the cylinder sheds a clean street (measured in
  the app, `St 0.194`, `C_D 1.54`). The other shapes at the same wind did not shed when run (the
  sphere, the block, the wing and the car, 32 000 steps each); their lift swung only with the
  box's sound, which the panel does not call shedding (`render::gas::sound_round_steps`).
- **The modelled shapes are held to what is published, where it is open.** The airliner's wing
  is the NASA CRM's, station by station; the turbine the NREL 5-MW's rotor, hub, tilt, precone and
  blades; the saloon has a DrivAer's frontal area for its wheelbase; the building is CAARC's; the
  deck BARC's `5:1`. Everything else of them is generic, and says so. The deck at `Re 10 000`,
  `16` nodes deep and a depth of span, has BARC's wind-tunnel drag (`C_D 1.022` against `1.0`
  to `1.029`) but sheds faster (`St 0.171` against `0.105` to `0.132`): why is open.
- **The water's fastest cell and its highest Froude number depend on the cell.** Each is one cell's, at a brink or a boulder: on
  cells half as wide the creek's are about a fifth higher and still rising, though its depths, its volume and what flows out
  are the same within some `2%`. The panel says they are one cell's.
- **Thin parts are fatter for the gas than drawn**, as one thinner than `1.2` nodes could fall between nodes
  (`gas_mesh::THINNEST_HALF_NODES`). The front the gas meets, over the front drawn, at each shape's own fit; the
  others are within a tenth. The drag likely reads high for it, by how much was not found; the panel says so.

  | Shape | Front larger by |
  | --- | --- |
  | Rocket (Saturn V) | `20%` |
  | Airliner (NASA CRM wing) | `13%` |
  | Open-wheel racing car | `18%` |
  | Wind turbine (NREL 5 MW) | `21%` |
- **Past Mach `0.3`, a caution, not a refusal.** The lattice's own Mach number is fixed by
  `lattice_speed`, so a fast wind runs as well as a slow one; it is the air's compression that
  is left out, and the menu and the panel say so.

## The hybrid: what stood in its way

Perenna 13-H (`own_hybrid`, [`hybrid.rs`](hybrid.rs)) is the slim tokamak with its main coils bent, so that they add a little twist of their own to the field. It was built to compare the three ways to one goal, not because it won: **it makes less power than 13-T, takes a little from the grid where that gives, and has a third of the twist it would need for its purpose**, which is to keep a plasma from ending suddenly when its current fails. What was tried, what failed and what was done about it, as found on 2026-12-28 and 29:

| # | The challenge | What was found | What was done |
| --- | --- | --- | --- |
| 1 | **Extra coils beside a tokamak's own have no room.** Four or so tilted coils between the blanket and the main coils were the first idea (after Henneberg and Plunk, [arXiv:2406.02353](https://arxiv.org/abs/2406.02353)). | For a twist of `0.094` they carry `23 MA` each. Their tips bend at `0.2` to `0.4 m`, they stand in `16` to `18 T` of their own making, and need some `2.2 m` of solid steel in a gap of about `1 m`. | Given up. |
| 2 | **Making them weaker does not help.** | Twist goes as the square of their current, the push on them only as the current itself: at half the current a quarter of the twist is left and half the push. Proved in `proofs/Reactor/Twist.lean` (`weaker_they_lose_twist_before_load`). | The main coils are bent instead, so that there is no second set. |
| 3 | **The first figures were too good.** | Followed in finer steps, `0.101` became `0.089`. The twist at "the last closed surface" jumps from one run to the next, as that surface does. | The twist is given at a fixed area, `20 m²` of some `28`. |
| 4 | **Coils that twist well are coils that cannot be built.** | With nothing in the way the best searches gave `0.05` to `0.06`, bent at `1.75 m` and less than a case's width apart. | Searched again with room for the winding and its case between neighbours: `0.036`, bent at `2.7 m`, `1.67 m` apart for cases of `1.63`. |
| 5 | **The plasma shrinks.** | Outside `22 m²` of the slim tokamak's `28` the field lines no longer close. Coils bent `5%` more or less keep `22`, with thin chains of islands. | Shown as found. The power is still reckoned for the whole plasma, which is **kind to it**. |
| 6 | **Sixteen thicker coils in place of the eighteen 13-T then had.** | The winding stands in `17 T`, and the field holds a third more energy than the stellarator's (`389` for `292 GJ`). | The cases are `2.1 m` deep. |
| 7 | **There is no room for a hub.** The stellarator's coils lean on one in the bore; the first reckoning gave the hybrid one too. | That was a mistake: a tokamak's solenoid stands there. Without it and with the stellarator's `0.9 m` shell the steel bears `120%` of what it may. | A shell of `1.5 m`, in which the inner legs lean on each other as the stones of an arch do. It bears some `80%`. |
| 8 | **The openings.** | A slot all round the outside, as the stellarator has, puts the cases at `132` to `207%`. | Openings of a size, only where something goes through: at the middle in every other gap, at the ducts' height in every gap. They cost next to nothing. |
| 9 | **The cases stood askew.** Each faced its coil's own middle, as the stellarator's do. | On the inner side they were up to `17°` off, and their corners cut `6 cm` into the vessel and as far as `15 cm` into the solenoid. It was not seen until the drawn vessel was held against them. | They stand square to the surface the coils lie on. `0.1 m` is left to the vessel and `0.13` to the solenoid. |
| 10 | **What goes in and out was made for flat coils.** | The gaps between bent ones are from `0.4` to `7 m` wide, and those that are wide below are not the ones that are wide above. | Each duct, port, valve and tube stands in the gap with most room near it; there are eight ports for the eighteen the slim one then had, and five ways for the water and the salt for its thirteen, which then comes in by one gap and goes out by the next. |
| 11 | **Twist cannot be added without end.** | With the current's own, at a safety factor of `4`, another `0.05` brings it to `3.3` and `0.10` to `2.9` (`how_much_twist_there_is_room_for`). | More twist would need less current, and so less power. |
| 12 | **Its coils let the helium out.** What a fusion makes has to stay long enough to warm the plasma. Sixteen bent coils make the field up to `17%` uneven at the plasma's edge. | Followed one by one on the GPU, helium nuclei take some `40%` of their energy out before they have slowed down, `25%` within `8 ms`. The same plasma in an even field loses none, and the stellarator, whose coils were found for an even field, a tenth. | Counted. **Over half of it is that there are only sixteen coils, and not that they are bent**: left flat, sixteen lose `14%` in `30 ms` where the bent ones lose `25%`. This was put down to the bending alone until the eighteen 13-T then had were followed, and found to lose `21%`. The plasma is cooler and fuses less. Coils sought for an even field as well as for twist might do better; that search was not made. |
| 13 | **Thicker coils are dearer to keep cold.** | Their skin is a quarter larger than that of the eighteen the slim one then had. | Counted: some `12 MW` more than 13-T takes with its twenty-four. |

What it comes to, settled, beside the machine it is made from (`the_hybrids_table_is_what_comes_out`):

| | 13-T | 13-H |
| --- | --- | --- |
| Fusion | `720 MW` | `591 MW` |
| Gain | `5.3` | `4.5` |
| To the grid | `+69 MW` | `-6 MW` |
| …if it holds its heat `0.9` times as well | `+14 MW` | `-51 MW` |
| …`0.8` | `-46 MW` | `-101 MW` |
| Its current driven, by waves as measured | `112%` | `107%` |
| On its plates | `8.8 MW/m²` | `6.3 MW/m²` |
| Most field in the winding | `10.8 T` | `17.1 T` |

It burns without end, but with less to spare than the `110%` our other designs were chosen by. This holds it to what 13-T was run at with eighteen coils (`9.25 MA`, `130 MW`); each run as suits it best is in the next section.

What is **not** known: whether `0.036` does any good against a sudden end (small experiments that saw it do so were not read, only what others say of them: some `0.07` to `0.11`); whether twist from coils adds to a current's as is taken here (a plasma's answer to them was not solved in three dimensions); whether it holds its heat as well as the slim one, as is taken; and the holes of gas pipes through the shell are not reckoned.

## What each does over time

The three of `13 m` run from cold with no window ([`reactor_run.rs`](reactor_run.rs), `stellarator_run.rs`), left `15` minutes to settle, and then each done the same to ([`reactor_record.rs`](reactor_record.rs)). Each is guarded, run as suits it best, and its waves drive as measured. What it gives the grid, averaged over the `15` minutes after:

| | 13-T | 13-H | 13-S |
| --- | --- | --- | --- |
| Nothing happens | `+72 MW` | `+100 MW` | `+219 MW` |
| …but a minute later it is pushed as hard as it goes | `+152 MW` | `+105 MW` | `+276 MW` |
| It holds its heat `0.9` times as well | `+16 MW` | `+42 MW` | `−46 MW` |
| …`0.9`, and a minute later it is pushed so | `+110 MW` | `+47 MW` | `+130 MW` |
| …`0.8` times | `−46 MW` | `−25 MW` | `−154 MW` |
| …`0.8`, and a minute later it is pushed so | `+29 MW` | `−25 MW` | `−14 MW` |
| A fifth of its heating is lost | `+86 MW` | `+113 MW` | `+38 MW` |
| All of it is, for `5 s` | `+71 MW` | `+99 MW` | lost |
| …for `60 s` | `+60 MW` | `+85 MW` | lost |
| No pellets for `30 s` | `+60 MW` | `+86 MW` | `+203 MW` |
| It is asked to stop | `−112 MW` | `−123 MW` | `−164 MW` |

- **Pushed as hard as it goes**, each is run at its own best for the case with nothing to spare (all its current driven and no more, its plates at what they bear, or its guard holding it), and once settled the three give `+158`, `+105` and `+280 MW`; at `0.9` of their heat `+118`, `+47` and `+143`; at `0.8` `+34`, `−25` and `−4`. **So the stellarator's lead shrinks the worse heat is held, and at `0.8` the slim tokamak is ahead.** That one is run at up to `10.5 MA` then: its steel bears it (`84%`), and its safety factor is `3.6` at the edge for `4.0`.
- **The stellarator gives most and is the steadiest**, but **it cannot be without its heating for more than half a second**. The most it can hold (Sudo's limit) falls as what heats it does, and its plasma is ended on purpose. So it was at every density tried, down to `0.7` of its own. It outlives losing half its heating, though its burn then sinks to some `200 MW`; with a tenth left it is lost. Supplies that cannot all fail at once are what it needs. How long a plasma may be past a limit is chosen, and a real one's limit is not so sharp.
- **A tokamak rides that out**: the most it can hold goes by its current, and its solenoid keeps that up. A minute without waves costs `59 Wb` of it (13-H `67`), and it is back in some ten seconds.
- **Losing the lead it is run with**: a tenth less heat held costs the tokamaks some `57 MW` and the stellarator `265`, until it is answered.
- **Guarded, 13-S gives less at its worst than its settled figures below say**: run as those are, `+129 MW` for `+148` at `0.9`, and `−8` for `+12` at `0.8`, as the guard keeps it at `0.9` of its density limit.
- **With a fifth less heating the tokamaks give more**, as waves are dear, but use their solenoid up: 13-T `1.7 Wb` in those `15` minutes. It was given its heating for the tenth to spare. Its waves drive as measured in its steady burn, and from there go with the plasma's heat and density as reckoned.
- **Why these are over the figures below** (`+66`, `+93`): those are of `20 s`, half the time between two crashes of the core, with which what a tokamak gives swings by some `23` to `30 MW` from least to most. Over five minutes they come to the same as here.
- **What is not alike**: the tokamaks have crashes, bursts and a pulse, and the stellarator is taken to have none; each kind has its own fit, its own density limit and its own reckoning of its plates. A plasma once lost is not lit again here; from cold 13-S is at full power in some `5 s` and the tokamaks in `45`.
- **How exact**: a step a third as long moves the fusion by less than a hundredth or so, and what the grid gets by some `5 MW` at most. The recordings are made by `each_is_written_down_through_the_same`, into `target/reactor-records`.

## How sure any of this is

Three things were not known when the three ways were first compared. As found on 2026-12-29 and 30:

| | 13-T with 18 coils | 13-T | 13-H | 13-S |
| --- | --- | --- | --- | --- |
| Helium's heat let out | `28%` | `5%` | `40%` | `10%` |
| Run as suits it best | `10.25 MA, 160 MW` | `9.5 MA, 135 MW` | `10.5 MA, 170 MW` | as shipped |
| To the grid, so run | `+113 MW` | `+66 MW` | `+93 MW` | `+220 MW` |
| …if it holds its heat a tenth worse | `+59 MW` | `+12 MW` | `+40 MW` | `+148 MW` |
| On the wall where most helium lands, `MW/m²` | `0.5 to 1.0` | `0.1 to 0.1` | `0.7 to 1.4` | not reckoned |
| Can hold this much of its heat and still pay | `0.80` | `0.80` | `0.85` | `0.80` |
| Would hold, by the other fits | `0.74 to 1.07`, as it was run | `0.78 to 1.08` | `0.72 to 1.07` | `1.11 to 1.56` |

- **What helium a tokamak loses.** Separate coils leave the field weaker between them ([`uneven.rs`](uneven.rs)), and helium drifts out there. In ITER the ripple and the loss come out as published (Kramer et al. 2009, PPPL-4363). With as many as ITER's on a ring twice as long, 13-T's field rippled by `0.5%` at its plasma's outer edge and `1.8%` at its top.
  Six coils more take the same part of the ripple away again (`proofs/Reactor/Ripple.lean`): with its twenty-four it is `0.08%` and `0.4%`. That is why it was given them.
- **What is lost lands on the wall.** The row above has it land as unevenly as ITER's, which is **taken**; ITER's wall is made for `0.5 MW/m²`, of which light and neutrons take some `0.2`. So **13-T with eighteen coils may be over what its wall bears, and 13-H is**, run so. Their lead over 13-T as it is now is only that what goes to the wall spares the plates, which are what limits that one, and that fewer coils are cheaper to keep cold.
- **Each run as suits it best** (`each_run_as_suits_it`, a survey): of `216` runs asked of each on waves as measured, the one that gives the grid most should its plasma hold its heat a tenth worse, within every margin of `REACTOR_ENDLESS`. 13-S was not asked again. The app runs 13-T so; 13-H is as it was.
- **How well each holds its heat** (`plasma::confinement`): by six other fits for a tokamak and three for a stellarator. For a tokamak the two newest, made to be carried on to larger machines, say least (Butt et al. 2026, arXiv:2604.22728): by the lowest, 13-T with eighteen coils loses and as it is now comes out about even. All three say 13-S holds its heat better than is taken (Murari et al. 2022, doi:10.3390/app12062862), **but that is the least certain of all**: nineteen times in twenty the true time is between `0.3` and `3.3` times what two of the three say.
- **What each could bear** (`how_much_worse_each_could_hold_its_heat`, a survey in steps of `0.05`) is with nothing to spare: all its current driven and no more, its plates at what they bear.
- **Left out**: iron between the coils, which evens ITER's field; and that the helium was followed without collisions.

## Where the tests are

[`tst/projects/fluids/`](../../../tst/projects/fluids/README.md), `#[path]`-included at the end of
each source file.

## Adding a fluid experiment

1. A variant on `FluidExperimentId`, in `ALL`, with a slug numbered after the last experiment of
   any project, and aliases no other experiment uses. `launch_tests.rs` checks the names.
2. A module here that builds its world from settings, and a `config/<name>.toml` if it has any.
3. Its `FluidSetup`, and a branch for it in `render::stream::fluid_setup` and in `main.rs`'s
   `run_fluid` (its camera speed). Or, like the gas, a view of its own in `render/` and a panel in
   `ui/`, their plugins added in `main.rs`'s `run_in_place`.
