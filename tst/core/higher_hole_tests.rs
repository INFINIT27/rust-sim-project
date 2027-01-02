//! Tests for [`crate::core::higher_hole`], `#[path]`-included into it.

use super::*;
use crate::physics_utils::dimensions::holes::circle_turning;
use crate::projects::interstellar::higher_black_hole::horizon_units;
use crate::projects::interstellar::higher_black_hole::tests::eight_bodies;

/// A body on the circle at `start`, going at `share` of its speed.
fn on_circle(start: f64, dimensions: u32, share: f64) -> (DVec3, DVec3) {
    let speed = circle_turning(start, dimensions).unwrap() * start * share;
    (DVec3::X * start, DVec3::NEG_Z * speed)
}

/// Its energy over its rest energy, and its spin, both of which stay as they are.
fn kept((place, velocity): (DVec3, DVec3), dimensions: u32) -> (f64, f64) {
    let own = clock_rate(place, velocity, dimensions).unwrap();
    let lapse = 1.0 - place.length().powi(3 - dimensions as i32);
    (lapse / own, place.cross(velocity).length() / own)
}

fn scene(dimensions: u32) -> Scene {
    let mut scene = Scene::empty(Scene::demo().bounds);
    scene.higher_hole = Some(HigherHole::new(horizon_units(), dimensions));
    scene
}

/// Step `scene` through what light takes for `horizons`, in goes a clock faster than ours might make.
fn run(scene: &mut Scene, horizons: f64) {
    let seconds = scene.higher_hole.as_ref().unwrap().light_seconds();
    let goes = (horizons / 60.0).ceil();
    for _ in 0..goes as u32 {
        scene.step(TimeStep::from_seconds(horizons / goes * seconds).unwrap());
    }
}

#[test]
fn a_circle_comes_round_when_its_turning_says() {
    for dimensions in 4..=10 {
        let start = on_circle(4.0, dimensions, 1.0);
        let turn = std::f64::consts::TAU / circle_turning(4.0, dimensions).unwrap();
        let end = free_fall(start, 0.5 * turn, dimensions).unwrap();
        assert!(
            (end.0 + start.0).length() < 1.0e-4,
            "{dimensions}: {:?}",
            end.0
        );
    }
}

#[test]
fn a_free_fall_keeps_its_energy_and_its_spin() {
    for dimensions in 4..=10 {
        for share in [0.7, 0.99, 1.2] {
            let start = on_circle(6.0, dimensions, share);
            let Some(end) = free_fall(start, 60.0, dimensions) else {
                continue;
            };
            let ((e0, l0), (e1, l1)) = (kept(start, dimensions), kept(end, dimensions));
            assert!((e1 / e0 - 1.0).abs() < 1.0e-6, "{dimensions}: {e0} {e1}");
            assert!((l1 / l0 - 1.0).abs() < 1.0e-6, "{dimensions}: {l0} {l1}");
        }
    }
}

/// Going in short spans makes the steps short: a tenth as long and more.
#[test]
fn shorter_steps_lead_to_the_same_place() {
    for dimensions in [4, 5, 10] {
        let start = on_circle(4.0, dimensions, 1.01);
        let turn = std::f64::consts::TAU / circle_turning(4.0, 4).unwrap();
        let once = free_fall(start, turn, dimensions).unwrap();
        let mut often = start;
        let goes = 4_000;
        for _ in 0..goes {
            often = free_fall(often, turn / f64::from(goes), dimensions).unwrap();
        }
        let apart = (once.0 - often.0).length();
        println!("{dimensions}: {apart:.1e} horizons apart after a turn");
        assert!(apart < 1.0e-5, "{dimensions}: {apart}");
    }
}

/// Dropped from rest with four dimensions: the far clock's time, by the textbook integral (C. W. Misner et al., *Gravitation*, 1973, eq. 31.10 and 25.37), cut fine.
#[test]
fn a_dropped_body_takes_as_long_as_the_integral_says() {
    let (top, bottom) = (5.0_f64, 2.0_f64);
    // dt/dr = E / (f sqrt(E² - f)), E² = 1 - 1/top; with r = top - s² the top is no trouble.
    let energy = (1.0 - 1.0 / top).sqrt();
    let deep = (top - bottom).sqrt();
    let pieces = 20_000;
    let mut time = 0.0;
    for i in 0..pieces {
        let s = deep * (f64::from(i) + 0.5) / f64::from(pieces);
        let r = top - s * s;
        let f = 1.0 - 1.0 / r;
        time += energy / (f * (energy * energy - f).sqrt()) * 2.0 * s * deep / f64::from(pieces);
    }
    let end = free_fall((DVec3::Y * top, DVec3::ZERO), time, 4).unwrap();
    assert!((end.0.length() - bottom).abs() < 1.0e-4, "{}", end.0);
}

/// How far out a body released at `start` at `share` of its circle's speed comes to be, at least and at most, over `turns` of a circle there.
fn swings(start: f64, dimensions: u32, share: f64, turns: f64) -> (f64, f64) {
    let turn = std::f64::consts::TAU / circle_turning(start, dimensions).unwrap();
    let mut state = on_circle(start, dimensions, share);
    let (mut least, mut most) = (start, start);
    for _ in 0..(turns * 40.0) as u32 {
        let Some(next) = free_fall(state, turn / 40.0, dimensions) else {
            return (0.0, most);
        };
        state = next;
        least = least.min(state.0.length());
        most = most.max(state.0.length());
    }
    (least, most)
}

/// A circle disturbed a little holds past three horizons with four dimensions, and nowhere with more: proved in `proofs/Dimensions/Holes.lean`, and so the bodies here have to do.
#[test]
fn circles_hold_with_our_four_and_with_no_more() {
    for start in [4.0, 6.0, 8.0] {
        for share in [0.98, 1.02] {
            let (least, most) = swings(start, 4, share, 20.0);
            assert!(
                least > 0.65 * start && most < 1.3 * start,
                "{start}: {least} {most}"
            );
        }
        for dimensions in 5..=10 {
            assert!(swings(start, dimensions, 0.99, 4.0).0 < 0.5 * start);
            assert!(swings(start, dimensions, 1.01, 4.0).1 > 1.5 * start);
        }
    }
    assert!(swings(2.0, 4, 0.99, 20.0).0 < 1.1);
}

#[test]
fn no_body_goes_faster_than_light_or_starts_inside() {
    assert_eq!(free_fall((DVec3::X * 5.0, DVec3::Z), 1.0, 5), None);
    assert_eq!(free_fall((DVec3::X * 0.5, DVec3::ZERO), 1.0, 5), None);
    let still = (DVec3::X * 5.0, DVec3::ZERO);
    assert_eq!(free_fall(still, 0.0, 5), Some(still));
}

/// A body stepped in four directions of space, by the same law written out for them, with none of it from the code: what a body out of our space is held to.
fn fall_in_four(mut x: [f64; 4], v: [f64; 4], span: f64, steps: u32) -> [f64; 4] {
    type Four = [f64; 4];
    let dot = |a: &Four, b: &Four| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let add = |a: &Four, b: &Four, s: f64| -> Four { std::array::from_fn(|i| a[i] + s * b[i]) };
    // Five dimensions of space and time: f = 1 - 1/r².
    let f = |x: &Four| 1.0 - 1.0 / dot(x, x);
    let outward = dot(&x, &v) / dot(&x, &x).sqrt();
    let across = dot(&v, &v) - outward * outward;
    let own = (f(&x) - outward * outward / f(&x) - across).sqrt();
    let energy = f(&x) / own;
    let mut v = v.map(|v| v / own);
    let rates = |x: &Four, v: &Four| -> (Four, Four) {
        let squared = dot(x, x);
        let spin = (squared * dot(v, v) - dot(x, v).powi(2)) / squared;
        let slow = f(x) / energy;
        let pull = -(2.0 + 4.0 * spin) / (2.0 * squared * squared) * slow;
        (v.map(|v| v * slow), x.map(|x| x * pull))
    };
    let h = span / f64::from(steps);
    for _ in 0..steps {
        let (a, b) = rates(&x, &v);
        let (c, d) = rates(&add(&x, &a, 0.5 * h), &add(&v, &b, 0.5 * h));
        let (e, g) = rates(&add(&x, &c, 0.5 * h), &add(&v, &d, 0.5 * h));
        let (k, l) = rates(&add(&x, &e, h), &add(&v, &g, h));
        for i in 0..4 {
            x[i] += h / 6.0 * (a[i] + 2.0 * (c[i] + e[i]) + k[i]);
            v[i] += h / 6.0 * (b[i] + 2.0 * (d[i] + g[i]) + l[i]);
        }
    }
    x
}

/// A body out of our space is followed in its own plane. Stepped in all four directions of space, it comes to the same place.
#[test]
fn a_body_out_of_our_space_falls_as_through_four_directions() {
    let speed = circle_turning(6.0, 5).unwrap() * 6.0;
    for (place, way) in [
        // From rest, beside the hole: what a ball let go does.
        (DVec4::new(4.0, -4.0, 4.0, 1.5), DVec4::ZERO),
        // Across our space, along the hidden direction, and both.
        (
            DVec4::new(5.0, 1.0, 0.0, 3.0),
            DVec4::new(0.0, 0.3, 0.9, 0.0),
        ),
        (
            DVec4::new(6.0, 0.0, 0.0, 0.0),
            DVec4::new(0.0, 0.0, 0.0, 1.0),
        ),
        (
            DVec4::new(3.0, 2.0, -4.0, -2.0),
            DVec4::new(0.2, -0.5, 0.3, 0.7),
        ),
    ] {
        let velocity = way * speed;
        let span = 25.0;
        let wanted = fall_in_four(place.to_array(), velocity.to_array(), span, 4_000);
        let (ours, _) = free_fall_aside((place, velocity), span, 5).unwrap();
        for (ours, wanted) in ours.to_array().iter().zip(wanted) {
            assert!((ours - wanted).abs() < 1.0e-5, "{place}: {ours} {wanted}");
        }
        assert!((ours - place).length() > 0.3);
    }
}

/// Stepped many times over, as the app does, a body keeps its way along the hidden direction too.
#[test]
fn a_body_let_go_beside_the_hole_falls_out_of_our_space_and_in() {
    let mut scene = scene(5);
    scene.slide_to(1.5);
    eight_bodies(&mut scene);
    let hole = |scene: &Scene| scene.higher_hole.clone().unwrap();
    let begin = hole(&scene).shown(&scene);
    assert_eq!(begin.len(), 8);
    assert!(begin.iter().all(|body| body.place.w == 1.5));
    for _ in 0..30 {
        run(&mut scene, 1.0);
    }
    let wanted = fall_in_four(begin[0].place.to_array(), [0.0; 4], 30.0, 4_000);
    let now = hole(&scene).shown(&scene)[0].place;
    for (ours, wanted) in now.to_array().iter().zip(wanted) {
        assert!((ours - wanted).abs() < 1.0e-5, "{now}: {wanted}");
    }
    // Straight at the middle, so by as large a share along the hidden direction as along the others.
    assert!(now.w < 1.4 && (now.w / 1.5 - now.x / begin[0].place.x).abs() < 1.0e-6);
    // Our space moves on and the bodies do not.
    scene.slide_to(-2.0);
    assert_eq!(hole(&scene).slide(), -2.0);
    assert_eq!(hole(&scene).shown(&scene)[0].place, now);
    // What is put in our space now is in it there.
    let other = scene.add(scene.props[0].clone());
    assert_eq!(hole(&scene).aside(other), (-2.0, 0.0));
    scene.remove(other);
    assert_eq!(scene.props.len(), 8);
    run(&mut scene, 400.0);
    assert!(scene.props.is_empty());
}

/// With its middle in our space the hole keeps what is in our space there.
#[test]
fn what_falls_at_the_holes_middle_stays_in_our_space() {
    let mut scene = scene(7);
    eight_bodies(&mut scene);
    run(&mut scene, 100.0);
    let hole = scene.higher_hole.as_ref().unwrap();
    let shown = hole.shown(&scene);
    assert_eq!(shown.len(), 8);
    assert!(shown.iter().all(|body| body.place.w == 0.0));
    for prop in &scene.props {
        assert!(prop.is_valid());
        assert!(prop.body.center().length() > HIGHER_HOLE_SWALLOW_HORIZONS * horizon_units());
    }
}
