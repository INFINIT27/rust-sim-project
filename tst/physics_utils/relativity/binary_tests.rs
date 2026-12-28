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

/// The angle an orbit's nearest point moves on by each time round, from its `n`th to its `n + 1`th: over a whole turn.
fn advance_of_the_nearest(start: BinaryOrbit, terms: PostNewtonian, fraction: f64) -> f64 {
    let mut orbit = start;
    let mut nearest = Vec::new();
    let mut swept = 0.0;
    while nearest.len() < 2 {
        let h = fraction * TAU * orbit.separation.length().powf(1.5);
        let next = orbit.step(h, terms);
        let turned = orbit.separation.angle_between(next.separation);
        let (before, after) = (orbit.closing(), next.closing());
        if before < 0.0 && after >= 0.0 {
            // Where between the two it stopped closing.
            nearest.push(swept + turned * before / (before - after));
        }
        swept += turned;
        orbit = next;
    }
    nearest[1] - nearest[0] - TAU
}

#[test]
fn the_nearest_point_moves_on_as_einstein_said() {
    // At 1PN, 3 M^1.5 / (a^2.5 (1 − e²)) a unit of time: H. Arakida (2026), arXiv:2612.32721, Sec. II.2, read 2026-12-27. Times Kepler's
    // period, 6π M / (a (1 − e²)) an orbit, whatever the masses' ratio.
    let (a, e) = (1000.0, 0.3);
    let shape = OrbitShape {
        semi_major: a,
        eccentricity: e,
    };
    let first = PostNewtonian {
        first: true,
        ..PostNewtonian::NEWTON
    };
    let expected = 3.0 * TAU / (a * (1.0 - e * e));
    for nu in [0.01, 0.25] {
        let start = BinaryOrbit::eccentric(nu, shape, first).unwrap();
        let measured = advance_of_the_nearest(start, first, 1.0e-3);
        // What is next is about a/M smaller, times some 5.
        assert!(
            (measured / expected - 1.0).abs() < 0.01,
            "nu {nu}: {measured} for {expected}"
        );
    }
    // And not at all for Newton.
    let start = BinaryOrbit::eccentric(0.25, shape, PostNewtonian::NEWTON).unwrap();
    let measured = advance_of_the_nearest(start, PostNewtonian::NEWTON, 1.0e-3);
    assert!(measured.abs() < 1e-7, "{measured}");
}

#[test]
fn an_eccentric_orbit_is_as_near_and_as_far_as_asked() {
    for (a, e) in [(14.0, 0.29), (14.0, 0.4), (20.0, 0.1), (200.0, 0.6)] {
        let shape = OrbitShape {
            semi_major: a,
            eccentricity: e,
        };
        let conservative = PostNewtonian::CONSERVATIVE;
        let mut orbit = BinaryOrbit::eccentric(nu(), shape, conservative).unwrap();
        assert!((orbit.separation.length() - a * (1.0 + e)).abs() < 1e-9);
        let (mut least, mut most) = (f64::INFINITY, 0.0_f64);
        for _ in 0..4000 {
            let r = orbit.separation.length();
            (least, most) = (least.min(r), most.max(r));
            orbit = orbit.step(1.0e-3 * TAU * r.powf(1.5), conservative);
        }
        assert!(
            (least / (a * (1.0 - e)) - 1.0).abs() < 2e-3,
            "{a} {e}: {least}"
        );
        assert!(
            (most / (a * (1.0 + e)) - 1.0).abs() < 2e-3,
            "{a} {e}: {most}"
        );
        let found = orbit.shape();
        assert!((found.semi_major / a - 1.0).abs() < 2e-3, "{found:?}");
        assert!((found.eccentricity - e).abs() < 2e-3, "{found:?}");
    }
}

#[test]
fn an_orbit_too_near_to_turn_is_not_one() {
    let shape = OrbitShape {
        semi_major: 6.0,
        eccentricity: 0.6,
    };
    assert!(BinaryOrbit::eccentric(nu(), shape, PostNewtonian::ALL).is_none());
}

#[test]
fn an_eccentric_pair_grows_rounder_and_closer_until_it_merges() {
    let shape = OrbitShape {
        semi_major: 14.0,
        eccentricity: 0.4,
    };
    let mut orbit = BinaryOrbit::eccentric(nu(), shape, PostNewtonian::ALL).unwrap();
    let (mut time, mut turned) = (0.0, 0.0);
    let mut last = orbit.shape();
    while !orbit.has_ended() {
        let (next, went) = orbit.advance(5.0, 1.0e-3, PostNewtonian::ALL);
        turned += orbit.separation.angle_between(next.separation);
        time += went;
        orbit = next;
        let now = orbit.shape();
        assert!(now.semi_major < last.semi_major * 1.02, "{now:?} {last:?}");
        last = now;
        assert!(time < 1.0e4);
    }
    println!(
        "e 0.4: {time:.0} M, {:.1} turns, at the end {last:?}",
        turned / TAU
    );
    assert!(last.eccentricity < 0.4);
    assert!(last.semi_major < 9.0, "{last:?}");
    // It radiates faster than a circle of the same size, as most of it goes out while they are near.
    let circle = BinaryOrbit::circular(nu(), 14.0, PostNewtonian::ALL)
        .advance(1.0e4, 1.0e-3, PostNewtonian::ALL)
        .1;
    println!("circle: {circle:.0} M");
    assert!(time < 0.8 * circle, "{time} {circle}");
}
