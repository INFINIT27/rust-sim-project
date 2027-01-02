//! How many dimensions a place has, told by wandering in it: the spectral dimension.
//!
//! A wanderer is back where it set out, after a time `s`, with a chance that goes as `s^(-d/2)`. So `d` is read off how fast that chance falls: S. Carlip, *Class. Quantum Grav.* **34**, 193001 (2017), arXiv:1705.05417,
//! eqs. 2.6 and 2.7. It hangs on how long the walk is: a dimension too small for it is not noticed. Proofs: `proofs/Dimensions/Walks.lean`.

use super::positive;
use std::f64::consts::PI;

/// The chance to be back after `time` on a ring of `cells`, stepping either way once in a unit of time on average each: the ring's own waves, each dying at its own rate.
pub fn ring_return(cells: u32, time: f64) -> Option<f64> {
    if cells == 0 || !time.is_finite() || time < 0.0 {
        return None;
    }
    let waves = (0..cells)
        .map(|k| (-2.0 * time * (1.0 - (2.0 * PI * f64::from(k) / f64::from(cells)).cos())).exp());
    Some(waves.sum::<f64>() / f64::from(cells))
}

/// The dimensions there seem to be, from the chance to be back sooner and later, `times_longer` as long after.
///
/// ```
/// use physics_sandbox::physics_utils::dimensions::walks::spectral_dimension;
///
/// // Four times as long, and an eighth of the chance: three.
/// assert!((spectral_dimension(0.8, 0.1, 4.0).unwrap() - 3.0).abs() < 1.0e-12);
/// ```
pub fn spectral_dimension(sooner: f64, later: f64, times_longer: f64) -> Option<f64> {
    (positive(sooner) && positive(later) && times_longer.is_finite() && times_longer > 1.0)
        .then(|| -2.0 * (later / sooner).ln() / times_longer.ln())
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/dimensions/walks_tests.rs"]
mod tests;
