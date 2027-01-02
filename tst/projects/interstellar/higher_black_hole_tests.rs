//! Tests for [`crate::projects::interstellar::higher_black_hole`], `#[path]`-included into it.

use super::*;
use crate::constants::METRES_PER_UNIT;
use crate::core::scene::{Body, Color, Pose, Prop, Quat};
use crate::physics_utils::dimensions::holes::circle_turning;
use crate::physics_utils::relativity::constants::SPEED_OF_LIGHT_M_S;
use bevy::math::DVec3;

fn settings(dimensions: u32) -> HigherHoleSettings {
    HigherHoleSettings {
        dimensions,
        sweep: false,
        slide: 0.0,
    }
}

/// Eight bodies at rest in our space, at the corners of a cube of four horizons to each side of the hole's middle and a third of one in radius, for tests that need something there.
pub(crate) fn eight_bodies(scene: &mut Scene) {
    let horizon = horizon_units();
    for corner in 0..8 {
        let side = |bit: u32| if corner >> bit & 1 == 0 { -4.0 } else { 4.0 };
        let body = Body::Sphere {
            pose: Pose {
                position: DVec3::new(side(0), side(1), side(2)) * horizon,
                rotation: Quat::IDENTITY,
            },
            radius: (0.32 * horizon) as f32,
            color: Color {
                r: 0.3,
                g: 0.9,
                b: 0.35,
                a: 1.0,
            },
        };
        scene.add(Prop::at_rest(body, 1.0e15));
    }
}

#[test]
fn the_scene_is_a_hole_with_nothing_round_it() {
    let experiment = higher_black_hole();
    assert!(experiment.spec.is_valid() && is_higher_hole(&experiment.spec));
    let hole = experiment.scene.higher_hole.as_ref().unwrap();
    // Sgr A*'s horizon, if it did not turn: two G M / c², some 12.7 million km.
    assert!((hole.horizon_units - 12.69).abs() < 0.02);
    assert!(experiment.scene.props.is_empty());
    assert_eq!(hole.dimensions, 5);
}

/// The seconds the constants' docs quote for a circle at eight horizons.
#[test]
fn a_turn_takes_seconds_to_watch() {
    let light = horizon_units() * METRES_PER_UNIT / SPEED_OF_LIGHT_M_S;
    let turn = |dimensions| {
        std::f64::consts::TAU / circle_turning(8.0, dimensions).unwrap() * light
            / f64::from(HIGHER_HOLE_TIME_SCALE)
    };
    assert_eq!((turn(4).round(), turn(5).round()), (9.0, 17.0));
}

#[test]
fn settings_out_of_range_are_refused_and_change_nothing() {
    let good = settings(7);
    assert_eq!(good.check(), Ok(()));
    let mut scene = higher_black_hole().scene;
    let before = scene.clone();
    for bad in [
        HigherHoleSettings {
            dimensions: 3,
            ..good
        },
        HigherHoleSettings {
            dimensions: 11,
            ..good
        },
        HigherHoleSettings {
            slide: f64::NAN,
            ..good
        },
        HigherHoleSettings { slide: 3.1, ..good },
    ] {
        assert!(bad.check().is_err());
        set_hole(&mut scene, &bad);
        assert!(scene == before);
    }
}

#[test]
fn one_more_goes_through_them_all_and_back_to_ours() {
    let mut settings = HigherHoleSettings {
        slide: 1.5,
        ..settings(4)
    };
    let mut seen = Vec::new();
    for _ in 0..8 {
        seen.push(settings.dimensions);
        settings = settings.next();
    }
    assert_eq!(seen, [4, 5, 6, 7, 8, 9, 10, 4]);
    assert_eq!((settings.slide, settings.sweep), (1.5, false));
}

#[test]
fn our_space_stops_and_moves_and_needs_a_fifth_dimension() {
    // Asked for with four, it does nothing: there is nowhere to move to.
    let mut four = settings(4);
    (four.sweep, four.slide) = (true, 2.0);
    assert!(!four.can_slide());
    let mut scene = higher_black_hole().scene;
    set_hole(&mut scene, &four);
    assert_eq!(scene.higher_hole.as_ref().unwrap().slide(), 0.0);
    // The key goes on to five, and moves.
    let moving = four.stopped_or_moving(0.0);
    assert_eq!((moving.dimensions, moving.sweep), (5, true));
    let stopped = moving.stopped_or_moving(-1.25);
    assert_eq!((stopped.sweep, stopped.slide), (false, -1.25));
    assert_eq!(stopped.check(), Ok(()));
    set_hole(&mut scene, &stopped);
    assert_eq!(scene.higher_hole.as_ref().unwrap().slide(), -1.25);
    assert!(stopped.stopped_or_moving(-1.25).sweep);
}

#[test]
fn our_space_is_put_where_it_is_wanted_and_stays() {
    let moving = HigherHoleSettings {
        sweep: true,
        ..settings(6)
    };
    let at = |slide: f64| {
        let put = moving.moved_to(slide);
        assert_eq!((put.sweep, put.dimensions, put.check()), (false, 6, Ok(())));
        put.slide
    };
    assert_eq!(
        (at(-1.5), at(2.0), at(40.0), at(-40.0)),
        (-1.5, 2.0, 3.0, -3.0)
    );
    // With four there is nowhere to put it.
    assert_eq!(settings(4).moved_to(1.0), settings(4));
}
