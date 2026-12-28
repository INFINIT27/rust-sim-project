//! Tests for [`crate::core::binary`], `#[path]`-included into it: the orbit moves the two holes,
//! everything else falls under them, and at the end of the inspiral they become one.

use super::*;
use crate::core::scene::{Aabb, Color, Pose, Prop, Quat, Vec3};
use crate::physics_utils::relativity::binary::{mass_fractions, symmetric_mass_ratio};

/// `2e36 kg` in all: one total mass of time is about `5 s`.
const TOTAL_MASS_KG: f64 = 2.0e36;
const MASS_RATIO: f64 = 0.8;

fn sphere(radius: f32) -> Body {
    Body::Sphere {
        pose: Pose {
            position: DVec3::ZERO,
            rotation: Quat::IDENTITY,
        },
        radius,
        color: Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        },
    }
}

/// A scene with a binary `separation` total masses apart, centred at `centre`.
fn scene(separation: f64, centre: DVec3) -> Scene {
    let mut scene = Scene::empty(Aabb {
        min: Vec3::splat(-1.0e4),
        max: Vec3::splat(1.0e4),
    });
    scene.gravity_model = GravityModel::Schwarzschild;
    scene.softening_units = 0.01;
    let nu = symmetric_mass_ratio(MASS_RATIO);
    let (heavy_fraction, light_fraction) = mass_fractions(nu);
    let mut hole = |fraction: f64| {
        let mass = fraction * TOTAL_MASS_KG;
        scene.add(Prop::absorbing(
            sphere(horizon_units(mass, 0.0).unwrap() as f32),
            DVec3::ZERO,
            mass as f32,
        ))
    };
    let (heavy, light) = (hole(heavy_fraction), hole(light_fraction));
    let binary = BinaryHoles {
        heavy,
        light,
        total_mass_kg: TOTAL_MASS_KG,
        centre_units: centre,
        start: OrbitShape {
            semi_major: separation,
            eccentricity: 0.0,
        },
        orbit: BinaryOrbit::circular(nu, separation, PostNewtonian::ALL),
    };
    binary.place(&mut scene);
    scene.binary = Some(binary);
    scene
}

fn seconds(value: f64) -> TimeStep {
    TimeStep::from_seconds(value).unwrap()
}

#[test]
fn the_orbit_moves_the_holes_about_their_centre_of_mass() {
    let centre = DVec3::new(3.0, -2.0, 1.0);
    let mut scene = scene(20.0, centre);
    let binary = scene.binary.clone().unwrap();
    let length = binary.units_per_mass();
    for _ in 0..20 {
        scene.step(seconds(30.0));
    }
    let binary = scene.binary.clone().unwrap();
    // Where the orbit says, and it has gone some way round.
    for (id, (position, velocity)) in [binary.heavy, binary.light]
        .into_iter()
        .zip(binary.states())
    {
        let prop = scene.get(id).unwrap();
        assert!(prop.body.center().distance(position) < 1e-9 * length);
        assert_eq!(prop.velocity_units_s, velocity);
    }
    assert!(binary.orbit.separation.angle_between(DVec3::X) > 0.5);
    // The centre of mass stays put.
    let weighted = scene
        .props
        .iter()
        .map(|prop| f64::from(prop.mass_kg) * prop.body.center())
        .sum::<DVec3>()
        / scene
            .props
            .iter()
            .map(|prop| f64::from(prop.mass_kg))
            .sum::<f64>();
    assert!(weighted.distance(centre) < 1e-6 * length, "{weighted}");
}

#[test]
fn the_scene_time_is_the_orbits_time() {
    let mut scene = scene(20.0, DVec3::ZERO);
    let start = scene.binary.clone().unwrap();
    for _ in 0..10 {
        scene.step(seconds(25.0));
    }
    let alone = start
        .orbit
        .advance(
            250.0 / start.seconds_per_mass(),
            BINARY_STEP_FRACTION,
            PostNewtonian::ALL,
        )
        .0;
    let stepped = scene.binary.unwrap().orbit;
    // Stepped in pieces rather than at once: the same orbit to the integrator's accuracy.
    assert!(stepped.separation.distance(alone.separation) < 1e-6);
}

#[test]
fn a_body_far_away_falls_towards_both_holes_together() {
    let mut scene = scene(20.0, DVec3::ZERO);
    let length = scene.binary.as_ref().unwrap().units_per_mass();
    let far = 2000.0 * length;
    let id = scene.add(Prop::new(sphere(0.01), DVec3::ZERO, 1.0));
    scene.get_mut(id).unwrap().body.translate(DVec3::Y * far);
    let dt = 1.0;
    scene.step(seconds(dt));
    // Newton for the two masses together, to the binary's quadrupole, `(20/2000)²`, and a few per
    // cent more: each hole's Schwarzschild pull takes the body's velocity relative to it, Galilean,
    // and the holes move at about `0.1c`, so its `v²/c²` terms add that much (see the module docs).
    let speed = scene.get(id).unwrap().velocity_units_s;
    let metres = far * crate::constants::METRES_PER_UNIT;
    let expected = GRAVITATIONAL_CONSTANT * TOTAL_MASS_KG / (metres * metres) * dt
        / crate::constants::METRES_PER_UNIT;
    let excess = speed.y / -expected - 1.0;
    assert!((0.0..0.05).contains(&excess), "{speed} {expected}");
}

#[test]
fn at_the_end_of_the_inspiral_the_holes_become_the_remnant() {
    let centre = DVec3::new(0.0, 5.0, 0.0);
    let mut scene = scene(7.0, centre);
    let binary = scene.binary.clone().unwrap();
    let mut waited = 0.0;
    while scene.binary.is_some() {
        scene.step(seconds(10.0));
        waited += 10.0;
        assert!(waited < 1.0e4, "no merger");
    }
    // When the orbit stepped by itself ends, to within the last 10 s step.
    let (_, alone) = binary
        .orbit
        .advance(1.0e6, BINARY_STEP_FRACTION, PostNewtonian::ALL);
    let alone = alone * binary.seconds_per_mass();
    assert!(
        waited >= alone && waited < alone + 10.0 + 1e-9,
        "{waited} {alone}"
    );
    // And roughly Peters's time from 7 to 6 total masses, (5/256)(7⁴ − 6⁴)/ν: the post-Newtonian
    // terms hasten the end.
    let peters = 5.0 / 256.0 * (7.0_f64.powi(4) - 6.0_f64.powi(4)) / binary.orbit.nu
        * binary.seconds_per_mass();
    assert!((waited / peters - 1.0).abs() < 0.5, "{waited} {peters}");

    assert_eq!(scene.props.len(), 1);
    assert!(scene.get(binary.light).is_none());
    let (mass_fraction, spin) = remnant(binary.orbit.nu);
    let hole = scene.get(binary.heavy).unwrap();
    assert_eq!(hole.mass_kg, (mass_fraction * TOTAL_MASS_KG) as f32);
    assert!(hole.body.center().distance(centre) < 1e-9);
    assert_eq!(hole.velocity_units_s, DVec3::ZERO);
    assert!(hole.absorbs && !hole.immovable);
    let Body::Sphere { radius, .. } = hole.body else {
        panic!("a sphere");
    };
    let horizon = horizon_units(mass_fraction * TOTAL_MASS_KG, spin).unwrap();
    assert!((f64::from(radius) / horizon - 1.0).abs() < 1e-6);
    assert_eq!(scene.gravity_model, GravityModel::Kerr { spin });
}

#[test]
fn a_spinning_horizon_is_smaller() {
    let mass = 1.0e36;
    let still = horizon_units(mass, 0.0).unwrap();
    // 2GM/c² for a hole not spinning.
    let schwarzschild = 2.0 * GRAVITATIONAL_CONSTANT * mass
        / (SPEED_OF_LIGHT_M_S * SPEED_OF_LIGHT_M_S)
        / METRES_PER_UNIT;
    assert!((still / schwarzschild - 1.0).abs() < 1e-12);
    assert!(horizon_units(mass, 0.7).unwrap() < still);
}
