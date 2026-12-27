//! Tests for [`crate::physics_utils::plasma::equilibrium`].
//!
//! Compiled into `src/physics_utils/plasma/equilibrium.rs` via `#[path]`.
//!
//! The paper the construction comes from could not be opened, so nothing here rests on it: the
//! solution is put back into the equation, the forces are balanced from the field itself, the
//! current is recovered by going round the plasma, and `q` by following a field line.

use super::*;
use crate::physics_utils::plasma::constants::{ITER, SPARC};

const ITER_PRESSURE_PA: f64 = 2.6e5;

fn iter() -> Equilibrium {
    Equilibrium::with_mean_pressure(ITER, ITER_PRESSURE_PA).unwrap()
}

#[test]
fn every_term_solves_the_equation() {
    for (x, y) in [(0.7, 0.1), (1.0, 0.5), (1.3, -0.4)] {
        for (i, terms) in HOMOGENEOUS.iter().enumerate() {
            let j = jet(terms, x, y);
            let left = j.xx - j.x / x + j.yy;
            assert!(left.abs() < 1.0e-11, "term {i} at ({x}, {y}): {left}");
        }
        for split in [-1.0, 0.0, 0.7] {
            let e = Equilibrium {
                machine: ITER,
                split,
                c: [0.0; COUNT],
                scale: 1.0,
                axis: (1.0, 0.0),
                depth: 0.0,
                volume_m3: 0.0,
                mean_pressure_pa: 0.0,
            };
            let j = e.particular(x, y);
            let left = j.xx - j.x / x + j.yy;
            assert!((left - ((1.0 - split) * x * x + split)).abs() < 1.0e-12);
        }
    }
}

#[test]
fn the_derivatives_are_the_slopes() {
    let (x, y, h) = (1.13, 0.27, 1.0e-5);
    for terms in HOMOGENEOUS {
        let v = |x, y| jet(terms, x, y);
        let j = v(x, y);
        for (exact, slope) in [
            (j.x, (v(x + h, y).v - v(x - h, y).v) / (2.0 * h)),
            (j.y, (v(x, y + h).v - v(x, y - h).v) / (2.0 * h)),
            (j.xx, (v(x + h, y).x - v(x - h, y).x) / (2.0 * h)),
            (j.yy, (v(x, y + h).y - v(x, y - h).y) / (2.0 * h)),
            (j.xy, (v(x, y + h).x - v(x, y - h).x) / (2.0 * h)),
        ] {
            assert!((exact - slope).abs() < 1.0e-6 * (1.0 + exact.abs()));
        }
    }
}

#[test]
fn the_edge_is_the_d_shape_asked_for() {
    for machine in [ITER, SPARC] {
        let e = Equilibrium::new(machine, 0.0).unwrap();
        let (r0, a) = (machine.major_radius_m, machine.minor_radius_m);
        let edge = e.surface_m(1.0, 720).unwrap();
        let widest = edge.iter().map(|p| p.0).fold(f64::MIN, f64::max);
        let narrowest = edge.iter().map(|p| p.0).fold(f64::MAX, f64::min);
        let top = edge
            .iter()
            .copied()
            .max_by(|p, q| p.1.total_cmp(&q.1))
            .unwrap();
        assert!((widest - (r0 + a)).abs() < 1.0e-3 * a);
        assert!((narrowest - (r0 - a)).abs() < 1.0e-3 * a);
        assert!((top.1 - machine.elongation * a).abs() < 1.0e-3 * a);
        assert!((top.0 - (r0 - machine.triangularity * a)).abs() < 0.02 * a);
        // In between, the drawn D is followed too, but where it comes to the X-point.
        let alpha = machine.triangularity.asin();
        for i in 0..180 {
            let tau = TAU * f64::from(i) / 360.0;
            let r = r0 + a * (tau + alpha * tau.sin()).cos();
            let z = a * machine.elongation * tau.sin();
            let miss = edge
                .iter()
                .map(|p| (p.0 - r).hypot(p.1 - z))
                .fold(f64::MAX, f64::min);
            assert!(miss < 0.08 * a, "{tau}: {miss}");
        }
    }
}

/// `∇ × B` at `(R, Z)` by differences, as `(R, φ, Z)`, for a field the same all the way round.
fn curl(e: &Equilibrium, r: f64, z: f64) -> (f64, f64, f64) {
    let h = 1.0e-4;
    let b = |r, z| e.field_components_t(r, z);
    let slope = |p: f64, q: f64| (p - q) / (2.0 * h);
    let (up, down, out, inn) = (b(r, z + h), b(r, z - h), b(r + h, z), b(r - h, z));
    (
        -slope(up.1, down.1),
        slope(up.0, down.0) - slope(out.2, inn.2),
        slope((r + h) * out.1, (r - h) * inn.1) / r,
    )
}

#[test]
fn the_field_holds_the_pressure() {
    let e = iter();
    let h = 1.0e-4;
    let hardest = e.pressure_slope() * e.axis_flux() / ITER.minor_radius_m;
    for (r, z) in [(5.0, 0.3), (6.0, 1.5), (7.2, -0.8), (7.8, 0.2), (5.6, -2.4)] {
        assert!(e.contains(r, z));
        let b = e.field_components_t(r, z);
        let j = curl(&e, r, z);
        let force = [
            (j.1 * b.2 - j.2 * b.1) / VACUUM_PERMEABILITY,
            (j.2 * b.0 - j.0 * b.2) / VACUUM_PERMEABILITY,
            (j.0 * b.1 - j.1 * b.0) / VACUUM_PERMEABILITY,
        ];
        let push = [
            (e.pressure_pa(r + h, z) - e.pressure_pa(r - h, z)) / (2.0 * h),
            0.0,
            (e.pressure_pa(r, z + h) - e.pressure_pa(r, z - h)) / (2.0 * h),
        ];
        for (held, pushed) in force.iter().zip(push) {
            assert!((held - pushed).abs() < 1.0e-4 * hardest, "{held} {pushed}");
        }
        // And no field line ends: ∇·B = 0.
        let c = |r, z| e.field_components_t(r, z);
        let spread = ((r + h) * c(r + h, z).0 - (r - h) * c(r - h, z).0) / (2.0 * h * r)
            + (c(r, z + h).2 - c(r, z - h).2) / (2.0 * h);
        assert!(spread.abs() < 1.0e-6, "{spread}");
    }
}

#[test]
fn round_the_edge_the_field_adds_up_to_the_current() {
    for machine in [ITER, SPARC] {
        let e = Equilibrium::new(machine, 0.3).unwrap();
        let edge = e.surface_m(1.0, 4000).unwrap();
        let mut round = 0.0;
        for (i, p) in edge.iter().enumerate() {
            let q = edge[(i + 1) % edge.len()];
            let b = e.field_components_t(0.5 * (p.0 + q.0), 0.5 * (p.1 + q.1));
            round += b.0 * (q.0 - p.0) + b.2 * (q.1 - p.1);
        }
        // Counter-clockwise in (R, Z) is a left turn about φ.
        let current = -round / VACUUM_PERMEABILITY;
        assert!(
            (current / machine.current_a - 1.0).abs() < 5.0e-4,
            "{current}"
        );
    }
}

#[test]
fn a_field_line_winds_q_times_and_stays_on_its_surface() {
    let e = iter();
    for level in [0.3, 0.7, 0.95] {
        let (r, z) = e.surface_m(level, 8).unwrap()[0];
        let start = DVec3::new(r, z, 0.0);
        let along = |p: DVec3| e.field_t(p).normalize();
        let (mut p, h) = (start, 0.02);
        let (mut long_way, mut short_way) = (0.0_f64, 0.0_f64);
        while short_way.abs() < TAU {
            let k1 = along(p);
            let k2 = along(p + 0.5 * h * k1);
            let k3 = along(p + 0.5 * h * k2);
            let k4 = along(p + h * k3);
            let q = p + h / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
            let turn =
                |a: (f64, f64), b: (f64, f64)| (a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1);
            let flat = |p: DVec3| {
                let (r, z) = Equilibrium::cylindrical(p);
                (r - e.axis_radius_m(), z - e.axis_height_m())
            };
            long_way += turn((p.x, p.z), (q.x, q.z));
            short_way += turn(flat(p), flat(q));
            p = q;
        }
        let (r, z) = Equilibrium::cylindrical(p);
        assert!((e.normalised_flux(r, z) - level).abs() < 1.0e-6);
        let wound = (long_way / short_way).abs();
        let q = e.safety_factor(level).unwrap();
        assert!((wound / q - 1.0).abs() < 2.0e-3, "{level}: {wound} {q}");
    }
}

#[test]
fn iter_is_the_size_and_twist_published() {
    let e = iter();
    // Wikipedia's ITER infobox: 840 m³ (read 2026-12-26). This shape's is 7% less: its bottom comes to a
    // point no lower than its top.
    assert!(
        (e.volume_m3() / 840.0 - 1.0).abs() < 0.08,
        "{}",
        e.volume_m3()
    );
    // Di Siena et al., arXiv:2511.03336, Sec. II: q₉₅ about 3.
    let q95 = e.safety_factor(0.95).unwrap();
    assert!((2.5..3.5).contains(&q95), "{q95}");
    assert!(e.safety_factor(0.1).unwrap() < q95);
    assert!(e.axis_radius_m() > ITER.major_radius_m, "pushed outward");
}

#[test]
fn the_mean_pressure_is_the_one_asked_for_and_pushes_the_axis_out() {
    let mut last = 0.0;
    for pressure in [0.0, 1.0e5, 2.6e5, 4.0e5] {
        let e = Equilibrium::with_mean_pressure(ITER, pressure).unwrap();
        assert!((e.mean_pressure_pa() - pressure).abs() < 1.0);
        assert!(e.axis_radius_m() > last);
        last = e.axis_radius_m();
    }
}

#[test]
fn finer_sums_change_nothing() {
    // The volume again from the edge alone, by Pappus's theorem, with thirty times the angles.
    let e = iter();
    let edge = e.surface_m(1.0, 4000).unwrap();
    let mut volume = 0.0;
    for (i, p) in edge.iter().enumerate() {
        let q = edge[(i + 1) % edge.len()];
        volume += PI * (p.0 * p.0 + p.0 * q.0 + q.0 * q.0) / 3.0 * (q.1 - p.1);
    }
    assert!((volume / e.volume_m3() - 1.0).abs() < 5.0e-4, "{volume}");
}

#[test]
fn no_balance_is_no_answer() {
    let open = Tokamak {
        minor_radius_m: 7.0,
        ..ITER
    };
    assert!(Equilibrium::new(open, 0.0).is_none());
    assert!(Equilibrium::new(ITER, f64::NAN).is_none());
    assert!(Equilibrium::with_mean_pressure(ITER, -1.0).is_none());
    // Hundreds of times ITER's pressure is more than its current can hold.
    assert!(Equilibrium::with_mean_pressure(ITER, 1.0e8).is_none());
}

#[test]
fn a_field_line_followed_for_long_stays_on_its_surface() {
    let e = iter();
    let start = e.surface_m(0.8, 8).unwrap()[2];
    let line = e.field_line_m(start, 1.0, 0.1, 3000);
    assert_eq!(line.len(), 3000);
    assert!((line[0].z / line[0].x - 1.0_f64.tan()).abs() < 1.0e-12);
    for pair in line.windows(2) {
        assert!((pair[1].distance(pair[0]) - 0.1).abs() < 1.0e-4);
        let (r, z) = Equilibrium::cylindrical(pair[1]);
        assert!((e.normalised_flux(r, z) - 0.8).abs() < 1.0e-4);
    }
}

#[test]
fn at_the_x_point_no_field_goes_round_the_cross_section() {
    for machine in [ITER, SPARC] {
        let e = Equilibrium::new(machine, 0.3).unwrap();
        let (r, z) = e.x_point_m();
        assert!((z + machine.elongation * machine.minor_radius_m).abs() < 1.0e-12);
        let (b_r, _, b_z) = e.field_components_t(r, z);
        // Against a tesla or so round the rest of the edge.
        assert!(b_r.hypot(b_z) < 1.0e-9 * machine.field_t, "{b_r} {b_z}");
        assert!((e.normalised_flux(r, z) - 1.0).abs() < 1.0e-9);
        // A saddle: plasma above it, and out to either side none.
        let step = 0.05 * machine.minor_radius_m;
        assert!(e.contains(r, z + step));
        assert!(!e.contains(r + step, z) && !e.contains(r - step, z));
        assert!(!e.contains(r, z - step), "between the legs is not plasma");
        // The top half is the bottom's no mirror: the axis is above the middle.
        assert!(e.axis_height_m() > 0.0);
    }
}

#[test]
fn just_outside_the_edge_a_field_line_ends_down_one_leg_or_the_other() {
    for machine in [ITER, SPARC] {
        let e = Equilibrium::with_mean_pressure(machine, 2.6e5).unwrap();
        let (x_r, x_z) = e.x_point_m();
        let floor = x_z - 0.5 * machine.minor_radius_m;
        let start = e.outside_m(1.01).unwrap();
        assert_eq!(e.outside_m(1.0), None);
        let ends = [true, false].map(|forward| {
            let step = 0.005 * machine.major_radius_m;
            let line = e
                .open_line_m(start, 0.4, forward, step, 9000, |_, z| z < floor)
                .expect("it leaves the plasma");
            assert!((line[0].z / line[0].x - 0.4_f64.tan()).abs() < 1.0e-12);
            for p in &line {
                let (r, z) = Equilibrium::cylindrical(*p);
                assert!((e.normalised_flux(r, z) - 1.01).abs() < 1.0e-4);
                assert!(!e.contains(r, z));
            }
            Equilibrium::cylindrical(line[line.len() - 1]).0 - x_r
        });
        assert!(ends[0] * ends[1] < 0.0, "one each side: {ends:?}");
        // Inside there is no way out, nor to a wall never met.
        assert!(e
            .open_line_m((e.axis_radius_m(), 0.0), 0.0, true, 0.1, 100, |_, _| true)
            .is_none());
        assert!(e
            .open_line_m(start, 0.0, true, 0.1, 100, |_, _| false)
            .is_none());
    }
}
