//! How a tokamak's toroidal coils bear being pushed over sideways, and what the braces between them bear.
//!
//! A toroidal coil's current crosses not only its own field but that of the plasma and of every coil round the axis. Where that goes through the coil's plane at right angles to the coil, it pushes the
//! coil along the ring: one way over the middle, mostly, and the other way under it. By `B = ∇Ψ × e_φ / R`, a stretch of the coil across which the flux changes by `dΨ` is pushed with
//!
//! ```text
//! dF = −I dΨ / R          and so turned about the axis with  R dF = −I dΨ
//! ```
//!
//! Round the whole closed coil that comes to nothing, whatever the field (proved: `proofs/Reactor/Sideways.lean`): the machine does not turn, but its top is wrung against its bottom.
//!
//! All the coils are pushed alike, so each moves as its neighbours do, and what stands between two of them bears only *shear*: a **brace** ([`Brace`]) is strained by how much further along the ring one end of it is moved than the other. Along the straight inner leg the coils' own cases lean on one another
//! and are one.
//!
//! [`wrung`] is that sum: the coil as a beam, bent out of its plane and twisted, a ring of straight pieces with the braces as springs against `γ = R d(u/R)/ds`. It is the matrix method for a grid of beams as any textbook has it, with `u` and two angles at each joint.
//!
//! # Twisting a square bar
//!
//! `J = c₁ a b³`, and the most shear `T / c₂ a b²`, in the middle of the longer side `a`, by Saint-Venant's series ([`twists`]). Tests hold `c₁` to the table in <https://en.wikipedia.org/wiki/Torsion_constant> (read 2026-12-27), and both to the equation solved on a grid.
//!
//! # What is left out
//!
//! The case is taken as solid, as in [`structure`](super::structure). A brace does not keep the case beside it from twisting, though it would help. Bolts, welds, slipping, and what the braces are pulled by as the coils swell outwards.

use std::f64::consts::PI;

use super::rings::solved;
use super::structure::Section;

/// What stands between two neighbouring coils, along a stretch of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brace {
    /// The joints of the coil it goes from and to.
    pub joints: (usize, usize),
    /// How thick it is, in metres.
    pub thick_m: f64,
    /// How far it spans from case to case: nought if they lean on it all along, as wedges do or keys.
    pub clear_m: f64,
}

/// What a stretch of coil bears of being pushed sideways.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wrung {
    /// The bending out of its plane, at its middle, in newton metres.
    pub bending_n_m: f64,
    /// And the twist, in newton metres.
    pub twist_n_m: f64,
    /// How far it is moved along the ring, in metres, turning with the axis aside.
    pub moved_m: f64,
}

/// How a coil and its braces bear it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sideways {
    /// Each stretch.
    pub stretches: Vec<Wrung>,
    /// The shear in each brace along the coil, in newtons.
    pub braces_n: Vec<f64>,
}

/// `c₁` and `c₂` for a bar `long` by `short`: see the module's docs.
pub fn twists(long: f64, short: f64) -> (f64, f64) {
    let ratio = long / short;
    let odd = (0..12).map(|k| f64::from(2 * k + 1));
    let (mut stiff, mut most) = (0.0, 0.0);
    for n in odd {
        let x = 0.5 * n * PI * ratio;
        stiff += x.tanh() / n.powi(5);
        most += 1.0 / (n * n * x.cosh());
    }
    let c1 = (1.0 - 192.0 / PI.powi(5) / ratio * stiff) / 3.0;
    (c1, c1 / (1.0 - 8.0 / (PI * PI) * most))
}

impl Section {
    /// Its two sides, the longer first.
    fn sides(&self) -> (f64, f64) {
        (self.wide_m.max(self.deep_m), self.wide_m.min(self.deep_m))
    }

    /// The most shear a twist puts in it, in pascals.
    pub fn sheared_pa(&self, twist_n_m: f64) -> f64 {
        let (long, short) = self.sides();
        twist_n_m.abs() / (twists(long, short).1 * long * short * short)
    }

    /// The strain at its skin of being bent out of the plane it is deep in, in pascals.
    pub fn bent_over_pa(&self, bending_n_m: f64) -> f64 {
        6.0 * bending_n_m.abs() / (self.deep_m * self.wide_m * self.wide_m)
    }
}

/// Tresca's measure of being pulled and sheared at once, `√(σ² + 4τ²)`: twice the most shear there is any way across. ITER's limits are of it.
pub fn together_pa(pulled_pa: f64, sheared_pa: f64) -> f64 {
    pulled_pa.hypot(2.0 * sheared_pa)
}

/// How a closed coil through `joints`, `(R, Z)`, with a section for each stretch (the last goes back to the first joint), bears being pushed along the ring with `pushes_n` on each stretch, one of `coils` alike. The braces and it are of steel as stiff as
/// `youngs_pa`, which narrows by `poisson` of what it is drawn out.
///
/// # Returns
///
/// `None` if nothing holds it.
pub fn wrung(
    joints: &[(f64, f64)],
    sections: &[Section],
    pushes_n: &[f64],
    braces: &[Brace],
    coils: usize,
    (youngs_pa, poisson): (f64, f64),
) -> Option<Sideways> {
    let count = joints.len();
    assert!(sections.len() == count && pushes_n.len() == count);
    let shear_pa = 0.5 * youngs_pa / (1.0 + poisson);
    let stretch = |i: usize| {
        let (a, b) = (joints[i], joints[(i + 1) % count]);
        let long = (b.0 - a.0).hypot(b.1 - a.1);
        (
            long,
            ((b.0 - a.0) / long, (b.1 - a.1) / long),
            0.5 * (a.0 + b.0),
        )
    };
    let beams: Vec<[[f64; 6]; 6]> = (0..count)
        .map(|i| beam(stretch(i).0, &sections[i], youngs_pa, shear_pa))
        .collect();
    let turned: Vec<[[f64; 6]; 6]> = (0..count).map(|i| turn(stretch(i).1)).collect();
    let mut matrix = vec![vec![0.0; 3 * count]; 3 * count];
    let mut right = vec![0.0; 3 * count];
    for i in 0..count {
        let place = |k: usize| 3 * ((i + k / 3) % count) + k % 3;
        for p in 0..6 {
            for q in 0..6 {
                let sum: f64 = (0..6)
                    .flat_map(|m| (0..6).map(move |n| (m, n)))
                    .map(|(m, n)| turned[i][m][p] * beams[i][m][n] * turned[i][n][q])
                    .sum();
                matrix[place(p)][place(q)] += sum;
            }
        }
        for k in [0, 3] {
            right[place(k)] += 0.5 * pushes_n[i];
        }
    }
    // The braces: each a spring against being sheared, shared out over its stretches as they are long.
    let sheared: Vec<(f64, Vec<usize>)> = braces
        .iter()
        .map(|brace| {
            let (from, to) = brace.joints;
            let across: Vec<usize> = (0..(to + count - from) % count)
                .map(|k| (from + k) % count)
                .collect();
            let high: f64 = across.iter().map(|&i| stretch(i).0).sum();
            let mean = across
                .iter()
                .map(|&i| stretch(i).2 * stretch(i).0)
                .sum::<f64>()
                / high;
            let pitch = 2.0 * PI * mean / coils as f64;
            // One edge moved along by a metre against the other: bent as a short beam clamped to both cases, and sheared. Where they lean on it, only sheared, cases and all.
            let gives = if brace.clear_m > 0.0 {
                brace.clear_m.powi(3) / (youngs_pa * brace.thick_m * high.powi(3))
                    + 1.2 * brace.clear_m / (shear_pa * brace.thick_m * high)
            } else {
                pitch / (shear_pa * brace.thick_m * high)
            };
            (pitch * pitch / (gives * high), across)
        })
        .collect();
    let strain = |i: usize| {
        let (long, way, out) = stretch(i);
        [
            (i, -1.0 / long - 0.5 * way.0 / out),
            ((i + 1) % count, 1.0 / long - 0.5 * way.0 / out),
        ]
    };
    for (stiff, across) in &sheared {
        for &i in across {
            let ends = strain(i);
            for (a, da) in ends {
                for (b, db) in ends {
                    matrix[3 * a][3 * b] += stiff * stretch(i).0 * da * db;
                }
            }
        }
    }
    // Nothing keeps it from turning about the axis, and nothing has to: hold one joint.
    matrix[0][0] *= 2.0;
    let moved = solved(matrix, right)?;
    let stretches = (0..count)
        .map(|i| {
            let at: Vec<f64> = (0..6)
                .map(|k| moved[3 * ((i + k / 3) % count) + k % 3])
                .collect();
            let own: Vec<f64> = (0..6)
                .map(|m| (0..6).map(|q| turned[i][m][q] * at[q]).sum())
                .collect();
            let force = |m: usize| (0..6).map(|n| beams[i][m][n] * own[n]).sum::<f64>();
            Wrung {
                bending_n_m: 0.5 * (force(4) - force(1)),
                twist_n_m: force(5),
                moved_m: 0.5 * (at[0] + at[3]),
            }
        })
        .collect();
    let braces_n = braces
        .iter()
        .zip(&sheared)
        .map(|(_, (stiff, across))| {
            across
                .iter()
                .map(|&i| {
                    let (long, _, out) = stretch(i);
                    let slides: f64 = strain(i).iter().map(|&(k, d)| d * moved[3 * k]).sum();
                    stiff * slides * long / (2.0 * PI * out / coils as f64)
                })
                .sum()
        })
        .collect();
    Some(Sideways {
        stretches,
        braces_n,
    })
}

/// A straight piece's stiffness against being moved, tilted along its length and twisted, at each end.
fn beam(long: f64, section: &Section, youngs_pa: f64, shear_pa: f64) -> [[f64; 6]; 6] {
    let bends = youngs_pa * section.deep_m * section.wide_m.powi(3) / 12.0;
    let (a, b) = section.sides();
    let turns = shear_pa * twists(a, b).0 * a * b.powi(3) / long;
    let (one, two, three) = (bends / long, bends / long.powi(2), bends / long.powi(3));
    let (f, s, w) = (12.0 * three, 6.0 * two, turns);
    [
        [f, s, 0.0, -f, s, 0.0],
        [s, 4.0 * one, 0.0, -s, 2.0 * one, 0.0],
        [0.0, 0.0, w, 0.0, 0.0, -w],
        [-f, -s, 0.0, f, -s, 0.0],
        [s, 2.0 * one, 0.0, -s, 4.0 * one, 0.0],
        [0.0, 0.0, -w, 0.0, 0.0, w],
    ]
}

/// From how far a joint is moved and turned about `R` and `Z` to how far it is moved, tilted along `way` and twisted about it.
fn turn((r, z): (f64, f64)) -> [[f64; 6]; 6] {
    let mut all = [[0.0; 6]; 6];
    for k in [0, 3] {
        all[k][k] = 1.0;
        (all[k + 1][k + 1], all[k + 1][k + 2]) = (-z, r);
        (all[k + 2][k + 1], all[k + 2][k + 2]) = (r, z);
    }
    all
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/sideways_tests.rs"]
mod tests;
