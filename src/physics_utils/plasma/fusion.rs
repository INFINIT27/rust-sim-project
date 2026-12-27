//! Fusion reactions: how often they happen at a temperature, and the energy they give.
//!
//! # The reactivity
//!
//! Nuclei repel each other, and fuse only by tunnelling through that barrier, so the rate climbs
//! steeply with temperature. Averaged over a thermal plasma's speeds it is the reactivity `⟨σv⟩`; the
//! reactions per cubic metre per second are `n₁n₂⟨σv⟩`, or `½n²⟨σv⟩` for deuterium with itself.
//!
//! Bosch & Hale (1992), "Improved formulas for fusion cross-sections and thermal reactivities",
//! Nucl. Fusion 32, 611, doi:10.1088/0029-5515/32/4/I07, with `T` in keV:
//!
//! ```text
//! θ = T / (1 − T(C₂ + T(C₄ + T C₆)) / (1 + T(C₃ + T(C₅ + T C₇))))
//! ξ = (B_G² / 4θ)^⅓
//! ⟨σv⟩ = C₁ θ √(ξ / (m_r c² T³)) e^{−3ξ}     cm³/s
//! ```
//!
//! **The paper is behind a paywall and was not read.** The formula is as the UKAEA's PROCESS systems
//! code documents it (<https://ukaea.github.io/PROCESS/physics-models/fusion_reactions/plasma_bosch_hale/>)
//! and the coefficients are those of its source (`process/models/physics/fusion_reactions.py`, read
//! 2026-12-26). They are held in the tests to an independent calculation from the ENDF/B-VIII.1
//! nuclear data (<https://scipython.com/blog/nuclear-fusion-cross-sections/>).

use super::constants::{JOULES_PER_KEV, MAX_REACTIVITY_KEV, MIN_REACTIVITY_KEV};

/// A fusion reaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    /// `D + T → ⁴He (3.5 MeV) + n (14.1 MeV)`: by far the easiest, and what ITER and SPARC burn.
    DeuteriumTritium,
    /// `D + D → ³He (0.82 MeV) + n (2.45 MeV)`: one of the two ways deuterium fuses with itself.
    DeuteriumToHelium3,
    /// `D + D → T (1.01 MeV) + p (3.02 MeV)`: the other.
    DeuteriumToTritium,
    /// `D + ³He → ⁴He (3.6 MeV) + p (14.7 MeV)`: no neutron, but needs a hotter plasma.
    DeuteriumHelium3,
}

/// Bosch & Hale's fit to one reaction: `B_G` (`√keV`), `m_r c²` (keV) and `C₁`…`C₇`.
struct Fit {
    gamow: f64,
    reduced_mass_kev: f64,
    c: [f64; 7],
}

impl Reaction {
    /// Every reaction here.
    pub const ALL: [Self; 4] = [
        Self::DeuteriumTritium,
        Self::DeuteriumToHelium3,
        Self::DeuteriumToTritium,
        Self::DeuteriumHelium3,
    ];

    fn fit(self) -> Fit {
        match self {
            Self::DeuteriumTritium => Fit {
                gamow: 34.3827,
                reduced_mass_kev: 1.124_656e6,
                c: [
                    1.173_02e-9,
                    1.513_61e-2,
                    7.518_86e-2,
                    4.606_43e-3,
                    1.350_00e-2,
                    -1.067_50e-4,
                    1.366_00e-5,
                ],
            },
            Self::DeuteriumToHelium3 => Fit {
                gamow: 31.3970,
                reduced_mass_kev: 0.937_814e6,
                c: [
                    5.433_60e-12,
                    5.857_78e-3,
                    7.682_22e-3,
                    0.0,
                    -2.964_00e-6,
                    0.0,
                    0.0,
                ],
            },
            Self::DeuteriumToTritium => Fit {
                gamow: 31.3970,
                reduced_mass_kev: 0.937_814e6,
                c: [
                    5.657_18e-12,
                    3.412_67e-3,
                    1.991_67e-3,
                    0.0,
                    1.050_60e-5,
                    0.0,
                    0.0,
                ],
            },
            Self::DeuteriumHelium3 => Fit {
                gamow: 68.7508,
                reduced_mass_kev: 1.124_572e6,
                c: [
                    5.510_36e-10,
                    6.419_18e-3,
                    -2.028_96e-3,
                    -1.910_80e-5,
                    1.357_76e-4,
                    0.0,
                    0.0,
                ],
            },
        }
    }

    /// The kinetic energies of the two products, in keV: `(charged, other)`. The first is always
    /// charged, so the field holds it and it heats the plasma; the second is a neutron, which leaves
    /// at once, or a proton.
    ///
    /// Wurzel & Hsu (2022), "Progress toward fusion energy breakeven and gain as measured against the
    /// Lawson criterion", Phys. Plasmas 29, 062103, arXiv:2105.10954, eqs. (1)–(4), read in arXiv's HTML.
    pub fn product_energies_kev(self) -> (f64, f64) {
        match self {
            Self::DeuteriumTritium => (3_500.0, 14_100.0),
            Self::DeuteriumToHelium3 => (820.0, 2_450.0),
            Self::DeuteriumToTritium => (1_010.0, 3_020.0),
            Self::DeuteriumHelium3 => (3_600.0, 14_700.0),
        }
    }

    /// Whether the second product is a neutron.
    pub fn makes_a_neutron(self) -> bool {
        matches!(self, Self::DeuteriumTritium | Self::DeuteriumToHelium3)
    }

    /// The energy one reaction gives, in joules.
    pub fn energy_j(self) -> f64 {
        let (first, second) = self.product_energies_kev();
        (first + second) * JOULES_PER_KEV
    }

    /// The share of the energy that charged products carry, and so can leave in the plasma.
    pub fn charged_fraction(self) -> f64 {
        let (first, second) = self.product_energies_kev();
        if self.makes_a_neutron() {
            first / (first + second)
        } else {
            1.0
        }
    }

    /// The reactivity `⟨σv⟩` in a plasma whose ions are at `temperature_kev`, in `m³/s`.
    ///
    /// # Returns
    ///
    /// `Some(0.0)` below [`MIN_REACTIVITY_KEV`], where hardly anything fuses; `None` above
    /// [`MAX_REACTIVITY_KEV`], where the fit is not to be trusted, or if the temperature is negative
    /// or not finite.
    ///
    /// # Examples
    ///
    /// ```
    /// use physics_sandbox::physics_utils::plasma::fusion::Reaction;
    ///
    /// // Deuterium-tritium at 10 keV beats deuterium-deuterium nearly two hundredfold.
    /// let dt = Reaction::DeuteriumTritium.reactivity_m3_s(10.0).unwrap();
    /// let dd = Reaction::DeuteriumToTritium.reactivity_m3_s(10.0).unwrap();
    /// assert!((dt / dd - 190.0).abs() < 10.0);
    /// ```
    pub fn reactivity_m3_s(self, temperature_kev: f64) -> Option<f64> {
        let t = temperature_kev;
        if !(0.0..=MAX_REACTIVITY_KEV).contains(&t) {
            return None;
        }
        if t < MIN_REACTIVITY_KEV {
            return Some(0.0);
        }
        let Fit {
            gamow,
            reduced_mass_kev,
            c: [c1, c2, c3, c4, c5, c6, c7],
        } = self.fit();
        let over = t * (c2 + t * (c4 + t * c6));
        let under = 1.0 + t * (c3 + t * (c5 + t * c7));
        let theta = t / (1.0 - over / under);
        let xi = (gamow * gamow / (4.0 * theta)).cbrt();
        let cm3_s = c1 * theta * (xi / (reduced_mass_kev * t.powi(3))).sqrt() * (-3.0 * xi).exp();
        Some(cm3_s * 1.0e-6)
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/fusion_tests.rs"]
mod tests;
