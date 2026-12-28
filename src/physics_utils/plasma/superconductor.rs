//! When a coil of niobium-tin stops superconducting. The more field it is in, the hotter it is and the more it is strained, the less
//! current it carries without resistance. Past that it heats, and its current has to be let down: a quench.
//!
//! ```text
//! I_c = (C/B) s(ε) (1 − t^1.52) (1 − t²) b^p (1 − b)^q        t = T/T_c(ε)      b = B/B_c2(T, ε)
//! T_c = T_c0 s^(1/3)      B_c2 = B_c20 s (1 − t^1.52)
//! ```
//!
//! for one strand, `s(ε)` being what strain leaves of it. The formula and the numbers in it for ITER's toroidal coils are those of
//! M. Kovari et al. (2016), "PROCESS: a systems code for fusion power plants – Part 2: Engineering", arXiv:1601.06147, §2.2,
//! eqs. (10) to (17) and Table 1, after L. Bottura and B. Bordini (2009), IEEE Trans. Appl. Supercond. 19, 1521. Both read
//! 2026-12-27.
//!
//! **What is not here:** the heat neutrons leave in the coils, and the changing field of a pulse: both eat into the margin.

/// `C`, in ampere-teslas.
const SCALE_A_T: f64 = 16_500.0; // ALGORITHM CONSTANT: the published fit's
/// `B_c20`, the most field with no strain at absolute zero.
const MOST_T: f64 = 32.97; // ALGORITHM CONSTANT: the published fit's
/// `T_c0`, the highest temperature with no strain and no field.
const HOTTEST_K: f64 = 16.06; // ALGORITHM CONSTANT: the published fit's
/// `p` and `q`.
const POWERS: (f64, f64) = (0.63, 2.1); // ALGORITHM CONSTANT: the published fit's
/// `C_a1`, `C_a2` and `ε_0,a`.
const STRAINS: (f64, f64, f64) = (44.0, 4.0, 0.00256); // ALGORITHM CONSTANT: the published fit's

/// `s(ε)`: what a strain leaves of it. `1` at none; `strain` is under nought where it is squeezed.
fn left_by(strain: f64) -> f64 {
    let (first, second, rest) = STRAINS;
    let shift = second * rest / (first * first - second * second).sqrt();
    let bend = shift.hypot(rest) - (strain - shift).hypot(rest);
    1.0 + (first * bend - second * strain) / (1.0 - first * rest)
}

/// The most a strand carries without resistance in `field_t` at `kelvin`, squeezed by `strain`, in amperes.
pub fn strand_a(field_t: f64, kelvin: f64, strain: f64) -> f64 {
    let left = left_by(strain);
    if left <= 0.0 {
        return 0.0;
    }
    let t = kelvin / (HOTTEST_K * left.cbrt());
    let warmth = 1.0 - t.powf(1.52);
    let b = field_t / (MOST_T * left * warmth);
    if t >= 1.0 || b >= 1.0 {
        return 0.0;
    }
    let (p, q) = POWERS;
    SCALE_A_T / field_t * left * warmth * (1.0 - t * t) * b.powf(p) * (1.0 - b).powf(q)
}

/// A coil's cable, as it is run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cable {
    /// Its superconducting strands.
    pub strands: f64,
    /// Its current, in amperes.
    pub current_a: f64,
    /// The most field it is in.
    pub field_t: f64,
    /// How cold it is kept.
    pub kelvin: f64,
    /// How it is squeezed.
    pub strain: f64,
}

impl Cable {
    /// How much warmer it could be, in kelvin, its current and so its field being `share` of what they are as designed. Under
    /// nought: it does not superconduct as it is.
    pub fn margin_k(&self, share: f64) -> f64 {
        let each_a = share * self.current_a / self.strands;
        let (mut low, mut high) = (0.0, HOTTEST_K);
        for _ in 0..50 {
            let middle = 0.5 * (low + high);
            if strand_a(share * self.field_t, middle, self.strain) > each_a {
                low = middle;
            } else {
                high = middle;
            }
        }
        low - self.kelvin
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/superconductor_tests.rs"]
mod tests;
