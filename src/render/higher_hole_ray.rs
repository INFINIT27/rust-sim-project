//! The Rust twin of the ray-marcher of `experiment_15`, `assets/shaders/higher_hole.wgsl`: the `f32` arithmetic the GPU does, function for function, where it can be tested.
//!
//! Change this first, let `higher_hole_ray_tests` say whether the change is right, then make the same change in the shader. `higher_hole_view_tests::the_shader_mirrors_its_twin` checks the shader's text.
//!
//! Lengths are in horizons, with the hole in the middle. Light is followed in plain coordinates in space by [`crate::physics_utils::dimensions::holes::pull`], without the mass.
//!
//! # Four directions of space
//!
//! Places have a fourth coordinate, along one hidden direction. Our space is where it is [`slide`](RayHigherHole::slide), and an eye in our space looks along the three directions it has. Beside the hole's middle the light it sees comes from out of our space, as the hole bends it that way, and is
//! followed there. With `slide` nought light stays in our space, and the fourth coordinate stays nought.
//!
//! Our space is one whole slice of that larger space, and nothing but the eye is carried along with it. The hole, the bodies and the stars ([`crate::render::higher_hole_sky`]) are balls in all four directions, each at its own place. Nothing is drawn that would mark off a part of our space from the rest of it.

use bevy::math::{Vec3, Vec4};

use crate::render::constants::{
    HIGHER_HOLE_BODY_EDGE, HIGHER_HOLE_BODY_GLOW, HIGHER_HOLE_RAY_REACH,
};

/// The hole as the ray-marcher sees it, and the march's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHigherHole {
    /// How gravity falls off, `d - 3`: one with four dimensions.
    pub power: i32,
    /// Each step, as a share of the distance from the middle.
    pub step_fraction: f32,
    /// The most steps a ray takes.
    pub max_steps: u32,
    /// How far beside the hole's middle our space is, along the hidden direction.
    pub slide: f32,
}

/// A body as the ray-marcher sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RayBall {
    /// Where it is: `xyz` in our three directions of space, `w` along the hidden one.
    pub place: Vec4,
    /// How large.
    pub radius: f32,
}

/// What all the bodies are within: nothing outside it need be looked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayBand {
    /// The least and the most distance from the middle.
    pub out: (f32, f32),
    /// The least and the most height.
    pub up: (f32, f32),
}

impl RayBand {
    /// What `bodies` are within, their sizes counted.
    pub fn round(bodies: &[RayBall]) -> Self {
        let mut band = Self {
            out: (f32::MAX, -1.0),
            up: (f32::MAX, f32::MIN),
        };
        for body in bodies {
            let out = body.place.length();
            band.out.0 = band.out.0.min(out - body.radius);
            band.out.1 = band.out.1.max(out + body.radius);
            band.up.0 = band.up.0.min(body.place.y - body.radius);
            band.up.1 = band.up.1.max(body.place.y + body.radius);
        }
        band
    }
}

/// Where a ray's light comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LightEnd {
    /// The stars: where the light is as it leaves the hole behind, and which way it goes from there, of unit length in all four directions.
    Sky(Vec4, Vec4),
    /// The hole, or it was still going round it when the steps ran out: no light.
    Dark,
    /// A body: which, and how squarely its surface faces the light's way, nought at its edge and one in its middle.
    Body(usize, f32),
}

/// `(1 / r)^power`.
pub fn depth(hole: &RayHigherHole, r: f32) -> f32 {
    r.powi(-hole.power)
}

/// The rate at which light's velocity changes at `place`, with its spin squared `spin`: [`pull`](crate::physics_utils::dimensions::holes::pull) without the mass.
pub fn bend(hole: &RayHigherHole, place: Vec4, spin: f32) -> Vec4 {
    let squared = place.dot(place);
    let x = depth(hole, squared.sqrt());
    -place * (0.5 * (hole.power as f32 + 2.0) * x * spin / (squared * squared))
}

/// Which way light that reaches a camera standing still at `camera` in our space from `direction` goes there, in these coordinates: all in our space, as that is where the eye looks along.
///
/// Lengths outward from the hole are stretched by one over the lapse. Of a length in our space straight away from the hole's middle as it is seen there, only a part is outward when the middle is beside our space, so it is stretched by less: `1 + (1 / (1 - x) - 1) ρ² / r²`, squared, `ρ` being how far off it is in our
/// space and `r` how far off it is.
pub fn sent(hole: &RayHigherHole, camera: Vec3, direction: Vec3) -> Vec3 {
    let n = camera.normalize();
    let outward = direction.dot(n) * n;
    let here = camera.dot(camera);
    let squared = here + hole.slide * hole.slide;
    let x = depth(hole, squared.sqrt());
    outward + (direction - outward) * (1.0 + x / (1.0 - x) * here / squared).sqrt()
}

/// Twice the area light going with `v` past the middle sweeps in a unit of its path, squared: its spin.
pub fn spin(place: Vec4, v: Vec4) -> f32 {
    let across = place - v * (place.dot(v) / v.dot(v));
    across.dot(across) * v.dot(v)
}

/// How far along the way from `from` to `to`, from nought to one, a ball of `size` round the middle is met; over one if it is not. [`meets`](crate::render::wormhole_ray::meets) in four directions of space.
pub fn meets_ball(from: Vec4, to: Vec4, size: f32) -> f32 {
    let d = to - from;
    let a = d.dot(d);
    let b = from.dot(d);
    let c = from.dot(from) - size * size;
    let discriminant = b * b - a * c;
    if c < 0.0 || b >= 0.0 || discriminant < 0.0 {
        return 2.0;
    }
    let t = (-b - discriminant.sqrt()) / a;
    if t <= 1.0 {
        t
    } else {
        2.0
    }
}

/// How bright a body is where it is turned `facing` to the light's way, times its colour.
pub fn body_glow(facing: f32) -> f32 {
    HIGHER_HOLE_BODY_GLOW * (HIGHER_HOLE_BODY_EDGE + (1.0 - HIGHER_HOLE_BODY_EDGE) * facing)
}

/// Follow the light that reaches a camera at `camera` in our space from `direction` (of unit length) back to where it comes from: which, and the steps it took.
pub fn march(
    hole: &RayHigherHole,
    bodies: &[RayBall],
    band: &RayBand,
    camera: Vec3,
    direction: Vec3,
) -> (LightEnd, u32) {
    let mut x = camera.extend(hole.slide);
    if x.length() <= 1.0 {
        return (LightEnd::Dark, 0);
    }
    let mut v = sent(hole, camera, direction).extend(0.0);
    let spin = spin(x, v);
    let mut r = x.length();
    for steps in 0..hole.max_steps {
        if r > HIGHER_HOLE_RAY_REACH && x.dot(v) > 0.0 {
            return (LightEnd::Sky(x, v.normalize()), steps);
        }
        let h = hole.step_fraction * r;
        let a = bend(hole, x, spin);
        let b = bend(hole, x + 0.5 * h * v, spin);
        let c = bend(hole, x + 0.5 * h * v + 0.25 * h * h * a, spin);
        let d = bend(hole, x + h * v + 0.5 * h * h * b, spin);
        let next = x + h * v + h * h / 6.0 * (a + b + c);
        v += h / 6.0 * (a + 2.0 * (b + c) + d);
        let r_next = next.length();
        let way = next - x;

        let mut nearest = 1.5;
        let mut hit = bodies.len();
        if r.min(r_next) < band.out.1
            && r.max(r_next) > band.out.0
            && x.y.min(next.y) < band.up.1
            && x.y.max(next.y) > band.up.0
        {
            for (i, body) in bodies.iter().enumerate() {
                let along = meets_ball(x - body.place, next - body.place, body.radius);
                if along < nearest {
                    nearest = along;
                    hit = i;
                }
            }
        }
        if hit < bodies.len() {
            let out = (x + nearest * way - bodies[hit].place) / bodies[hit].radius;
            let facing = (-out.dot(way.normalize())).max(0.0);
            return (LightEnd::Body(hit, facing), steps);
        }
        if r_next <= 1.0 {
            return (LightEnd::Dark, steps);
        }
        x = next;
        r = r_next;
    }
    (LightEnd::Dark, hole.max_steps)
}

#[cfg(test)]
#[path = "../../tst/render/higher_hole_ray_tests.rs"]
mod tests;
