//! How many dimensions there could be, and what each number of them would do: formulas in `f64`, with no Bevy.
//!
//! - [`orbits`]: a pull that spreads over a sphere in `n` dimensions of space, and whether a circle under it holds.
//! - [`holes`]: circles round a black hole in `d` dimensions of space and time.
//! - [`hidden`]: dimensions rolled up small: the ladder of particles, and gravity close by.
//! - [`strings`]: where string theory's `26` and `10` come from. **They follow only if things are made of strings, which nothing measured says.**
//! - [`walks`]: telling how many dimensions a place has by wandering in it.
//! - [`times`]: waves with a second dimension of time.
//! - [`constants`]: Planck's constant and what the strings' ghosts bring.
//!
//! What follows from these formulas for any numbers at all is proved in Lean, in `proofs/Dimensions/`, and tests hold the two to the same values.
//! Every function gives `None` where its question has no answer.

pub mod constants;
pub mod hidden;
pub mod holes;
pub mod orbits;
pub mod strings;
pub mod times;
pub mod walks;

/// Whether a value is finite and over nought.
fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}
