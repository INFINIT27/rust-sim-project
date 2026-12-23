//! The solid shapes the gas flows past ([`Shape3d`]), each described by its signed distance: how
//! far a point is from its surface, negative inside.
//!
//! The solver asks two things of a shape: whether a node is inside it ([`Shape3d::contains`]), and
//! where a link from a gas node into it meets its surface ([`Shape3d::crossing`]), the `q` of
//! Bouzidi's rule. A sphere and a cylinder answer the second exactly, as the root of a quadratic.
//! Any other shape answers it from its distance alone, by bisection along the link
//! ([`CROSSING_SAMPLES`], [`CROSSING_HALVINGS`]), so a new shape is only its distance function. The
//! renderer draws every shape from the same function (`render::gas`).
//!
//! # The shapes and their sources
//!
//! - **Sphere** and **cylinder** along `z`: the DFG benchmark's and Clift's (see
//!   [`super::lattice_boltzmann_3d`]).
//! - **Block**: a box with rounded edges, Inigo Quilez's exact distance `sdRoundBox`
//!   ("distance functions", <https://iquilezles.org/articles/distfunctions/>, read 2026-12-22):
//!   `q = |p| − b + r`, `d = |max(q, 0)| + min(max(q_x, q_y, q_z), 0) − r`.
//! - **Wing**: a NACA four-digit section, its span along `y`. The thickness and the mean line are
//!   Jacobs, Ward & Pinkerton's (NACA Report 460, 1933, p. 4–5): with `x` and every length in chords,
//!   `y_t = (t / 0.20)(0.29690 √x − 0.12600 x − 0.35160 x² + 0.28430 x³ − 0.10150 x⁴)`, the mean line
//!   `y_c = (m / p²)(2 p x − x²)` ahead of its highest point `p` and `(m / (1 − p)²)((1 − 2p) + 2 p x
//!   − x²)` behind it. The report lays the thickness off perpendicular to the mean line
//!   (`x_u = x − y_t sin θ`); here it is laid off straight up and down, which moves the surface by
//!   `y_t (1 − cos θ)`, under `0.2 %` of the chord for a camber of `6 %` and none for a symmetric
//!   section. Its distance is exact only in sign: what the solver and the mesh need.
//! - **Car-like body**: Ahmed's (S. R. Ahmed, G. Ramm and G. Faltin, "Some salient features of the
//!   time-averaged ground vehicle wake", SAE Technical Paper 840300, 1984), with the proportions
//!   ERCOFTAC's QNET-CFD wiki gives (case AC1-05, "Description" and "Test Data" pages, read
//!   2026-12-22): `1.044 m` long, `0.389 m` wide, `0.288 m` high, `50 mm` above the ground, a
//!   slant `222 mm` long at the back, the front's curvature centred `100 mm` in from the front and
//!   from the upper, lower and side faces, sharp edges at the back. Here the front's edges are
//!   quarter-circles of `100 mm` (the wiki's exact forebody, `Ahmed_Front_Geo.dat`, is not used),
//!   and the body has no stilts (the wiki's are `30 mm` across).
//! - **Composite bodies** ([`Body`]): a rocket, an airliner, a saloon, an open-wheel racing car and
//!   a wind turbine, each built of simple solids in its own units ([`super::gas_bodies`], where
//!   their sources are), scaled, pitched and placed by [`Shape3d::Body`].
//! - **A model** read from an STL or OBJ file, its distance sampled on a grid ([`MeshField`],
//!   [`super::gas_mesh`]).

use std::sync::Arc;

pub use super::gas_bodies::Body;
use super::gas_bodies::THINNEST_HALF_NODES;
pub use super::gas_mesh::MeshField;

/// How many points along a link the bisection first samples, to find the first one inside a thin
/// shape (a wing's trailing edge) rather than step over it.
pub const CROSSING_SAMPLES: usize = 16; // ALGORITHM CONSTANT: root bracketing
/// How many times it then halves the bracket: `2⁻⁴⁰` of a sample, far below `f64`'s use here.
pub const CROSSING_HALVINGS: usize = 40; // ALGORITHM CONSTANT: root finding

/// Ahmed's body's width over its length (ERCOFTAC AC1-05: `0.389 m` over `1.044 m`).
pub const AHMED_WIDTH: f64 = 0.389 / 1.044; // ALGORITHM CONSTANT: Ahmed's body
/// Its height over its length (`0.288 m`).
pub const AHMED_HEIGHT: f64 = 0.288 / 1.044; // ALGORITHM CONSTANT: Ahmed's body
/// The radius of its front's edges over its length (`100 mm`).
pub const AHMED_FRONT_RADIUS: f64 = 0.100 / 1.044; // ALGORITHM CONSTANT: Ahmed's body
/// Its slant's length over its length (`222 mm`).
pub const AHMED_SLANT: f64 = 0.222 / 1.044; // ALGORITHM CONSTANT: Ahmed's body
/// How far it stands above the ground over its length (`50 mm`).
pub const AHMED_CLEARANCE: f64 = 0.050 / 1.044; // ALGORITHM CONSTANT: Ahmed's body

/// A solid shape in the gas, in the grid's coordinates: node `(x, y, z)` is at the point
/// `(x, y, z)`. The wind blows along `+x`.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape3d {
    /// A sphere.
    Sphere {
        /// Its centre, in nodes.
        centre: [f64; 3],
        /// Its radius, in nodes.
        radius: f64,
    },
    /// A circular cylinder along `z`, through the whole box.
    Cylinder {
        /// Its axis's `(x, y)`, in nodes.
        axis: [f64; 2],
        /// Its radius, in nodes.
        radius: f64,
    },
    /// A box with rounded edges, square to the axes.
    Block {
        /// Its centre, in nodes.
        centre: [f64; 3],
        /// Half its size along each axis, in nodes.
        half: [f64; 3],
        /// The radius of its edges, in nodes, from `0` (sharp) to its smallest half-size.
        rounding: f64,
    },
    /// A wing of NACA four-digit section, its span along `y` and its lift along `z`.
    Wing {
        /// Its leading edge at mid-span, in nodes.
        leading: [f64; 3],
        /// Its chord, in nodes.
        chord: f64,
        /// Its span, in nodes.
        span: f64,
        /// The section's highest camber, in chords (`m`: the first digit over `100`).
        camber: f64,
        /// Where along the chord it is highest, in chords (`p`: the second digit over `10`).
        camber_at: f64,
        /// Its thickness, in chords (`t`: the last two digits over `100`).
        thickness: f64,
        /// Its angle of attack, in radians, nose up; it turns about the leading edge.
        angle: f64,
    },
    /// Ahmed's car-like body, its nose to the wind, standing on the ground (see the module docs).
    Ahmed {
        /// The middle of its nose's foot, in nodes: the front of the body, across its middle, on
        /// its underside.
        nose: [f64; 3],
        /// Its length, in nodes; every other size follows from it.
        length: f64,
        /// The slant's angle down from the roof, in radians (Ahmed's studies: `0°` to `40°`).
        slant: f64,
    },
    /// A composite body ([`Body`]), its own frame scaled by `size`, turned nose up by `pitch` about
    /// the middle of its bounds, and that middle put at `centre`.
    Body {
        /// Which body.
        body: Body,
        /// Where the middle of its bounds is, in nodes.
        centre: [f64; 3],
        /// Nodes to its size ([`Body::per_size`] of its own units).
        size: f64,
        /// How far it is turned nose up about `y`, in radians.
        pitch: f64,
    },
    /// A model read from a file, its distance sampled on a grid ([`MeshField`]), already in nodes.
    Mesh(Arc<MeshField>),
}

/// The length of a vector.
fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// The distance in two dimensions from a rectangle whose corners are rounded by `r`, the point's
/// offsets past its straight sides being `a` and `b`: Quilez's `sdRoundBox`, in a plane.
fn rounded(a: f64, b: f64, r: f64) -> f64 {
    a.max(0.0).hypot(b.max(0.0)) + a.max(b).min(0.0) - r
}

/// A NACA four-digit section's half-thickness at `x` along the chord, both in chords (NACA Report
/// 460, p. 4).
pub fn naca_thickness(thickness: f64, x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    thickness / 0.20
        * (0.29690 * x.sqrt() - 0.12600 * x - 0.35160 * x * x + 0.28430 * x.powi(3)
            - 0.10150 * x.powi(4))
}

/// Its mean line's height at `x`, in chords (NACA Report 460, p. 5).
pub fn naca_mean_line(camber: f64, camber_at: f64, x: f64) -> f64 {
    let (m, p) = (camber, camber_at);
    if m == 0.0 || p <= 0.0 || p >= 1.0 {
        return 0.0;
    }
    let x = x.clamp(0.0, 1.0);
    if x < p {
        m / (p * p) * (2.0 * p * x - x * x)
    } else {
        m / ((1.0 - p) * (1.0 - p)) * ((1.0 - 2.0 * p) + 2.0 * p * x - x * x)
    }
}

impl Shape3d {
    /// The signed distance from `point` to the surface, in nodes: negative inside. Exact for the
    /// sphere, the cylinder and the block; exact in sign, and near the surface close to the
    /// distance, for the wing and the car.
    pub fn distance(&self, point: [f64; 3]) -> f64 {
        match *self {
            Shape3d::Body {
                body,
                centre,
                size,
                pitch,
            } => {
                let per = body.per_size() / size;
                size / body.per_size()
                    * body.distance(
                        body_point(body, centre, size, pitch, point),
                        THINNEST_HALF_NODES * per,
                    )
            }
            Shape3d::Mesh(ref field) => field.distance(point),
            Shape3d::Sphere { centre, radius } => {
                norm(std::array::from_fn(|a| point[a] - centre[a])) - radius
            }
            Shape3d::Cylinder { axis, radius } => {
                (point[0] - axis[0]).hypot(point[1] - axis[1]) - radius
            }
            Shape3d::Block {
                centre,
                half,
                rounding,
            } => {
                let q: [f64; 3] =
                    std::array::from_fn(|a| (point[a] - centre[a]).abs() - half[a] + rounding);
                norm(q.map(|v| v.max(0.0))) + q[0].max(q[1]).max(q[2]).min(0.0) - rounding
            }
            Shape3d::Wing {
                leading,
                chord,
                span,
                camber,
                camber_at,
                thickness,
                angle,
            } => {
                let (dx, dz) = (point[0] - leading[0], point[2] - leading[2]);
                let (sin, cos) = angle.sin_cos();
                // Into the wing's frame: along its chord, and square to it.
                let along = dx * cos - dz * sin;
                let up = dx * sin + dz * cos;
                let x = along / chord;
                let off = (up / chord - naca_mean_line(camber, camber_at, x)).abs()
                    - naca_thickness(thickness, x);
                (chord * off)
                    .max(-along)
                    .max(along - chord)
                    .max((point[1] - leading[1]).abs() - 0.5 * span)
            }
            Shape3d::Ahmed {
                nose,
                length,
                slant,
            } => {
                let width = AHMED_WIDTH * length;
                let height = AHMED_HEIGHT * length;
                let r = AHMED_FRONT_RADIUS * length;
                let x = point[0] - nose[0];
                let y = (point[1] - nose[1]).abs();
                let z = point[2] - nose[2];
                // The front's edges: rounded in (x, z) against the roof and the floor, and in
                // (x, y) against the sides; square where they meet.
                let front = r - x;
                let roof_and_floor =
                    rounded(front, (z - 0.5 * height).abs() - (0.5 * height - r), r);
                let sides = rounded(front, y - (0.5 * width - r), r);
                // The back, and the slant down to it from the roof.
                let (sin, cos) = slant.sin_cos();
                let slant_from = length - AHMED_SLANT * length * cos;
                let slanted = (x - slant_from) * sin + (z - height) * cos;
                roof_and_floor.max(sides).max(x - length).max(slanted)
            }
        }
    }

    /// Whether a point is inside the shape (on the surface counts as inside).
    pub fn contains(&self, point: [f64; 3]) -> bool {
        self.distance(point) <= 0.0
    }

    /// Where the segment from `from` (outside) to `from + step` first meets the surface, as a
    /// fraction of the segment in `(0, 1]`; `None` if it does not.
    pub fn crossing(&self, from: [f64; 3], step: [f64; 3]) -> Option<f64> {
        match *self {
            Shape3d::Sphere { centre, radius } => {
                let m = std::array::from_fn(|a| from[a] - centre[a]);
                nearer_root(m, step, radius)
            }
            Shape3d::Cylinder { axis, radius } => nearer_root(
                [from[0] - axis[0], from[1] - axis[1], 0.0],
                [step[0], step[1], 0.0],
                radius,
            ),
            _ => self.bisect(from, step),
        }
    }

    /// The crossing by bisection on the distance: the first of [`CROSSING_SAMPLES`] points along
    /// the segment that is inside, then [`CROSSING_HALVINGS`] halvings back towards the one
    /// before it.
    fn bisect(&self, from: [f64; 3], step: [f64; 3]) -> Option<f64> {
        let at = |t: f64| self.distance(std::array::from_fn(|a| from[a] + t * step[a]));
        let mut outside = 0.0;
        let inside = (1..=CROSSING_SAMPLES)
            .map(|k| k as f64 / CROSSING_SAMPLES as f64)
            .find(|&t| {
                let hit = at(t) <= 0.0;
                if !hit {
                    outside = t;
                }
                hit
            })?;
        let (mut low, mut high) = (outside, inside);
        for _ in 0..CROSSING_HALVINGS {
            let mid = 0.5 * (low + high);
            if at(mid) <= 0.0 {
                high = mid;
            } else {
                low = mid;
            }
        }
        Some(high)
    }

    /// A box the shape lies inside, `(lowest, highest)` corners in nodes; the cylinder's is
    /// unbounded along `z`.
    pub fn bounds(&self) -> ([f64; 3], [f64; 3]) {
        match *self {
            Shape3d::Sphere { centre, radius } => {
                (centre.map(|c| c - radius), centre.map(|c| c + radius))
            }
            Shape3d::Cylinder { axis, radius } => (
                [axis[0] - radius, axis[1] - radius, f64::NEG_INFINITY],
                [axis[0] + radius, axis[1] + radius, f64::INFINITY],
            ),
            Shape3d::Block { centre, half, .. } => (
                std::array::from_fn(|a| centre[a] - half[a]),
                std::array::from_fn(|a| centre[a] + half[a]),
            ),
            Shape3d::Wing {
                leading,
                chord,
                span,
                thickness,
                camber,
                ..
            } => {
                // However it is turned, it stays within a chord of its leading edge, plus its
                // thickness and camber.
                let reach = chord * (1.0 + thickness + camber);
                (
                    [
                        leading[0] - reach,
                        leading[1] - 0.5 * span,
                        leading[2] - reach,
                    ],
                    [
                        leading[0] + reach,
                        leading[1] + 0.5 * span,
                        leading[2] + reach,
                    ],
                )
            }
            Shape3d::Body {
                body,
                centre,
                size,
                pitch,
            } => body_bounds(body, centre, size, pitch),
            Shape3d::Mesh(ref field) => field.bounds(),
            Shape3d::Ahmed { nose, length, .. } => (
                [nose[0], nose[1] - 0.5 * AHMED_WIDTH * length, nose[2]],
                [
                    nose[0] + length,
                    nose[1] + 0.5 * AHMED_WIDTH * length,
                    nose[2] + AHMED_HEIGHT * length,
                ],
            ),
        }
    }
}

/// Where `point` (in nodes) lies in `body`'s own frame: the middle of its bounds at `centre`,
/// scaled by `size`, turned nose up by `pitch` (as a wing's angle of attack, [`Shape3d::Wing`]).
fn body_point(body: Body, centre: [f64; 3], size: f64, pitch: f64, point: [f64; 3]) -> [f64; 3] {
    let (low, high) = body.bounds();
    let scale = body.per_size() / size;
    let d: [f64; 3] = std::array::from_fn(|a| (point[a] - centre[a]) * scale);
    let (sin, cos) = pitch.sin_cos();
    let turned = [d[0] * cos - d[2] * sin, d[1], d[0] * sin + d[2] * cos];
    std::array::from_fn(|a| 0.5 * (low[a] + high[a]) + turned[a])
}

/// The box, in nodes, that `body` placed as [`Shape3d::Body`] lies inside: its own bounds' corners
/// turned and scaled.
fn body_bounds(body: Body, centre: [f64; 3], size: f64, pitch: f64) -> ([f64; 3], [f64; 3]) {
    let (low, high) = body.bounds();
    let scale = size / body.per_size();
    let (sin, cos) = pitch.sin_cos();
    let mut lowest = [f64::INFINITY; 3];
    let mut highest = [f64::NEG_INFINITY; 3];
    for corner in 0..8 {
        let c: [f64; 3] = std::array::from_fn(|a| {
            let v = if corner >> a & 1 == 0 {
                low[a]
            } else {
                high[a]
            };
            v - 0.5 * (low[a] + high[a])
        });
        // The inverse of `body_point`'s turn.
        let world = [c[0] * cos + c[2] * sin, c[1], -c[0] * sin + c[2] * cos];
        for a in 0..3 {
            lowest[a] = lowest[a].min(centre[a] + world[a] * scale);
            highest[a] = highest[a].max(centre[a] + world[a] * scale);
        }
    }
    (lowest, highest)
}

/// `|m + t d|² = R²`, `m` the offset from the centre (or the axis): `a t² + 2 b t + c = 0`, its
/// nearer root if it lies in `(0, 1]`.
fn nearer_root(m: [f64; 3], d: [f64; 3], radius: f64) -> Option<f64> {
    let a = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let b = m[0] * d[0] + m[1] * d[1] + m[2] * d[2];
    let c = m[0] * m[0] + m[1] * m[1] + m[2] * m[2] - radius * radius;
    let discriminant = b * b - a * c;
    if a == 0.0 || discriminant < 0.0 {
        return None;
    }
    let t = (-b - discriminant.sqrt()) / a;
    (t > 0.0 && t <= 1.0).then_some(t)
}

#[cfg(test)]
#[path = "../../tst/fluid/gas_shapes_tests.rs"]
mod tests;
