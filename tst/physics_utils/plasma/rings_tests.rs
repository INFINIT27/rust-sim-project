//! Tests for [`crate::physics_utils::plasma::rings`], `#[path]`-included into it: a ring's field is Biot and Savart's, and the coils found for a plasma do hold it.

use super::*;
use crate::physics_utils::plasma::constants::ITER;

/// Biot and Savart's law, summed round a ring of an ampere: `(A_φ R, B_R, B_Z)`.
fn summed(radius: f64, r: f64, z: f64) -> (f64, f64, f64) {
    let count = 4000;
    let each = VACUUM_PERMEABILITY * radius * TAU / f64::from(count) / (4.0 * PI);
    (0..count)
        .map(|k| {
            let (sin, cos) = (TAU * f64::from(k) / f64::from(count)).sin_cos();
            // From the piece at (a cos, a sin, 0), which goes along (−sin, cos, 0), to (r, 0, z).
            let (x, y) = (r - radius * cos, -radius * sin);
            let far = (x * x + y * y + z * z).sqrt();
            let cube = far.powi(3);
            (
                each * cos / far * r,
                each * cos * z / cube,
                each * (-sin * y - cos * x) / cube,
            )
        })
        .fold((0.0, 0.0, 0.0), |s, o| (s.0 + o.0, s.1 + o.1, s.2 + o.2))
}

#[test]
fn a_rings_field_is_biot_and_savarts() {
    for (r, z) in [(0.3, 0.2), (2.0, 1.5), (3.4, -0.4), (6.0, 2.0), (1.0, -5.0)] {
        let (made, known) = (ring_field(3.0, r, z), summed(3.0, r, z));
        for (a, b) in [(made.0, known.0), (made.1, known.1), (made.2, known.2)] {
            assert!(
                (a / b - 1.0).abs() < 1.0e-6,
                "({r}, {z}): {made:?} {known:?}"
            );
        }
    }
    let (k, e) = elliptic(0.0);
    assert!((k - 0.5 * PI).abs() < 1.0e-14 && (e - 0.5 * PI).abs() < 1.0e-14);
}

/// ITER's coils, near enough: see `REACTOR_RINGS_SHORT_M`.
fn windings() -> Vec<Winding> {
    let ring = |r, z| Winding {
        at_m: (r, z),
        wide_m: 0.8,
        high_m: 0.9,
    };
    let module = |k: i32| Winding {
        at_m: (1.75, 2.15 * (f64::from(k) - 2.5)),
        wide_m: 0.8,
        high_m: 2.07,
    };
    [
        ring(4.0, 7.75),
        ring(8.7, 6.9),
        ring(12.0, 3.3),
        ring(12.0, -2.4),
        ring(8.7, -6.9),
        ring(4.2, -7.75),
    ]
    .into_iter()
    .chain((0..6).map(module))
    .collect()
}

#[test]
fn the_coils_found_hold_the_plasma_where_it_is_to_be() {
    let plasma = Equilibrium::with_mean_pressure(ITER, 2.8e5).unwrap();
    let all = windings();
    let held = |linked| Rings::holding(&plasma, &all, linked, &[]).unwrap();
    for linked_wb in [60.0, 0.0, -110.0] {
        let rings = held(linked_wb);
        let carried: Vec<f64> = rings.coils.iter().map(|c| c.1 * 1.0e-6).collect();
        println!("{linked_wb} Wb: off {:.4}, {carried:.1?} MA", rings.off);
        assert!(rings.off < 0.12);
        // The field inside is the plasma's own, but for its edge, where the current of ours stops as it does not in the formula.
        for (r, z) in [(6.2, 0.5), (5.2, 1.0), (7.2, -0.8), (6.0, -2.0)] {
            let (_, out, up) = rings.field((r, z));
            let (b_r, _, b_z) = plasma.field_components_t(r, z);
            assert!(
                (out - b_r).hypot(up - b_z) < 0.2,
                "({r}, {z}): {out} {up}, {b_r} {b_z}"
            );
        }
        // It neither sinks nor rises: next to what the coils push each other with, some 50 MN.
        assert!(rings.lifts_n().abs() < 3.0e6, "{}", rings.lifts_n());
        // The outer ones push it in, as they have to: against its current.
        assert!(rings.coils[2].1 + rings.coils[3].1 < 0.0);
    }
    // The solenoid swings; the outer rings stay about as they are.
    let (up, down) = (held(60.0), held(-110.0));
    let sum = |rings: &Rings| rings.coils[6..].iter().map(|c| c.1).sum::<f64>();
    assert!(sum(&up) > sum(&down) + 5.0e7);
}

#[test]
fn what_pushes_on_the_coils_comes_to_what_pushes_on_the_plasma() {
    let plasma = Equilibrium::with_mean_pressure(ITER, 2.8e5).unwrap();
    let rings = Rings::holding(&plasma, &windings(), -50.0, &[]).unwrap();
    // Every push upwards has its equal: each coil's on the rest.
    let up: Vec<f64> = (0..rings.coils.len())
        .map(|k| TAU * rings.coils[k].0.at_m.0 * rings.pushes_n_m(k).1)
        .collect();
    let all: f64 = up.iter().sum::<f64>() + rings.lifts_n();
    let largest = up.iter().fold(0.0_f64, |m, f| m.max(f.abs()));
    assert!(all.abs() < 0.03 * largest, "{all} of {largest}");
}

#[test]
fn a_ring_alone_is_pushed_outwards() {
    // `½ I² dL/dR`, by the difference of two inductances.
    let ring = Winding {
        at_m: (5.0, 0.0),
        wide_m: 0.5,
        high_m: 0.5,
    };
    let inductance = |r: f64| {
        let a = (0.25_f64 / PI).sqrt();
        VACUUM_PERMEABILITY * r * ((8.0 * r / a).ln() - 1.75)
    };
    let amps = 3.0e6;
    let slope = (inductance(5.01) - inductance(4.99)) / 0.02;
    let expected = 0.5 * amps * amps * slope / (TAU * 5.0);
    assert!((ring.bursts_n_m(amps) / expected - 1.0).abs() < 1.0e-5);
}
