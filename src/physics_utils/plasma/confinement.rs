//! How long a plasma would hold its heat by fits other than the one used.
//!
//! [`Discharge::leaked_w`] goes by the ITER physics basis's fit to experiments, IPB98(y,2). It was made mostly of plasmas about three times as large round as they are wide: how it goes with
//! `ε = a/R` is the least certain of it. S. M. Kaye et al. (2006), "The role of aspect ratio and beta in H-mode confinement scalings", PPPL-4121, fit the same database with newer, squat machines in it,
//! in several ways, and got powers of `ε` from `0.38` to `1.29` where the basis has `0.58`. Slim plasmas in it (`R/a` of `4` and more, PDX, ASDEX and PBX-M) were round or bean-shaped, not D-shaped. J. Butt et
//! al. (2026), "Revisiting confinement scalings and fusion performance with a perspective optimized for extrapolation", arXiv:2604.22728, eq. (1), leave `ε`, the field and the density out, and hold the current to matter more.
//! Both read 2026-12-27.
//!
//! In amperes, teslas, metres and watts for Kaye et al. (Table 2a), and in megaamperes, metres and megawatts for Butt et al., whose `0.896` is for walls of metal:
//!
//! ```text
//! weighted       6.25e-10 I^0.80 B^0.32 n^0.39 R^2.12 P^−0.66 ε^0.95
//! with errors    1.02e-9  I^0.66 B^0.42 n^0.42 R^2.28 P^−0.64 ε^1.29
//! Bayesian       3.40e-9  I^0.96 B^0.16 n^0.30 R^1.83 P^−0.67 ε^0.38
//! three levers   0.123 × 0.896 I^1.31 R^1.05 P^−0.49
//! ```
//!
//! None of these knows how tall the plasma is, so they are to be held against each other for plasmas about as tall as each other.

use super::power::Discharge;

/// A fit to how long plasmas in H-mode have held their heat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// Kaye et al.'s least squares, each machine weighted by the root of how much it gave.
    Weighted,
    /// Theirs that has what is measured be wrong too.
    WithErrors,
    /// Theirs that weights nothing, and so goes by the large machines.
    Bayesian,
    /// Butt et al.'s of the three that matter most.
    ThreeLevers,
}

impl Fit {
    /// All of them.
    pub const ALL: [Self; 4] = [
        Self::Weighted,
        Self::WithErrors,
        Self::Bayesian,
        Self::ThreeLevers,
    ];
}

impl Discharge {
    /// How long it would hold its heat by `fit`, in seconds, with `leaked_w` leaking out.
    pub fn held_by_s(&self, fit: Fit, leaked_w: f64) -> f64 {
        let m = &self.machine;
        let kaye = |[made, i, b, n, r, p, e]: [f64; 7]| {
            made * m.current_a.powf(i)
                * m.field_t.powf(b)
                * self.line_density_m3().powf(n)
                * m.major_radius_m.powf(r)
                * leaked_w.powf(p)
                * m.inverse_aspect_ratio().powf(e)
        };
        match fit {
            Fit::Weighted => kaye([6.25e-10, 0.80, 0.32, 0.39, 2.12, -0.66, 0.95]),
            Fit::WithErrors => kaye([1.02e-9, 0.66, 0.42, 0.42, 2.28, -0.64, 1.29]),
            Fit::Bayesian => kaye([3.40e-9, 0.96, 0.16, 0.30, 1.83, -0.67, 0.38]),
            Fit::ThreeLevers => {
                0.123
                    * 0.896
                    * (m.current_a * 1.0e-6).powf(1.31)
                    * m.major_radius_m.powf(1.05)
                    * (leaked_w * 1.0e-6).powf(-0.49)
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/confinement_tests.rs"]
mod tests;
