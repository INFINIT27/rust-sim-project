//! `experiment_10` — two black holes of similar mass spiralling together until they merge.
//!
//! A fictional supermassive pair: the heavier hole has Sgr A*'s mass ([`BINARY_HEAVY_MASS_KG`]),
//! the lighter [`BINARY_MASS_RATIO`] of it, and neither spins. They start
//! [`BINARY_START_SEPARATION_M`] total masses apart on a quasi-circular orbit, or an eccentric one ([`BinarySettings`]), in the horizontal
//! plane, counter-clockwise seen from above, and close as they radiate gravitational waves: the
//! post-Newtonian orbit of [`crate::physics_utils::relativity::binary`], driven in the scene by
//! [`crate::core::binary`]. At the end of the inspiral they become one spinning hole, and the scene
//! goes on as `experiment_6`'s does, under its Kerr gravity.
//!
//! Each hole is drawn, and captures, at its horizon, `2Gm/c²`, as neither spins.
//!
//! # What is not here yet
//!
//! The holes are drawn as dark spheres, lit by the scene's general light so their outlines show;
//! the ray-marched view of the two together, and their circumbinary disc, are to come (see
//! `notes.md`). After the merger the single hole's ray-marched view and disc take over, as in
//! `experiment_6`.

use crate::core::binary::{horizon_units, BinaryHoles};
use crate::core::integrator::GravityModel;
use crate::core::scene::{Aabb, Body, DVec3, Pose, Prop, Quat, Scene, Vec3};
use crate::physics_utils::relativity::binary::{
    mass_fractions, symmetric_mass_ratio, BinaryOrbit, OrbitShape, PostNewtonian,
};
use crate::projects::interstellar::catalog::{BodyNames, Experiment, ExperimentId, ExperimentSpec};
use crate::projects::interstellar::constants::{
    BINARY_CAMERA_OFFSET_UNITS, BINARY_ECCENTRICITY_RANGE, BINARY_FRAMED_RADIUS_UNITS,
    BINARY_HEAVY_MASS_KG, BINARY_MASS_RATIO, BINARY_START_SEPARATION_M, BINARY_TIME_SCALE,
    BINARY_TRAIL_LENGTH_UNITS, BLACK_HOLE_BOUNDS_EXTENT_UNITS, BLACK_HOLE_SOFTENING_UNITS,
    DEFAULT_RANDOM_SEED, SGR_A_STAR_COLOR,
};

/// The name the heavier hole is shown under; it keeps it as the remnant.
pub const HEAVY_HOLE_NAME: &str = "Hole A";

/// The name the lighter hole is shown under.
pub const LIGHT_HOLE_NAME: &str = "Hole B";

/// How the pair starts, as set in `config/binary.toml` and the menu. As shipped, on a circle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BinarySettings {
    /// How far from round its orbit is: see [`BinaryOrbit::eccentric`]. Within [`BINARY_ECCENTRICITY_RANGE`].
    pub eccentricity: f64,
}

impl BinarySettings {
    /// Whether its orbit is one that is offered: `Err` names what is not.
    pub fn check(&self) -> Result<(), String> {
        let (low, high) = BINARY_ECCENTRICITY_RANGE;
        if (low..=high).contains(&self.eccentricity) {
            Ok(())
        } else {
            Err(format!(
                "`eccentricity` must be from {low} to {high}, got {}",
                self.eccentricity
            ))
        }
    }
}

/// `experiment_10`: see the module docs.
pub fn binary_black_hole() -> Experiment {
    let extent = BLACK_HOLE_BOUNDS_EXTENT_UNITS;
    let mut scene = Scene::empty(Aabb {
        min: Vec3::splat(-extent),
        max: Vec3::splat(extent),
    });
    scene.softening_units = BLACK_HOLE_SOFTENING_UNITS;
    scene.gravity_model = GravityModel::Schwarzschild;

    let nu = symmetric_mass_ratio(BINARY_MASS_RATIO);
    let total_mass_kg = BINARY_HEAVY_MASS_KG * (1.0 + BINARY_MASS_RATIO);
    let (heavy_fraction, light_fraction) = mass_fractions(nu);
    let hole = |mass_kg: f64| {
        let horizon = horizon_units(mass_kg, 0.0).expect("a positive mass is a valid hole");
        Prop::absorbing(
            Body::Sphere {
                pose: Pose {
                    position: DVec3::ZERO,
                    rotation: Quat::IDENTITY,
                },
                radius: horizon as f32,
                color: SGR_A_STAR_COLOR,
            },
            DVec3::ZERO,
            mass_kg as f32,
        )
    };
    let heavy = scene.add(hole(heavy_fraction * total_mass_kg));
    let light = scene.add(hole(light_fraction * total_mass_kg));
    let binary = BinaryHoles {
        heavy,
        light,
        total_mass_kg,
        centre_units: DVec3::ZERO,
        start: OrbitShape {
            semi_major: BINARY_START_SEPARATION_M,
            eccentricity: 0.0,
        },
        orbit: BinaryOrbit::circular(nu, BINARY_START_SEPARATION_M, PostNewtonian::ALL),
    };
    binary.place(&mut scene);
    scene.binary = Some(binary);

    let mut names = BodyNames::default();
    names.insert(heavy, HEAVY_HOLE_NAME);
    names.insert(light, LIGHT_HOLE_NAME);

    Experiment {
        scene,
        spec: ExperimentSpec {
            id: ExperimentId::BinaryBlackHole,
            seed: DEFAULT_RANDOM_SEED,
            time_scale: BINARY_TIME_SCALE,
            camera_position_units: BINARY_CAMERA_OFFSET_UNITS,
            camera_target_units: Vec3::ZERO,
            framed_radius_units: BINARY_FRAMED_RADIUS_UNITS,
            trail_length_units: Some(BINARY_TRAIL_LENGTH_UNITS),
            // The fleet launches from Earth, and there is no Earth here.
            launches: false,
            // Until the pair is ray-marched, the scene's light shows the dark holes' outlines.
            general_lighting: true,
        },
        names,
    }
}

#[cfg(test)]
#[path = "../../../tst/projects/interstellar/binary_black_hole_tests.rs"]
mod tests;
