//! Tests for [`crate::physics_utils::plasma::bent`], `#[path]`-included into it: coils bent every way make the field, bear the push and hold the energy that exact answers have.

use super::*;
use std::f64::consts::TAU;

/// A round coil about the axis, of `count` pieces, `up` metres over the middle.
fn round(radius_m: f64, up: f64, amps: f64, pack_m: (f64, f64), count: usize) -> BentCoil {
    // As far out as makes its area a circle's.
    let turn = TAU / count as f64;
    let out = radius_m * (turn / turn.sin()).sqrt();
    BentCoil {
        middle: (0..count)
            .map(|i| {
                let (s, c) = (turn * i as f64).sin_cos();
                [out * c, out * s, up]
            })
            .collect(),
        amps,
        pack_m,
        faces: Vec::new(),
    }
}

#[test]
fn a_square_winding_is_smoothed_as_published() {
    // Landreman et al. (2023), after eq. (13): `δ = 0.19985`.
    assert!((smoothed_m2((1.0, 1.0)) - 0.19985).abs() < 1.0e-5);
    // Much wider than it is thick: `a/(b e³)`.
    let wide = smoothed_m2((200.0, 1.0)) / 200.0;
    assert!(
        (wide / (200.0 / 3.0_f64.exp()) - 1.0).abs() < 0.02,
        "{wide}"
    );
    assert!((smoothed_m2((0.3, 0.7)) - smoothed_m2((0.7, 0.3))).abs() < 1.0e-12);
}

#[test]
fn a_rings_field_is_the_exact_one() {
    let coil = round(6.0, 0.0, 1.0e6, (0.5, 0.5), 240);
    // On its axis: `μ₀ I R² / 2 (R² + z²)^(3/2)`.
    for up in [0.0, 2.0, 7.0] {
        let exact = VACUUM_PERMEABILITY * 1.0e6 * 36.0 / (2.0 * (36.0_f64 + up * up).powf(1.5));
        let [x, y, z] = coil.field_t([0.0, 0.0, up]);
        assert!((z / exact - 1.0).abs() < 1.0e-4, "{z} {exact}");
        assert!(x.hypot(y) < 1.0e-9);
    }
    // Off it, as the elliptic integrals of `rings` have it.
    let (out, up) = (4.0, 1.5);
    let (_, radial, along) = crate::physics_utils::plasma::rings::ring_field(6.0, out, up);
    let [x, _, z] = coil.field_t([out, 0.0, up]);
    let of = |t: f64| t * 1.0e6;
    assert!((x / of(radial) - 1.0).abs() < 1.0e-3, "{x} {}", of(radial));
    assert!((z / of(along) - 1.0).abs() < 1.0e-3, "{z} {}", of(along));
}

#[test]
fn a_round_coil_pushes_itself_outwards_as_its_inductance_has_it() {
    for pack_m in [(1.2, 1.2), (0.6, 1.4)] {
        let coil = round(5.0, 0.0, 30.0e6, pack_m, 160);
        let exact = round_push_n_m(5.0, 30.0e6, pack_m);
        let pushes = pushes_n_m(std::slice::from_ref(&coil), 0, &|_| [0.0; 3]);
        for (push, (a, _)) in pushes.iter().zip(coil.pieces()) {
            let out = (push[0] * a[0] + push[1] * a[1]) / a[0].hypot(a[1]);
            assert!((out / exact - 1.0).abs() < 0.03, "{out:e} {exact:e}");
        }
    }
}

#[test]
fn what_coils_push_on_each_other_adds_up_to_nothing() {
    let coils = [
        round(5.0, 0.0, 20.0e6, (1.0, 1.0), 120),
        round(4.0, 3.0, -15.0e6, (1.0, 1.0), 120),
    ];
    let net = |k: usize| -> f64 {
        let pushes = pushes_n_m(&coils, k, &|_| [0.0; 3]);
        let each = pushes.iter().zip(coils[k].pieces());
        each.map(|(f, (a, b))| f[2] * long(less(b, a))).sum()
    };
    let (one, other) = (net(0), net(1));
    // Currents that run opposite ways push apart.
    assert!(one < 0.0 && other > 0.0, "{one:e} {other:e}");
    assert!((one / other + 1.0).abs() < 2.0e-3, "{one:e} {other:e}");
}

#[test]
fn energy_is_what_moving_a_coil_takes() {
    // The push between two rings is how fast their energy falls as they part, at the same currents: `F = I₁I₂ dM/dz`.
    let at = |up: f64| {
        [
            round(5.0, 0.0, 20.0e6, (1.0, 1.0), 120),
            round(4.0, up, 15.0e6, (1.0, 1.0), 120),
        ]
    };
    let slope = (energy_j(&at(3.05)) - energy_j(&at(2.95))) / 0.1;
    let coils = at(3.0);
    let pushes = pushes_n_m(&coils, 1, &|_| [0.0; 3]);
    let each = pushes.iter().zip(coils[1].pieces());
    let push: f64 = each.map(|(f, (a, b))| f[2] * long(less(b, a))).sum();
    // What links them is smoothed too, which matters little so far apart.
    assert!((push / slope - 1.0).abs() < 0.02, "{push:e} {slope:e}");
}

#[test]
fn twice_as_many_pieces_change_nothing() {
    let of = |count: usize| {
        let coils = [
            round(5.0, 0.0, 20.0e6, (1.1, 1.1), count),
            round(4.0, 3.0, 15.0e6, (1.1, 1.1), count),
        ];
        (energy_j(&coils), pushes_n_m(&coils, 0, &|_| [0.0; 3])[0][0])
    };
    let (few, many) = (of(120), of(240));
    assert!((few.0 / many.0 - 1.0).abs() < 2.0e-3, "{few:?} {many:?}");
    assert!((few.1 / many.1 - 1.0).abs() < 5.0e-3, "{few:?} {many:?}");
}

#[test]
fn the_most_field_in_a_straight_run_is_a_bars() {
    // A long way round, so nearly straight. A square bar's field at the middle of a side is about `μ₀ I / (4 a)` times `1.06`: by adding up its threads
    // on a grid ten times as fine, that is what is held here.
    let (side, amps) = (1.0, 20.0e6);
    let coil = round(60.0, 0.0, amps, (side, side), 720);
    let most = most_t(&[coil], 0);
    let fine = 200;
    let place = |k: usize| (k as f64 + 0.5) / fine as f64 - 0.5;
    let mut sum = 0.0;
    for a in 0..fine {
        for b in 0..fine {
            let (x, y) = (0.5 - place(a), place(b));
            sum += x / (x * x + y * y);
        }
    }
    let bar = 2.0e-7 * amps * sum / (fine * fine) as f64;
    // Its bend adds some twentieth on the inner side.
    assert!((1.0..1.2).contains(&(most / bar)), "{most} {bar}");
}
