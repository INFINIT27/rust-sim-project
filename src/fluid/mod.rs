//! Fluids: water and gas on a grid.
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
//! | [`lattice_boltzmann`] | Gas past a shape: [`GasFlow2d`](lattice_boltzmann::GasFlow2d), a D2Q9 lattice Boltzmann solver (regularized BGK, Smagorinsky, Zou & He's open ends, Bouzidi's bounce-back on a curved shape, the momentum-exchange force), in lattice units, held to the DFG cylinder benchmark. |
//! | [`lattice_boltzmann_3d`] | The same in three dimensions: [`GasFlow3d`](lattice_boltzmann_3d::GasFlow3d), D3Q19, Hecht & Harting's open ends, round a sphere or a cylinder; checked against the two-dimensional solver and the DFG three-dimensional cylinder. |
//! | [`gas_shapes`] | The shapes the gas flows past, [`Shape3d`](gas_shapes::Shape3d), each its signed distance: a sphere, a cylinder, a rounded block (Quilez), a NACA four-digit wing (Report 460) and Ahmed's car-like body (ERCOFTAC AC1-05); links found exactly or by bisection. |
//! | [`gas_bodies`] | Composite bodies built from simple solids: a generic rocket, an airliner with the NASA CRM wing (AIAA 2008-6919), a generic saloon of DrivAer proportions, a generic open-wheel racing car, the NREL 5-MW wind turbine (NREL/TP-500-38060). |
//! | [`gas_mesh`] | A shape from an STL or OBJ model file: its triangles read and turned into a grid of signed distances. |
//! | [`gas_twin`] | The three-dimensional gas in `f32`, kernel for kernel as the GPU runs it (`compute/lattice_boltzmann.wgsl`): [`GasTwin`](gas_twin::GasTwin), its populations shifted by their weights (Lehmann et al. 2022). |
//! | [`air`] | Air's density, viscosity and speed of sound from its temperature and pressure, by the U.S. Standard Atmosphere 1976's equations. |
//! | [`constants`] | The dry depth and the Courant number. |
//!
//! # Units and precision
//!
//! SI, in `f64` ([`twin`] in `f32`); the gas in lattice units (node spacing, step and density at
//! rest `1`), which a scene scales. Not the scene's world unit (`10⁹ m`,
//! [`crate::constants::METRES_PER_UNIT`]): a stream is metres across, so it is its own world, not a
//! [`Scene`](crate::core::scene::Scene).
//!
//! # Import restrictions
//!
//! **No Bevy at all**, like [`crate::time`]: the solver is plain arithmetic on arrays. It may read
//! `crate::physics_utils` for constants. [`crate::projects::fluids`] builds a stream from it,
//! `render::stream` steps and draws it, and `compute::shallow_water` runs its twin on the GPU.

pub mod air;
pub mod analytic;
pub mod constants;
pub mod gas_bodies;
pub mod gas_mesh;
pub mod gas_shapes;
pub mod gas_twin;
pub mod jet;
pub mod lattice_boltzmann;
pub mod lattice_boltzmann_3d;
pub mod shallow_water;
pub mod twin;
