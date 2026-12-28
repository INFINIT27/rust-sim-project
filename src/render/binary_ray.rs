//! Two black holes' light, followed one pixel at a time: the Rust twin of
//! `assets/shaders/binary_black_hole.wgsl`.
//!
//! As [`crate::render::kerr_ray`] is for one hole: the shader cannot be unit-tested, so it is written
//! here first, in `f32` like the GPU, function for function as the WGSL, and tested against the
//! `f64` reference, [`crate::physics_utils::relativity::superposed`].
//!
//! # Units and axes
//!
//! Total masses (`M = 1`, `G = c = 1`), relative to the pair's centre of mass, in Kerr–Schild axes:
//! world `(x, y, z)` is `(y, z, x)` here, as for the single hole, so the orbit (in the world's `xz`
//! plane) is in this `xy` plane and its angular momentum along `+z`.
//!
//! # The metric, and light in it
//!
//! `g = η + 2H₁ l¹l¹ + 2H₂ l²l²` with `2H = 2m/r` and `l = (1, n)` for each hole (neither spins), the
//! holes frozen where they are at the frame: see
//! [`crate::physics_utils::relativity::superposed`] for the source and its limits. With
//! `p_t = −1`, Hamilton's equations for `H = ½ g^μν p_μ p_ν`, by the closed-form inverse
//! `g^μν p_μ p_ν = p⃗·p⃗ − 1 − Q/D`, are
//!
//! - `dx/dλ = p⃗ − ½ (∂Q/∂L₁ n₁ + ∂Q/∂L₂ n₂)/D`,
//! - `dp/dλ = ½ ∇(Q/D)`,
//!
//! with `Q = f₁L₁² − 2s f₁f₂ L₁L₂ + f₂L₂²`, `D = 1 − s² f₁f₂`, `Lᵢ = 1 + nᵢ·p⃗`, `s = n₁·n₂ − 1`, and the
//! gradient from `∇fᵢ = −fᵢ nᵢ/rᵢ`, `∇(nᵢ·v) = (v − (nᵢ·v) nᵢ)/rᵢ` ([`rates`]). Derived here; the
//! tests hold it to the `f64` reference's central differences.
//!
//! # The march
//!
//! [`march`] starts the light at the camera, moving towards it along the pixel's direction
//! ([`start_momentum`]), and steps it backwards in time with RK4, each step
//! [`step_fraction`](RayBinary::step_fraction) of the distance to the nearer hole. It stops when the
//! light
//!
//! - reaches either horizon (`2m` from it), or is inside that hole's photon sphere
//!   ([`BINARY_RAY_PHOTON_SPHERE`]) still falling in: a **shadow** ([`BinaryRayEnd::Shadow`]);
//! - is past [`BINARY_RAY_SKY_M`] (or the camera's distance) and moving away: the **sky**;
//! - runs out of steps: circling at a shadow's edge, drawn as shadow.
//!
//! # The disc
//!
//! Every crossing of the orbit's plane within the circumbinary disc's outer edge is passed to
//! [`march_with`]'s `stop`; [`composite`] reads the gas texture there ([`gas_coordinates`]) for how
//! much the gas covers and how fast it moves, adds its light ([`disc_colour`]: a blackbody at the
//! redshifted thin-disc temperature, [`disc_profile`]) and lets the rest through, as the single
//! hole's disc does. See [`crate::render::binary_disc`] for the gas itself.
//!
//! # Not yet
//!
//! The holes are frozen and not boosted: in the time the light crosses the pair (tens of `M`) they
//! move by a fair part of an orbit near the merger, and their speed (up to about `0.3c`) would boost
//! their pieces of the metric. The gas is seen where it is now, not where it was when the light
//! left it.

use bevy::math::{Vec2, Vec3, Vec4};

use crate::render::constants::{
    BINARY_RAY_PHOTON_SPHERE, BINARY_RAY_SKY_M, BLACK_HOLE_EXPOSURE, KERR_RAY_MAX_STEPS,
    KERR_RAY_STEP_FRACTION,
};
use crate::render::kerr_ray::{blackbody, star_field, tone_map, OPAQUE_TRANSMITTANCE};

/// The two holes and the march's settings, as the shader's uniform holds them. Lengths in `M`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayBinary {
    /// Each hole: `xyz` where it is (Kerr–Schild axes, from the centre of mass), `w` its mass (a
    /// fraction of `M`; `0` for no hole).
    pub holes: [Vec4; 2],
    /// Each step, as a fraction of the distance to the nearer hole.
    pub step_fraction: f32,
    /// The most steps one ray takes.
    pub max_steps: u32,
    /// The circumbinary disc: `x` its inner edge and `y` its outer edge (in `M`, from the centre of
    /// mass), `z` its temperature scale `T_s` in kelvin
    /// ([`temperature_scale_k`](crate::render::binary_disc::temperature_scale_k)), `w` the streams'
    /// flux ([`BINARY_DISC_STREAM_FLUX`](crate::render::constants::BINARY_DISC_STREAM_FLUX)). An
    /// outer edge of `0` is no disc.
    pub disc: Vec4,
}

impl RayBinary {
    /// The holes at `positions` with `masses`, no disc, and the default march settings.
    pub fn new(positions: [Vec3; 2], masses: [f32; 2]) -> RayBinary {
        RayBinary {
            holes: [
                positions[0].extend(masses[0]),
                positions[1].extend(masses[1]),
            ],
            step_fraction: KERR_RAY_STEP_FRACTION,
            max_steps: KERR_RAY_MAX_STEPS,
            disc: Vec4::ZERO,
        }
    }
}

/// One hole's `f = 2m/r`, `n`, and `r` at `x`.
pub fn hole_pieces(hole: Vec4, x: Vec3) -> (f32, Vec3, f32) {
    let offset = x - hole.truncate();
    let r = offset.length();
    (2.0 * hole.w / r, offset / r, r)
}

/// `(dx/dλ, dp/dλ)` for light at `x` with spatial momentum `p` (`p_t = −1`), all analytic.
pub fn rates(binary: &RayBinary, x: Vec3, p: Vec3) -> (Vec3, Vec3) {
    let (f1, n1, r1) = hole_pieces(binary.holes[0], x);
    let (f2, n2, r2) = hole_pieces(binary.holes[1], x);
    let c1 = n1.dot(p);
    let c2 = n2.dot(p);
    let l1 = 1.0 + c1;
    let l2 = 1.0 + c2;
    let cos = n1.dot(n2);
    let s = cos - 1.0;
    let d = 1.0 - s * s * f1 * f2;
    let q = f1 * l1 * l1 - 2.0 * s * f1 * f2 * l1 * l2 + f2 * l2 * l2;
    let q_l1 = 2.0 * f1 * l1 - 2.0 * s * f1 * f2 * l2;
    let q_l2 = 2.0 * f2 * l2 - 2.0 * s * f1 * f2 * l1;
    let dx = p - 0.5 * (q_l1 * n1 + q_l2 * n2) / d;

    let q_s = -2.0 * f1 * f2 * l1 * l2;
    let q_f1 = l1 * l1 - 2.0 * s * f2 * l1 * l2;
    let q_f2 = l2 * l2 - 2.0 * s * f1 * l1 * l2;
    let d_s = -2.0 * s * f1 * f2;
    let d_f1 = -s * s * f2;
    let d_f2 = -s * s * f1;
    let grad_f1 = -f1 * n1 / r1;
    let grad_f2 = -f2 * n2 / r2;
    let grad_l1 = (p - c1 * n1) / r1;
    let grad_l2 = (p - c2 * n2) / r2;
    let grad_s = (n2 - cos * n1) / r1 + (n1 - cos * n2) / r2;
    let grad_q = q_l1 * grad_l1 + q_l2 * grad_l2 + q_s * grad_s + q_f1 * grad_f1 + q_f2 * grad_f2;
    let grad_d = d_s * grad_s + d_f1 * grad_f1 + d_f2 * grad_f2;
    let dp = 0.5 * (grad_q * d - q * grad_d) / (d * d);
    (dx, dp)
}

/// `H = ½ g^μν p_μ p_ν` for `p_t = −1`: zero for light, so its size along a ray is the march's
/// error.
pub fn hamiltonian(binary: &RayBinary, x: Vec3, p: Vec3) -> f32 {
    let (f1, n1, _) = hole_pieces(binary.holes[0], x);
    let (f2, n2, _) = hole_pieces(binary.holes[1], x);
    let l1 = 1.0 + n1.dot(p);
    let l2 = 1.0 + n2.dot(p);
    let s = n1.dot(n2) - 1.0;
    let d = 1.0 - s * s * f1 * f2;
    let q = f1 * l1 * l1 - 2.0 * s * f1 * f2 * l1 * l2 + f2 * l2 * l2;
    0.5 * (p.dot(p) - 1.0 - q / d)
}

/// One RK4 step of `h` in `λ` (negative to go backwards in time).
pub fn rk4(binary: &RayBinary, x: Vec3, p: Vec3, h: f32) -> (Vec3, Vec3) {
    let (dx1, dp1) = rates(binary, x, p);
    let (dx2, dp2) = rates(binary, x + 0.5 * h * dx1, p + 0.5 * h * dp1);
    let (dx3, dp3) = rates(binary, x + 0.5 * h * dx2, p + 0.5 * h * dp2);
    let (dx4, dp4) = rates(binary, x + h * dx3, p + h * dp3);
    (
        x + h / 6.0 * (dx1 + 2.0 * dx2 + 2.0 * dx3 + dx4),
        p + h / 6.0 * (dp1 + 2.0 * dp2 + 2.0 * dp3 + dp4),
    )
}

/// The distance from `x` to the nearer hole that has a mass.
pub fn nearest(binary: &RayBinary, x: Vec3) -> f32 {
    let mut closest = f32::INFINITY;
    for hole in binary.holes {
        if hole.w > 0.0 {
            closest = closest.min((x - hole.truncate()).length());
        }
    }
    closest
}

/// `√(−g_tt) = √(1 − f₁ − f₂)` at the camera: how much a camera sitting there blueshifts what it
/// sees, against one far away. `0` where nothing can sit still.
pub fn camera_lapse(binary: &RayBinary, camera: Vec3) -> f32 {
    let f = hole_pieces(binary.holes[0], camera).0 + hole_pieces(binary.holes[1], camera).0;
    if f >= 1.0 {
        return 0.0;
    }
    (1.0 - f).sqrt()
}

/// The spatial momentum, with `p_t = −1`, of light arriving at `camera` from `direction` (the way
/// the camera looks): travelling along `n = −direction` at the speed `s` that makes it null there.
///
/// With `cᵢ = nᵢ·n`, the velocity `(1, s n)` is null where
/// `s²(1 + Σfᵢcᵢ²) + 2s Σfᵢcᵢ + (Σfᵢ − 1) = 0`; then `p_μ = g_μν (1, s n)`, rescaled to `p_t = −1`.
///
/// # Returns
///
/// `None` for a zero direction, or where light cannot move that way.
pub fn start_momentum(binary: &RayBinary, camera: Vec3, direction: Vec3) -> Option<Vec3> {
    let n = -direction.normalize_or_zero();
    if n == Vec3::ZERO {
        return None;
    }
    let (f1, n1, _) = hole_pieces(binary.holes[0], camera);
    let (f2, n2, _) = hole_pieces(binary.holes[1], camera);
    let (c1, c2) = (n1.dot(n), n2.dot(n));
    let a = 1.0 + f1 * c1 * c1 + f2 * c2 * c2;
    let b = f1 * c1 + f2 * c2;
    let c = f1 + f2 - 1.0;
    let discriminant = b * b - a * c;
    if discriminant < 0.0 {
        return None;
    }
    let s = (-b + discriminant.sqrt()) / a;
    if s <= 0.0 || !s.is_finite() {
        return None;
    }
    let (k1, k2) = (1.0 + s * c1, 1.0 + s * c2);
    let p_t = -1.0 + f1 * k1 + f2 * k2;
    if p_t >= 0.0 {
        return None;
    }
    Some((s * n + f1 * k1 * n1 + f2 * k2 * n2) / -p_t)
}

/// The step in `λ` from `x`, where the light moves at `dx`: backwards in time,
/// [`step_fraction`](RayBinary::step_fraction) of the distance to the nearer hole.
pub fn step_length(binary: &RayBinary, x: Vec3, dx: Vec3) -> f32 {
    -binary.step_fraction * nearest(binary, x) / dx.length()
}

/// How a backward ray ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BinaryRayEnd {
    /// It fell into hole `0` or `1`.
    Shadow {
        /// Which hole.
        hole: usize,
    },
    /// It came from the sky, from `direction` (unit, pointing away from the pair).
    Sky {
        /// Where on the sky the light came from.
        direction: Vec3,
    },
    /// It was stopped at a crossing of the plane ([`march_with`]).
    Disc,
    /// It ran out of steps first: circling at a shadow's edge.
    Exhausted,
    /// No light reaches the camera from that direction.
    Invalid,
}

/// One crossing of the orbit's plane by a backward ray, within the disc's outer edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BinaryCrossing {
    /// Where, in the plane (`z = 0`).
    pub position: Vec3,
    /// The light's spatial momentum there (`p_t = −1`).
    pub momentum: Vec3,
}

/// Follow the light reaching `camera` from `direction` backwards until it falls into a hole, comes
/// from the sky, or runs out of steps. Returns how it ended and how many steps it took.
pub fn march(binary: &RayBinary, camera: Vec3, direction: Vec3) -> (BinaryRayEnd, u32) {
    march_with(binary, camera, direction, |_| false)
}

/// [`march`], calling `stop` at every crossing of the plane within the disc's outer edge, and ending
/// there ([`BinaryRayEnd::Disc`]) when it returns `true`: how [`composite`] sees through the gas.
pub fn march_with(
    binary: &RayBinary,
    camera: Vec3,
    direction: Vec3,
    mut stop: impl FnMut(&BinaryCrossing) -> bool,
) -> (BinaryRayEnd, u32) {
    let Some(mut p) = start_momentum(binary, camera, direction) else {
        return (BinaryRayEnd::Invalid, 0);
    };
    let mut x = camera;
    let escape = camera.length().max(BINARY_RAY_SKY_M) * 1.05;
    for step in 0..binary.max_steps {
        let (dx, _) = rates(binary, x, p);
        for (index, hole) in binary.holes.into_iter().enumerate() {
            if hole.w <= 0.0 {
                continue;
            }
            let offset = x - hole.truncate();
            let r = offset.length();
            if r <= 2.0 * hole.w * 1.001
                || (r <= BINARY_RAY_PHOTON_SPHERE * hole.w && offset.dot(dx) > 0.0)
            {
                return (BinaryRayEnd::Shadow { hole: index }, step);
            }
        }
        if x.length() > escape && x.dot(dx) < 0.0 {
            return (
                BinaryRayEnd::Sky {
                    direction: -dx.normalize(),
                },
                step,
            );
        }
        let h = step_length(binary, x, dx);
        let (nx, np) = rk4(binary, x, p, h);
        if x.z * nx.z < 0.0 || (nx.z == 0.0 && x.z != 0.0) {
            let t = x.z / (x.z - nx.z);
            let position = x + t * (nx - x);
            let position = Vec3::new(position.x, position.y, 0.0);
            if position.length() <= binary.disc.y {
                let crossing = BinaryCrossing {
                    position,
                    momentum: p + t * (np - p),
                };
                if stop(&crossing) {
                    return (BinaryRayEnd::Disc, step + 1);
                }
            }
        }
        (x, p) = (nx, np);
    }
    (BinaryRayEnd::Exhausted, binary.max_steps)
}

/// Where the gas texture is read for a point of the plane: `f32`
/// [`gas_coordinates`](crate::render::binary_disc::gas_coordinates).
pub fn gas_coordinates(binary: &RayBinary, position: Vec3) -> Vec2 {
    let turn = position.y.atan2(position.x) / std::f32::consts::TAU;
    let r = Vec2::new(position.x, position.y).length();
    Vec2::new(
        turn - turn.floor(),
        (r / binary.disc.y).clamp(0.0, 1.0).sqrt(),
    )
}

/// The largest value of `x³(1 − √x)`, at `x = 36/49`: the thin disc's peak flux, over `3GMṀ/8πr_in³`.
pub const PEAK_FLUX: f32 = 0.056_652_8; // ALGORITHM CONSTANT: the profile's own maximum

/// `(temperature in kelvin, flux over the disc's peak)` of the gas at radius `r` from the centre of
/// mass. In the disc, the thin disc's ([`crate::render::binary_disc`]): with `x = r_in/r`,
/// `T = T_s [x³(1 − √x)]^{1/4}` and the flux `x³(1 − √x)` over its peak. Inside the inner edge, the
/// streams: the disc's peak temperature and the streams' flux (see `BINARY_DISC_STREAM_FLUX`).
pub fn disc_profile(binary: &RayBinary, r: f32) -> Vec2 {
    let inner = binary.disc.x;
    if r < inner {
        return Vec2::new(binary.disc.z * PEAK_FLUX.powf(0.25), binary.disc.w);
    }
    let x = inner / r;
    let q = x * x * x * (1.0 - x.sqrt());
    Vec2::new(binary.disc.z * q.max(0.0).powf(0.25), q / PEAK_FLUX)
}

/// The redshift factor `g = ν_seen/ν_emitted` of light with momentum `momentum` (`p_t = −1`)
/// leaving gas at `position` that moves at `velocity` (in the plane, a fraction of `c`), seen by a
/// camera with [`camera_lapse`] `lapse`: `g = 1/(lapse u^t (1 − p⃗·v⃗))`, with
/// `u^t = 1/√(1 − v² − Σ fᵢ (1 + nᵢ·v⃗)²)` in the superposed metric.
///
/// # Returns
///
/// `None` where the gas would be moving faster than light allows there.
pub fn redshift(
    binary: &RayBinary,
    position: Vec3,
    momentum: Vec3,
    velocity: Vec3,
    lapse: f32,
) -> Option<f32> {
    let mut norm = -1.0 + velocity.dot(velocity);
    for hole in binary.holes {
        let (f, n, _) = hole_pieces(hole, position);
        let k = 1.0 + n.dot(velocity);
        norm += f * k * k;
    }
    if norm >= 0.0 {
        return None;
    }
    let u_t = 1.0 / (-norm).sqrt();
    let g = 1.0 / (lapse * u_t * (1.0 - momentum.dot(velocity)));
    (g.is_finite() && g > 0.0).then_some(g)
}

/// The light the camera receives from gas at `crossing` moving at `velocity`, in linear RGB before
/// exposure: a [`blackbody`] at `g T`, times `g⁴` times the flux ([`disc_profile`]), as the single
/// hole's [`disc_colour`](crate::render::kerr_ray::disc_colour).
pub fn disc_colour(
    binary: &RayBinary,
    crossing: &BinaryCrossing,
    velocity: Vec3,
    lapse: f32,
) -> Option<Vec3> {
    let g = redshift(
        binary,
        crossing.position,
        crossing.momentum,
        velocity,
        lapse,
    )?;
    let sample = disc_profile(binary, crossing.position.length());
    Some(blackbody(g * sample.x) * sample.y.max(0.0) * g.powi(4))
}

/// The test pattern on the disc: rings every `5 M` and spokes every `30°`, opaque, so the lens's
/// distortion of the plane is easy to read. Orange in the disc, blue in the cavity.
pub fn disc_pattern(binary: &RayBinary, position: Vec3) -> Vec3 {
    let r = position.length();
    let ring = (r / 5.0).fract() < 0.5;
    let spoke = (position.y.atan2(position.x) / std::f32::consts::FRAC_PI_6).rem_euclid(1.0) < 0.5;
    let shade = if ring != spoke { 1.0 } else { 0.55 };
    let tint = if r >= binary.disc.x {
        Vec3::new(1.0, 0.62, 0.25)
    } else {
        Vec3::new(0.3, 0.75, 1.0)
    };
    tint * shade
}

/// The test pattern on the sky, in direction `d` (unit): lines every `15°` of latitude and longitude
/// about the orbit's axis, orange above the orbit's plane and blue below, so the lens's distortion
/// is easy to read.
pub fn sky_pattern(d: Vec3) -> Vec3 {
    let latitude = d.z.clamp(-1.0, 1.0).asin();
    let longitude = d.y.atan2(d.x);
    let step = 15.0_f32.to_radians();
    let a = latitude / step;
    let b = longitude / step;
    let line = (a - a.round()).abs() < 0.06 || (b - b.round()).abs() < 0.06;
    let tint = if d.z >= 0.0 {
        Vec3::new(1.0, 0.62, 0.25)
    } else {
        Vec3::new(0.3, 0.75, 1.0)
    };
    if line {
        tint
    } else {
        0.25 * tint
    }
}

/// `(rgb, alpha)` from what a ray gathered: `rgb` tone-mapped at [`BLACK_HOLE_EXPOSURE`] and not
/// premultiplied.
pub fn finish(colour: Vec3, transmittance: f32) -> Vec4 {
    let alpha = 1.0 - transmittance;
    if alpha <= 0.0 {
        return Vec4::ZERO;
    }
    tone_map(colour / alpha, BLACK_HOLE_EXPOSURE).extend(alpha)
}

/// What a pixel shows, as the shader draws it: `(rgb, alpha)`, `rgb` not premultiplied.
///
/// The light is followed back through every crossing of the plane within the disc. `gas` is the
/// gas texture's sample there ([`gas_coordinates`]): `x` the coverage, `y` and `z` the encoded
/// coverage times velocity, `½ + ½ c v` ([`splat_binary_gas`](crate::render::binary_disc::splat_binary_gas)).
/// Each crossing adds its [`disc_colour`] times its coverage times the light still let through, and
/// lets through `1 − coverage` of the rest, as the single hole's
/// [`composite`](crate::render::kerr_ray::composite). A shadow is black and opaque, and so is light
/// that circled until it ran out of steps. Light from the sky ends, with `stars`, on the
/// [`star_field`] blueshifted by the camera's `lapse`; without, it keeps what it was not covered by.
///
/// With `pattern` the disc (from its inner edge out) is the opaque [`disc_pattern`] and the sky the
/// [`sky_pattern`]; the cavity is clear.
pub fn composite(
    binary: &RayBinary,
    camera: Vec3,
    direction: Vec3,
    lapse: f32,
    pattern: bool,
    stars: bool,
    gas: impl Fn(Vec2) -> Vec4,
) -> Vec4 {
    let mut colour = Vec3::ZERO;
    let mut transmittance = 1.0f32;
    let mut painted = Vec3::ZERO;
    let (end, _) = march_with(binary, camera, direction, |crossing| {
        if pattern {
            if crossing.position.length() >= binary.disc.x {
                painted = disc_pattern(binary, crossing.position);
                return true;
            }
            return false;
        }
        let sample = gas(gas_coordinates(binary, crossing.position));
        let covered = sample.x.clamp(0.0, 1.0);
        if covered > 0.0 {
            let flow = 2.0 * Vec2::new(sample.y, sample.z) - 1.0;
            let velocity = (flow / covered).extend(0.0);
            if let Some(seen) = disc_colour(binary, crossing, velocity, lapse) {
                colour += transmittance * covered * seen;
            }
            transmittance *= 1.0 - covered;
        }
        transmittance < OPAQUE_TRANSMITTANCE
    });
    match end {
        BinaryRayEnd::Disc if pattern => painted.extend(1.0),
        BinaryRayEnd::Sky { direction } if pattern => sky_pattern(direction).extend(1.0),
        BinaryRayEnd::Shadow { .. } | BinaryRayEnd::Exhausted | BinaryRayEnd::Disc => {
            finish(colour, 0.0)
        }
        BinaryRayEnd::Sky { direction } if stars => {
            finish(colour + transmittance * star_field(direction, lapse), 0.0)
        }
        _ => finish(colour, transmittance),
    }
}

#[cfg(test)]
#[path = "../../tst/render/binary_ray_tests.rs"]
mod tests;
