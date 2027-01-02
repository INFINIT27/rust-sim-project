//! Orbits in any number of dimensions of space.
//!
//! In `n` dimensions what comes from a point spreads over a sphere that grows as `r^(n-1)`, so a pull falls as `1 / r^(n-1)` (Gauss's law). The outward push of an orbit falls as `1 / r³` in any number, since an orbit
//! lies in a plane. A circle holds only if the pull falls more slowly than that: in fewer than four dimensions.
//!
//! **Sources.** P. Ehrenfest, *Proc. Amsterdam Acad.* **20**, 200 (1917), as told by M. Tegmark, *Class. Quantum Grav.* **14**, L69 (1997), arXiv:gr-qc/9702052, section II, which is what was read.
//! That it holds for a push of any size, not only a small one, is proved in `proofs/Dimensions/Orbits.lean`.

use super::positive;

/// How hard a body is drawn in at `r`, for each kilogram of it, in `space` dimensions, where `strength` is the pull at `r = 1`.
///
/// ```
/// use physics_sandbox::physics_utils::dimensions::orbits::pull;
///
/// assert_eq!(pull(8.0, 2.0, 3), Some(2.0));
/// assert_eq!(pull(8.0, 2.0, 4), Some(1.0));
/// ```
pub fn pull(strength: f64, r: f64, space: u32) -> Option<f64> {
    if !positive(strength) || !positive(r) || space == 0 {
        return None;
    }
    let pull = strength / r.powi(space as i32 - 1);
    pull.is_finite().then_some(pull)
}

/// The outward push less the pull at `r`, for a body with the spin of the circle at `circle`. Over nought, it is driven out; under, it is drawn in.
pub fn net_outward(strength: f64, circle: f64, r: f64, space: u32) -> Option<f64> {
    let spin_squared = pull(strength, circle, space)? * circle.powi(3);
    let net = spin_squared / r.powi(3) - pull(strength, r, space)?;
    net.is_finite().then_some(net)
}

/// How often a circle nudged a little goes in and out, over how often it goes round, squared: `4 - n`. Under nought it does not come back.
///
/// By the slope of [`net_outward`] at the circle, which a test takes. In three dimensions it is one, so an orbit closes on itself.
///
/// ```
/// use physics_sandbox::physics_utils::dimensions::orbits::wobble_squared;
///
/// assert_eq!(wobble_squared(3), 1.0);
/// assert!(wobble_squared(5) < 0.0);
/// ```
pub fn wobble_squared(space: u32) -> f64 {
    4.0 - f64::from(space)
}

/// A circle's energy for each kilogram, over `strength / r^(n-2)`: `1/2 - 1/(n-2)`. Under nought, it is bound.
///
/// `None` in two dimensions or fewer, where the pull never lets go and there is no energy to leave with.
pub fn circle_energy(space: u32) -> Option<f64> {
    (space > 2).then(|| 0.5 - 1.0 / (f64::from(space) - 2.0))
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/dimensions/orbits_tests.rs"]
mod tests;
