//! What a tokamak's main coils make uneven round the ring, as they are single coils and not a sheet, and the field its ions then fly in.
//!
//! Between two coils the field is weaker than under one: it *ripples*. Helium made by fusion that is turned back near there drifts up or down and out, or wanders from one turn to the next until it is out
//! (G. J. Kramer et al. (2009), "Fusion-born alpha particle ripple loss studies in ITER", PPPL-4363, read 2026-12-29: with ITER's eighteen coils and no iron to even them, over `1%` at the plasma's edge, some
//! `1%` of the helium's power is lost in its steady run, and half that or less in its short one).
//!
//! ```text
//! δ = (B_most − B_least) / (B_most + B_least)      round the ring at one (R, Z)
//! ```
//!
//! # What is left out
//!
//! Iron put between coils to even their field, as ITER has: what is lost here is lost without it. How the plasma answers. The winding is a line, over a metre off.

use crate::physics_utils::plasma::bent::BentCoil;
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::tables::FieldTable;
use crate::physics_utils::plasma::traced::Spot;
use crate::physics_utils::plasma::twisters::Evened;
use crate::projects::fluids::constants::*;
use crate::projects::fluids::reactor_frame::{coil, coil_a, coil_count};
use std::f64::consts::TAU;
use std::sync::Arc;

/// The main coils of `machine`, a tokamak whose coils are flat, as lines: `count` of them, that make its field together.
pub fn flat_coils(machine: &Tokamak, count: usize) -> Vec<BentCoil> {
    let way = coil(machine).0;
    let amps = coil_a(machine) * coil_count(machine) as f64 / count as f64;
    // The inner leg, which `coil` leaves out as it is straight, cut as finely as the rest.
    let (top, bottom) = (way[0], way[way.len() - 1]);
    let pieces = ((top.1 - bottom.1) / REACTOR_RIPPLE_PIECE_M).ceil() as usize;
    let leg = (1..pieces).map(|k| {
        let t = k as f64 / pieces as f64;
        (
            bottom.0 + t * (top.0 - bottom.0),
            bottom.1 + t * (top.1 - bottom.1),
        )
    });
    // From the inner side over the top, as the hybrid's go.
    let round: Vec<Spot> = way.iter().copied().chain(leg).collect();
    (0..count)
        .map(|k| {
            let (s, c) = (TAU * (k as f64 + 0.5) / count as f64).sin_cos();
            BentCoil {
                middle: round.iter().map(|&(r, z)| [r * c, r * s, z]).collect(),
                amps,
                pack_m: (1.0, 1.0),
                faces: Vec::new(),
            }
        })
        .collect()
}

/// How much the field of `coils`, of which `count` stand evenly round the ring, ripples at `(R, Z)`: half of what there is between its most and its least, over the mean.
pub fn ripple(coils: &[BentCoil], count: usize, (r, z): Spot) -> f64 {
    let (least, most) = (0..REACTOR_RIPPLE_LAYERS)
        .map(|k| {
            let (s, c) = (TAU * k as f64 / (REACTOR_RIPPLE_LAYERS * count) as f64).sin_cos();
            let [x, y, _] = crate::physics_utils::plasma::bent::field_t(coils, [r * c, r * s, z]);
            (y * c - x * s).abs()
        })
        .fold((f64::INFINITY, 0.0_f64), |(l, m), b| (l.min(b), m.max(b)));
    (most - least) / (most + least)
}

/// What some coils' field differs by from a sheet's, `(B_R, B_φ, B_Z)` in teslas at the field their machine has: over the box from `low` to `high`, `(R, Z)` in metres, layer by layer round one of the parts of the ring that are alike.
pub struct Uneven {
    low: Spot,
    high: Spot,
    spacing_m: Spot,
    layers: usize,
    alike: usize,
    field_t: f64,
    nodes: Vec<[f64; 3]>,
}

impl Uneven {
    /// That of `coils`, `alike` parts of the ring of which are alike, which make `machine`'s field. Where a place `is_clear` of them; else it is nought. The box is from the first place to the second, in so many layers.
    pub fn new(
        machine: &Tokamak,
        coils: Vec<BentCoil>,
        alike: usize,
        is_clear: &(dyn Fn(Spot) -> bool + Sync),
        (low, high, layers): (Spot, Spot, usize),
    ) -> Self {
        let [wide, tall] = REACTOR_HYBRID_UNEVEN;
        let spacing_m = (
            (high.0 - low.0) / (wide - 1) as f64,
            (high.1 - low.1) / (tall - 1) as f64,
        );
        let theirs = Evened::new(coils, alike, low, high);
        let layer = |k: usize| -> Vec<[f64; 3]> {
            let (s, c) = (TAU * k as f64 / (layers * alike) as f64).sin_cos();
            (0..wide * tall)
                .map(|n| {
                    let r = low.0 + (n % wide) as f64 * spacing_m.0;
                    let z = low.1 + (n / wide) as f64 * spacing_m.1;
                    if !is_clear((r, z)) {
                        return [0.0; 3];
                    }
                    let [x, y, up] = theirs.field_t([r * c, r * s, z]);
                    let flat = machine.field_t * machine.major_radius_m / r;
                    [x * c + y * s, y * c - x * s - flat, up]
                })
                .collect()
        };
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let numbers: Vec<usize> = (0..layers).collect();
        let nodes = std::thread::scope(|scope| {
            let work: Vec<_> = numbers
                .chunks(layers.div_ceil(threads))
                .map(|part| {
                    let layer = &layer;
                    scope.spawn(move || part.iter().flat_map(|k| layer(*k)).collect::<Vec<_>>())
                })
                .collect();
            work.into_iter()
                .flat_map(|w| w.join().unwrap_or_default())
                .collect()
        });
        Self {
            low,
            high,
            spacing_m,
            layers,
            alike,
            field_t: machine.field_t,
            nodes,
        }
    }

    /// Whether it is over that box, in so many layers.
    pub fn is_over(&self, low: Spot, high: Spot, layers: usize) -> bool {
        self.low == low && self.high == high && self.layers == layers
    }

    /// Layer `k`'s at `(R, Z)`, in straight lines between its nodes.
    fn at(&self, k: usize, (r, z): Spot) -> [f64; 3] {
        let [wide, tall] = REACTOR_HYBRID_UNEVEN;
        let place = |at: f64, from: f64, apart: f64, count: usize| {
            let nodes = (at - from) / apart;
            let first = nodes.floor().clamp(0.0, (count - 2) as f64);
            (first as usize, (nodes - first).clamp(0.0, 1.0))
        };
        let (i, x) = place(r, self.low.0, self.spacing_m.0, wide);
        let (j, y) = place(z, self.low.1, self.spacing_m.1, tall);
        let first = (k * tall + j) * wide + i;
        let [a, b, c, d] = [0, 1, wide, wide + 1].map(|on| self.nodes[first + on]);
        std::array::from_fn(|n| {
            (1.0 - y) * ((1.0 - x) * a[n] + x * b[n]) + y * ((1.0 - x) * c[n] + x * d[n])
        })
    }
}

/// `plasma`'s own field over the box round it and `margin_m` more, with what its coils make uneven, as `uneven` has it over that box. `size` is the nodes along `R` and `Z`, and the layers.
pub fn table(
    plasma: &Equilibrium,
    margin_m: f64,
    [wide, tall, layers]: [usize; 3],
    uneven: impl FnOnce(Spot, Spot) -> Arc<Uneven>,
) -> FieldTable {
    let even = FieldTable::of_size(plasma, margin_m, [wide, tall]);
    let [low, high] = [0.0, 1.0].map(|t| {
        (
            even.corner_m[0] + t * (wide - 1) as f64 * even.spacing_m[0],
            even.corner_m[1] + t * (tall - 1) as f64 * even.spacing_m[1],
        )
    });
    let uneven = uneven(low, high);
    let stronger = plasma.machine().field_t / uneven.field_t;
    let nodes = (0..layers)
        .flat_map(|k| (0..wide * tall).map(move |n| (k, n)))
        .map(|(k, n)| {
            let at = (
                low.0 + (n % wide) as f64 * even.spacing_m[0],
                low.1 + (n / wide) as f64 * even.spacing_m[1],
            );
            let add = uneven.at(k, at);
            let [out, round, up, level] = even.nodes[n];
            let with = |b: f32, i: usize| b + (stronger * add[i]) as f32;
            [with(out, 0), with(round, 1), with(up, 2), level]
        })
        .collect();
    FieldTable {
        layers,
        alike: uneven.alike,
        nodes,
        ..even
    }
}

/// That of a tokamak held by `count` flat coils.
pub fn rippled(
    plasma: &Equilibrium,
    margin_m: f64,
    [wide, tall]: [usize; 2],
    count: usize,
) -> FieldTable {
    let machine = plasma.machine();
    let round: Vec<Spot> = flat_coils(machine, count)[0]
        .middle
        .iter()
        .map(|p| (p[0].hypot(p[1]), p[2]))
        .collect();
    let is_clear = |(r, z): Spot| {
        round
            .iter()
            .all(|p| (p.0 - r).hypot(p.1 - z) > REACTOR_HYBRID_WALL_M)
    };
    let size = [wide, tall, REACTOR_RIPPLE_LAYERS];
    table(plasma, margin_m, size, |low, high| {
        Arc::new(Uneven::new(
            machine,
            flat_coils(machine, count),
            count,
            &is_clear,
            (low, high, REACTOR_RIPPLE_LAYERS),
        ))
    })
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/uneven_tests.rs"]
mod tests;
