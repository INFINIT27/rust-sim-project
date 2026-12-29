//! A tokamak's main coils bent along the ring, so that they twist its field by themselves: what makes it a hybrid of a tokamak and a stellarator.
//!
//! A tokamak's field is twisted by the current through its plasma, and when that current is lost, so is all that holds the plasma. Coils that are not the same all the way round the ring twist it too, whatever the plasma does.
//! S. A. Henneberg and G. G. Plunk (2024), "A compact stellarator-tokamak hybrid", arXiv:2406.02353 (read 2026-12-28), add four coils to a tokamak for it, and nothing else.
//! They say that experiments needed `0.1` to `0.15` of twist from outside to keep a plasma from being lost at a stroke. Those experiments themselves were not read.
//!
//! # The coils
//!
//! Added coils were tried first and cannot be held: see below. So the main coils do it. Each lies on a surface round the plasma, as a tokamak's would, but is led aside along the ring by an angle that differs round the plasma and from coil to coil.
//! With `u` the angle about the plasma's middle from its inner side, and `φₖ` where the coil would stand,
//!
//! ```text
//! φ = φₖ + Σ cₘₙ sin(m u − n N φₖ)
//! ```
//!
//! for `N` parts of the ring that are alike and the `(m, n)` of [`WAYS`]. As these are all sines, half a turn about the line `φ = 0` leaves the coils as they are. The shape is **ours**, for searching over.
//!
//! # The field
//!
//! It is the tokamak's ([`Equilibrium`](super::equilibrium::Equilibrium)) and the coils', without the part of theirs across the ring that is the same all the way round ([`Evened`]). That part pushes the plasma about without twisting it. It is made
//! outside the plasma, so coils that go round the axis can undo it, and are taken to.
//!
//! # What holds them
//!
//! A stretch `dl` of a coil is pushed by the ring's own field `B` with `I dl × B` ([`pushed_n`]). That does not change if the stretch is led aside along the ring, so a main coil can be bent that way and be pushed by it no harder. A coil that is *added* brings a push of its own:
//! its two legs are pushed opposite ways, and what is between them, `s` across, is bent by `I B s/4` on each metre ([`between_legs_n`]), which takes solid steel [`solid_m`] thick, `√(6M/σ)`. Their twist goes as `I²` and that bending as `I`, so weaker ones are no way out.
//! These, and how much twist there is room for before the edge's safety factor is too low ([`safety_with`]), are proved in Lean for any numbers at all: `proofs/Reactor/Twist.lean`.
//!
//! # What is left out
//!
//! How the plasma answers: its own field is held as it is without them. That is the most there is to doubt here: what follows is where field lines go in the sum of the two fields, and not a plasma in balance with them.

use super::bent::{field_t, BentCoil, Place};
use super::traced::{Line, Spot, Traced};
use std::f64::consts::{PI, TAU};

/// The `(m, n)` of each way a coil is led aside.
pub const WAYS: [(i32, i32); 9] = [
    // ALGORITHM CONSTANT: which those of [`Mains::leans`] are, as searched over
    (0, 1),
    (1, 0),
    (1, 1),
    (1, -1),
    (2, 1),
    (2, -1),
    (3, 1),
    (2, 0),
    (3, -1),
];

/// The shape of such coils.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mains {
    /// How many parts of the ring are alike.
    pub alike: usize,
    /// How many coils each has.
    pub each: usize,
    /// How far they are led aside, in radians, in each of [`WAYS`].
    pub leans: [f64; WAYS.len()],
    /// The current in each, in amperes.
    pub amps: f64,
    /// Its winding across: towards the plasma, and along the surface, in metres.
    pub pack_m: (f64, f64),
    /// `(R, Z)` that `u` is about, in metres.
    pub about_m: Spot,
    /// How far from there the coils' middle is, in metres, at even steps of `u` from `−π` round to before `π`.
    pub surface_m: &'static [f64],
}

/// How many corners each has.
const CORNERS: usize = 144; // ALGORITHM CONSTANT: with half as many the twist they give is within a hundredth of the same

impl Mains {
    /// How far the surface is from [`about_m`](Self::about_m) at `u`: a smooth curve through what is given.
    pub fn out_m(&self, u: f64) -> f64 {
        let count = self.surface_m.len();
        let x = (u + PI).rem_euclid(TAU) / TAU * count as f64;
        let weights = smooth(x.fract());
        (0..4)
            .map(|k| weights[k] * self.surface_m[(x as usize + count + k - 1) % count])
            .sum()
    }

    /// `(R, Z)` on the surface at `u`.
    pub fn on_surface_m(&self, u: f64) -> Spot {
        let out = self.out_m(u);
        (
            self.about_m.0 - out * u.cos(),
            self.about_m.1 + out * u.sin(),
        )
    }

    /// How many coils there are.
    pub fn count(&self) -> usize {
        self.alike * self.each
    }

    /// Where round the ring the coil that would stand at `stands` is at `u`.
    pub fn round_at(&self, stands: f64, u: f64) -> f64 {
        let aside = |((m, n), c): (&(i32, i32), &f64)| {
            c * (f64::from(*m) * u - f64::from(*n) * self.alike as f64 * stands).sin()
        };
        stands + WAYS.iter().zip(&self.leans).map(aside).sum::<f64>()
    }

    /// Which way is square to the surface they lie on at the angle `u`, to its inner side, `(R, Z)`: which way their cases stand. Were they to face their own middles, bent ones would stand askew, and their corners reach further in and out.
    fn inwards(&self, u: f64) -> Spot {
        let step = TAU / CORNERS as f64;
        let (a, b) = (self.on_surface_m(u - step), self.on_surface_m(u + step));
        let (r, z) = (b.0 - a.0, b.1 - a.1);
        let long = r.hypot(z);
        // `u` goes from the inner side over the top, so that inwards is to the right.
        (z / long, -r / long)
    }

    /// The coils, each cut into `corners` pieces from its inner side.
    pub fn coils_cut(&self, corners: usize) -> Vec<BentCoil> {
        (0..self.count())
            .map(|k| {
                let stands = TAU * (k as f64 + 0.5) / self.count() as f64;
                BentCoil {
                    middle: (0..corners)
                        .map(|i| {
                            let u = TAU * i as f64 / corners as f64;
                            let (r, z) = self.on_surface_m(u);
                            let phi = self.round_at(stands, u);
                            [r * phi.cos(), r * phi.sin(), z]
                        })
                        .collect(),
                    amps: self.amps,
                    pack_m: self.pack_m,
                    faces: (0..corners)
                        .map(|i| {
                            let u = TAU * i as f64 / corners as f64;
                            let (n_r, n_z) = self.inwards(u);
                            let phi = self.round_at(stands, u);
                            [n_r * phi.cos(), n_r * phi.sin(), n_z]
                        })
                        .collect(),
                }
            })
            .collect()
    }

    /// The coils.
    pub fn coils(&self) -> Vec<BentCoil> {
        self.coils_cut(CORNERS)
    }

    /// The same coils, each in its plane: a tokamak's.
    pub fn straight(&self) -> Self {
        Self {
            leans: [0.0; WAYS.len()],
            ..*self
        }
    }
}

/// How much each of four values an even step apart counts for, `t` of the way from the second to the third: Catmull and Rom's cubic.
fn smooth(t: f64) -> [f64; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [
        0.5 * (-t + 2.0 * t2 - t3),
        0.5 * (2.0 - 5.0 * t2 + 3.0 * t3),
        0.5 * (t + 4.0 * t2 - 3.0 * t3),
        0.5 * (t3 - t2),
    ]
}

/// How far apart the places are at which what is even is known, in metres.
const EVEN_M: f64 = 0.2; // ALGORITHM CONSTANT: it is smooth, as its coils are over a metre off
/// At how many places round each part that is alike it is averaged.
const EVEN_ROUND: usize = 16; // ALGORITHM CONSTANT: the mean of a smooth round thing settles at once

/// The field of some coils without the part across the ring that is the same all the way round it.
#[derive(Clone, Debug)]
pub struct Evened {
    coils: Vec<BentCoil>,
    /// `(R, Z)` of its first place, and how many there are outwards and up.
    from_m: Spot,
    count: (usize, usize),
    /// `(B_R, B_Z)` of what is even, row by row outwards.
    even_t: Vec<[f64; 2]>,
}

impl Evened {
    /// That of `coils`, `alike` of them, between `low` and `high`, `(R, Z)`: none of them may be in there.
    pub fn new(coils: Vec<BentCoil>, alike: usize, low: Spot, high: Spot) -> Self {
        // One more place on each side, for the smooth curve through them.
        let from_m = (low.0 - EVEN_M, low.1 - EVEN_M);
        let many = |a: f64, b: f64| ((b - a) / EVEN_M).ceil() as usize + 3;
        let count = (many(low.0, high.0), many(low.1, high.1));
        let mean = |i: usize, j: usize| {
            let (r, z) = (from_m.0 + EVEN_M * i as f64, from_m.1 + EVEN_M * j as f64);
            let mut sum = [0.0; 2];
            for k in 0..EVEN_ROUND {
                let (s, c) = (TAU * (k as f64 + 0.5) / (EVEN_ROUND * alike) as f64).sin_cos();
                let b = field_t(&coils, [r * c, r * s, z]);
                sum[0] += (b[0] * c + b[1] * s) / EVEN_ROUND as f64;
                sum[1] += b[2] / EVEN_ROUND as f64;
            }
            sum
        };
        let even_t = (0..count.1)
            .flat_map(|j| (0..count.0).map(move |i| (i, j)))
            .map(|(i, j)| mean(i, j))
            .collect();
        Self {
            coils,
            from_m,
            count,
            even_t,
        }
    }

    /// The coils.
    pub fn coils(&self) -> &[BentCoil] {
        &self.coils
    }

    /// `(B_R, B_Z)` of what is even at `(R, Z)`, in teslas: what the coils round the axis have to undo. Beyond where it is known it is as at the brink.
    pub fn even_t(&self, (r, z): Spot) -> [f64; 2] {
        let place = |x: f64, from: f64, count: usize| {
            let x = ((x - from) / EVEN_M).clamp(1.0, count as f64 - 2.0 - 1.0e-9);
            (x as usize, smooth(x.fract()))
        };
        let (i, across) = place(r, self.from_m.0, self.count.0);
        let (j, up) = place(z, self.from_m.1, self.count.1);
        let mut sum = [0.0; 2];
        for (n, v) in up.iter().enumerate() {
            for (m, u) in across.iter().enumerate() {
                let one = self.even_t[(j + n - 1) * self.count.0 + i + m - 1];
                sum[0] += u * v * one[0];
                sum[1] += u * v * one[1];
            }
        }
        sum
    }

    /// The field at `at` without it, in teslas.
    pub fn field_t(&self, at: Place) -> Place {
        let r = at[0].hypot(at[1]);
        let [out, up] = self.even_t((r, at[2]));
        let b = field_t(&self.coils, at);
        [b[0] - out * at[0] / r, b[1] - out * at[1] / r, b[2] - up]
    }
}

/// The push on a stretch of a coil that runs `(out, along, up)` metres, from the axis, along the ring and up, in a field of `field_t` along the ring, in newtons, the same three ways.
pub fn pushed_n(amps: f64, field_t: f64, (out, _along, up): (f64, f64, f64)) -> (f64, f64, f64) {
    (-amps * up * field_t, 0.0, amps * out * field_t)
}

/// The most bending on each metre up what holds an added coil's two legs, `apart_m` from one another round the ring and as far from the next coil's: a beam pushed one way and the other in turn. In newtons, that is newton metres a metre.
pub fn between_legs_n(amps: f64, field_t: f64, apart_m: f64) -> f64 {
    amps * field_t * apart_m / 4.0
}

/// How thick solid steel has to be, in metres, for `bend_n` on each metre of it to strain it by `may_pa`.
pub fn solid_m(bend_n: f64, may_pa: f64) -> f64 {
    (6.0 * bend_n / may_pa).sqrt()
}

/// The safety factor of a plasma whose own current would give it `q`, with `twist` from its coils beside.
pub fn safety_with(q: f64, twist: f64) -> f64 {
    1.0 / (1.0 / q + twist)
}

/// The closed surfaces of `traced` at `steps_m` out from their middle, `rounds` of the parts that are alike long, from the innermost until a line leaves; and where the middle is.
///
/// One that is `rough` is left out and those past it are not: where a line closes on itself after a few times round there is a thin chain of islands, with whole surfaces on both sides of it.
pub fn surfaces(
    traced: &Traced,
    guess: Spot,
    steps_m: &[f64],
    rounds: usize,
    rough: f64,
) -> Option<(Spot, Vec<Line>)> {
    let middle = traced.middle(guess)?;
    let all: Vec<Option<Line>> = std::thread::scope(|scope| {
        let each: Vec<_> = steps_m
            .iter()
            .map(|out| scope.spawn(move || traced.line(middle, (middle.0 + out, middle.1), rounds)))
            .collect();
        each.into_iter().map(|h| h.join().ok().flatten()).collect()
    });
    let mut kept: Vec<Line> = Vec::new();
    for line in all.into_iter().map_while(|line| line) {
        if line.rough > rough || kept.last().is_some_and(|last| line.area_m2 <= last.area_m2) {
            continue;
        }
        kept.push(line);
    }
    Some((middle, kept))
}

/// The twist of `lines`, from the innermost out, on the surface that holds `area_m2`. `None` if none of them holds as much, or all do.
///
/// It is asked for at an area as how far out the last closed surface is jumps with the least change of anything, and the twist there with it.
pub fn twist_at(lines: &[Line], area_m2: f64) -> Option<f64> {
    let next = lines.iter().position(|line| line.area_m2 > area_m2)?;
    let (a, b) = (lines.get(next.checked_sub(1)?)?, &lines[next]);
    let share = (area_m2 - a.area_m2) / (b.area_m2 - a.area_m2);
    Some(a.twist.abs() + share * (b.twist.abs() - a.twist.abs()))
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/twisters_tests.rs"]
mod tests;
