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
//! `f` is the share of the current that has to be driven: the plasma's own pressure drives the rest (the bootstrap
//! current). What radio waves and beams can drive is left out.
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
        let weighted = 0.1
            * electrons_kev.max(1.0e-6)
            * Self::overlap(self.density_peaking, self.temperature_peaking);
        2.15e-9 * self.effective_charge * trapped * m.major_radius_m
            / (self.area_elongation() * m.minor_radius_m.powi(2) * weighted.powf(1.5))
    }

    /// What keeps the current going, as hot as `heat`. No more than [`MOST_LOOP_V`].
    pub fn driving(&self, heat: impl Into<Heat>) -> Driving {
        let heat = heat.into();
        let current_a = self.machine.current_a;
        let bootstrap = self.bootstrap(heat);
        let loop_v = ((1.0 - bootstrap) * current_a * self.resistance_ohm(heat.electrons_kev))
            .min(MOST_LOOP_V);
        Driving {
            loop_v,
            bootstrap,
            ohmic_w: loop_v * current_a,
        }
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/current_tests.rs"]
mod tests;
