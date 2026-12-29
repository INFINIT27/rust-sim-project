//! A stellarator: a ring of plasma held by bent coils alone, which twist the field themselves, so that no current has to be driven through it.
//!
//! What stops a tokamak in the end is the current its field needs. Here there is none to keep up, and nothing that runs out. What it asks for instead is coils bent every way, in a strong field, held against each other.
//!
//! The plasma's shape is published ([`STELLARATOR_EDGE`]); the coils for it were found here ([`STELLARATOR_COILS`]). Both are for a ring of any size: they grow with it.
//!
//! `z` is up along the axis, as in [`bent`](super::bent).
//!
//! # What is left out
//!
//! The field is that of the coils alone. The plasma's pressure drives a current of its own in this kind of shape, which moves its edge and its twist: that is not reckoned.

use super::bent::{field_t, BentCoil, Place};
use super::constants::{STELLARATOR_COILS, STELLARATOR_COIL_SHARES, STELLARATOR_EDGE};
use super::tables::FieldTable;
use super::traced::{Spot, Traced};
use std::f64::consts::{PI, TAU};

/// How many parts of its ring are alike.
pub const ALIKE: usize = 2; // ALGORITHM CONSTANT: the published shape's, not to be tuned

/// How many corners a coil's middle line has.
const CORNERS: usize = 120; // ALGORITHM CONSTANT: at twice as many, the twist and the pushes are the same to a thousandth and a hundredth

/// Places round one of the parts that are alike where the surfaces are measured, and the steps lines are followed in.
pub const LAYERS: usize = 192; // ALGORITHM CONSTANT: at twice as many the middle is the same to a tenth of a millimetre

/// Surfaces that are measured, with the edge.
const SURFACES: usize = 8; // ALGORITHM CONSTANT: evenly far apart; between two the way out is taken to go evenly

/// How many of the parts that are alike each line is followed through.
const ROUNDS: usize = 400; // ALGORITHM CONSTANT: its marks are then some hundredths of a metre apart

/// Ways about the middle in which the edge is measured.
const WAYS: usize = 720; // ALGORITHM CONSTANT: at a quarter as many a sharp corner is cut by seven millimetres

/// Round how many places the mean of the field is taken.
const ROUND: usize = 180; // ALGORITHM CONSTANT: it is the coils' current to a millionth, by Ampère's law

/// `(R, Z)` of the plasma's edge, `theta` the short way and `phi` the long way round, for a ring of `major_m`.
pub fn edge_m(major_m: f64, theta: f64, phi: f64) -> (f64, f64) {
    let of = STELLARATOR_EDGE.iter().map(|&(n, m, r, z)| {
        let (s, c) = (m * theta - ALIKE as f64 * n * phi).sin_cos();
        (r * c, z * s)
    });
    let (r, z) = of.fold((0.0, 0.0), |sum, one| (sum.0 + one.0, sum.1 + one.1));
    (major_m * r, major_m * z)
}

/// Its coils for a ring of `major_m`, with a field of `mean_t` round the circle of that radius on the average, wound square with `winding_a_m2` through each square metre: of each kind its four, one after the other.
pub fn coils(major_m: f64, mean_t: f64, winding_a_m2: f64) -> Vec<BentCoil> {
    coils_cut(major_m, mean_t, winding_a_m2, CORNERS)
}

/// The same, each cut into `corners` pieces.
pub fn coils_cut(major_m: f64, mean_t: f64, winding_a_m2: f64, corners: usize) -> Vec<BentCoil> {
    let mut all = Vec::new();
    for (waves, share) in STELLARATOR_COILS.iter().zip(STELLARATOR_COIL_SHARES) {
        let line: Vec<Place> = (0..corners)
            .map(|k| {
                let turn = TAU * k as f64 / corners as f64;
                waves.map(|of| {
                    let sum: f64 = of[1..]
                        .chunks(2)
                        .zip(1..)
                        .map(|(pair, m)| {
                            let (s, c) = (f64::from(m) * turn).sin_cos();
                            pair[0] * c + pair[1] * s
                        })
                        .sum();
                    major_m * (of[0] + sum)
                })
            })
            .collect();
        // Half a turn about the axis, and half a turn about the line it is alike across: there the current runs the other way.
        for (x, y, z, way) in [
            (1.0, 1.0, 1.0, 1.0),
            (-1.0, -1.0, 1.0, 1.0),
            (1.0, -1.0, -1.0, -1.0),
            (-1.0, 1.0, -1.0, -1.0),
        ] {
            all.push(BentCoil {
                middle: line
                    .iter()
                    .map(|p| [x * p[0], y * p[1], z * p[2]])
                    .collect(),
                amps: way * share,
                pack_m: (1.0, 1.0),
                faces: Vec::new(),
            });
        }
    }
    let by = mean_t / mean_round_t(&all, major_m);
    for coil in &mut all {
        coil.amps *= by;
        let side = (coil.amps.abs() / winding_a_m2).sqrt();
        coil.pack_m = (side, side);
    }
    all
}

/// The field of `coils` round the circle of `radius_m`, on the average, in teslas.
pub fn mean_round_t(coils: &[BentCoil], radius_m: f64) -> f64 {
    let sum: f64 = (0..ROUND)
        .map(|k| {
            let (s, c) = (TAU * (k as f64 + 0.5) / ROUND as f64).sin_cos();
            let [x, y, _] = field_t(coils, [radius_m * c, radius_m * s, 0.0]);
            y * c - x * s
        })
        .sum();
    sum / ROUND as f64
}

/// Its field in a table, and the surfaces inside its plasma that the field's lines keep to.
///
/// No formula has them: a line is followed through the table for each, for `ROUNDS` of the parts that are alike, and where it goes is the surface. The outermost is the published edge.
#[derive(Clone, Debug)]
pub struct Inside {
    /// The field, for the ions: how far out a node is is its [`level`](Self::level).
    pub table: FieldTable,
    /// The middle at each of [`LAYERS`] places, evenly round one of the parts that are alike.
    pub middle: Vec<Spot>,
    /// The share of the volume within each surface, from the middle (`0`) to the edge (`1`).
    pub shares: Vec<f64>,
    /// How far each is from the middle, at each place round and each way about it from outwards.
    reach_m: Vec<Vec<Vec<f64>>>,
}

/// A wall round the plasma.
#[derive(Clone, Debug)]
pub struct Wall {
    middle: Vec<Spot>,
    /// How far it is from the middle, at each place round and each way about it.
    reach_m: Vec<Vec<f64>>,
}

impl Wall {
    /// The middle at `phi`, and how far the wall is from it `way` about it.
    fn reach(&self, phi: f64, way: f64) -> f64 {
        let layer = (phi / TAU * ALIKE as f64).rem_euclid(1.0) * LAYERS as f64;
        let (low, high) = (layer as usize % LAYERS, (layer as usize + 1) % LAYERS);
        let turn = (way / TAU).rem_euclid(1.0) * WAYS as f64;
        let (from, to) = (turn as usize % WAYS, (turn as usize + 1) % WAYS);
        let one = |k: usize| {
            self.reach_m[k][from] + turn.fract() * (self.reach_m[k][to] - self.reach_m[k][from])
        };
        one(low) + layer.fract() * (one(high) - one(low))
    }

    /// Its middle at `phi`.
    pub fn middle(&self, phi: f64) -> Spot {
        let layer = (phi / TAU * ALIKE as f64).rem_euclid(1.0) * LAYERS as f64;
        let (a, b) = (
            self.middle[layer as usize % LAYERS],
            self.middle[(layer as usize + 1) % LAYERS],
        );
        let on = layer.fract();
        (a.0 + on * (b.0 - a.0), a.1 + on * (b.1 - a.1))
    }

    /// Whether `(R, Z)` at `phi` is past it.
    pub fn is_past(&self, (r, z): Spot, phi: f64) -> bool {
        let m = self.middle(phi);
        let (x, y) = (r - m.0, z - m.1);
        x.hypot(y) > self.reach(phi, y.atan2(x))
    }

    /// The place on it `way` about its middle, at `phi`.
    pub fn spot(&self, way: f64, phi: f64) -> Spot {
        let (m, out) = (self.middle(phi), self.reach(phi, way));
        (m.0 + out * way.cos(), m.1 + out * way.sin())
    }
}

/// How far `round`, in order of its angle about the middle, is from it in each of `WAYS`. `None` if some way it is not seen from there, or more than once.
fn reached(round: &[(f64, f64)]) -> Option<Vec<f64>> {
    let mut ways = vec![*round.first()?];
    for next in round[1..].iter().chain([&round[0]]) {
        let last = ways[ways.len() - 1];
        let on = (next.0 - last.0 + PI).rem_euclid(TAU) - PI;
        if on < 0.0 {
            return None;
        }
        ways.push((last.0 + on, next.1));
    }
    let from = ways[0].0;
    ((ways[ways.len() - 1].0 - from - TAU).abs() < 1.0e-6).then(|| {
        (0..WAYS)
            .map(|w| {
                let way = from + (TAU * w as f64 / WAYS as f64 - from).rem_euclid(TAU);
                let on = ways
                    .partition_point(|p| p.0 <= way)
                    .clamp(1, ways.len() - 1);
                let (a, b) = (ways[on - 1], ways[on]);
                a.1 + (b.1 - a.1) * (way - a.0) / (b.0 - a.0).max(1.0e-12)
            })
            .collect()
    })
}

/// How far round layer `k` is.
fn round_at(k: usize) -> f64 {
    TAU * k as f64 / (LAYERS * ALIKE) as f64
}

impl Inside {
    /// Those of a ring of `major_m` in `field`: the table has `size` nodes along `R` and `Z` in `layers` layers, over the box round the plasma and `margin_m` more. `None` if lines do not keep to surfaces there.
    pub fn new(
        major_m: f64,
        field: &(dyn Fn(Place) -> Place + Sync),
        size: [usize; 2],
        layers: usize,
        margin_m: f64,
    ) -> Option<Self> {
        let mut table = tabled(major_m, field, size, layers, margin_m);
        let by_table = |[x, y, z]: Place| {
            let (r, phi) = (x.hypot(y), y.atan2(x));
            let [[out, round, up], _] = table.between([r, z], phi);
            let (s, c) = phi.sin_cos();
            [out * c - round * s, out * s + round * c, up]
        };
        let traced = Traced {
            field: &by_table,
            alike: ALIKE,
            steps: LAYERS,
        };
        let (outer, inner) = (edge_m(major_m, 0.0, 0.0), edge_m(major_m, PI, 0.0));
        let start = traced.middle((0.5 * (outer.0 + inner.0), 0.0))?;
        let middle: Vec<Spot> = traced.through(start)?.into_iter().take(LAYERS).collect();
        let seen = |p: Spot, k: usize| {
            let (x, y) = (p.0 - middle[k].0, p.1 - middle[k].1);
            (y.atan2(x), x.hypot(y))
        };
        let mut reach_m = Vec::new();
        for n in 1..SURFACES {
            let out = n as f64 / SURFACES as f64;
            let mut at = (start.0 + out * (outer.0 - start.0), start.1);
            let mut rounds = vec![Vec::new(); LAYERS];
            for _ in 0..ROUNDS {
                let part = traced.through(at)?;
                for (k, p) in part[..LAYERS].iter().enumerate() {
                    rounds[k].push(seen(*p, k));
                }
                at = part[LAYERS];
            }
            for round in &mut rounds {
                round.sort_by(|a, b| a.0.total_cmp(&b.0));
            }
            reach_m.push(
                rounds
                    .iter()
                    .map(|r| reached(r))
                    .collect::<Option<Vec<_>>>()?,
            );
        }
        let edge = (0..LAYERS).map(|k| {
            let corners = 4 * WAYS;
            let round: Vec<_> = (0..corners)
                .map(|j| {
                    seen(
                        edge_m(major_m, TAU * j as f64 / corners as f64, round_at(k)),
                        k,
                    )
                })
                .collect();
            reached(&round)
        });
        reach_m.push(edge.collect::<Option<Vec<_>>>()?);
        // By `∮ ½ R² dZ` at each place round the ring.
        let holds: Vec<f64> = reach_m
            .iter()
            .map(|surface| {
                let slices = surface.iter().zip(&middle).map(|(round, m)| {
                    let at = |w: usize| {
                        let (s, c) = (TAU * w as f64 / WAYS as f64).sin_cos();
                        (m.0 + round[w % WAYS] * c, m.1 + round[w % WAYS] * s)
                    };
                    (0..WAYS)
                        .map(|w| {
                            let (a, b) = (at(w), at(w + 1));
                            0.125 * (a.0 + b.0).powi(2) * (b.1 - a.1)
                        })
                        .sum::<f64>()
                });
                slices.sum()
            })
            .collect();
        let whole = holds[holds.len() - 1];
        let shares = std::iter::once(0.0)
            .chain(holds.iter().map(|v| v / whole))
            .collect();
        let mut all = Self {
            table: table.clone(),
            middle,
            shares,
            reach_m,
        };
        for (n, node) in table.nodes.iter_mut().enumerate() {
            let (i, j) = (n % size[0], n / size[0] % size[1]);
            let at = (
                table.corner_m[0] + i as f64 * table.spacing_m[0],
                table.corner_m[1] + j as f64 * table.spacing_m[1],
            );
            let phi = TAU * (n / (size[0] * size[1])) as f64 / (layers * ALIKE) as f64;
            node[3] = all.level(at, phi) as f32;
        }
        all.table = table;
        Some(all)
    }

    /// The middle at `phi`, and how far each surface is from it `way` about it.
    fn at(&self, phi: f64, way: f64) -> (Spot, impl Fn(usize) -> f64 + '_) {
        let layer = (phi / TAU * ALIKE as f64).rem_euclid(1.0) * LAYERS as f64;
        let (low, high) = (layer as usize % LAYERS, (layer as usize + 1) % LAYERS);
        let on = layer.fract();
        let turn = (way / TAU).rem_euclid(1.0) * WAYS as f64;
        let (from, to) = (turn as usize % WAYS, (turn as usize + 1) % WAYS);
        let mix = |a: f64, b: f64, t: f64| a + t * (b - a);
        let (a, b) = (self.middle[low], self.middle[high]);
        let reach = move |surface: usize| {
            let Some(rounds) = surface.checked_sub(1).map(|n| &self.reach_m[n]) else {
                return 0.0;
            };
            let one = |k: usize| mix(rounds[k][from], rounds[k][to], turn.fract());
            mix(one(low), one(high), on)
        };
        ((mix(a.0, b.0, on), mix(a.1, b.1, on)), reach)
    }

    /// How far out `(R, Z)` is at `phi`: the share of the volume that is further in, `1` at the edge and more outside it.
    pub fn level(&self, (r, z): Spot, phi: f64) -> f64 {
        let (middle, _) = self.at(phi, 0.0);
        let (x, y) = (r - middle.0, z - middle.1);
        let (_, reach) = self.at(phi, y.atan2(x));
        let (out, last) = (x.hypot(y), self.shares.len() - 1);
        let edge = reach(last);
        if out >= edge {
            return (out / edge).powi(2);
        }
        let n = (1..last).find(|n| out < reach(*n)).unwrap_or(last);
        let (a, b) = (reach(n - 1), reach(n));
        // The way out goes about as the root of what is within.
        let (low, high) = (self.shares[n - 1].sqrt(), self.shares[n].sqrt());
        (low + (high - low) * (out - a) / (b - a)).powi(2)
    }

    /// The place on the surface at `level`, `way` about the middle, at `phi`.
    pub fn spot(&self, level: f64, way: f64, phi: f64) -> Spot {
        let (middle, reach) = self.at(phi, way);
        let last = self.shares.len() - 1;
        let n = (1..last).find(|n| level < self.shares[*n]).unwrap_or(last);
        let (low, high) = (self.shares[n - 1].sqrt(), self.shares[n].sqrt());
        let (a, b) = (reach(n - 1), reach(n));
        let out = a + (b - a) * (level.sqrt() - low) / (high - low);
        (middle.0 + out * way.cos(), middle.1 + out * way.sin())
    }

    /// The way about the middle in which `(R, Z)` is at `phi`, from outwards.
    pub fn way(&self, (r, z): Spot, phi: f64) -> f64 {
        let (middle, _) = self.at(phi, 0.0);
        (z - middle.1).atan2(r - middle.0)
    }

    /// The wall `gap_m` outside the edge all round, across it in the plane of each `φ`.
    pub fn outside(&self, gap_m: f64) -> Wall {
        let last = self.shares.len() - 1;
        let reach_m = (0..LAYERS).map(|k| {
            let middle = self.middle[k];
            let edge = |w: usize| {
                let (s, c) = (TAU * (w % WAYS) as f64 / WAYS as f64).sin_cos();
                let out = self.reach_m[last - 1][k][w % WAYS];
                (middle.0 + out * c, middle.1 + out * s)
            };
            let edge: Vec<Spot> = (0..WAYS).map(edge).collect();
            (0..WAYS)
                .map(|w| {
                    let (s, c) = (TAU * w as f64 / WAYS as f64).sin_cos();
                    let near_m = |out: f64| {
                        let at = (middle.0 + out * c, middle.1 + out * s);
                        let far = |p: &Spot| (p.0 - at.0).powi(2) + (p.1 - at.1).powi(2);
                        edge.iter().map(far).fold(f64::INFINITY, f64::min).sqrt()
                    };
                    // Halved down to where it is so far from all of the edge.
                    let from = self.reach_m[last - 1][k][w];
                    let (mut low, mut high) = (from, from + 6.0 * gap_m);
                    for _ in 0..20 {
                        let out = 0.5 * (low + high);
                        if near_m(out) < gap_m {
                            low = out;
                        } else {
                            high = out;
                        }
                    }
                    low
                })
                .collect()
        });
        Wall {
            middle: self.middle.clone(),
            reach_m: reach_m.collect(),
        }
    }

    /// `count` places, `(R, Z, φ)` and their [`level`](Self::level), as many in each part of the plasma as its volume times `density` there: always the same ones. `density` is of the level, and at most `1`. Fewer, if it is next to nothing everywhere.
    pub fn births(&self, count: usize, density: impl Fn(f64) -> f64) -> Vec<([f64; 3], f64)> {
        let (corner, step) = (self.table.corner_m, self.table.spacing_m);
        let across = [0, 1].map(|i| step[i] * (self.table.size[i] - 1) as f64);
        // Whole numbers written backwards to four bases (Halton's) spread evenly, whichever are kept.
        let back = |mut i: usize, base: usize| {
            let (mut sum, mut part) = (0.0, 1.0);
            while i > 0 {
                part /= base as f64;
                sum += part * (i % base) as f64;
                i /= base;
            }
            sum
        };
        (1..=1000 * count)
            .filter_map(|i| {
                let r = corner[0] + across[0] * back(i, 2);
                let z = corner[1] + across[1] * back(i, 3);
                let phi = TAU / ALIKE as f64 * back(i, 5);
                let level = self.level((r, z), phi);
                let share = r / (corner[0] + across[0]);
                (level < 1.0 && back(i, 7) < share * density(level)).then_some(([r, z, phi], level))
            })
            .take(count)
            .collect()
    }
}

/// `field` over the box round the plasma's edge and `margin_m` more. How far out a node is is left at nothing.
fn tabled(
    major_m: f64,
    field: &(dyn Fn(Place) -> Place + Sync),
    size: [usize; 2],
    layers: usize,
    margin_m: f64,
) -> FieldTable {
    let edge = (0..layers).flat_map(|k| {
        let phi = TAU * k as f64 / (layers * ALIKE) as f64;
        (0..WAYS).map(move |j| edge_m(major_m, TAU * j as f64 / WAYS as f64, phi))
    });
    let far = (f64::INFINITY, f64::INFINITY);
    let (low, high) = edge.fold((far, (0.0_f64, 0.0_f64)), |(low, high), (r, z)| {
        ((low.0.min(r), low.1.min(z)), (high.0.max(r), high.1.max(z)))
    });
    let corner_m = [low.0 - margin_m, low.1 - margin_m];
    let spacing_m = [
        (high.0 + margin_m - corner_m[0]) / (size[0] - 1) as f64,
        (high.1 + margin_m - corner_m[1]) / (size[1] - 1) as f64,
    ];
    let layer = |k: usize| -> Vec<[f32; 4]> {
        let (s, c) = (TAU * k as f64 / (layers * ALIKE) as f64).sin_cos();
        (0..size[0] * size[1])
            .map(|n| {
                let r = corner_m[0] + (n % size[0]) as f64 * spacing_m[0];
                let z = corner_m[1] + (n / size[0]) as f64 * spacing_m[1];
                let [x, y, up] = field([r * c, r * s, z]);
                [x * c + y * s, y * c - x * s, up, 0.0].map(|v| v as f32)
            })
            .collect()
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    // Half a turn about the line it is alike across brings one half of these layers to the other, upside down.
    let numbers: Vec<usize> = (0..=layers / 2).collect();
    let mut nodes: Vec<[f32; 4]> = std::thread::scope(|scope| {
        let work: Vec<_> = numbers
            .chunks(numbers.len().div_ceil(threads))
            .map(|part| {
                let layer = &layer;
                scope.spawn(move || part.iter().flat_map(|k| layer(*k)).collect::<Vec<_>>())
            })
            .collect();
        work.into_iter()
            .flat_map(|w| w.join().unwrap_or_default())
            .collect()
    });
    let each = size[0] * size[1];
    for k in layers / 2 + 1..layers {
        for n in 0..each {
            let (i, j) = (n % size[0], size[1] - 1 - n / size[0]);
            let [out, round, up, _] = nodes[(layers - k) * each + j * size[0] + i];
            nodes.push([-out, round, up, 0.0]);
        }
    }
    FieldTable {
        size,
        corner_m,
        spacing_m,
        layers,
        alike: ALIKE,
        nodes,
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/stellarator_tests.rs"]
mod tests;
