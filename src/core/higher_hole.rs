//! Bodies round a black hole in a space-time of four dimensions or more: where they go.
//!
//! A scene with a [`HigherHole`] ([`Scene::higher_hole`]) is stepped by [`Scene::step`] along the exact free-fall paths of
//! [`crate::physics_utils::dimensions::holes`], in place of gravity. The hole is at the scene's middle.
//!
//! # Our space, and the hidden direction
//!
//! The hole is round in every direction of space there is, and ours has three of them. The scene is that slice, and it may lie **beside the hole's middle**, along one hidden direction ([`HigherHole::slide`]). How far along that direction each body is, is kept next to the
//! scene's own three coordinates ([`HigherHole::aside`]): one let go beside the middle falls towards it, and so out of our space.
//!
//! A free path stays in the plane it starts in, whatever the number of dimensions, so each is followed in its own plane and put back ([`free_fall_aside`]; that it comes to the same is proved in `proofs/Dimensions/Holes.lean`, and a test follows one in four directions of space).
//!
//! # What is left out
//!
//! The bodies do not pull on each other or on the hole, and they pass through each other. They give off no gravitational waves.
//!
//! # Clocks
//!
//! Time is that of a clock far away, so a body slows as it nears the horizon and never reaches it. It is taken away at [`HIGHER_HOLE_SWALLOW_HORIZONS`], where its light has all but gone out.

use std::collections::HashMap;

use bevy::math::{DVec3, DVec4};

use crate::constants::METRES_PER_UNIT;
use crate::core::constants::{
    HIGHER_HOLE_MAX_STEPS, HIGHER_HOLE_STEP_FRACTION, HIGHER_HOLE_SWALLOW_HORIZONS,
};
use crate::core::scene::{BodyId, Scene};
use crate::physics_utils::dimensions::holes::pull;
use crate::physics_utils::relativity::constants::SPEED_OF_LIGHT_M_S;
use crate::time::simulation::TimeStep;

/// A body as it is shown: see [`HigherHole::shown`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    /// Which body.
    pub id: BodyId,
    /// Where it is, in horizons from the hole's middle: `xyz` in our three directions of space, and `w` along the hidden one.
    pub place: DVec4,
}

/// The black hole a scene is round.
#[derive(Clone, Debug, PartialEq)]
pub struct HigherHole {
    /// How large its horizon is, in world units.
    pub horizon_units: f64,
    /// How many dimensions space and time have together, four or more.
    pub dimensions: u32,
    /// How far beside the hole's middle our space is, along the hidden direction, in horizons. Changed by [`Scene::slide_to`].
    slide: f64,
    /// How far along the hidden direction each body is, and how fast it goes there: in horizons, and in shares of light's speed. One that is not here is in our space, and still there.
    asides: HashMap<BodyId, (f64, f64)>,
}

impl HigherHole {
    /// A hole with nothing round it, with its middle in our space.
    pub fn new(horizon_units: f64, dimensions: u32) -> Self {
        Self {
            horizon_units,
            dimensions,
            slide: 0.0,
            asides: HashMap::new(),
        }
    }

    /// How far beside the hole's middle our space is, along the hidden direction, in horizons.
    pub fn slide(&self) -> f64 {
        self.slide
    }

    /// How far along the hidden direction the body `id` is, in horizons, and how fast it goes there, in shares of light's speed.
    pub fn aside(&self, id: BodyId) -> (f64, f64) {
        self.asides.get(&id).copied().unwrap_or((self.slide, 0.0))
    }

    /// Every body of `scene` and where it is, in the scene's order.
    pub fn shown(&self, scene: &Scene) -> Vec<Shown> {
        scene
            .iter()
            .map(|(id, prop)| {
                let place = prop.body.center() / self.horizon_units;
                Shown {
                    id,
                    place: place.extend(self.aside(id).0),
                }
            })
            .collect()
    }

    /// How long light takes to go as far as the horizon's radius, in seconds.
    pub fn light_seconds(&self) -> f64 {
        self.horizon_units * METRES_PER_UNIT / SPEED_OF_LIGHT_M_S
    }

    /// Move every body of `scene` on by `step`, and take away those the hole swallows.
    pub(crate) fn fall(&mut self, scene: &mut Scene, step: TimeStep) {
        let light = SPEED_OF_LIGHT_M_S / METRES_PER_UNIT;
        let span = step.seconds() / self.light_seconds();
        let mut swallowed = Vec::new();
        let ids: Vec<BodyId> = scene.iter().map(|(id, _)| id).collect();
        for (id, prop) in ids.into_iter().zip(&mut scene.props) {
            if prop.immovable {
                continue;
            }
            let start = prop.body.center();
            let (aside, drift) = self.aside(id);
            let state = (
                (start / self.horizon_units).extend(aside),
                (prop.velocity_units_s / light).extend(drift),
            );
            match free_fall_aside(state, span, self.dimensions) {
                Some((place, velocity)) => {
                    prop.body
                        .translate(place.truncate() * self.horizon_units - start);
                    prop.velocity_units_s = velocity.truncate() * light;
                    if (place.w, velocity.w) != (self.slide, 0.0) {
                        self.asides.insert(id, (place.w, velocity.w));
                    } else {
                        self.asides.remove(&id);
                    }
                }
                None => swallowed.push(id),
            }
        }
        for id in swallowed {
            self.asides.remove(&id);
            scene.remove(id);
        }
    }
}

/// How fast the clock of a body at `place` with velocity `velocity` runs against one far away, `dτ/dt`, or `None` at or over the speed of light.
fn clock_rate(place: DVec3, velocity: DVec3, dimensions: u32) -> Option<f64> {
    let r = place.length();
    let f = 1.0 - r.powi(3 - dimensions as i32);
    let outward = velocity.dot(place) / r;
    let across = velocity.length_squared() - outward * outward;
    let squared = f - outward * outward / f - across;
    (f > 0.0 && squared > 0.0).then(|| squared.sqrt())
}

/// Where a body at `place` with `velocity` is after `span`, falling freely: lengths in horizons, times in what light takes for one, both by a clock far away.
///
/// `None` once it is within [`HIGHER_HOLE_SWALLOW_HORIZONS`], or if it starts there or at the speed of light.
/// Its energy over its rest energy, `(1 - x) dt/dτ`, stays as it is along the path, so the far clock's time follows from the body's own.
pub fn free_fall(
    (mut place, velocity): (DVec3, DVec3),
    span: f64,
    dimensions: u32,
) -> Option<(DVec3, DVec3)> {
    let lapse = |place: DVec3| 1.0 - place.length().powi(3 - dimensions as i32);
    if place.length() <= HIGHER_HOLE_SWALLOW_HORIZONS {
        return None;
    }
    let own = clock_rate(place, velocity, dimensions)?;
    let energy = lapse(place) / own;
    let mut velocity = velocity / own;
    // The state moves by the far clock: `d/dt = (1 - x)/E d/dτ`.
    let rates = |place: DVec3, velocity: DVec3| {
        let slow = lapse(place) / energy;
        (
            velocity * slow,
            pull(place, velocity, dimensions, true) * slow,
        )
    };
    let shortest = span / f64::from(HIGHER_HOLE_MAX_STEPS);
    let mut left = span;
    while left > 0.0 {
        let step = (HIGHER_HOLE_STEP_FRACTION * place.length())
            .max(shortest)
            .min(left);
        let (a, b) = rates(place, velocity);
        let (c, d) = rates(place + 0.5 * step * a, velocity + 0.5 * step * b);
        let (e, f) = rates(place + 0.5 * step * c, velocity + 0.5 * step * d);
        let (g, h) = rates(place + step * e, velocity + step * f);
        place += step / 6.0 * (a + 2.0 * (c + e) + g);
        velocity += step / 6.0 * (b + 2.0 * (d + f) + h);
        if !place.is_finite() || place.length() <= HIGHER_HOLE_SWALLOW_HORIZONS {
            return None;
        }
        left -= step;
    }
    Some((place, velocity * (lapse(place) / energy)))
}

/// [`free_fall`] for a body that may be out of our space: `w` of its place and velocity are along the hidden direction.
///
/// It is followed in the plane of its place and its velocity, which it never leaves.
pub fn free_fall_aside(
    (place, velocity): (DVec4, DVec4),
    span: f64,
    dimensions: u32,
) -> Option<(DVec4, DVec4)> {
    if place.w == 0.0 && velocity.w == 0.0 {
        let (place, velocity) =
            free_fall((place.truncate(), velocity.truncate()), span, dimensions)?;
        return Some((place.extend(0.0), velocity.extend(0.0)));
    }
    let far = place.length();
    let out = place / far;
    let outward = velocity.dot(out);
    let rest = velocity - outward * out;
    let (across, sideways) = (rest.normalize_or_zero(), rest.length());
    let flat = (DVec3::X * far, DVec3::new(outward, sideways, 0.0));
    let (place, velocity) = free_fall(flat, span, dimensions)?;
    let back = |flat: DVec3| out * flat.x + across * flat.y;
    Some((back(place), back(velocity)))
}

impl Scene {
    /// Move our space to `slide` horizons beside the hole's middle. The bodies stay where they are, and so may be left out of it.
    pub fn slide_to(&mut self, slide: f64) {
        let ids: Vec<BodyId> = self.iter().map(|(id, _)| id).collect();
        let Some(hole) = &mut self.higher_hole else {
            return;
        };
        hole.asides = ids.into_iter().map(|id| (id, hole.aside(id))).collect();
        hole.slide = slide;
    }
}

#[cfg(test)]
#[path = "../../tst/core/higher_hole_tests.rs"]
mod tests;
