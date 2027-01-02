//! Tests for [`crate::physics_utils::dimensions::orbits`].

use super::*;
use crate::physics_utils::plasma::proved::holds;

#[test]
fn the_formulas_are_the_ones_proved_of() {
    holds("dim_pull", pull(7.0, 1.5, 5).unwrap());
    holds("dim_net_three", net_outward(7.0, 2.0, 2.5, 3).unwrap());
    holds("dim_net_five", net_outward(7.0, 2.0, 2.5, 5).unwrap());
    holds("dim_energy_three", circle_energy(3).unwrap());
    holds("dim_energy_six", circle_energy(6).unwrap());
}

/// Run a body from `r = 1` at `speed` times a circle's, and give the nearest and the furthest it went, stopping at `0.1` and `10`, and the time between its first two furthest places.
fn run(space: u32, speed: f64) -> (f64, f64, Option<f64>) {
    let step = 1.0e-3;
    let slope = |s: [f64; 4]| {
        let r = s[0].hypot(s[1]);
        let g = -pull(1.0, r, space).unwrap() / r;
        [s[2], s[3], g * s[0], g * s[1]]
    };
    let along = |s: [f64; 4], d: [f64; 4], h: f64| std::array::from_fn(|i| s[i] + h * d[i]);
    let mut s = [1.0, 0.0, 0.0, speed];
    let (mut near, mut far, mut last, mut rising, mut tops) =
        (1.0_f64, 1.0_f64, 1.0, false, Vec::new());
    for i in 0..100_000 {
        let a = slope(s);
        let b = slope(along(s, a, step / 2.0));
        let c = slope(along(s, b, step / 2.0));
        let d = slope(along(s, c, step));
        s = std::array::from_fn(|k| s[k] + step / 6.0 * (a[k] + 2.0 * b[k] + 2.0 * c[k] + d[k]));
        let r = s[0].hypot(s[1]);
        (near, far) = (near.min(r), far.max(r));
        if rising && r < last {
            tops.push(f64::from(i) * step);
        }
        (rising, last) = (r > last, r);
        if !(0.1..=10.0).contains(&r) {
            break;
        }
    }
    (near, far, tops.get(1).map(|t| t - tops[0]))
}

/// Followed step by step, with none of the formulas for it: a hundredth off a circle's speed is nothing in two dimensions or three, and the end of the orbit in four or five.
#[test]
fn a_nudged_planet_stays_in_three_dimensions_and_is_lost_in_more() {
    for space in [2, 3] {
        for speed in [0.99, 1.01] {
            let (near, far, _) = run(space, speed);
            assert!(near > 0.95 && far < 1.05, "{space}: {near} to {far}");
        }
    }
    for space in [4, 5] {
        assert!(run(space, 0.99).0 < 0.1, "{space} dimensions: it falls in");
        assert!(run(space, 1.01).1 > 10.0, "{space} dimensions: it is off");
    }
}

/// The wobble's own time is that of `√(4 - n)`: in three dimensions once a turn, so that an ellipse closes.
#[test]
fn a_nudged_planet_wobbles_as_often_as_is_said() {
    for space in [2, 3] {
        let took = run(space, 1.001).2.unwrap();
        let said = 2.0 * std::f64::consts::PI / wobble_squared(space).sqrt();
        assert!(
            (took / said - 1.0).abs() < 5.0e-3,
            "{space}: {took} for {said}"
        );
    }
}

/// `4 - n` is the slope of the push at the circle, in units of the turning squared.
#[test]
fn the_wobble_is_the_slope_of_the_push() {
    for space in 1..=9 {
        let (circle, h) = (1.7, 1.0e-5);
        let slope = (net_outward(3.0, circle, circle + h, space).unwrap()
            - net_outward(3.0, circle, circle - h, space).unwrap())
            / (2.0 * h);
        let turning_squared = pull(3.0, circle, space).unwrap() / circle;
        assert!(
            (-slope / turning_squared - wobble_squared(space)).abs() < 1.0e-6,
            "{space}"
        );
    }
}

#[test]
fn a_question_with_no_answer_has_none() {
    assert_eq!(pull(1.0, 0.0, 3), None);
    assert_eq!(pull(-1.0, 1.0, 3), None);
    assert_eq!(pull(1.0, 1.0, 0), None);
    assert_eq!(net_outward(1.0, f64::NAN, 1.0, 3), None);
    assert_eq!(circle_energy(2), None);
}
