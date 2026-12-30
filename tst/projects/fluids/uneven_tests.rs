//! Tests for [`crate::projects::fluids::uneven`], `#[path]`-included into it: single coils make the field of a sheet and a ripple, which is ITER's in ITER.

use super::*;
use crate::physics_utils::plasma::bent::field_t;
use crate::physics_utils::plasma::constants::ITER;

/// The ripple of `machine` with so many coils at its plasma's outer edge, and at its top.
fn at_edge(machine: &Tokamak, count: usize) -> [f64; 2] {
    let (r, a) = (machine.major_radius_m, machine.minor_radius_m);
    let coils = flat_coils(machine, count);
    [
        (r + a, 0.0),
        (r - machine.triangularity * a, machine.elongation * a),
    ]
    .map(|at| ripple(&coils, count, at))
}

#[test]
fn round_the_ring_single_coils_make_a_sheets_field() {
    // By Ampère's law, whatever their shape.
    for machine in [ITER, REACTOR_SLIM] {
        let coils = flat_coils(&machine, machine.coils);
        let r = machine.major_radius_m + 0.8 * machine.minor_radius_m;
        let mean: f64 = (0..64)
            .map(|k| {
                let (s, c) = (TAU * k as f64 / (64 * machine.coils) as f64).sin_cos();
                let [x, y, _] = field_t(&coils, [r * c, r * s, 0.3]);
                (y * c - x * s) / 64.0
            })
            .sum();
        let sheet = machine.field_t * machine.major_radius_m / r;
        assert!((mean / sheet - 1.0).abs() < 1.0e-6, "{mean} T, {sheet}");
    }
}

#[test]
fn iters_field_ripples_as_it_is_said_to_and_ours_as_we_say() {
    // "Well over 1%" at its edge without iron (Kramer et al. 2009, §II).
    let [outer, _] = at_edge(&ITER, REACTOR_COILS);
    assert!((0.0100..0.0130).contains(&outer), "{outer}");
    // Our fourth's, with the eighteen coils it had, and with what it has.
    let [outer, top] = at_edge(&REACTOR_SLIM, 18);
    println!("{outer} {top}");
    assert!((outer - 0.005).abs() < 5.0e-4 && (top - 0.018).abs() < 5.0e-4);
    let more = at_edge(&REACTOR_SLIM, REACTOR_SLIM.coils);
    println!("{more:?}");
    assert!(more[0] < 0.3 * outer && more[1] < 0.3 * top);
}

#[test]
fn its_ions_fly_in_the_field_of_its_own_coils() {
    let machine = REACTOR_SLIM;
    let plasma = Equilibrium::with_mean_pressure(machine, 2.6e5).unwrap();
    let count = machine.coils;
    let table = rippled(&plasma, 0.2, [128, 256], count);
    assert_eq!((table.layers, table.alike), (REACTOR_RIPPLE_LAYERS, count));
    let coils = flat_coils(&machine, count);
    let [wide, tall] = table.size;
    let mut worst: f64 = 0.0;
    for k in 0..REACTOR_RIPPLE_LAYERS {
        for n in (0..wide * tall).step_by(97) {
            let [out, round, up, level] = table.nodes[k * wide * tall + n];
            if level > 1.0 {
                continue;
            }
            let r = table.corner_m[0] + (n % wide) as f64 * table.spacing_m[0];
            let z = table.corner_m[1] + (n / wide) as f64 * table.spacing_m[1];
            let (s, c) = (TAU * k as f64 / (REACTOR_RIPPLE_LAYERS * count) as f64).sin_cos();
            let [x, y, high] = field_t(&coils, [r * c, r * s, z]);
            let (own_out, own_round, own_up) = plasma.field_components_t(r, z);
            let sheet = machine.field_t * machine.major_radius_m / r;
            let off = [
                f64::from(out) - own_out - (x * c + y * s),
                f64::from(round) - own_round - (y * c - x * s - sheet),
                f64::from(up) - own_up - high,
            ];
            worst = off.into_iter().fold(worst, |w, b| w.max(b.abs()));
        }
    }
    println!("{worst} T");
    // A fiftieth of the ripple at its top.
    assert!(worst < 3.0e-3, "{worst} T");
}

#[test]
fn as_many_coils_more_take_the_same_part_of_the_ripple_away() {
    // `as_many_more_take_the_same_part`, in `proofs/Reactor/Ripple.lean`, of straight legs; real coils are held to it within a tenth.
    for at in [0, 1] {
        let [few, some, many] = [12, 18, 24].map(|n| at_edge(&REACTOR_SLIM, n)[at]);
        println!("{few} {some} {many}: {}", few * many / (some * some));
        assert!(few > some && some > many);
        assert!((few * many / (some * some) - 1.0).abs() < 0.1);
    }
}
