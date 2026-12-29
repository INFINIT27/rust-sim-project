//! Tests for [`crate::physics_utils::plasma::twisters`], `#[path]`-included into it: the coils lie on their surface and are alike, and their field without what is even is only that.

use super::*;
use crate::physics_utils::plasma::proved::holds;

/// Three parts of two round a ring of `6 m`, on a surface `2` to `2.4 m` from its middle.
const COILS: Mains = Mains {
    alike: 3,
    each: 2,
    leans: [0.02, -0.03, 0.04, 0.01, 0.1, -0.02, 0.03, -0.05, 0.015],
    amps: 4.0e6,
    pack_m: (0.3, 0.3),
    about_m: (6.0, 0.1),
    surface_m: &[2.0, 2.1, 2.2, 2.4, 2.3, 2.4, 2.2, 2.1],
};

#[test]
fn the_surface_goes_through_what_it_is_given_by() {
    for (k, out) in COILS.surface_m.iter().enumerate() {
        let u = TAU * k as f64 / 8.0 - PI;
        assert!((COILS.out_m(u) - out).abs() < 1.0e-9);
        // The same once round.
        assert!((COILS.out_m(u + TAU) - out).abs() < 1.0e-9);
    }
    // `u` is from the inner side.
    let (r, z) = COILS.on_surface_m(0.0);
    assert!((r - (6.0 - 2.3)).abs() < 1.0e-9 && (z - 0.1).abs() < 1.0e-9);
}

#[test]
fn each_part_is_the_one_before_turned_and_the_coils_lie_on_the_surface() {
    let coils = COILS.coils();
    assert_eq!((coils.len(), COILS.count()), (6, 6));
    let (s, c) = (TAU / 3.0).sin_cos();
    for k in 0..6 {
        for (p, q) in coils[k].middle.iter().zip(&coils[(k + 2) % 6].middle) {
            let turned = [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]];
            for i in 0..3 {
                assert!((turned[i] - q[i]).abs() < 1.0e-9);
            }
            let (r, z) = (p[0].hypot(p[1]), p[2]);
            let u = (z - 0.1).atan2(6.0 - r);
            assert!(((z - 0.1).hypot(6.0 - r) - COILS.out_m(u)).abs() < 1.0e-9);
        }
    }
}

#[test]
fn half_a_turn_about_a_line_leaves_them_as_they_are() {
    // What the steel that holds them is reckoned by: the last is the first's likeness, corner for corner the other way about.
    let on_its_line = Mains {
        about_m: (6.0, 0.0),
        ..COILS
    };
    let coils = on_its_line.coils();
    let count = coils[0].middle.len();
    for k in 0..6 {
        for (i, p) in coils[k].middle.iter().enumerate() {
            let q = coils[5 - k].middle[(count - i) % count];
            for (a, b) in [(p[0], q[0]), (p[1], -q[1]), (p[2], -q[2])] {
                assert!((a - b).abs() < 1.0e-9, "{k} {i}: {p:?} {q:?}");
            }
        }
    }
}

#[test]
fn led_aside_by_nothing_each_is_in_its_plane() {
    for (k, coil) in COILS.straight().coils().iter().enumerate() {
        for p in &coil.middle {
            let stands = TAU * (k as f64 + 0.5) / 6.0;
            assert!((p[0] * stands.sin() - p[1] * stands.cos()).abs() < 1.0e-9);
        }
    }
}

#[test]
fn nothing_even_is_left_of_their_field_and_the_rest_is_theirs() {
    let evened = Evened::new(COILS.coils(), 3, (5.2, -0.9), (6.8, 0.9));
    for (r, z) in [(5.33, 0.31), (6.0, -0.77), (6.71, 0.52), (5.2, 0.9)] {
        let count = 240;
        let (mut left, mut all) = ([0.0; 2], 0.0_f64);
        for k in 0..count {
            let (s, c) = (TAU * k as f64 / count as f64).sin_cos();
            let at = [r * c, r * s, z];
            let b = evened.field_t(at);
            let whole = field_t(evened.coils(), at);
            left[0] += (b[0] * c + b[1] * s) / count as f64;
            left[1] += b[2] / count as f64;
            all = all.max(whole[0].hypot(whole[1]).hypot(whole[2]));
            // What was taken away does not go round the ring.
            let round = |b: Place| b[1] * c - b[0] * s;
            assert!((round(b) - round(whole)).abs() < 1.0e-12);
        }
        let left = left[0].hypot(left[1]);
        assert!(left < 2.0e-3 * all, "{r} {z}: {left} of {all}");
    }
}

#[test]
fn the_twist_is_read_between_the_surfaces() {
    let line = |twist: f64, area_m2: f64| Line {
        marks: Vec::new(),
        twist,
        rough: 0.0,
        area_m2,
    };
    // Which way it winds does not matter.
    let lines = [line(-0.4, 10.0), line(-0.3, 20.0)];
    assert!((twist_at(&lines, 15.0).unwrap() - 0.35).abs() < 1.0e-12);
    assert_eq!(twist_at(&lines, 5.0), None);
    assert_eq!(twist_at(&lines, 25.0), None);
    assert_eq!(twist_at(&[], 5.0), None);
}

#[test]
fn what_holds_them_is_reckoned_as_was_proved() {
    let (out, along, up) = pushed_n(23.0, 11.7, (0.3, 0.5, 1.2));
    holds("push_out", out);
    holds("push_up", up);
    assert_eq!(along, 0.0);
    holds("between_legs", between_legs_n(238.0, 11.0, 7.3));
    holds("solid_squared", solid_m(4777.0, 600.0).powi(2));
    holds("safety_with", safety_with(4.0, 0.05));
}

#[test]
fn the_push_is_what_the_coils_own_sum_has() {
    use crate::physics_utils::plasma::bent::{pushes_n_m, BentCoil};
    // A square of 2 m, tiny in current, so that its own field does not count: at y = 0, where along the ring is y.
    let coil = BentCoil {
        middle: vec![
            [8.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 0.0, 2.0],
            [8.0, 0.5, 2.0],
        ],
        amps: 1.0,
        pack_m: (0.1, 0.1),
        faces: Vec::new(),
    };
    let all = pushes_n_m(std::slice::from_ref(&coil), 0, &|_| [0.0, 5.0, 0.0]);
    for ((a, b), push) in coil.pieces().zip(all) {
        let way = [0, 1, 2].map(|i| b[i] - a[i]);
        let long = way.iter().map(|w| w * w).sum::<f64>().sqrt();
        let (x, y, z) = pushed_n(1.0, 5.0, (way[0], way[1], way[2]));
        for (one, two) in push.iter().zip([x, y, z]) {
            assert!((one * long - two).abs() < 1.0e-5, "{push:?} {x} {y} {z}");
        }
    }
}
