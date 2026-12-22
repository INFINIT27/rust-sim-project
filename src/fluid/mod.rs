//! Fluids: water (and, later, gas) on a grid.
//!
//! The first fluid of the project is water in a stream, solved as the shallow-water equations: the
//! flow averaged over its depth, a depth and a velocity per cell of a grid over a bed. It is the
//! natural first step, as the same finite-volume machinery (Riemann problems, upwind fluxes, a
//! Courant-limited step) carries over to a gas, the compressible Euler equations.
//!
//! | Module | Job |
//! | --- | --- |
//! | [`shallow_water`] | The solver: [`ShallowWater`](shallow_water::ShallowWater), its [`Boundary`](shallow_water::Boundary)s and [`Physics`](shallow_water::Physics). FullSWOF's first-order scheme: HLL fluxes, the hydrostatic reconstruction, semi-implicit Manning friction. |
//! | [`analytic`] | Exact solutions from SWASHES (Delestre et al. 2013) to hold it to: Ritter's and Stoker's dam breaks, steady flow over a bump. |
//! | [`twin`] | The same scheme in `f32`, kernel for kernel as the GPU runs it (`compute/shallow_water.wgsl`): [`ShallowWaterTwin`](twin::ShallowWaterTwin). |
//! | [`jet`] | A waterfall's falling sheet: the [`Brink`](jet::Brink) the water leaves the grid at and the [`Parcel`](jet::Parcel)s it falls as, which the GPU flies. |
//! | [`constants`] | The dry depth and the Courant number. |
//!
//! # Units and precision
//!
//! SI, in `f64` ([`twin`] in `f32`). Not the scene's world unit (`10⁹ m`,
//! [`crate::constants::METRES_PER_UNIT`]): a stream is metres across, so it is its own world, not a
//! [`Scene`](crate::core::scene::Scene).
//!
//! # Import restrictions
//!
//! **No Bevy at all**, like [`crate::time`]: the solver is plain arithmetic on arrays. It may read
//! `crate::physics_utils` for constants. [`crate::projects::fluids`] builds a stream from it,
//! `render::stream` steps and draws it, and `compute::shallow_water` runs its twin on the GPU.

pub mod analytic;
pub mod constants;
pub mod jet;
pub mod shallow_water;
pub mod twin;
