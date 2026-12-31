//! Fluids: liquids and gases at the scale you could stand in, in metres.
//!
//! The second project. Its worlds are grids of [`crate::fluid`], not [`Scene`]s: the scene's unit
//! is `10⁹ m`, and a stream is metres across. `main.rs` runs a fluid experiment with its own app
//! setup; `render::stream` and `ui::stream_hud` show the water, `render::gas` and `ui::gas_hud`
//! the gas, `render::reactor` and `ui::reactor_hud` the fusion reactor.
//!
//! | Module | What it holds |
//! | --- | --- |
//! | [`catalog`] | [`FluidExperimentId`](catalog::FluidExperimentId): the fluid experiments, numbered after the interstellar ones. |
//! | [`stream`] | `experiment_11`: a gravel stream with boulders and a ledge, built from `config/stream.toml`. |
//! | [`ground`] | The grounds the stream and the creek run over, modelled in Blender. |
//! | [`channel`] | Water already running down one of those grounds, as a grid. |
//! | [`creek`] | `experiment_12`: a shallow creek with a waterfall, built from `config/creek.toml`. |
//! | [`gas`] | `experiment_13`: wind past a shape, built from `config/gas.toml`: the air, the lattice's units, the shape, and the shedding frequency against Roshko's. |
//! | [`reactor`] | `experiment_14`: a fusion reactor, a tokamak's burning plasma, built from `config/reactor.toml`. |
//! | [`protection`] | What guards it: fuel and heating held back near a limit, an early end, and a gentle one if a limit is passed. |
//! | [`pulse`] | Its pulse: the current brought up, the burn, the current brought down, and the flux that takes. |
//! | [`reactor_flow`] | The way into its plasma and out: pellets, gas, the divertor and the pumps. |
//! | [`reactor_parts`] | Its machine's parts: where each is in a cut through it, how hot, and how hard pressed. |
//! | [`constants`] | The shipped stream, creek, gas and reactor, and the flows they give. |
//!
//! # Import restrictions
//!
//! As for every project: **`bevy::math` only**, and here not even that. It reads `fluid` and
//! `physics_utils`, and no other project.
//!
//! [`Scene`]: crate::core::scene::Scene

pub mod catalog;
pub mod channel;
pub mod constants;
pub mod creek;
pub mod gas;
pub mod ground;
pub mod hybrid;
pub mod protection;
pub mod pulse;
pub mod reactor;
pub mod reactor_compare;
pub mod reactor_design;
pub mod reactor_flow;
pub mod reactor_frame;
pub mod reactor_magnets;
pub mod reactor_parts;
pub mod reactor_record;
pub mod reactor_run;
pub mod reactor_strain;
pub mod reactor_water;
pub mod setup;
pub mod stellarator;
pub mod stellarator_parts;
pub mod stellarator_run;
pub mod stellarator_shape;
pub mod stream;
pub mod uneven;
