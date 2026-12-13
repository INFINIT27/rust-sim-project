//! The fluid layer's tunables. Each says why it holds its value, who reads it, and what changes if
//! it moves (`.claude/steering/constants.md`).

/// The depth below which a cell is taken as dry: its velocity is `0`, and friction leaves it alone.
///
/// **Why this value.** The velocity is the discharge over the depth, and as the depth goes to `0`
/// that quotient is round-off. A tenth of a nanometre is far below any water the scenes hold (the
/// thinnest, SWASHES's dam breaks, are millimetres), and far above `f64`'s round-off at metre
/// scale (`~1e-16 m`), so no wet cell is ever cut off and no dry one moves.
///
/// **Used by.** [`crate::fluid::shallow_water`]: the velocity of a cell, and the friction update.
///
/// **If you change it.** Larger cuts off thin films, which then stop flowing; smaller lets
/// round-off in nearly dry cells become large velocities and small time steps.
pub const DRY_DEPTH_M: f64 = 1.0e-10;

/// The Courant number of the first-order scheme in two dimensions: the time step is this times the
/// cell size over the fastest wave.
///
/// **Why this value.** `0.5`, the bound FullSWOF gives for its first-order scheme in two
/// dimensions (Delestre et al., "FullSWOF: A free software package for the simulation of shallow
/// water flows", arXiv:1401.4125 v3, §4.2, after eq. 12: `C = 1` first order in 1D, `0.5` in 2D,
/// `0.5` and `0.25` at second order). The hydrostatic reconstruction keeps the depth positive under
/// it.
///
/// **Used by.** [`crate::fluid::shallow_water::ShallowWater::stable_step`].
///
/// **If you change it.** Above `0.5` a 2D flow may oscillate and go negative; below, the same run
/// takes more steps.
pub const SHALLOW_WATER_COURANT: f64 = 0.5;

/// The dry depth of the `f32` twin and the GPU solver: below it a cell's velocity is `0`.
///
/// **Why this value.** `DRY_DEPTH_M`'s `1e-10 m` sits far above `f64`'s round-off. In `f32` the
/// round-off on a depth of a metre is about `1e-7 m`, so a cell that should be dry can hold that
/// much water, and a discharge of round-off over it would be a large, meaningless velocity. A
/// micrometre is ten times that, and still thousands of times thinner than any water the scenes
/// hold.
///
/// **Used by.** [`crate::fluid::twin`], and `compute/shallow_water.wgsl`, which must match.
///
/// **If you change it.** Change the shader with it. Smaller lets `f32` noise move near-dry cells
/// and shrink the time step; larger stops thin films flowing.
pub const TWIN_DRY_DEPTH_M: f32 = 1.0e-6;

/// The shallowest water the panel's fastest speed and highest Froude number count, in metres.
///
/// **Why this value.** A centimetre, the depth the water surface counts as wet. Thinner water is a
/// film at a wet edge, on a bar or a stone's flank, where any speed over `√(gh)` is large and means
/// nothing: in the creek, such films read a Froude number above `25` where the flow itself is under
/// `3`.
///
/// **Used by.** [`crate::fluid::twin::cell_stats`], and `compute/shallow_water.wgsl`'s, which must
/// match.
///
/// **If you change it.** Change the shader with it. Lower, and the edges' films show in the panel;
/// higher, and real shallow water over a riffle goes uncounted.
pub const TWIN_FIGURE_DEPTH_M: f32 = 0.01;
