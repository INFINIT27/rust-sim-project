//! The real sky: NASA's Milky Way map and the Hipparcos and Tycho-2 stars, downloaded and made
//! ready for the renderer by `fetch-sky` (`src/bin/fetch_sky.rs`), and read back at start-up.
//!
//! Nothing here draws: this is the data and the astronomy. The renderer's side, the stars and the
//! map seen through a lens, is [`crate::render::sky`].
//!
//! - [`frame`]: equatorial and galactic directions, proper motion.
//! - [`catalogue`]: reading HEASARC's Hipparcos and Tycho-2 tables, NASA's merge, colours, the far
//!   side's shuffle.
//! - [`cube`]: cube-map faces and cells, the `RGB9_E5` texel, mip levels.
//! - [`files`]: the files in `assets/sky/`.
//! - [`fetch`]: downloading, calibrating, writing.
//! - [`constants`]: the published values and the dials.
//!
//! The files are git-ignored: run `cargo run --release --bin fetch-sky` once. Without them the
//! renderer draws its generated stars, as before.

pub mod catalogue;
pub mod constants;
pub mod cube;
pub mod fetch;
pub mod files;
pub mod frame;

/// The name of the Milky Way cube map of detail level `detail` (`4k`, `8k`, `16k`).
pub fn milkyway_file(detail: &str) -> String {
    format!("milkyway_{detail}.cube")
}
