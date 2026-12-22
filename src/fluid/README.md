# `src/fluid/` — fluids on a grid

> **Purpose:** Water (and, later, gas) on a grid, in SI `f64`. First, the shallow-water solver:
> water over a bed, a depth and a velocity per cell, for a stream.
> **Edit here to:** change the scheme, add a boundary kind or a friction law, or add an exact
> solution to test against.
> **Not here:** a stream's scene (its channel, rocks and inflow) is in
> [`projects/fluids/`](../projects/fluids/README.md); drawing and stepping it are in `render/stream.rs`.

The shallow-water (Saint-Venant) equations average a flow over its depth. That suits water much
wider than it is deep, such as streams, rivers, floods and tides. It cannot show splashes or
overturning waves, and a waterfall only by taking its water out of the grid while it falls
(`jet.rs`). The same finite-volume machinery (Riemann problems, upwind fluxes,
a Courant-limited step) is what the compressible Euler equations of a gas need, which is why it
comes first.

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | Declares the layer. |
| `shallow_water.rs` | `ShallowWater`: the grid, its bed and water, `step` and `advance`. `Boundary` (`Wall`, `Outflow`, `Inflow` over the whole side or a `span` of it, `Depth`; `Boundary::at` says which a point along the side meets) and `Boundaries`, `Physics` (gravity, Manning's `n`), `face_flux`. FullSWOF's first-order scheme (Delestre et al., arXiv:1401.4125): HLL fluxes, the hydrostatic reconstruction (Audusse et al. 2004), semi-implicit Manning friction. |
| `analytic.rs` | Exact solutions from SWASHES (Delestre et al. 2013, arXiv:1110.0288): the critical depth, steady flow over a bump (`bernoulli_depth`), the hydraulic jump's Rankine–Hugoniot residual, Ritter's and Stoker's dam breaks. |
| `twin.rs` | `ShallowWaterTwin`: the same scheme in `f32`, kernel for kernel as `compute/shallow_water.wgsl` runs it. Gathered (each cell computes its own four faces, as a GPU thread must), with the step planned from the fastest wave and the time left (`fastest`, `plan`). `Params`, the GPU's uniform (with each side's inflow span); `cells_of` and `write_cells`, a `ShallowWater`'s cells to the GPU's and back. Also what the GPU does beside the water: `Tracer` and `advect_tracer` (a midpoint step through `velocity_at`, bilinear between cell centres; a tracer whose path meets dry bed or leaves the grid stops), and `Stats` (`cell_stats`, `combine`, `stats`: the depth's sum, the outflow, the fastest water and the highest Froude number in water at least `TWIN_FIGURE_DEPTH_M` deep, which the GPU reduces per workgroup). |
| `jet.rs` | A waterfall's falling sheet, after Chentanez & Müller (2010): the `Brink` the water leaves the grid at, its place on a grid (`JetParams`), and the `Parcel`s it falls as. They carry the solver's own flux over the brink into a dry cell, mass and momentum, which makes a critical flow leave at `3/2` of its speed (`launch_speed`), and the cells they land in take both. The parcels are flown on the GPU only, by `compute/shallow_water.wgsl`; the twin and the `f64` solver run the water down the face. |
| `constants.rs` | `DRY_DEPTH_M`, `TWIN_DRY_DEPTH_M`, `TWIN_FIGURE_DEPTH_M`, `SHALLOW_WATER_COURANT`, `JET_SLOTS` and `JET_LANDED_SCALE`. |

## Constants

| Constant | Value | Why |
| --- | --- | --- |
| `DRY_DEPTH_M` | `1e-10 m` | Below it a cell's velocity is `0`. It is far below any real water, and far above round-off at metre scale. |
| `TWIN_DRY_DEPTH_M` | `1e-6 m` | The twin's and the GPU's dry depth: ten times `f32`'s round-off on a metre of water. The shader's `DRY` must equal it. |
| `TWIN_FIGURE_DEPTH_M` | `0.01 m` | The shallowest water the panel's fastest speed and highest Froude number count: thinner is a film at a wet edge, whose Froude number means nothing (above `25` in the creek, where the flow is under `3`). The shader's `FIGURE` must equal it. |
| `SHALLOW_WATER_COURANT` | `0.5` | FullSWOF's bound for the first-order scheme in 2D (§4.2). |
| `JET_SLOTS` | `128` | The parcels in a row of a falling sheet, launched over `1.5` times its fall: one about every step of the creek's. |
| `JET_LANDED_SCALE` | `2²⁴` | Landings are summed in fixed point, as WGSL's atomics are integers: rounded to `3e-8 m`. The shader's `LANDED_SCALE` must equal it. |

## Rules and invariants

- **No Bevy at all**, like `time/`: plain arithmetic on arrays. It may read `physics_utils`.
- **SI units, not the world unit.** The scene's unit is `10⁹ m`, and a stream is metres across, so a
  stream is its own world, not a `Scene`.
- **A lake at rest stays exactly at rest** over any bed, wet or partly dry (the hydrostatic
  reconstruction). **The depth never goes negative**, and **walls lose no water**. Tests hold all
  three.
- **Inflow is imposed as a flux**, the physical flux of the boundary water carrying exactly the
  discharge asked for. A ghost cell would let HLL's diffusion change it by a fraction of a per
  cent. The other boundaries are ghost cells on the same bed as the cell inside. An inflow with a
  `span` feeds only the edge cells whose centres lie in it; beyond it the side is a wall.
- **Outflow is one way.** The ghost copies the cell inside, except that where that cell flows back
  towards the grid (an eddy at the outlet) it is reflected, as at a wall. A plain copy fed such a
  cell from nowhere: an eddy across a river's slanted outlet (the creek's forerunner) drew water in
  without limit.
- **First order** in space and time, so errors halve when the cells halve; the tests check that
  rate. Second order needs a MUSCL reconstruction, whose formulas FullSWOF leaves to Bouchut (2004),
  not read yet.
- **The falling sheet has no twin.** It is the one part of `shallow_water.wgsl` that is the GPU's alone,
  and it is compiled in only where there is a brink (`JET`), so that elsewhere the shader rounds as
  it did without it. GPU tests hold it to ballistics and to conservation.
- **The twin is the shader.** A change to the scheme goes into `shallow_water.rs`, then `twin.rs`,
  then `compute/shallow_water.wgsl`, in that order, each held to the one before by its tests.

## Tests

`tst/fluid/`, one `*_tests.rs` per file, each `#[path]`-included into its subject.

## Adding a file here

A new solver or law comes with its source read at first hand and cited in its docs, and with a
test against a published solution. Exact solutions go in `analytic.rs`, each checked against what
its source says of it before a solver is held to it.
