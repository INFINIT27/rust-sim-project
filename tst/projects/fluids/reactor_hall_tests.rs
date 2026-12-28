//! `reactor_hall`: the pipes join, stand clear of the machine, and what is drawn in them is the power they carry.

use super::*;
use crate::physics_utils::plasma::constants::{ITER, LONG_LEG};
use crate::physics_utils::plasma::machine::Tokamak;
use crate::projects::fluids::constants::{REACTOR_LARGE, REACTOR_LARGEST, REACTOR_OWN};

fn made() -> Yield {
    Yield {
        heat_w: 600.0e6,
        electric_w: 260.0e6,
        pumps_w: 9.0e6,
        heating_w: 150.0e6,
        own_w: Some(70.0e6),
        burned_kg_s: 0.0,
        bred_kg_s: 0.0,
    }
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

#[test]
fn what_comes_to_the_transformer_is_what_leaves_it() {
    let made = made();
    let [into, taken, grid] =
        [Carries::Made, Carries::Taken, Carries::Grid].map(|c| c.watts(&made));
    assert!((into - taken - grid).abs() < 1.0);
    assert!((grid - 31.0e6).abs() < 1.0);
    assert!((Carries::Heat.watts(&made) - into - Carries::Waste.watts(&made)).abs() < 1.0);
    // Side by side, they share it.
    let all = pipes(&REACTOR_LARGE);
    for carries in [Carries::Grid, Carries::Waste] {
        let shares: f64 = all
            .iter()
            .filter(|p| p.carries == carries && p.share < 1.0)
            .map(|p| p.share)
            .sum();
        assert!((shares - 1.0).abs() < 1e-12, "{carries:?}");
    }
}

#[test]
fn as_many_streaks_pass_as_there_is_power() {
    let all = pipes(&REACTOR_LARGE);
    let (once, mut twice) = (made(), made());
    twice.heat_w *= 2.0;
    for pipe in all.iter().filter(|p| p.carries == Carries::Heat) {
        let per_m = |made| streaks_in(pipe, made).0 as f64 / pipe.path.length_m();
        let meant = once.heat_w / REACTOR_HALL_STREAK_W_M;
        let whole = 0.51 / pipe.path.length_m();
        assert!((per_m(&once) - meant).abs() < whole);
        assert!((per_m(&twice) - 2.0 * meant).abs() < whole);
    }
    // Under nought, it comes from the grid.
    let short = Yield {
        electric_w: 100.0e6,
        ..made()
    };
    let wire = all.iter().find(|p| p.carries == Carries::Grid).unwrap();
    assert!(!streaks_in(wire, &once).1 && streaks_in(wire, &short).1);
}

#[test]
fn a_streams_streaks_fill_their_room_and_none_flow_without_a_plasma() {
    let all = pipes(&REACTOR_LARGE);
    let lit = |made: Option<&Yield>, stream, room| {
        let segments = hall_streaks(&all, stream, made, room, 3.0);
        assert_eq!(
            segments.len(),
            room * REACTOR_STREAK_PIECES * SEGMENT_FLOATS
        );
        segments.iter().filter(|v| **v != 0.0).count()
    };
    for stream in Stream::ALL {
        assert_eq!(lit(None, stream, 320), 0);
        assert!(lit(Some(&made()), stream, 320) > 0, "{stream:?}");
        // With too little room there are fewer, and it holds.
        assert!(lit(Some(&made()), stream, 8) <= lit(Some(&made()), stream, 320));
    }
}

#[test]
fn each_loop_comes_back_to_where_it_set_out() {
    let all = pipes(&REACTOR_LARGE);
    let ends = |k: usize| {
        let points = all[k].path.points();
        (points[0], points[points.len() - 1])
    };
    // The salt: out of one port and into another as far out and as high.
    let (out, back) = (ends(0).0, ends(2).1);
    assert!((out[0].hypot(out[2]) - back[0].hypot(back[2])).abs() < 1e-9);
    assert_eq!(out[1], back[1]);
    // Every other end is at a nozzle of the hall, a few metres from the next pipe's start, through one of its machines.
    let gas = [3, 4, 5, 6, 7, 8];
    for (k, &pipe) in gas.iter().enumerate() {
        let next = gas[(k + 1) % gas.len()];
        let gap = apart(ends(pipe).1, ends(next).0);
        assert!(gap < 13.1, "{pipe} to {next}: {gap}");
    }
}

#[test]
fn no_pipe_meets_another_or_doubles_back() {
    for machine in [REACTOR_OWN, REACTOR_LARGE, REACTOR_LARGEST] {
        let all = pipes(&machine);
        let solid: Vec<_> = all.iter().filter(|p| p.radius_m > 0.0).collect();
        for (i, a) in solid.iter().enumerate() {
            for b in &solid[i + 1..] {
                let steps = |p: &Pipe| (p.path.length_m() / 0.1) as usize;
                let nearest = (0..=steps(a))
                    .flat_map(|k| (0..=steps(b)).map(move |j| (k, j)))
                    .map(|(k, j)| apart(a.path.at(0.1 * k as f64), b.path.at(0.1 * j as f64)))
                    .fold(f64::INFINITY, f64::min);
                // The wires fan out of one place.
                let wires = a.carries == Carries::Grid && b.carries == Carries::Grid;
                assert!(
                    wires || nearest > a.radius_m + b.radius_m,
                    "{:?} {:?}: {nearest}",
                    (a.stream, a.carries, a.path.points()[0]),
                    (b.stream, b.carries, b.path.points()[0])
                );
            }
            for w in a.path.points().windows(3) {
                let dot: f64 = (0..3)
                    .map(|i| (w[1][i] - w[0][i]) * (w[2][i] - w[1][i]))
                    .sum();
                assert!(dot > 0.0, "{:?} turns sharply at {:?}", a.stream, w[1]);
            }
        }
    }
}

#[test]
fn the_salt_carries_the_heat() {
    // ARC's, warmed by 100 K: 2.4 kJ/kg/K.
    assert!((salt_kg_s(240.0e6) - 1000.0).abs() < 1e-6);
    let twice = Tokamak {
        leg: LONG_LEG,
        ..ITER
    };
    assert_eq!(pipes(&twice).len(), pipes(&ITER).len());
}
