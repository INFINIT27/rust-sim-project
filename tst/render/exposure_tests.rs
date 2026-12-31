//! Unit tests for the [`crate::render::exposure`] module.

use super::*;
use crate::projects::interstellar::catalog::ExperimentId;
use bevy::math::DVec3;

#[test]
fn white_paper_is_as_bright_at_every_planet() {
    let scene = ExperimentId::SolarSystem.build(42).scene;
    for units in [57.9_f64, 149.6, 778.6, 4_495.0] {
        let place = DVec3::new(0.0, 0.0, units)
            + scene
                .iter()
                .find(|(_, p)| p.is_luminous())
                .unwrap()
                .1
                .body
                .center();
        let lux = starlight_lux(&scene, place);
        let ev100 = exposure_ev100(lux).unwrap();
        // What Bevy makes of the light paper sends back.
        let drawn = lux / std::f32::consts::PI * Exposure { ev100 }.exposure();
        assert!(
            (drawn - EXPOSURE_WHITE).abs() < 1e-3 * EXPOSURE_WHITE,
            "{units}: {drawn}"
        );
    }
}

#[test]
fn the_earth_gets_full_sunlight() {
    let experiment = ExperimentId::SolarSystem.build(42);
    let earth = experiment
        .names
        .0
        .iter()
        .find(|(_, n)| *n == "Earth")
        .unwrap()
        .0;
    let place = experiment.scene.get(earth).unwrap().body.center();
    let lux = starlight_lux(&experiment.scene, place);
    assert!((lux / 120_000.0 - 1.0).abs() < 0.02, "{lux}");
}

#[test]
fn no_star_no_change() {
    let scene = ExperimentId::Jovian.build(42).scene;
    assert_eq!(starlight_lux(&scene, DVec3::ONE), 0.0);
    assert_eq!(exposure_ev100(0.0), None);
    assert_eq!(exposure_ev100(f32::INFINITY), None);
}

#[test]
fn the_camera_is_set_for_what_it_looks_at() {
    let experiment = ExperimentId::SolarSystem.build(42);
    let scene = &experiment.scene;
    let body = |name: &str| {
        let id = experiment
            .names
            .0
            .iter()
            .find(|(_, n)| *n == name)
            .unwrap()
            .0;
        scene.get(id).unwrap().body.clone()
    };
    for name in ["Mercury", "Earth", "Neptune"] {
        let Body::Sphere { radius, .. } = body(name) else {
            panic!("not a ball")
        };
        let place = body(name).center();
        let close = exposure_at(scene, place + DVec3::Y * 5.0 * f64::from(radius)).unwrap();
        let its_own = exposure_ev100(starlight_lux(scene, place)).unwrap();
        assert!((close - its_own).abs() < 0.01, "{name}: {close} {its_own}");
    }
    // Near the star but not looking at a body, the light at the camera; from above them all, Bevy's.
    let between = DVec3::Y * 100.0;
    let there = exposure_ev100(starlight_lux(scene, between)).unwrap();
    assert!(there > EXPOSURE_FAR_EV100);
    assert!((exposure_at(scene, between).unwrap() - there).abs() < 0.01);
    let far = exposure_at(scene, DVec3::Y * 3_000.0).unwrap();
    assert_eq!(far, EXPOSURE_FAR_EV100);
    assert_eq!(
        exposure_at(&ExperimentId::Jovian.build(42).scene, DVec3::Y),
        None
    );
}

/// What no star lights is as faint beside what one does at every planet, however far the camera has
/// opened, and is left off where an experiment has none.
#[test]
fn a_night_side_is_as_dark_at_every_planet() {
    for ev100 in [EXPOSURE_FAR_EV100, 7.4, 14.0] {
        let drawn = fill_light(ev100) * Exposure { ev100 }.exposure();
        assert!((drawn / EXPOSURE_WHITE - EXPOSURE_FILL).abs() < 1e-6);
    }
    for (first, kept) in [(80.0, false), (0.0, true)] {
        let mut app = App::new();
        app.insert_resource(ExperimentId::SolarSystem.build(42).scene)
            .insert_resource(AmbientLight {
                brightness: first,
                ..Default::default()
            })
            .add_plugins(ExposurePlugin);
        app.world_mut()
            .spawn((Transform::from_xyz(0.0, 3_000.0, 0.0), Camera3d::default()));
        app.update();
        let now = app.world().resource::<AmbientLight>().brightness;
        assert_eq!(now == first, kept, "{first} became {now}");
    }
}
