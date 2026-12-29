//! How strong a field a tokamak has room for: how thick the inner leg of its toroidal coils must be, and what flux the solenoid
//! that fits inside can give.
//!
//! Between the plasma and the machine's axis everything has to fit: a gap for the wall, the blanket and the shield; the coils'
//! winding, thick enough to carry the current; the steel that bears the force on it; and the solenoid. The force is of two kinds. The
//! field presses the legs towards the axis with `P = B²/2μ₀`, and as they lean on each other like the stones of a vault, the ring of steel they
//! make is squeezed by `σ_θ = P R/Δ`. The field also pulls the coil's top and bottom apart, and half of that pull stretches the inner leg:
//!
//! ```text
//! Δ_winding = B / (μ₀ J)          Δ_steel = P R / σ (1 + ½ ln (R_outer / R_inner))
//! ```
//!
//! From T. Auclair et al. (2026), "Impact of mechanical constraints on tokamak design and implications for high field power plants",
//! arXiv:2606.07201, §2.1, eqs. (1) and (5) to (7) and the thickness solved from them, for coils that wedge; and eq. (12) for the solenoid's flux
//! (read 2026-12-27). It is their simpler, "academic" model. The tests hold it to the thicknesses they list for ITER, EU-DEMO and ARC.
//!
//! What follows from these formulas for any numbers at all is proved in Lean: `proofs/Reactor/Coils.lean`.
//!
//! # What is left out
//!
//! Steel inside the winding, which their fuller model counts; bending; the sideways push of the other coils' field; fatigue; and the
//! superconductor's own limit, which only sets `J`.

use super::constants::VACUUM_PERMEABILITY;
use super::machine::Tokamak;
use super::vessel::magnetic_pressure_pa;
use std::f64::consts::PI;

/// What the coils of a tokamak are made of, and the room before them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoilDesign {
    /// From the plasma's inner edge to the coils: wall, blanket and shield, in metres.
    pub gap_m: f64,
    /// The current through each square metre of the winding, in amperes.
    pub winding_a_m2: f64,
    /// The most stress its steel is to be under, in pascals.
    pub allowed_pa: f64,
}

/// The inner leg of a machine's toroidal coils, by radius from the axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InnerLeg {
    /// Its face towards the plasma, in metres.
    pub face_m: f64,
    /// The field there, in teslas: the most anywhere.
    pub field_t: f64,
    /// How thick its winding is, in metres.
    pub winding_m: f64,
    /// How thick the steel behind that is, in metres.
    pub steel_m: f64,
}

impl InnerLeg {
    /// What is left inside it for the solenoid, in metres from the axis. `0` or less: it does not fit.
    pub fn bore_m(&self) -> f64 {
        self.face_m - self.winding_m - self.steel_m
    }

    /// How thick all of it is, in metres.
    pub fn thickness_m(&self) -> f64 {
        self.winding_m + self.steel_m
    }
}

/// How thick a winding of `winding_a_m2` is that makes `field_t`, in metres.
fn winding_m(field_t: f64, winding_a_m2: f64) -> f64 {
    field_t / (VACUUM_PERMEABILITY * winding_a_m2)
}

/// How thick a ring of steel `radius_m` round is that bears `pressure_pa` with no more stress than `allowed_pa`, stretched so that its stress is
/// `pull` times what the squeezing alone would make it.
fn steel_m(pressure_pa: f64, radius_m: f64, allowed_pa: f64, pull: f64) -> f64 {
    pressure_pa * radius_m / allowed_pa * pull
}

impl CoilDesign {
    /// The inner leg `machine` needs. `None` if the gap leaves no room for one at all.
    pub fn inner_leg(&self, machine: &Tokamak) -> Option<InnerLeg> {
        let half_m = machine.minor_radius_m + self.gap_m;
        let face_m = machine.major_radius_m - half_m;
        if face_m <= 0.0 {
            return None;
        }
        let field_t = machine.field_t * machine.major_radius_m / face_m;
        let winding_m = winding_m(field_t, self.winding_a_m2);
        let steel_from_m = face_m - winding_m;
        let pull = 1.0 + 0.5 * ((machine.major_radius_m + half_m) / face_m).ln();
        let steel_m = steel_m(
            magnetic_pressure_pa(field_t),
            steel_from_m.max(0.0),
            self.allowed_pa,
            pull,
        );
        Some(InnerLeg {
            face_m,
            field_t,
            winding_m,
            steel_m,
        })
    }
}

/// How hard the steel of a coil's inner leg is strained, in pascals, if its face towards the plasma is at `face_m`, it is `deep_m` through with its winding of `winding_a_m2`, and the coil goes out to `outer_m`: [`CoilDesign::inner_leg`] the other way about. It is endless if all of it is winding.
pub fn inner_leg_strained_pa(
    machine: &Tokamak,
    winding_a_m2: f64,
    (face_m, deep_m, outer_m): (f64, f64, f64),
) -> f64 {
    let field_t = machine.field_t * machine.major_radius_m / face_m;
    let winding_m = winding_m(field_t, winding_a_m2);
    let steel_m = (deep_m - winding_m).max(0.0);
    let pull = 1.0 + 0.5 * (outer_m / face_m).ln();
    magnetic_pressure_pa(field_t) * (face_m - winding_m) / steel_m * pull
}

/// The flux a long solenoid gives, swung from `field_t` one way to as much the other, in webers: out to `outer_m`, with a
/// winding `winding_m` thick across which its field falls off evenly.
pub fn solenoid_wb(field_t: f64, outer_m: f64, winding_m: f64) -> f64 {
    let inner_m = (outer_m - winding_m).max(0.0);
    let outer_m = outer_m.max(0.0);
    2.0 * PI * field_t / 3.0 * (outer_m * outer_m + outer_m * inner_m + inner_m * inner_m)
}

/// How hard a long solenoid's winding is pulled round the axis by its own field, in pascals, that being `field_t` in its bore: spread over all of its winding, `winding_m` thick and out to
/// `outer_m`. Its current is even through it, so that its field falls off evenly to nought at its outside:
///
/// ```text
/// σ = 1/w ∫ j B r dr = B² / μ₀w · (r₁/2 + w/6)        j = B / μ₀w
/// ```
///
/// Steel is only some of a winding, and bears that much more than this.
pub fn solenoid_hoop_pa(field_t: f64, outer_m: f64, winding_m: f64) -> f64 {
    let inner_m = outer_m - winding_m;
    field_t * field_t / (VACUUM_PERMEABILITY * winding_m) * (0.5 * inner_m + winding_m / 6.0)
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/coils_tests.rs"]
mod tests;
