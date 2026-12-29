//! The current through the plasma: what drives it, what it costs, and the heat it makes.
//!
//! A tokamak's plasma is the second winding of a transformer. The first is the coil in the middle of the ring, and
//! its magnetic flux, in webers, is what pushes the current up and then keeps it going against the plasma's
//! resistance. A volt round the ring costs a weber a second. The coil has only so many, so a pulse ends:
//!
//! ```text
//! dΦ/dt = V + L dI/dt        V = f R_p I        P_ohmic = V I
//! ```
//!
//! `f` is the share of the current that has to be driven by the coil. The plasma's own pressure drives some (the bootstrap
//! current), and beams and waves shot in along the ring can drive some more, which makes the flux last longer:
//!
//! ```text
//! I = γ P/(n R)
//! ```
//!
//! for a power `P` of efficiency `γ`, in `A/(W m²)`: B. N. Sorbom et al. (2015), "ARC: A compact, high-field, fusion nuclear science
//! facility and demonstration power plant with demountable magnets", arXiv:1409.3540, eq. (12). `n` is taken as the average
//! along a line. For beams `γ` is given, and that it rises with the temperature is left out, as is charging the coil up again with more current than is wanted. For lower
//! hybrid waves it is reckoned, by the same paper's eqs. (11) and (21):
//!
//! ```text
//! γ = 31/ln Λ · 4/(5 + Z_eff) / n∥²        n∥ ≥ ω_pe/ω_ce + √(1 + ω_pe²/ω_ce² − ω_pi²/ω²)
//! ```
//!
//! in `10²⁰ A/(W m²)`, with `ln Λ = 17`. `n∥`, how much slower than light the waves go along the field, is the least they get in with; they push electrons that
//! go as fast, and the slower those are the more they collide. So a strong field and a thin, clean plasma are what makes a current cheap.
//!
//! **Sources**, read 2026-12-27. The UKAEA's PROCESS, its documentation and, where named, its code
//! (<https://github.com/ukaea/PROCESS>), which give for `R_p`, the bootstrap share and the edge's safety factor
//! N. A. Uckan and the ITER Physics Group, "ITER Physics Design Guidelines: 1989" (IAEA, 1990; not read itself):
//!
//! - `R_p = 2.15e-9 Z_eff γ R/(κ₉₅ a² T₁₀^1.5)` ohms, `γ = 4.3 − 0.6 R/a` for the electrons a tokamak's field traps, `T₁₀` the
//!   electrons' temperature weighted by their density, over `10 keV`: `physics.py`, `_plasma_resistance`.
//! - `f_bs = C (√ε β_p)^1.3`, `C = 1.32 − 0.235 q₉₅/q₀ + 0.0185 (q₉₅/q₀)²`: `bootstrap_current.py`,
//!   `bootstrap_fraction_iter89`. `q₀`, in the middle, is taken as `1`.
//! - `q₉₅`: `plasma_current.py`, `current_coefficient_ipdg89`.
//! - `L = L_ext + μ₀ R l_i/2`, `L_ext` after S. P. Hirshman and G. H. Neilson (1986), Phys. Fluids 29, 790 (its abstract alone could
//!   be read): `physics.py`, `_external_plasma_inductance`.
//! - The flux a rising current burns in the plasma, `0.4 μ₀ R I`, after S. Ejima et al. (1982), Nucl. Fusion 22, 1313 (not
//!   read): the documentation's page "Inductive Plasma Current".
//!
//! SPARC's ohmic heat comes out a quarter to a third over Creely et al. (2020)'s for the discharges in their Table 2 (a test holds it to that).
//! ITER's burn, at `0.07 V`, takes what others expect of it: `0.06` to `0.075` (T. C. Luce et al., OSTI 1353061, §4.2).

use std::f64::consts::PI;

use super::constants::{
    EDGE_TRIANGULARITY, EJIMA, INTERNAL_INDUCTANCE, MOST_LOOP_V, VACUUM_PERMEABILITY,
    WAVES_UNTRAPPED,
};
use super::machine::Tokamak;
use super::power::{Discharge, Heat};

/// What keeps the current going at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Driving {
    /// The volts round the ring it takes, or the webers a second.
    pub loop_v: f64,
    /// The share of the current the plasma's own pressure drives.
    pub bootstrap: f64,
    /// The share beams and waves from outside do.
    pub driven: f64,
    /// The heat the driven current makes.
    pub ohmic_w: f64,
}

impl Tokamak {
    /// `L`: webers of flux for each ampere through the plasma.
    pub fn inductance_h(&self) -> f64 {
        let e = self.inverse_aspect_ratio();
        let a = (1.0 + 1.81 * e.sqrt() + 2.05 * e) * (8.0 / e).ln()
            - (2.0 + 9.25 * e.sqrt() - 1.21 * e);
        let b = 0.73 * e.sqrt() * (1.0 + 2.0 * e.powi(4) - 6.0 * e.powi(5) + 3.7 * e.powi(6));
        let outside = a * (1.0 - e) / (1.0 - e + b * self.elongation);
        VACUUM_PERMEABILITY * self.major_radius_m * (outside + 0.5 * INTERNAL_INDUCTANCE)
    }

    /// The flux a rise of the current from nothing to `current_a` takes, in webers: its field's, and what is burned in the
    /// plasma on the way.
    pub fn rise_wb(&self, current_a: f64) -> f64 {
        (self.inductance_h() + EJIMA * VACUUM_PERMEABILITY * self.major_radius_m) * current_a
    }
}

impl Discharge {
    /// `q₉₅`, by the fit: how often a field line at the edge goes round the ring for once round its cross-section.
    pub fn edge_safety_factor(&self) -> f64 {
        let m = &self.machine;
        if m.is_stellarator() {
            return 1.0 / m.coils_twist;
        }
        let e = m.inverse_aspect_ratio();
        let leans = EDGE_TRIANGULARITY * m.triangularity;
        let shape = 0.5 * (1.17 - 0.65 * e) / (1.0 - e * e).powi(2)
            * (1.0
                + self.area_elongation().powi(2)
                    * (1.0 + 2.0 * leans.powi(2) - 1.2 * leans.powi(3)));
        shape * 2.0 * PI / VACUUM_PERMEABILITY * m.minor_radius_m.powi(2) * m.field_t
            / (m.major_radius_m * m.current_a)
    }

    /// The share of the current the plasma's pressure drives, as hot as `heat`. Never quite all.
    pub fn bootstrap(&self, heat: impl Into<Heat>) -> f64 {
        let m = &self.machine;
        let q = self.edge_safety_factor();
        let c = 1.32 - 0.235 * q + 0.0185 * q * q;
        let round_m = (self.volume_m3 / (2.0 * PI * PI * m.major_radius_m)).sqrt();
        let poloidal_t = m.current_a * 1.0e-6 / (5.0 * round_m);
        let beta = 2.0 * VACUUM_PERMEABILITY * self.mean_pressure_pa(heat) / poloidal_t.powi(2);
        (c * (m.inverse_aspect_ratio().sqrt() * beta).powf(1.3)).clamp(0.0, 0.95)
    }

    /// `R_p`: the plasma's resistance round the ring, in ohms, with its electrons at an average of `electrons_kev`.
    pub fn resistance_ohm(&self, electrons_kev: f64) -> f64 {
        let m = &self.machine;
        let trapped = (4.3 - 0.6 / m.inverse_aspect_ratio()).max(1.0);
        let weighted = 0.1 * electrons_kev.max(1.0e-6) * self.overlap_now(self.density_peaking);
        2.15e-9 * self.effective_charge * trapped * m.major_radius_m
            / (self.area_elongation() * m.minor_radius_m.powi(2) * weighted.powf(1.5))
    }

    /// `n∥`: how many times slower than light, along the field, lower hybrid waves of `wave_hz` must go to get to the middle.
    pub fn waves_index(&self, wave_hz: f64) -> f64 {
        let density_e20 = self.electron_density_at_m3(0.0) * 1.0e-20;
        // Gigahertz, as eq. (10) has them.
        let plasma = 89.9 * density_e20.sqrt();
        let over = plasma / (28.0 * self.machine.field_t);
        // The ions are deuterium and tritium by halves, two and a half protons each.
        let ions = plasma / (2.5_f64 * 1836.15).sqrt() / (wave_hz * 1.0e-9);
        over + (1.0 + over * over - ions * ions).max(0.0).sqrt()
    }

    /// `γ`: how well lower hybrid waves of `wave_hz` drive a current, in `A/(W m²)`.
    pub fn waves_drive_a_w_m2(&self, wave_hz: f64) -> f64 {
        let slower = self.waves_index(wave_hz);
        waves_give(self.effective_charge, slower)
    }

    /// The electrons' temperature, in `keV`, at which such waves have given up their energy: `35/n∥²` (eq. (25)).
    pub fn waves_stop_kev(&self, wave_hz: f64) -> f64 {
        35.0 / self.waves_index(wave_hz).powi(2)
    }

    /// The current beams and waves drive, in amperes, if there is need of it.
    pub fn driven_a(&self) -> f64 {
        self.pushed_a_m2 / (self.line_density_m3().max(1.0) * self.machine.major_radius_m)
    }

    /// What keeps the current going, as hot as `heat`. No more than [`MOST_LOOP_V`].
    pub fn driving(&self, heat: impl Into<Heat>) -> Driving {
        // With no current there is none to keep up.
        if self.machine.is_stellarator() {
            return Driving::default();
        }
        let heat = heat.into();
        let current_a = self.machine.current_a;
        let bootstrap = self.bootstrap(heat);
        let driven = (self.driven_a() / current_a).min(1.0 - bootstrap);
        let loop_v =
            ((1.0 - bootstrap - driven) * current_a * self.resistance_ohm(heat.electrons_kev))
                .min(MOST_LOOP_V);
        Driving {
            loop_v,
            bootstrap,
            driven,
            ohmic_w: loop_v * current_a,
        }
    }
}

/// Eq. (11), in `A/(W m²)`: what waves `slower` than light give in a plasma of effective charge `charge`.
fn waves_give(charge: f64, slower: f64) -> f64 {
    1.0e20 * WAVES_UNTRAPPED * 31.0 / 17.0 * 4.0 / (5.0 + charge) / (slower * slower)
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/current_tests.rs"]
mod tests;
