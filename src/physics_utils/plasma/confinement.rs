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
//! None of these knows how tall the plasma is, so they are to be held against each other for plasmas about as tall as each other. Two more of Butt et al.'s do, both of all the walls there are data for:
//! their Table IV's of nine powers, which is the update of the basis's (ITPA20), and their Table V's of four and a wall of metal.
//!
//! ```text
//! nine powers    0.0531 I^0.9777 B^0.2163 n^0.2439 R^1.7045 P^−0.6679 ε^0.3475 κ^0.8077 M^0.1985 (1+δ)^0.3760
//! four levers    0.0934 × 0.9184 I^1.2252 R^1.2086 P^−0.5410 κ^0.5900
//! ```
//!
//! The density's unit in the nine is not said where they were read. It is **taken** to be `10¹⁹`, as in the basis's: only so do they come to ITER's `3 s` or so, as they say they do.
//!
//! # A stellarator's
//!
//! ISS04, which [`Discharge::leaked_w`] goes by, had each machine's times first divided by a factor of its own, from `0.25` to about `1.1`: how well it is shaped, which nobody can tell beforehand
//! (H. Yamada et al. (2004), "Confinement study of net-current free toroidal plasmas based on extended International Stellarator Database", IAEA FEC EX/1-5, the talk's slides, read 2026-12-29).
//! A. Murari et al. (2022), "Considerations on stellarator's optimization from the perspective of the energy confinement time scaling laws", Appl. Sci. 12, 2862, doi:10.3390/app12062862, eqs. (2) to (4) (read 2026-12-29), fit the same data without
//! such factors, those whose field's twist changes from inside out apart from those where it hardly does, with `a` and `R` in metres, `P` in megawatts, `n` in `10¹⁹` and `ι` at two thirds of the way out:
//!
//! ```text
//! sheared        0.0792 a^2.53 R^0.97 P^−0.60 n^0.45 B^0.67 ι^0.50 (1 + exp(−((a/R − 0.19)/0.017)²))
//! shearless      0.0554 a^2.17 R^0.64 P^−0.62 n^0.74 B^1.25 ι^0.30 / (1 + 1.44 exp(−2R/1.8377))
//! …ι counts less 0.0527 a^2.15 R^0.62 P^−0.62 n^0.71 B^1.20 ι^0.20 / (1 + 1.24 exp(−2R/1.8377))
//! ```
//!
//! For reactors they give, nineteen times in twenty, from `0.68` to `1.54` times the first and from `0.3` to `3.3` times the others (their Table 7).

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
    /// Theirs of nine powers, the update of the basis's.
    NinePowers,
    /// Theirs of four, with walls of metal.
    FourLevers,
}

/// A fit to how long stellarators have held their heat, with no factor for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BentFit {
    /// Murari et al.'s of machines whose twist changes from inside out.
    Sheared,
    /// Theirs of those where it hardly does.
    Shearless,
    /// The same, with the twist counting for less.
    ShearlessFlatter,
}

impl BentFit {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Sheared, Self::Shearless, Self::ShearlessFlatter];

    /// How long it has a plasma hold its heat, in seconds: of `(a, R)` metres, on `power_mw`, with `line_e19` electrons a cubic metre along a line, in `field_t` twisted by `twist`.
    pub fn held_s(
        self,
        (a, r): (f64, f64),
        power_mw: f64,
        line_e19: f64,
        (field_t, twist): (f64, f64),
    ) -> f64 {
        let powers = |[made, by_a, by_r, p, n, b, i]: [f64; 7]| {
            made * a.powf(by_a)
                * r.powf(by_r)
                * power_mw.powf(p)
                * line_e19.powf(n)
                * field_t.powf(b)
                * twist.powf(i)
        };
        let small = |by: f64| 1.0 + by * (-2.0 * r / 1.8377).exp();
        match self {
            Self::Sheared => {
                let off = (a / r - 0.19) / 0.017;
                powers([0.0792, 2.53, 0.97, -0.60, 0.45, 0.67, 0.50]) * (1.0 + (-off * off).exp())
            }
            Self::Shearless => powers([0.0554, 2.17, 0.64, -0.62, 0.74, 1.25, 0.30]) / small(1.44),
            Self::ShearlessFlatter => {
                powers([0.0527, 2.15, 0.62, -0.62, 0.71, 1.20, 0.20]) / small(1.24)
            }
        }
    }
}

impl Fit {
    /// All of them.
    pub const ALL: [Self; 6] = [
        Self::Weighted,
        Self::WithErrors,
        Self::Bayesian,
        Self::ThreeLevers,
        Self::NinePowers,
        Self::FourLevers,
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
            Fit::NinePowers => {
                let mass = 2.0 + self.tritium_share;
                0.0531
                    * (m.current_a * 1.0e-6).powf(0.9777)
                    * m.field_t.powf(0.2163)
                    * (self.line_density_m3() * 1.0e-19).powf(0.2439)
                    * m.major_radius_m.powf(1.7045)
                    * (leaked_w * 1.0e-6).powf(-0.6679)
                    * m.inverse_aspect_ratio().powf(0.3475)
                    * m.elongation.powf(0.8077)
                    * mass.powf(0.1985)
                    * (1.0 + m.triangularity).powf(0.3760)
            }
            Fit::FourLevers => {
                0.0934
                    * 0.9184
                    * (m.current_a * 1.0e-6).powf(1.2252)
                    * m.major_radius_m.powf(1.2086)
                    * (leaked_w * 1.0e-6).powf(-0.5410)
                    * m.elongation.powf(0.5900)
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/confinement_tests.rs"]
mod tests;
