//! Tests for [`crate::physics_utils::plasma::orbit`].
//!
//! Compiled into `src/physics_utils/plasma/orbit.rs` via `#[path]`.
//!
//! The one worth most is the last pair: the alpha particles that must heat the plasma stay in the
//! twisted field, and are lost at once from the coils' field alone.

use super::*;
use crate::physics_utils::plasma::constants::{ALPHA, DEUTERON, ITER, JOULES_PER_KEV};
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use std::f64::consts::TAU;

#[test]
fn in_an_even_field_it_circles_at_the_gyroradius_and_keeps_its_speed() {
    let field = DVec3::new(0.0, 0.0, 5.3);
    let speed = speed_m_s(DEUTERON, 10.0 * JOULES_PER_KEV);
    let period = TAU / gyrofrequency_rad_s(DEUTERON, 5.3);
    let step = period / 200.0;
    let mut ion = Particle::new(DEUTERON, DVec3::ZERO, DVec3::X * speed, step);
    let (mut low, mut high) = (0.0_f64, 0.0_f64);
    for _ in 0..20_000 {
        ion.step(step, DVec3::ZERO, field);
        let y = ion.centred_position_m(step).y;
        low = low.min(y);
        high = high.max(y);
    }
    let radius = gyroradius_m(DEUTERON, speed, 5.3);
    assert!((0.5 * (high - low) / radius - 1.0).abs() < 1.0e-3);
    // 3.9 mm: a deuteron's circle in ITER.
    assert!((radius - 3.86e-3).abs() < 0.02e-3, "{radius}");
    assert!((ion.velocity_m_s.length() / speed - 1.0).abs() < 1.0e-11);
}

#[test]
fn across_an_electric_field_it_drifts_at_e_cross_b() {
    let (electric, magnetic) = (DVec3::Y * 1.0e4, DVec3::Z * 2.0);
    let step = TAU / gyrofrequency_rad_s(DEUTERON, 2.0) / 100.0;
    let mut ion = Particle::new(DEUTERON, DVec3::ZERO, DVec3::ZERO, step);
    for _ in 0..100_000 {
        ion.step(step, electric, magnetic);
    }
    let drift = ion.position_m / (100_000.0 * step);
    let expected = electric.cross(magnetic) / magnetic.length_squared();
    assert!((drift - expected).length() < 1.0e-3 * expected.length());
}

/// Follow an alpha born at `(r, 0)` with `pitch` of its speed along the ring, for `time_s`. Returns the
/// furthest its toroidal momentum strayed (as a share of `qΨ` on the axis), and its last place, or
/// `None` where it left the plasma.
fn follow_alpha(
    e: &Equilibrium,
    field: impl Fn(DVec3) -> DVec3,
    r: f64,
    pitch: f64,
    time_s: f64,
) -> (f64, Option<DVec3>) {
    let speed = speed_m_s(ALPHA, 3_500.0 * JOULES_PER_KEV);
    let step = TAU / gyrofrequency_rad_s(ALPHA, 8.0) / 40.0;
    let across = (1.0 - pitch * pitch).sqrt();
    // At (r, 0, 0) the ring runs along −z.
    let velocity = speed * DVec3::new(0.0, across, -pitch);
    let mut alpha = Particle::new(ALPHA, DVec3::X * r, velocity, step);
    let momentum = |p: &Particle| {
        let place = p.centred_position_m(step);
        let (r, z) = Equilibrium::cylindrical(place);
        let round = (place.z * p.velocity_m_s.x - place.x * p.velocity_m_s.z) / r;
        ALPHA.mass_kg * r * round + ALPHA.charge_c * e.flux(r, z)
    };
    let (first, whole) = (momentum(&alpha), ALPHA.charge_c * e.axis_flux());
    let mut strayed = 0.0_f64;
    for _ in 0..(time_s / step) as usize {
        alpha.step(step, DVec3::ZERO, field(alpha.position_m));
        let (r, z) = Equilibrium::cylindrical(alpha.position_m);
        if !e.contains(r, z) {
            return (strayed, None);
        }
        strayed = strayed.max((momentum(&alpha) - first).abs() / whole);
    }
    assert!((alpha.velocity_m_s.length() / speed - 1.0).abs() < 1.0e-9);
    (strayed, Some(alpha.position_m))
}

#[test]
fn an_alpha_stays_in_iters_twisted_field() {
    let e = Equilibrium::with_mean_pressure(ITER, 2.6e5).unwrap();
    // One that runs round the ring, and one that the stronger field inside turns back.
    for (r, pitch) in [(6.6, 0.8), (7.0, 0.2)] {
        let (strayed, place) = follow_alpha(&e, |p| e.field_t(p), r, pitch, 2.0e-4);
        assert!(place.is_some(), "lost from {r} at {pitch}");
        // The field is the same all the way round, so this momentum is kept.
        assert!(strayed < 2.0e-3, "{strayed}");
    }
}

#[test]
fn without_the_plasmas_current_it_is_lost() {
    let e = Equilibrium::with_mean_pressure(ITER, 2.6e5).unwrap();
    let coils_only = |p: DVec3| {
        let r = p.x.hypot(p.z);
        let out = DVec3::new(p.x / r, 0.0, p.z / r);
        ITER.field_t * ITER.major_radius_m / r * DVec3::Y.cross(out)
    };
    for (r, pitch) in [(6.6, 0.8), (7.0, 0.2)] {
        let (_, place) = follow_alpha(&e, coils_only, r, pitch, 2.0e-4);
        assert!(place.is_none(), "it should drift out: {r} {pitch}");
    }
}
