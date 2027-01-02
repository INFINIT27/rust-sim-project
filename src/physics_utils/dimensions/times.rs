//! Waves, were there a second dimension of time.
//!
//! A plain wave put into the wave equation goes round with `w² = k² - q²`, `k` its waves to the metre in space and `q` those along the second time. With no second time it is never under nought. With one it can be as far
//! under as one likes, and there the wave grows, as `exp(√(-w²) t)`: the least fault in what is known grows without limit, however soon.
//!
//! The setting is M. Tegmark's, *Class. Quantum Grav.* **14**, L69 (1997), arXiv:gr-qc/9702052, section III. It is not the last word: starts kept to a further rule do have one future (W. Craig and S. Weinstein,
//! *Proc. R. Soc. A* (2009), arXiv:0812.0210). Proofs: `proofs/Dimensions/Times.lean`.

/// `k² - q²`.
pub fn turning_squared(in_space: f64, in_second_time: f64) -> f64 {
    in_space * in_space - in_second_time * in_second_time
}

/// How fast such a wave grows, for each unit of time: nought if it only goes round.
///
/// ```
/// use physics_sandbox::physics_utils::dimensions::times::growth_rate;
///
/// assert_eq!(growth_rate(5.0, 0.0), 0.0);
/// assert_eq!(growth_rate(3.0, 5.0), 4.0);
/// ```
pub fn growth_rate(in_space: f64, in_second_time: f64) -> f64 {
    (-turning_squared(in_space, in_second_time)).max(0.0).sqrt()
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/dimensions/times_tests.rs"]
mod tests;
