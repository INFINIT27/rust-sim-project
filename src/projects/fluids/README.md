# `src/projects/fluids/` — water and air, at the scale you could stand in

> **Purpose:** The fluid experiments: their catalog, and each one's world. `experiment_11`,
> water in a stream; `experiment_12`, a shallow creek; `experiment_13`, gas past a shape.
> **Edit here to:** change a stream's shape, flow or rocks, or the gas's air, wind, shape or box,
> in code (its shipped values), or add a fluid experiment.
> **Not here:** the solvers are in [`src/fluid/`](../../fluid/README.md), the gas's GPU kernels in
> [`src/compute/`](../../compute/README.md). Drawing and stepping the water are in
> `render/stream.rs` (on the GPU, `render/stream_gpu.rs`), the gas in `render/gas.rs`; their
> panels in `ui/stream_hud.rs` and `ui/gas_hud.rs`; the settings files are `config/stream.toml`,
> `config/creek.toml` and `config/gas.toml`. Picking an experiment from the command line is in
> `projects/launch.rs`.

A fluid experiment is not a `Scene`: the scene's unit is `10⁹ m`, and a stream is metres across.
The water is a [`ShallowWater`](../../fluid/shallow_water.rs) grid, with metres for its units; the
gas a lattice Boltzmann box in lattice units, which `gas.rs` scales to metres. `main.rs` runs all
three in the in-place app (`run_in_place`), which also holds the experiment picker and switches
between them without a restart (`render/showing.rs`): the window, the free-fly camera,
`StreamViewPlugin`, `StreamGpuPlugin`, `StreamHudPlugin`, `GasViewPlugin`, `GasHudPlugin`, the
picker, and the menu every experiment shares, where `Esc` > Settings > Stream, Creek and Gas edit
their files. None of the space experiments' plugins are added. `StreamSettings::check`,
`CreekSettings::check` and `GasSettings::check` are the rules their files must meet; the menu
checks an edit with them before applying it. The gas runs on the GPU only (it shares the water's
device, `StreamDevice`); without one its panel says so.

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | Declares the project. |
| `catalog.rs` | `FluidExperimentId`: the fluid experiments, numbered after the interstellar ones (`experiment_11`, aliases `11`, `stream`, `water`; `experiment_12`, aliases `12`, `creek`, `brook`; `experiment_13`, aliases `13`, `gas`, `wind`). |
| `stream.rs` | `StreamSettings` (`config/stream.toml`), `Rock`, and `build_stream`, which turns them into a grid with the water already running: the inflow, the outlet held at the normal depth, the pool behind the sill filled. Also the normal depth and the level the sill holds the pool to. `stream_setup` adds its colours, banks and camera. |
| `creek.rs` | `CreekSettings` (`config/creek.toml`), `Step`, and `build_creek`: a valley `100 m` long carved into terrain (not walled), its gravel channel winding on a sine eased straight at both ends, riffles between the bends and pools at them, a point bar inside each bend, pebbles (smooth seeded noise), a waterfall (its face a smoothstep across the whole valley, bare dark rock, a plunge pool scoured at its foot, no boulders on it), a rock step with a pool below, a narrows between rock walls, and seeded boulders (SplitMix64, as `interstellar::random::Rng` has it). The water comes in across the channel's mouth (an inflow over part of the west side, widened to whole cells) and starts level at Manning's normal depth over the even bed. `creek_setup` adds its colours and camera, the camera below the waterfall looking back up at it. |
| `gas.rs` | `experiment_13`, gas past a shape. `GasSettings` (`config/gas.toml`: the air's temperature and pressure, the wind, the shape and its size, the wing's NACA digits, angle and span, the car's slant, the rocket's or the airliner's pitch, a model's file, axes and footing, the box in shape sizes, tunnel walls or open sides, the resolution, the lattice speed, Smagorinsky's `C`, the outlet's viscous layer, the views), with `check` (the box at least twice the shape's `extent` across and up, half a size of gas before and behind it); `GasShapeKind` (cylinder, sphere, block, wing, car; the Saturn V, an airliner, a saloon and an open-wheel racing car, a wind turbine; the CAARC building and the BARC bridge deck, sharp blocks; a model file). Each built-in one is a Blender model in `assets/models/` (`models_dir`, `tools/blender/`), which `GasRun::drawn` holds placed for the renderer; the gas flows past the same model (`fluid::gas_mesh`), or past the formula where there is an exact one (cylinder, sphere, block, wing, building, deck). The wing's section and the car's slant move the model's corners. Each has its `fit` (`ShapeFit`: a box, a distance from the inlet and nodes across that hold it, which the menu sets on choosing it and `gas.toml` assumes when they are left out). `SliceQuantity` is speed, pressure or vorticity. `build_gas` (or `try_build_gas`, which says why a model cannot be read) turns them into a `GasRun`: the lattice's `GasSetup3d` with the shape placed, the `Air` (`fluid::air`), the `LatticeUnits` that turn lattice numbers into metres, seconds, newtons and pascals, the Reynolds and Mach numbers, and the start (the wind everywhere, with a nudge across the wake so a symmetric shape starts shedding). `shedding_frequency` reads the strongest peak of the lift's spectrum (block-averaged, Hann-windowed, refined between bins), if it stands `PEAK_OVER_MEDIAN` above the band's median, so a turbulent wake's many crossings of its mean are not periods; `mach_warning` cautions past `COMPRESSIBLE_MACH` (`0.3`), giving the air's `stagnation_density_rise`; `roshko_strouhal` is Roshko's (NACA Report 1191, Eqs. 2a and 2b); `naca_digits` reads a four-digit section. The rocket's five engines are jets (`Posed::engines`), blowing at `exhaust_winds` times the wind, off at `0`. |
| `setup.rs` | `FluidSetup`, what the view needs of any fluid experiment (water, the brink it falls from if any, bed colours, banks, inlet, camera, tracers); `cell_within`, the coarsest cell that keeps a grid under a cell limit (the CPU's fallback); `mix_colour`. |
| `constants.rs` | The shipped stream and creek: their size, slope, flow, roughness and features, and the cell limits. The module docs work through the depths these give. |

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
- **Past Mach `0.3`, a caution, not a refusal.** The lattice's own Mach number is fixed by
  `lattice_speed`, so a fast wind runs as well as a slow one; it is the air's compression that
  is left out, and the menu and the panel say so.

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
