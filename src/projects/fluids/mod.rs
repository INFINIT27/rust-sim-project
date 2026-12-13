//! Fluids: liquids (and, later, gases) at the scale you could stand in, in metres.
//!
//! The second project. Its worlds are grids of [`crate::fluid`], not [`Scene`]s: the scene's unit
//! is `10⁹ m`, and a stream is metres across. `main.rs` runs a fluid experiment with its own app
//! setup, and `render::stream` and `ui::stream_hud` show it.
//!
//! | Module | What it holds |
//! | --- | --- |
//! | [`catalog`] | [`FluidExperimentId`](catalog::FluidExperimentId): the fluid experiments, numbered after the interstellar ones. |
//! | [`stream`] | `experiment_11`: a sloping channel with rocks and a sill, built from `config/stream.toml`. |
//! | [`constants`] | The stream's shipped shape and flow, and the depths they give. |
//!
//! # Import restrictions
//!
//! As for every project: **`bevy::math` only**, and here not even that. It reads `fluid` and
//! `physics_utils`, and no other project.
//!
//! [`Scene`]: crate::core::scene::Scene

pub mod catalog;
pub mod constants;
pub mod creek;
pub mod setup;
pub mod stream;
