//! Two black holes orbiting each other in a scene: the orbit drives them, and the rest of the scene
//! falls under their pull.
//!
//! A scene with a [`BinaryHoles`] ([`Scene::binary`]) moves its two holes along the post-Newtonian
//! orbit of [`crate::physics_utils::relativity::binary`] each substep, in the orbit's own small
//! steps. The scene's integrator moves them with everything else, and the orbit then puts them back
//! where it says (`Scene::advance_binary`, straight after gravity), so what the integrator did to
//! them does not count. Their pull on everything else is the scene's
//! [`GravityModel::Schwarzschild`]: each hole's exact pull on a test particle, the two added.
//!
//! They are not held [`immovable`](crate::core::scene::Prop::immovable): an immovable prop must be
//! at rest, and the Schwarzschild pull needs each hole's velocity.
//!
//! When the inspiral ends ([`BinaryOrbit::has_ended`]), the two become one ([`merge`]): the heavier
//! hole's body stays, as the remnant, at the centre of mass and at rest (no kick is applied), with
//! the remnant's mass, spin and horizon. The lighter hole's body is removed, and the scene's
//! gravity becomes [`GravityModel::Kerr`] at the remnant's spin, about `+Y`, which is the direction
//! of the orbit's angular momentum.
//!
//! # What is left out
//!
//! The pull of everything else on the holes, and any mass they swallow: the orbit is the two holes
//! alone.
//!
//! The pull on everything else is each hole's Schwarzschild pull on a test particle, taking the
//! particle's velocity relative to the hole by subtraction, not by a Lorentz boost. The holes move
//! at about `0.1c`, so its `v²/c²` terms are a few per cent off: a body far away falls about `2%`
//! faster than Newton's law for the two masses gives
//! (`a_body_far_away_falls_towards_both_holes_together`).

use bevy::math::DVec3;

use crate::constants::METRES_PER_UNIT;
use crate::core::integrator::GravityModel;
use crate::core::scene::{Body, BodyId, Scene};
use crate::physics_utils::physics_constants::GRAVITATIONAL_CONSTANT;
use crate::physics_utils::relativity::binary::{remnant, BinaryOrbit, OrbitShape, PostNewtonian};
use crate::physics_utils::relativity::constants::SPEED_OF_LIGHT_M_S;
use crate::physics_utils::relativity::kerr::{horizon_radius, KerrBlackHole};
use crate::time::simulation::TimeStep;

/// Each step of the orbit, as a fraction of its period.
pub const BINARY_STEP_FRACTION: f64 = 1.0e-3; // ALGORITHM CONSTANT: the integrator's step

/// The two holes of a binary in a scene, and their orbit.
#[derive(Clone, Debug, PartialEq)]
pub struct BinaryHoles {
    /// The heavier hole's body, which becomes the remnant.
    pub heavy: BodyId,
    /// The lighter hole's body.
    pub light: BodyId,
    /// The two masses together, in kilograms.
    pub total_mass_kg: f64,
    /// The centre of mass, in world units; it stays where it is.
    pub centre_units: DVec3,
    /// The size and shape its orbit began with, in total masses.
    pub start: OrbitShape,
    /// The orbit, in units of the total mass.
    pub orbit: BinaryOrbit,
}

impl BinaryHoles {
    /// `GM/c²` in world units: the orbit's unit of length.
    pub fn units_per_mass(&self) -> f64 {
        GRAVITATIONAL_CONSTANT * self.total_mass_kg
            / (SPEED_OF_LIGHT_M_S * SPEED_OF_LIGHT_M_S)
            / METRES_PER_UNIT
    }

    /// `GM/c³` in seconds: the orbit's unit of time.
    pub fn seconds_per_mass(&self) -> f64 {
        GRAVITATIONAL_CONSTANT * self.total_mass_kg / SPEED_OF_LIGHT_M_S.powi(3)
    }

    /// Where each hole is and how fast it moves, in world units: `[(heavy), (light)]`, each
    /// `(position, velocity)`.
    pub fn states(&self) -> [(DVec3, DVec3); 2] {
        let length = self.units_per_mass();
        let speed = SPEED_OF_LIGHT_M_S / METRES_PER_UNIT;
        let (x1, x2) = self.orbit.positions();
        let (v1, v2) = self.orbit.velocities();
        [
            (self.centre_units + length * x1, speed * v1),
            (self.centre_units + length * x2, speed * v2),
        ]
    }

    /// Begin the inspiral again, on an orbit of `start`. `false`, and nothing changes, if there is no such orbit.
    pub fn restart(&mut self, start: OrbitShape) -> bool {
        let orbit = BinaryOrbit::eccentric(self.orbit.nu, start, PostNewtonian::ALL);
        if let Some(orbit) = orbit {
            self.start = start;
            self.orbit = orbit;
        }
        orbit.is_some()
    }

    /// Put the two holes' bodies where the orbit says.
    pub fn place(&self, scene: &mut Scene) {
        for (id, (position, velocity)) in [self.heavy, self.light].into_iter().zip(self.states()) {
            if let Some(prop) = scene.get_mut(id) {
                let moved = position - prop.body.center();
                prop.body.translate(moved);
                prop.velocity_units_s = velocity;
            }
        }
    }

    /// Advance the orbit by `substep` and move the holes; merge them if the inspiral ends.
    ///
    /// # Returns
    ///
    /// `true` if they merged, and the scene has no binary any more.
    pub(crate) fn advance(&mut self, scene: &mut Scene, substep: TimeStep) -> bool {
        let duration = substep.seconds() / self.seconds_per_mass();
        let (orbit, _) = self
            .orbit
            .advance(duration, BINARY_STEP_FRACTION, PostNewtonian::ALL);
        self.orbit = orbit;
        if orbit.has_ended() {
            merge(self, scene);
            return true;
        }
        self.place(scene);
        false
    }
}

/// The horizon's equatorial radius, `√(r₊² + a²) GM/c²`, in world units, of a hole of `mass_kg`
/// and spin `spin`; `None` for an invalid hole.
pub fn horizon_units(mass_kg: f64, spin: f64) -> Option<f64> {
    let hole = KerrBlackHole::new(mass_kg, spin)?;
    let r_plus = horizon_radius(spin)?;
    Some((r_plus * r_plus + spin * spin).sqrt() * hole.gravitational_radius_m() / METRES_PER_UNIT)
}

/// Make the binary's two holes one: see the module docs.
pub fn merge(binary: &BinaryHoles, scene: &mut Scene) {
    let (mass_fraction, spin) = remnant(binary.orbit.nu);
    let mass_kg = mass_fraction * binary.total_mass_kg;
    scene.remove(binary.light);
    if let Some(prop) = scene.get_mut(binary.heavy) {
        let moved = binary.centre_units - prop.body.center();
        prop.body.translate(moved);
        prop.velocity_units_s = DVec3::ZERO;
        prop.mass_kg = mass_kg as f32;
        if let (Body::Sphere { radius, .. }, Some(horizon)) =
            (&mut prop.body, horizon_units(mass_kg, spin))
        {
            *radius = horizon as f32;
        }
    }
    scene.gravity_model = GravityModel::Kerr { spin };
}

impl Scene {
    /// One substep of the binary, if this scene has one: the holes moved along their orbit, or
    /// merged.
    pub(crate) fn advance_binary(&mut self, substep: TimeStep) {
        if let Some(mut binary) = self.binary.take() {
            if !binary.advance(self, substep) {
                self.binary = Some(binary);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tst/core/binary_tests.rs"]
mod tests;
