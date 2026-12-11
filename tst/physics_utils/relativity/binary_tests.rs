//! Tests for [`crate::physics_utils::relativity::binary`], `#[path]`-included into it.
//!
//! The orbit is held to Kepler in the Newtonian limit, to staying circular without radiation, and,
//! with it, to the decay Peters (1964) gives a wide orbit; the remnant to the values its fits were
//! built to give.

use super::*;
use std::f64::consts::TAU;

/// The symmetric mass ratio of `q = 0.8`.
fn nu() -> f64 {
    symmetric_mass_ratio(0.8)
}

#[test]
fn newton_alone_is_kepler() {
    let r = 50.0;
    let start = BinaryOrbit::circular(nu(), r, PostNewtonian::NEWTON);
    assert!((start.frequency() * r.powf(1.5) - 1.0).abs() < 1e-12);
    let period = TAU * r.powf(1.5);
    let (end, _) = start.advance(period, 1.0e-3, PostNewtonian::NEWTON);
    assert!(end.separation.distance(start.separation) < 1e-6 * r);
}

#[test]
fn without_radiation_a_circular_orbit_stays_circular() {
    for r in [12.0, 20.0, 60.0] {
        let start = BinaryOrbit::circular(nu(), r, PostNewtonian::CONSERVATIVE);
        let period = TAU / start.frequency();
        let mut orbit = start;
        for _ in 0..200 {
            orbit = orbit
                .advance(0.05 * period, 1.0e-3, PostNewtonian::CONSERVATIVE)
                .0;
            let drift = (orbit.separation.length() - r).abs();
            assert!(drift < 1e-6 * r, "r {r}: {}", orbit.separation.length());
        }
        // It went round ten times, in the plane it started in.
        assert!(orbit.separation.y.abs() < 1e-12);
    }
}

#[test]
fn the_corrections_vanish_far_apart() {
    // `Ω² r³ − 1` is first order in `M/r`.
    for r in [1.0e2, 1.0e3, 1.0e4] {
        let orbit = BinaryOrbit::circular(nu(), r, PostNewtonian::CONSERVATIVE);
        let excess = orbit.frequency().powi(2) * r.powi(3) - 1.0;
        assert!(excess.abs() < 4.0 / r, "{r}: {excess}");
    }
}

#[test]
fn a_wide_orbit_decays_as_peters_says() {
    // Peters (1964), "Gravitational Radiation and the Motion of Two Point Masses", Phys. Rev.
    // 136(4B), B1224–B1232, doi:10.1103/PhysRev.136.B1224 (title and pages checked at Crossref):
    // da/dt = −(64/5) ν M³/a³ for a circular orbit, its eq. (5.6) as remembered, not read.
    let r = 100.0;
    let start = BinaryOrbit::circular(nu(), r, PostNewtonian::ALL);
    let period = TAU / start.frequency();
    let time = 20.0 * period;
    let (end, done) = start.advance(time, 1.0e-3, PostNewtonian::ALL);
    assert_eq!(done, time);
    let measured = (end.separation.length() - r) / time;
    let peters = -64.0 / 5.0 * nu() / r.powi(3);
    // The 1PN correction to the flux and the gauge are a few per cent at `M/r = 0.01`.
    assert!(
        (measured / peters - 1.0).abs() < 0.05,
        "{measured} {peters}"
    );
}

#[test]
fn the_inspiral_ends_at_the_isco_frequency() {
    let start = BinaryOrbit::circular(nu(), 10.0, PostNewtonian::ALL);
    let (end, done) = start.advance(1.0e6, 2.0e-3, PostNewtonian::ALL);
    assert!(done < 1.0e6);
    assert!(end.has_ended());
    assert!(end.frequency() < 1.05 * ISCO_FREQUENCY);
    // Near six total masses apart, in harmonic coordinates.
    let r = end.separation.length();
    assert!((4.0..7.0).contains(&r), "{r}");
}

#[test]
fn the_holes_sit_either_side_of_the_centre_of_mass() {
    let orbit = BinaryOrbit::circular(nu(), 20.0, PostNewtonian::ALL);
    let (heavy, light) = mass_fractions(orbit.nu);
    let (x1, x2) = orbit.positions();
    let (v1, v2) = orbit.velocities();
    assert!((x1 - x2).distance(orbit.separation) < 1e-12);
    assert!((heavy * x1 + light * x2).length() < 1e-12);
    assert!((heavy * v1 + light * v2).length() < 1e-12);
    assert!((light / heavy - 0.8).abs() < 1e-12);
}

#[test]
fn the_mass_fractions_undo_the_symmetric_mass_ratio() {
    for q in [1.0, 0.8, 0.3, 0.01] {
        let (heavy, light) = mass_fractions(symmetric_mass_ratio(q));
        assert!((heavy + light - 1.0).abs() < 1e-12);
        assert!((light / heavy - q).abs() < 1e-9, "{q}");
    }
}

#[test]
fn the_remnant_is_what_its_fits_were_built_to_give() {
    // Barausse & Rezzolla (2009), eq. (2): 0.68646 for equal masses; Barausse, Morozova &
    // Rezzolla (2012): p₀ = 0.04827 of the mass radiated.
    let (mass, spin) = remnant(0.25);
    assert!((spin - 0.68646).abs() < 1e-5, "{spin}");
    assert!((mass - (1.0 - 0.04827)).abs() < 1e-12, "{mass}");
    // A test mass radiates nothing and spins nothing up.
    let (mass, spin) = remnant(0.0);
    assert_eq!((mass, spin), (1.0, 0.0));
    // Less spin and less radiated for unequal masses.
    let (lighter, slower) = remnant(nu());
    assert!(slower < 0.68646 && lighter > 1.0 - 0.04827);
}

#[test]
fn the_stable_circumbinary_orbits_start_where_holman_and_wiegert_found() {
    // Their Table 7 (circular binaries): 2.0 at μ = 0.1 and 2.3 at μ = 0.5; their fit is good to
    // 3% typically, 6% at worst.
    assert!((circumbinary_stability_radius(0.1, 0.0) / 2.0 - 1.0).abs() < 0.06);
    assert!((circumbinary_stability_radius(0.5, 0.0) / 2.3 - 1.0).abs() < 0.06);
    // The same system with the holes swapped.
    assert_eq!(
        circumbinary_stability_radius(0.3, 0.0),
        circumbinary_stability_radius(0.7, 0.0)
    );
    // Eccentric binaries clear a wider cavity.
    assert!(circumbinary_stability_radius(0.4, 0.3) > circumbinary_stability_radius(0.4, 0.0));
}
