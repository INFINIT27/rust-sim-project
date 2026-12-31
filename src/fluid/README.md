# `src/fluid/` — fluids on a grid

> **Purpose:** Water and gas on a grid, in `f64`. The shallow-water solver: water over a bed, a
> depth and a velocity per cell, for a stream, in SI. The lattice Boltzmann solver: gas past a
> shape, in lattice units. And a whole planet's air on a globe, with its clouds.
> **Edit here to:** change a scheme, add a boundary kind, a friction law or a shape, or add an
> exact solution to test against.
> **Not here:** a stream's scene (its channel, rocks and inflow) and the gas's (its air, box and
> shape in metres) are in [`projects/fluids/`](../projects/fluids/README.md); the GPU's solvers in
> [`compute/`](../compute/README.md); drawing and stepping them in `render/stream.rs` and
> `render/gas.rs`, and the planet's clouds in `render/weather.rs`.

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
| `lattice_boltzmann.rs` | `GasFlow2d`: gas past a shape on a D2Q9 lattice, built from a `GasSetup` (grid, viscosity, Smagorinsky's `C`, `Ends`, `Banks`, `Shape`), stepped by `step` and `advance`, read by `density`, `velocity`, `force`, `mass`. One pass a step: each node pulls in what reached it and collides, by regularized BGK (Latt & Chopard, arXiv:physics/0506157) with Smagorinsky's eddy viscosity (Hou et al., arXiv:comp-gas/9401004, Eq. 26, solved in closed form in `relaxation_time`). Walls by half-way bounce-back; open ends by Zou & He (arXiv:comp-gas/9611001, Eqs. 18 and 22–23, turned to face west and east), with a viscous layer before the outlet (`sponge_relaxation_time`, after Wissocq et al., arXiv:1701.07734 §4); a curved shape by Bouzidi's quadratic interpolated bounce-back and its force by Wen et al.'s momentum exchange (both as Peng, Ayala & Wang give them, arXiv:1906.05445, Eqs. 10, 11a–b, 17a). Lattice units throughout. |
| `lattice_boltzmann_3d.rs` | `GasFlow3d`: the same in three dimensions, on D3Q19 (Hecht & Harting, arXiv:0811.4593, Eqs. 3, 6, 7), built from a `GasSetup3d` (`Ends3d`; `Banks` for the sides along `y` and for the `lids` along `z`; any `Shape3d`). `GasLayout`: the gas nodes, the links into the shape and each column's relaxation time, which the twin and the GPU share. Open ends by Hecht & Harting's on-site condition with its transverse momentum corrections (Eqs. 13, 16–26, turned to face west and east in `open_end`). Collision, Smagorinsky, the viscous layer, Bouzidi and the force as in two dimensions, whose functions it reuses. A `Jet` is a nozzle's exit that blows: a disc of wall closed by Ladd's moving-wall bounce-back (arXiv:comp-gas/9306004, Eq. 3.3), the gas it shuts in made solid, its face and lip left out of the force. |
| `gas_shapes.rs` | `Shape3d`, the solids the gas flows past, each its signed `distance` (negative inside), with `contains`, `crossing` (Bouzidi's `q` along a link: a sphere's and a cylinder's exactly, any other shape's by bisection, `CROSSING_SAMPLES` and `CROSSING_HALVINGS`) and `bounds`. A sphere, an upright cylinder, a block with rounded edges (Quilez's `sdRoundBox`), a NACA four-digit wing (`naca_thickness`, `naca_mean_line`: Report 460, pp. 4–5), and `Mesh`, a model's distance field (`gas_mesh.rs`). Also Ahmed's body's proportions (SAE 840300, from ERCOFTAC AC1-05: the `AHMED_*` constants). |
| `gas_mesh.rs` | A model file's shape, as the experiment's own are (made in Blender, `tools/blender/`). `read_model` (cached while the file is unchanged), `parse_stl` (binary or ASCII), `parse_obj` (fans, `usemtl`) and `parse_mtl` give a `Model`: corners, triangles and `ModelMaterial`s, which the renderer draws. `MeshField` is its signed distance on a grid (Ericson's nearest point on a triangle within `BAND_SPACINGS`; the sign by rays along each axis, two of three to call a node inside), interpolated trilinearly. A closed model (`is_closed`) is solid inside any of its shells, so its parts may overlap; its parts thinner than `2 × THINNEST_HALF_NODES` are grown to it so the lattice sees them. `Model::frontal_area`. |
| `gas_twin.rs` | `GasTwin`: the D3Q19 gas in `f32`, kernel for kernel as `compute/lattice_boltzmann.wgsl` runs it, built from a `GasLayout` and held to `GasFlow3d`. Its populations are stored shifted by their weights (`f − w`, Lehmann et al., arXiv:2112.08926 §2.2), in structure-of-arrays order; the force summed in `FORCE_CHUNK`s as the GPU's workgroups do. `GasParams` (the GPU's uniform, `SIDE_*` kinds), `GasLink` (a Bouzidi link as the shader reads it, `NO_NODE`), and the step's parts: `shifted_moments`, `shifted_equilibrium`, `update_node`, `open_end`, `collide`. A link carries what a jet blows (`blow`) and whether its force counts (`felt`). |
| `air.rs` | Air from its temperature and pressure by the U.S. Standard Atmosphere 1976 (NASA TM-X-74335): `density_kg_m3` (Eq. 42), `viscosity_pa_s` (Sutherland, Eq. 51), `kinematic_viscosity_m2_s` (Eq. 52), `sound_speed_m_s` (Eq. 50), from `physics_utils`' constants. |
| `sphere.rs` | `Sphere`: fields on a globe as spherical harmonics up to a triangular truncation, and back, on Gauss's latitudes; their slopes east and north (`Part`), a mean, and a value at any place, over the poles too. |
| `atmosphere.rs` | `Atmosphere`: a turning planet's air in two layers, by the quasi-geostrophic equations (C. Herbert, arXiv:1310.2280, Eqs. 2–3) with Marshall & Molteni's heating, drag and wear (as Lucarini & Gritsun give them, arXiv:1902.08464). Jets and storms form in it by themselves. `wind`, `rising_pa_s`. No mountains, seas or moisture, and not to be believed near the equator. |
| `clouds.rs` | `Clouds`: how cloudy each place is, carried by the lower wind and drawn to more where air rises (`gathered`, a chosen rule), and where in a `Picture` of real clouds each place's air came from, so that their grain flows; `cover`, which the shader mirrors. |
| `constants.rs` | `DRY_DEPTH_M`, `TWIN_DRY_DEPTH_M`, `TWIN_FIGURE_DEPTH_M`, `SHALLOW_WATER_COURANT`, `JET_SLOTS` and `JET_LANDED_SCALE`; the planet's air (`AIR_*`) and its clouds (`CLOUD_*`), each with its source or that it is chosen. |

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
- **The gas is in lattice units and slow.** The node spacing, the step and the density at rest are
  `1`; the speed of sound is `1/√3`. Its error has a part that goes as the square of the flow's
  speed (the gas is slightly compressible: about `+2%` on the DFG drag at a mean flow of `0.05`, a
  quarter of that at `0.025`), so a scene keeps the flow at a few hundredths per step and pays in
  steps.
- **Every gas node is written by itself only.** A step reads the last step's populations and writes
  the next, so it splits into bands of rows on the CPU and is one kernel on the GPU.
- **The gas's twin is its shader too.** A change to the gas goes into `lattice_boltzmann_3d.rs`,
  then `gas_twin.rs`, then `compute/lattice_boltzmann.wgsl`. The twin keeps the `f64` solver's
  force to `1e-3` of it round a cylinder and on a tilted wing; the GPU keeps the twin's to round-off.
- **A shape is its distance.** A shape with a formula is a `Shape3d` arm with a signed distance (exact
  at least in sign) and `bounds`; the links follow from it. Any other is a Blender model.
- **The force leaves out the gas's pressure at rest.** It cancels round a shape the gas surrounds,
  but no gas reaches under one standing on the floor, which it would press down by the whole
  atmosphere (it did: a lift coefficient of `-38` for the saloon).
- **A wake needs the viscous layer before the outlet.** Zou & He's outlet holds the pressure even
  across a passing eddy; at small viscosity (`τ = 0.515`) the DFG wake blew the gas up there
  without it.
- **The planet's air is driven by a slope of temperature and nothing else.** No wind, storm or place for
  one is put in. Left alone (`AirSetup::free`) it keeps its energy.
- **The twin is the shader.** A change to the scheme goes into `shallow_water.rs`, then `twin.rs`,
  then `compute/shallow_water.wgsl`, in that order, each held to the one before by its tests.

## Tests

`tst/fluid/`, one `*_tests.rs` per file, each `#[path]`-included into its subject.

## Adding a file here

A new solver or law comes with its source read at first hand and cited in its docs, and with a
test against a published solution. Exact solutions go in `analytic.rs`, each checked against what
its source says of it before a solver is held to it.
