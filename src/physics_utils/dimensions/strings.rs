//! Where string theory's `26` and `10` come from, and why it cannot tell a small circle from a large one.
//!
//! **These follow if things are made of strings. Nothing measured says that they are.**
//!
//! **Source.** D. Tong, *Lectures on String Theory* (2009), arXiv:0908.0333: sections 2.2.2 and 2.3 (the first way), 5.3 (the second), 8.2 and 8.3 (circles). Proofs: `proofs/Dimensions/Strings.lean`.

use super::constants::{STRING_GHOSTS, SUPERSTRING_GHOSTS};
use super::positive;

/// What is left of `1 + 2 + 3 + …` when each term is faded by `exp(-fade n)` and the part that has no end, `1/fade²`, is taken off. It goes to `-1/12` as `fade` goes to nought.
///
/// ```
/// use physics_sandbox::physics_utils::dimensions::strings::whole_numbers_left;
///
/// assert!((whole_numbers_left(0.01).unwrap() + 1.0 / 12.0).abs() < 1.0e-6);
/// ```
pub fn whole_numbers_left(fade: f64) -> Option<f64> {
    // The sum is `e^-a / (1 - e^-a)²`, which is `1 / (4 sinh²(a/2))`.
    positive(fade).then(|| 0.25 / (0.5 * fade).sinh().powi(2) - 1.0 / (fade * fade))
}

/// The mass squared of a closed string with `level` waves each way round, over `4/α'`, in `spacetime` dimensions (eq. 2.26). For the first to have none, `spacetime` must be `26`.
pub fn string_mass_squared(level: u32, spacetime: f64) -> f64 {
    f64::from(level) - (spacetime - 2.0) / 24.0
}

/// What is left over of the symmetry that must cancel, with `spacetime` dimensions that each bring `each`, and ghosts that bring `ghosts` (section 5.3).
pub fn left_over(spacetime: f64, each: f64, ghosts: f64) -> f64 {
    spacetime * each + ghosts
}

/// The dimensions with which nothing is left over: `26` for a plain string, and `10` for a superstring, where each brings half as much again.
///
/// A theory needs this much to cancel, not this many places to go: something with no size may bring a part of it.
pub fn critical_dimensions(superstring: bool) -> f64 {
    if superstring {
        -(STRING_GHOSTS + SUPERSTRING_GHOSTS) / 1.5
    } else {
        -STRING_GHOSTS
    }
}

/// The mass squared of a string on a circle of `radius`, with `turns` of movement round it and wound round it `wound` times; `size` is `α'`, and `shaken` the rest of eq. 8.6.
///
/// It is the same with `turns` and `wound` changed about and the circle's radius `α'/R`.
pub fn circle_mass_squared(
    turns: i32,
    wound: i32,
    radius: f64,
    size: f64,
    shaken: f64,
) -> Option<f64> {
    (positive(radius) && positive(size) && shaken.is_finite()).then(|| {
        (f64::from(turns) / radius).powi(2) + (f64::from(wound) * radius / size).powi(2) + shaken
    })
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/dimensions/strings_tests.rs"]
mod tests;
