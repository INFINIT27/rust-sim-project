//! Render layer: the boundary where the pure model meets Bevy's ECS.
//!
//! - [`bridge`] holds the pure `Body -> Transform` mapping plus the per-frame
//!   system that mirrors [`crate::core::scene::Scene`] onto ECS `Transform`s.
//! - [`plugin`] mounts the model into a Bevy `App`: it adopts `Scene` as a
//!   `Resource`, seeds the world at `Startup`, and registers the per-frame
//!   `step -> sync` pair.
//!
//! Unlike [`crate::core`], modules here may import Bevy freely — that is the
//! whole point of the split.

pub mod accretion_disc;
pub mod binary_disc;
pub mod binary_ray;
pub mod binary_view;
pub mod black_hole_view;
pub mod bridge;
pub mod constants;
pub mod eclipse;
pub mod exposure;
pub mod gas;
pub mod gpu_particles;
pub mod grid;
pub mod higher_hole_ray;
pub mod higher_hole_sky;
pub mod higher_hole_view;
pub mod hybrid;
pub mod kerr_ray;
pub mod light_streams;
pub mod mission;
pub mod origin;
pub mod placement;
pub mod plugin;
pub mod reactor;
pub mod reactor_magnets;
pub mod reactor_strain;
pub mod reactor_water;
pub mod showing;
pub mod sky;
pub mod stellarator;
pub mod stream;
pub mod stream_gpu;
pub mod surfaces;
pub mod trail;
pub mod water_jet;
pub mod water_surface;
pub mod weather;
pub mod wormhole_camera;
pub mod wormhole_ray;
pub mod wormhole_view;

/// What the tests that look at the GPU's drawing share.
#[cfg(all(test, feature = "gpu-tests"))]
#[path = "../../tst/render/windowless.rs"]
mod windowless;
