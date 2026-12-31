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

/// How many parcels a row of a waterfall's falling sheet has, launched from its brink in turn.
///
/// **Why this value.** They are launched over `1.5` times the fall, one every `6.5 ms` for the
/// creek's `1.5 m`: about its solver's step, so the sheet is launched as finely as it is stepped.
/// `46,080` parcels on the creek's `360` rows, `1.5 MB`.
///
/// **Used by.** [`crate::fluid::jet::JetParams::of`].
///
/// **If you change it.** Fewer, larger parcels land harder in their cells and draw a coarser sheet;
/// with many more, the launches are limited by the step and the rest wait unused.
pub const JET_SLOTS: u32 = 128;

/// The fixed-point scale of what lands in a cell: `1` metre (or `m²/s`) is this many units of an
/// `i32`.
///
/// **Why this value.** `2²⁴`: a landing is rounded to `3e-8 m`, about `f32`'s own round-off on a
/// metre of water, and up to `128 m` can land in one cell in one step.
///
/// **Used by.** The shader's `LANDED_SCALE`, which must equal it: WGSL's atomics are integers only.
///
/// **If you change it.** Higher risks overflow, lower loses water.
pub const JET_LANDED_SCALE: f32 = 16_777_216.0;

/// `R` in the two layers of air: across how far they feel each other, and so about how large a
/// storm grows.
///
/// **Why this value.** `700 km`, between the upper two of Marshall & Molteni's three levels (200 and
/// 500 hPa), as Lucarini & Gritsun's Table 1 gives it (arXiv:1902.08464). Between the lower two it is
/// `450 km`; two layers have one such distance, and taking the upper is a choice.
///
/// **Used by.** [`crate::fluid::atmosphere`].
///
/// **If you change it.** Smaller makes smaller and more storms, and needs a steeper temperature to
/// start them; much smaller than the grid's `480 km` and they are not resolved.
pub const AIR_DEFORMATION_RADIUS_M: f64 = 7.0e5;

/// How long sunlight takes to bring the air's temperature back.
///
/// **Why this value.** `25 days`: Marshall & Molteni's, from Lucarini & Gritsun's Table 1
/// (arXiv:1902.08464).
///
/// **Used by.** [`crate::fluid::atmosphere`].
///
/// **If you change it.** Shorter drives stronger jets and more storms.
pub const AIR_HEATING_S: f64 = 25.0 * 86_400.0;

/// How long the ground takes to stop the lower layer.
///
/// **Why this value.** `3 days`: Marshall & Molteni's, from Lucarini & Gritsun's Table 1
/// (arXiv:1902.08464). Theirs is up to `2.5` times as strong over land and mountains, which are left
/// out here.
///
/// **Used by.** [`crate::fluid::atmosphere`].
///
/// **If you change it.** Longer lets the winds at the ground grow and the storms last.
pub const AIR_DRAG_S: f64 = 3.0 * 86_400.0;

/// How long the smallest eddies kept last before they have worn away.
///
/// **Why this value.** Marshall & Molteni's is `2 days` at the 21st harmonic with the eighth power of
/// its size (Lucarini & Gritsun's Table 1, arXiv:1902.08464). Here the smallest is the 42nd, and an
/// eddy half as large turns over faster: `0.25 days` is chosen, at which no energy is seen
/// to pile up in the smallest.
///
/// **Used by.** [`crate::fluid::atmosphere`].
///
/// **If you change it.** Longer and the field turns to speckle; shorter and storms are smeared.
pub const AIR_FILTER_S: f64 = 0.25 * 86_400.0;

/// The power of the Laplacian that wears away the smallest eddies.
///
/// **Why this value.** `4`, which is the eighth power of an eddy's size, as in Marshall & Molteni's
/// (Lucarini & Gritsun, arXiv:1902.08464, Eq. 3).
///
/// **Used by.** [`crate::fluid::atmosphere`].
///
/// **If you change it.** Lower and larger eddies wear away too.
pub const AIR_FILTER_POWER: i32 = 4;

/// How much faster the upper wind would be than the lower at `32°`, were sunlight alone at work: how
/// much warmer the tropics are drawn to be than the poles.
///
/// **Why this value.** Chosen, as nothing measured says it for two layers: with it a jet of some
/// `30 m/s` forms in the middle latitudes, with westerlies under it and easterlies towards the
/// equator (`tst/fluid/atmosphere_tests.rs`). At `60` winds pass `150 m/s`.
///
/// **Used by.** [`crate::fluid::atmosphere`].
///
/// **If you change it.** Much lower and no storm forms; above, stronger jets and more storms.
pub const AIR_HEATING_SHEAR_M_S: f64 = 30.0;

/// How much of sunlight's slope of temperature the air begins with.
///
/// **Why this value.** Chosen: at `0.6` storms come within ten days, where from rest they take forty,
/// and with all of it the first ones are far stronger than those that follow.
///
/// **Used by.** [`crate::fluid::atmosphere::Atmosphere::new`].
///
/// **If you change it.** Only the first month differs.
pub const AIR_START_SHARE: f64 = 0.6;

/// How strong the first stir of the air is, by eddy.
///
/// **Why this value.** Chosen: `1 m/s`, small beside the winds that grow from it.
///
/// **Used by.** [`crate::fluid::atmosphere::Atmosphere::new`].
///
/// **If you change it.** Smaller and the first storms come later.
pub const AIR_STIR_M_S: f64 = 1.0;

/// How much pressure a layer of the air spans: half of an atmosphere.
///
/// **Why this value.** Two layers of equal mass of a surface pressure near `1,000 hPa`.
///
/// **Used by.** [`crate::fluid::atmosphere::Atmosphere::rising_pa_s`].
///
/// **If you change it.** The rising air is faster in proportion, and more of it is cloud.
pub const AIR_LAYER_PA: f64 = 5.0e4;

/// Below this latitude the planet's turn is taken as weaker than it needs to be for the equations,
/// and the rising air is held to what it would be here.
///
/// **Why this value.** Chosen: `20°`, about where the tropics' own weather begins.
///
/// **Used by.** [`crate::fluid::atmosphere::Atmosphere::rising_pa_s`].
///
/// **If you change it.** Nearer the equator and the tropics fill with rising air that is not there.
pub const AIR_EQUATOR_LATITUDE_DEG: f64 = 20.0;

/// How many longitudes the clouds are followed on, and twice as many as latitudes.
///
/// **Why this value.** `512`: `78 km` at the equator, six to each of the winds' own. The finer grain of
/// the clouds is the picture's, carried.
///
/// **Used by.** [`crate::fluid::clouds`].
///
/// **If you change it.** The work goes with its square.
pub const CLOUD_LONGITUDES: usize = 512;

/// How long clouds take to gather in rising air, and to clear in sinking air.
///
/// **Why this value.** Chosen: `0.75 days`, within a storm's life of a few days, so that its clouds are
/// carried round it before they clear.
///
/// **Used by.** [`crate::fluid::clouds`].
///
/// **If you change it.** Longer and they are drawn out into thin streaks; shorter and they only mark
/// where air rises now.
pub const CLOUD_GATHER_S: f64 = 0.75 * 86_400.0;

/// How fast air must rise for half of what clear sky there is to fill, or sink for half the cloud to go.
///
/// **Why this value.** Chosen: `0.2 Pa/s`, a storm's rising air rather than its strongest.
///
/// **Used by.** [`crate::fluid::clouds`].
///
/// **If you change it.** Smaller and the sky is all cloud or none.
pub const CLOUD_RISING_PA_S: f64 = 0.2;

/// How long one laying of the clouds' picture is carried before the next has taken its place.
///
/// **Why this value.** Chosen: `1 day`. The winds draw a picture out into threads in some three, and each laying is
/// carried for twice this.
///
/// **Used by.** [`crate::fluid::clouds`].
///
/// **If you change it.** Longer and it is all threads; shorter and clouds seem to fade, not to move.
pub const CLOUD_LAYING_S: f64 = 1.0 * 86_400.0;

/// Over how much longitude and latitude the picture of the clouds is smoothed to say how cloudy each
/// place usually is.
///
/// **Why this value.** Chosen: `20°` along and `5°` across, which keeps the belts (the equator's cloud,
/// the clear subtropics, the stormy sixties) and the deserts, and loses that week's storms.
///
/// **Used by.** [`crate::fluid::clouds`].
///
/// **If you change it.** Narrower and the picture's own storms never leave.
pub const CLOUD_USUAL_DEG: [f64; 2] = [20.0, 5.0];
