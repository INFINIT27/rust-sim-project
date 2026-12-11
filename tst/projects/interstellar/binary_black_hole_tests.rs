//! Tests for [`crate::projects::interstellar::binary_black_hole`], `#[path]`-included into it.

use super::*;
use crate::physics_utils::relativity::binary::ISCO_FREQUENCY;

#[test]
fn the_scene_is_two_holes_on_their_orbit() {
    let experiment = binary_black_hole();
    let scene = &experiment.scene;
    assert!(experiment.spec.is_valid());
    assert_eq!(experiment.spec.id, ExperimentId::BinaryBlackHole);
    assert_eq!(scene.props.len(), 2);
    assert_eq!(scene.gravity_model, GravityModel::Schwarzschild);
    let binary = scene.binary.as_ref().unwrap();
    let (heavy, light) = (
        scene.get(binary.heavy).unwrap(),
        scene.get(binary.light).unwrap(),
    );
    for hole in [heavy, light] {
        assert!(hole.absorbs && !hole.immovable && hole.is_valid());
    }
    assert!((f64::from(light.mass_kg / heavy.mass_kg) - BINARY_MASS_RATIO).abs() < 1e-6);
    // As far apart as asked, in total masses, and placed where the orbit says.
    let apart = heavy.body.center().distance(light.body.center()) / binary.units_per_mass();
    assert!((apart - BINARY_START_SEPARATION_M).abs() < 1e-9);
    let [(at_heavy, _), (at_light, _)] = binary.states();
    assert!(heavy.body.center().distance(at_heavy) < 1e-9);
    assert!(light.body.center().distance(at_light) < 1e-9);
    assert!(binary.orbit.frequency() < ISCO_FREQUENCY);
    assert_eq!(experiment.names.label(binary.heavy), HEAVY_HOLE_NAME);
}

#[test]
fn the_holes_do_not_touch_before_the_merger() {
    // At the end of the inspiral (about six total masses apart) the horizons, `2m₁ + 2m₂ = 2M`,
    // are still well apart.
    let experiment = binary_black_hole();
    let binary = experiment.scene.binary.as_ref().unwrap();
    let horizons: f32 = experiment
        .scene
        .props
        .iter()
        .map(|prop| match prop.body {
            Body::Sphere { radius, .. } => radius,
            _ => 0.0,
        })
        .sum();
    assert!(f64::from(horizons) < 2.01 * binary.units_per_mass());
}
