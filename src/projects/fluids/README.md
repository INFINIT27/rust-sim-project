# `src/projects/fluids/` — water, at the scale you could stand in

> **Purpose:** The fluid experiments: their catalog, and each one's world. `experiment_11`,
> water in a stream, and `experiment_12`, a shallow creek.
> **Edit here to:** change either one's shape, flow or rocks in code (its shipped values), or add
> a fluid experiment.
> **Not here:** the solver is in [`src/fluid/`](../../fluid/README.md). Drawing and stepping the
> water are in `render/stream.rs` (on the GPU, `render/stream_gpu.rs`), its panel in
> `ui/stream_hud.rs`, and the settings files are `config/stream.toml` and `config/creek.toml`.
> Picking an experiment from the command line is in `projects/launch.rs`.

A fluid experiment is not a `Scene`: the scene's unit is `10⁹ m`, and a stream is metres across.
It is a [`ShallowWater`](../../fluid/shallow_water.rs) grid, with metres for its units. `main.rs`
runs both in the in-place app (`run_in_place`), which also holds the experiment picker and
switches between them without a restart (`render/showing.rs`): the window, the free-fly camera,
`StreamViewPlugin`, `StreamGpuPlugin`, `StreamHudPlugin`, the picker, and the menu every
experiment shares, where `Esc` > Settings > Stream and Creek edit their files. None of the space
experiments' plugins are added. `StreamSettings::check` and `CreekSettings::check` are the rules
their files must meet; the menu checks an edit with them before applying it.

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | Declares the project. |
| `catalog.rs` | `FluidExperimentId`: the fluid experiments, numbered after the interstellar ones (`experiment_11`, aliases `11`, `stream`, `water`; `experiment_12`, aliases `12`, `creek`, `brook`). |
| `stream.rs` | `StreamSettings` (`config/stream.toml`), `Rock`, and `build_stream`, which turns them into a grid with the water already running: the inflow, the outlet held at the normal depth, the pool behind the sill filled. Also the normal depth and the level the sill holds the pool to. `stream_setup` adds its colours, banks and camera. |
| `creek.rs` | `CreekSettings` (`config/creek.toml`), `Step`, and `build_creek`: a valley `100 m` long carved into terrain (not walled), its gravel channel winding on a sine eased straight at both ends, riffles between the bends and pools at them, a point bar inside each bend, pebbles (smooth seeded noise), a waterfall (its face a smoothstep across the whole valley, bare dark rock, a plunge pool scoured at its foot, no boulders on it), a rock step with a pool below, a narrows between rock walls, and seeded boulders (SplitMix64, as `interstellar::random::Rng` has it). The water comes in across the channel's mouth (an inflow over part of the west side, widened to whole cells) and starts level at Manning's normal depth over the even bed. `creek_setup` adds its colours and camera, the camera below the waterfall looking back up at it. |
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
- **A setup, not a view.** Each experiment returns a `FluidSetup`; the view draws any of them.

## Where the tests are

[`tst/projects/fluids/`](../../../tst/projects/fluids/README.md), `#[path]`-included at the end of
each source file.

## Adding a fluid experiment

1. A variant on `FluidExperimentId`, in `ALL`, with a slug numbered after the last experiment of
   any project, and aliases no other experiment uses. `launch_tests.rs` checks the names.
2. A module here that builds its world from settings, and a `config/<name>.toml` if it has any.
3. Its `FluidSetup`, and a branch for it in `render::stream::fluid_setup` and in `main.rs`'s
   `run_fluid` (its camera speed).
