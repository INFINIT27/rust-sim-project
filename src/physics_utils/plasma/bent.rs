//! Coils bent every way, as a stellarator's are and a tokamak's extra ones may be: the field they make, what they push on each other and on themselves, and the energy they hold.
//!
//! A coil is a closed line of straight pieces with a square or oblong winding round it. Outside itself its field is that of its middle line, each piece's exactly (Biot and Savart's law). In itself a line's field is without
//! bound, so there the winding's size comes in: M. Landreman, S. Hurwitz and T. M. Antonsen (2023), "Efficient calculation of self magnetic field, self-force, and self-inductance for electromagnetic coils. II. Rectangular cross-section",
//! arXiv:2310.12087, eqs. (11) to (15) (read 2026-12-28):
//!
//! ```text
//! B = μ₀I/4π ∮ dr' × (r − r') / (|r − r'|² + δab)^(3/2)        L = μ₀/4π ∮∮ dr·dr' / √(|r − r'|² + δab)
//! δ = exp(−25/6 + k),  k = 4b/3a atan(a/b) + 4a/3b atan(b/a) + b²/6a² ln(b/a) + a²/6b² ln(a/b) − (a⁴ − 6a²b² + b⁴)/6a²b² ln(a/b + b/a)
//! ```
//!
//! # What it takes to hold them
//!
//! Whatever holds a magnet together, its strain added up over all of it is the energy in the field (the *virial theorem*: `∫ (σ₁ + σ₂ + σ₃) dV = W`). So with steel that may bear `σ`, all of it pulled one way and none pushed, there have to be
//! [`least_steel_m3`], `W/σ`. A real structure bends and is pushed too, and takes more.
//!
//! # What is left out
//!
//! The current is the same all over the winding. How the field differs across it is not here but in how [`most_t`] winds it as threads.

use super::constants::VACUUM_PERMEABILITY;
use std::f64::consts::PI;

/// A place or a direction, `[x, y, z]`, with `z` up along the machine's axis.
pub type Place = [f64; 3];

/// A closed coil, bent any way.
#[derive(Clone, Debug, PartialEq)]
pub struct BentCoil {
    /// Its middle line's corners, in metres. The last is joined to the first.
    pub middle: Vec<Place>,
    /// Its current, in amperes, along the corners.
    pub amps: f64,
    /// Its winding across: two sides, in metres.
    pub pack_m: (f64, f64),
    /// Which way its winding's inner side faces at each corner, about. None: towards its own middle.
    pub faces: Vec<Place>,
}

fn less(a: Place, b: Place) -> Place {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: Place, b: Place) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Place, b: Place) -> Place {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn long(a: Place) -> f64 {
    dot(a, a).sqrt()
}

/// `δab` of a winding `a` by `b` metres: how far its own field is smoothed, squared.
pub fn smoothed_m2((a, b): (f64, f64)) -> f64 {
    let (p, q) = (a / b, b / a);
    let k = 4.0 / 3.0 * (q * p.atan() + p * q.atan()) + (q * q * q.ln() + p * p * p.ln()) / 6.0
        - (p * p - 6.0 + q * q) / 6.0 * (p + q).ln();
    (k - 25.0 / 6.0).exp() * a * b
}

impl BentCoil {
    /// Each of its pieces: from where, to where.
    pub fn pieces(&self) -> impl Iterator<Item = (Place, Place)> + '_ {
        let count = self.middle.len();
        (0..count).map(move |i| (self.middle[i], self.middle[(i + 1) % count]))
    }

    /// How long it is round, in metres.
    pub fn round_m(&self) -> f64 {
        self.pieces().map(|(a, b)| long(less(b, a))).sum()
    }

    /// Its field at `at`, away from its winding, in teslas.
    pub fn field_t(&self, at: Place) -> Place {
        let mut sum = [0.0; 3];
        for (a, b) in self.pieces() {
            let (u, v) = (less(at, a), less(at, b));
            let (m, n) = (long(u), long(v));
            // A straight piece's: `μ₀I/4π (m + n) u × v / (m n (m n + u·v))`.
            let share = (m + n) / (m * n * (m * n + dot(u, v)));
            let turned = cross(u, v);
            for (s, t) in sum.iter_mut().zip(turned) {
                *s += share * t;
            }
        }
        sum.map(|s| s * 1.0e-7 * self.amps)
    }

    /// Its own field at `at` on its middle line, smoothed over its winding, in teslas: what pushes it all told.
    pub fn own_field_t(&self, at: Place) -> Place {
        let smooth = smoothed_m2(self.pack_m);
        let mut sum = [0.0; 3];
        for (a, b) in self.pieces() {
            let middle = [0, 1, 2].map(|i| 0.5 * (a[i] + b[i]));
            let from = less(at, middle);
            let turned = cross(less(b, a), from);
            let share = (dot(from, from) + smooth).powf(-1.5);
            for (s, t) in sum.iter_mut().zip(turned) {
                *s += share * t;
            }
        }
        sum.map(|s| s * 1.0e-7 * self.amps)
    }

    /// `∮∮ dr·dr' / √(|r − r'|² + δab)` with `other`, times `μ₀/4π`: the flux through it for each ampere in `other`, in henries. With itself, its inductance; only then is it smoothed.
    pub fn linked_h(&self, other: &Self) -> f64 {
        let smooth = if std::ptr::eq(self, other) {
            smoothed_m2(self.pack_m)
        } else {
            0.0
        };
        let cut = |coil: &Self| -> Vec<(Place, Place)> {
            coil.pieces()
                .map(|(a, b)| ([0, 1, 2].map(|i| 0.5 * (a[i] + b[i])), less(b, a)))
                .collect()
        };
        let (mine, theirs) = (cut(self), cut(other));
        let mut sum = 0.0;
        for (r, along) in &mine {
            for (s, beside) in &theirs {
                let apart = less(*r, *s);
                sum += dot(*along, *beside) / (dot(apart, apart) + smooth).sqrt();
            }
        }
        1.0e-7 * sum
    }
}

/// The field of all of `coils` at `at`, away from their windings, in teslas.
pub fn field_t(coils: &[BentCoil], at: Place) -> Place {
    coils.iter().fold([0.0; 3], |sum, coil| {
        let one = coil.field_t(at);
        [0, 1, 2].map(|i| sum[i] + one[i])
    })
}

/// What pushes on each metre of each piece of `coils[which]`, in newtons: the field of all of them, its own too, and `beside`, what else there is.
pub fn pushes_n_m(coils: &[BentCoil], which: usize, beside: &dyn Fn(Place) -> Place) -> Vec<Place> {
    let coil = &coils[which];
    coil.pieces()
        .map(|(a, b)| {
            let middle = [0, 1, 2].map(|i| 0.5 * (a[i] + b[i]));
            let mut all = beside(middle);
            for (k, other) in coils.iter().enumerate() {
                let one = if k == which {
                    coil.own_field_t(middle)
                } else {
                    other.field_t(middle)
                };
                for (s, o) in all.iter_mut().zip(one) {
                    *s += o;
                }
            }
            let along = less(b, a);
            let per_m = coil.amps / long(along);
            cross(along, all).map(|f| f * per_m)
        })
        .collect()
}

/// How many threads a winding is cut into, across and through, for the field in it.
const THREADS: usize = 6; // ALGORITHM CONSTANT: at eight the most field is within a hundredth of the same

impl BentCoil {
    /// At each of its corners: which way it runs, which way its inner side faces, and which is across both.
    pub fn frames(&self) -> Vec<[Place; 3]> {
        let count = self.middle.len();
        let unit = |a: Place| {
            let size = long(a);
            a.map(|x| x / size)
        };
        let centre =
            [0, 1, 2].map(|i| self.middle.iter().map(|p| p[i]).sum::<f64>() / count as f64);
        (0..count)
            .map(|k| {
                let along = unit(less(
                    self.middle[(k + 1) % count],
                    self.middle[(k + count - 1) % count],
                ));
                let to = match self.faces.get(k) {
                    Some(&faces) => faces,
                    None => less(centre, self.middle[k]),
                };
                let by = dot(to, along);
                let inwards = unit([0, 1, 2].map(|i| to[i] - by * along[i]));
                [along, inwards, cross(along, inwards)]
            })
            .collect()
    }

    /// The line that runs beside its middle one, `inwards` and `across` metres from it.
    pub fn beside(&self, frames: &[[Place; 3]], inwards: f64, across: f64) -> Vec<Place> {
        let each = self.middle.iter().zip(frames);
        each.map(|(p, [_, n, b])| [0, 1, 2].map(|i| p[i] + inwards * n[i] + across * b[i]))
            .collect()
    }
}

/// The most field on the skin of `coils[which]`'s winding, in teslas, that winding cut into threads that each carry as much.
pub fn most_t(coils: &[BentCoil], which: usize) -> f64 {
    let coil = &coils[which];
    let frames = coil.frames();
    let (deep, wide) = coil.pack_m;
    let place = |k: usize| (k as f64 + 0.5) / THREADS as f64 - 0.5;
    let mut all: Vec<BentCoil> = coils.to_vec();
    all.remove(which);
    for a in 0..THREADS {
        for b in 0..THREADS {
            all.push(BentCoil {
                middle: coil.beside(&frames, place(a) * deep, place(b) * wide),
                amps: coil.amps / (THREADS * THREADS) as f64,
                pack_m: coil.pack_m,
                faces: Vec::new(),
            });
        }
    }
    let mut most = 0.0_f64;
    // On its skin half-way between two threads.
    for (u, v) in [-1.0, 0.0, 1.0].into_iter().flat_map(|k| {
        let k = k / 3.0;
        [(0.5, k), (-0.5, k), (k, 0.5), (k, -0.5)]
    }) {
        let line = coil.beside(&frames, u * deep, v * wide);
        for at in line.iter().step_by(3) {
            most = most.max(long(field_t(&all, *at)));
        }
    }
    most
}

/// The energy in the field of `coils`, in joules.
pub fn energy_j(coils: &[BentCoil]) -> f64 {
    let mut sum = 0.0;
    for (i, one) in coils.iter().enumerate() {
        for other in &coils[i..] {
            let share = if std::ptr::eq(one, other) { 0.5 } else { 1.0 };
            sum += share * one.amps * other.amps * one.linked_h(other);
        }
    }
    sum
}

/// The least steel that holds a magnet with `energy_j` in its field, if none of it is to bear over `may_pa`, in cubic metres: the virial theorem's.
pub fn least_steel_m3(energy_j: f64, may_pa: f64) -> f64 {
    energy_j / may_pa
}

/// The outward push on each metre of a round coil of `radius_m` by its own field, in newtons: from how its inductance grows with it, `½ I² dL/dR / 2πR`, with `L = μ₀R (ln (8R/√(δab)) − 2)`.
pub fn round_push_n_m(radius_m: f64, amps: f64, pack_m: (f64, f64)) -> f64 {
    let far = (8.0 * radius_m / smoothed_m2(pack_m).sqrt()).ln();
    VACUUM_PERMEABILITY * amps * amps / (4.0 * PI * radius_m) * (far - 1.0)
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/bent_tests.rs"]
mod tests;
