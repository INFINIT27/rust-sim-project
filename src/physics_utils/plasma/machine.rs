//! A tokamak: a ring of plasma held by a magnetic field, and the limits it runs under.
//!
//! Coils round the ring make the strong toroidal field, along the ring. A current driven through
//! the plasma itself makes the weaker poloidal field, round its cross-section. Together they twist,
//! which is what holds the particles ([`super::orbit`]).

use super::edge::OuterLeg;
use std::f64::consts::PI;

/// A tokamak's size, shape, field and current.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokamak {
    /// `R₀`: from the axis to the middle of the plasma.
    pub major_radius_m: f64,
    /// `a`: half the plasma's width.
    pub minor_radius_m: f64,
    /// `κ`: its height over its width, at its edge.
    pub elongation: f64,
    /// `δ`: how far its top leans towards the axis, over `a`. A D has `δ > 0`.
    pub triangularity: f64,
    /// The room between the plasma's inner side and the coils, at its middle: for its wall, its blanket and its vessel.
    pub gap_m: f64,
    /// The outer of its two ways to the divertor's plates.
    pub leg: OuterLeg,
    /// `B₀`: the coils' field at `R₀`.
    pub field_t: f64,
    /// How many coils round the ring make it.
    pub coils: usize,
    /// `I_p`: the current through the plasma. Nought in a stellarator.
    pub current_a: f64,
    /// `ι` where two thirds of the way out: how far coils bent every way twist its field, by themselves. Nought in a tokamak whose coils are flat.
    pub coils_twist: f64,
    /// Whether it takes a current besides to hold its plasma: so in every tokamak, bent coils or not. Not so in a stellarator.
    pub needs_current: bool,
    /// The share of their energy that the helium nuclei just made take out of the plasma before they have slowed down, as coils that are bent, or few and far apart, hold some of them badly. `0`: what little is lost is left out.
    pub loses_helium: f64,
}

impl Tokamak {
    /// Whether its coils alone twist its field, so that it needs no current: a stellarator, and not a tokamak for all that this is called.
    pub fn is_stellarator(&self) -> bool {
        !self.needs_current
    }

    /// Whether its coils twist its field beside its current: a hybrid of a tokamak and a stellarator.
    pub fn is_hybrid(&self) -> bool {
        self.needs_current && self.coils_twist > 0.0
    }

    /// The most electrons per cubic metre it can hold, averaged along a line, with `heating_w` going into its plasma: for a tokamak [Greenwald's](Self::greenwald_density_m3). A stellarator's is what its heating can keep from being radiated away,
    /// `0.25 √(P B / a² R)` in `10²⁰`, megawatts, teslas and metres: S. Sudo et al. (1990), Nucl. Fusion 30, 11 (not read), as J. Lion et al. (2025), "Stellaris: A high-field quasi-isodynamic stellarator for a prototypical fusion power plant", Fusion Eng. Des., doi:10.1016/j.fusengdes.2025.114868, use it.
    pub fn density_limit_m3(&self, heating_w: f64) -> f64 {
        if !self.is_stellarator() {
            return self.greenwald_density_m3();
        }
        let round = self.minor_radius_m.powi(2) * self.major_radius_m;
        0.25e20 * (heating_w.max(0.0) * 1.0e-6 * self.field_t / round).sqrt()
    }

    /// Where the coils' inner leg ends towards the plasma: where their field is most.
    pub fn coil_face_m(&self) -> f64 {
        self.major_radius_m - self.minor_radius_m - self.gap_m
    }

    /// `ε = a/R₀`.
    pub fn inverse_aspect_ratio(&self) -> f64 {
        self.minor_radius_m / self.major_radius_m
    }

    /// Whether these describe a ring of plasma: everything finite and positive, the hole in the
    /// middle open, and `0 ≤ δ < 1`.
    pub fn is_valid(&self) -> bool {
        let positive = [
            self.major_radius_m,
            self.minor_radius_m,
            self.elongation,
            self.field_t,
            // The one or the other twists its field.
            if self.is_stellarator() {
                self.coils_twist
            } else {
                self.current_a
            },
        ];
        positive.iter().all(|v| v.is_finite() && *v > 0.0)
            && self.inverse_aspect_ratio() < 1.0
            && self.gap_m >= 0.0
            && self.coil_face_m() > 0.0
            && (0.0..1.0).contains(&self.triangularity)
    }

    /// The area of the plasma's surface, in square metres: of a D of this shape, `R = R₀ + a cos(θ + sin⁻¹δ sin θ)`,
    /// `Z = κ a sin θ` (R. L. Miller et al. (1998), Phys. Plasmas 5, 973; not read, the shape is a common one).
    pub fn surface_m2(&self) -> f64 {
        let steps = 400;
        let at = |k: usize| {
            let angle = 2.0 * PI * k as f64 / steps as f64;
            let lean = self.triangularity.asin() * angle.sin();
            (
                self.major_radius_m + self.minor_radius_m * (angle + lean).cos(),
                self.elongation * self.minor_radius_m * angle.sin(),
            )
        };
        (0..steps)
            .map(|k| {
                let ((r0, z0), (r1, z1)) = (at(k), at(k + 1));
                PI * (r0 + r1) * (r1 - r0).hypot(z1 - z0)
            })
            .sum()
    }

    /// The most electrons per cubic metre it can hold, averaged along a line through the middle,
    /// before the plasma's edge cools and the discharge ends: `n_G = 10¹⁴ I_p/(πa²)`.
    ///
    /// Greenwald's limit, as the UKAEA's PROCESS documents it
    /// (<https://ukaea.github.io/PROCESS/physics-models/plasma_density/>, read 2026-12-26). It is a rule
    /// drawn from experiments.
    pub fn greenwald_density_m3(&self) -> f64 {
        1.0e14 * self.current_a / (PI * self.minor_radius_m * self.minor_radius_m)
    }

    /// `β_N = β(%) a B₀ / I_p(MA)` for a plasma of volume-averaged pressure over magnetic pressure
    /// `beta`. Plasmas above about `3` tend to break up.
    ///
    /// Troyon's scaling, as PROCESS documents it
    /// (<https://ukaea.github.io/PROCESS/physics-models/plasma_beta/plasma_beta/>, read 2026-12-26 as a
    /// summary; held in the tests to Creely et al.'s Table 2).
    pub fn normalised_beta(&self, beta: f64) -> f64 {
        100.0 * beta * self.minor_radius_m * self.field_t / (self.current_a * 1.0e-6)
    }
}
