//! What a tokamak's plasma looks like to many ions at once: its field on a grid, and where in it ions
//! belong.
//!
//! An [`Equilibrium`] is exact but slow to ask a hundred thousand ions' worth of questions.
//! [`FieldTable`] asks it once at each node of a grid in `(R, Z)`; since the field is the same all the way
//! round, two dimensions are enough. [`births`] draws places from the plasma, as many in each part of
//! it as a density of the caller's says. The GPU's ions
//! ([`crate::compute::plasma_ions`]) use both.

use super::constants::{BIRTH_GRID, FIELD_TABLE_COLUMNS, FIELD_TABLE_ROWS};
use super::equilibrium::Equilibrium;

/// A field on a grid in `(R, Z)`, read between nodes in straight lines.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldTable {
    /// Nodes along `R`, and along `Z`.
    pub size: [usize; 2],
    /// The first node's `(R, Z)`.
    pub corner_m: [f64; 2],
    /// Between nodes, along `R` and `Z`.
    pub spacing_m: [f64; 2],
    /// Layers round one of the parts of the ring that are alike, evenly from its start: `1` where it is alike all round.
    pub layers: usize,
    /// How many such parts there are.
    pub alike: usize,
    /// `(B_R, B_φ, B_Z)` in tesla and the normalised flux (`1` at the plasma's edge, at least `1`
    /// outside it), `R` running fastest and the layers slowest.
    pub nodes: Vec<[f32; 4]>,
}

impl FieldTable {
    /// `equilibrium`'s field over the box round its plasma and `margin_m` more on every side (less
    /// towards the axis if the hole in the middle is too small for it).
    pub fn new(equilibrium: &Equilibrium, margin_m: f64) -> Self {
        Self::of_size(
            equilibrium,
            margin_m,
            [FIELD_TABLE_COLUMNS, FIELD_TABLE_ROWS],
        )
    }

    /// The same with `size` nodes along `R` and `Z`.
    pub fn of_size(equilibrium: &Equilibrium, margin_m: f64, size: [usize; 2]) -> Self {
        let machine = equilibrium.machine();
        let (r0, a) = (machine.major_radius_m, machine.minor_radius_m);
        let half = a * machine.elongation + margin_m;
        let first = (r0 - a - margin_m).max(0.5 * (r0 - a));
        let spacing_m = [
            (r0 + a + margin_m - first) / (size[0] - 1) as f64,
            2.0 * half / (size[1] - 1) as f64,
        ];
        let corner_m = [first, -half];
        let nodes = (0..size[1])
            .flat_map(|j| (0..size[0]).map(move |i| (i, j)))
            .map(|(i, j)| {
                let r = corner_m[0] + i as f64 * spacing_m[0];
                let z = corner_m[1] + j as f64 * spacing_m[1];
                let (b_r, b_phi, b_z) = equilibrium.field_components_t(r, z);
                let flux = equilibrium.normalised_flux(r, z);
                // Far outside, the formula's flux can turn back below the edge's.
                let flux = if equilibrium.contains(r, z) {
                    flux
                } else {
                    flux.max(1.0)
                };
                [b_r, b_phi, b_z, flux].map(|v| v as f32)
            })
            .collect();
        Self {
            size,
            corner_m,
            spacing_m,
            layers: 1,
            alike: 1,
            nodes,
        }
    }

    /// The field and how far out it is at `(R, Z)` and `phi` round, between the nodes as the shader reads it: `[[B_R, B_φ, B_Z], [level, 0, 0]]`.
    pub fn between(&self, [r, z]: [f64; 2], phi: f64) -> [[f64; 3]; 2] {
        let place = |at: f64, axis: usize| {
            let nodes = (at - self.corner_m[axis]) / self.spacing_m[axis];
            let low = nodes.floor().clamp(0.0, (self.size[axis] - 2) as f64);
            (low as usize, (nodes - low).clamp(0.0, 1.0))
        };
        let ((i, x), (j, y)) = (place(r, 0), place(z, 1));
        let layer =
            (phi / std::f64::consts::TAU * self.alike as f64).rem_euclid(1.0) * self.layers as f64;
        let low = layer as usize % self.layers;
        let node = |k: usize, j: usize, i: usize, n: usize| {
            f64::from(self.nodes[(k * self.size[1] + j) * self.size[0] + i][n])
        };
        let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
        let of = |n: usize| {
            let flat = |k: usize| {
                mix(
                    mix(node(k, j, i, n), node(k, j, i + 1, n), x),
                    mix(node(k, j + 1, i, n), node(k, j + 1, i + 1, n), x),
                    y,
                )
            };
            mix(flat(low), flat((low + 1) % self.layers), layer.fract())
        };
        [[of(0), of(1), of(2)], [of(3), 0.0, 0.0]]
    }

    /// The strongest field at any node: what an ion turns fastest in.
    pub fn strongest_t(&self) -> f64 {
        self.strongest_within_t(f32::INFINITY)
    }

    /// The strongest at any no further out than `level`: where a corner of the table is beside a coil, no ion that is held gets there.
    pub fn strongest_within_t(&self, level: f32) -> f64 {
        self.nodes
            .iter()
            .filter(|n| n[3] <= level)
            .map(|n| {
                f64::from(n[0])
                    .hypot(f64::from(n[1]))
                    .hypot(f64::from(n[2]))
            })
            .fold(0.0, f64::max)
    }
}

/// A place an ion starts from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Birth {
    /// From the machine's axis.
    pub r_m: f64,
    /// Above its midplane.
    pub z_m: f64,
    /// The share of the plasma's volume on surfaces inside this one: `0` in the middle, `1` at the edge.
    pub inside: f64,
}

/// The middles of a grid's cells in the plasma, `(normalised flux, R, Z)`, from the innermost surface
/// out, and a cell's width and height. A cell's volume goes as its `R`.
fn cells(equilibrium: &Equilibrium) -> (Vec<(f64, f64, f64)>, [f64; 2]) {
    let machine = equilibrium.machine();
    let (r0, a) = (machine.major_radius_m, machine.minor_radius_m);
    let half = a * machine.elongation;
    let step = [2.0 * a / BIRTH_GRID as f64, 2.0 * half / BIRTH_GRID as f64];
    let mut cells: Vec<(f64, f64, f64)> = (0..BIRTH_GRID)
        .flat_map(|j| (0..BIRTH_GRID).map(move |i| (i, j)))
        .map(|(i, j)| {
            let r = r0 - a + (i as f64 + 0.5) * step[0];
            let z = (j as f64 + 0.5) * step[1] - half;
            (equilibrium.normalised_flux(r, z), r, z)
        })
        .filter(|&(_, r, z)| equilibrium.contains(r, z))
        .collect();
    cells.sort_by(|p, q| p.0.total_cmp(&q.0));
    (cells, step)
}

/// The share of the plasma's volume inside each surface of `levels` (normalised flux, `0` the axis and
/// `1` the edge): what [`super::power::Discharge`]'s profiles go by.
pub fn volume_inside(equilibrium: &Equilibrium, levels: &[f64]) -> Vec<f64> {
    let (cells, _) = cells(equilibrium);
    let volume: f64 = cells.iter().map(|c| c.1).sum();
    levels
        .iter()
        .map(|&level| {
            let within = cells.partition_point(|c| c.0 < level);
            cells[..within].iter().map(|c| c.1).sum::<f64>() / volume
        })
        .collect()
}

/// A number in `[0, 1)` for each `i`, evenly spread: the multiples of an irrational `step`.
fn spread(i: usize, step: f64) -> f64 {
    ((i as f64 + 0.5) * step).fract()
}

/// `count` places in the plasma, as many in each part as its volume times `density` there, `density` a
/// function of [`Birth::inside`] in any unit. Always the same for the same plasma.
///
/// # Returns
///
/// Nothing if `density` is nowhere above `0`, or anywhere negative or not a number.
pub fn births(equilibrium: &Equilibrium, count: usize, density: impl Fn(f64) -> f64) -> Vec<Birth> {
    let (cells, step) = cells(equilibrium);
    let volume: f64 = cells.iter().map(|c| c.1).sum();
    let mut passed = 0.0;
    let mut sum = 0.0;
    let mut sums = Vec::with_capacity(cells.len());
    for &(_, r, _) in &cells {
        let inside = (passed + 0.5 * r) / volume;
        passed += r;
        let weight = density(inside);
        if !weight.is_finite() || weight < 0.0 {
            return Vec::new();
        }
        sum += r * weight;
        sums.push((sum, inside));
    }
    if sum <= 0.0 {
        return Vec::new();
    }
    (0..count)
        .map(|i| {
            let wanted = (i as f64 + 0.5) / count as f64 * sum;
            let k = sums.partition_point(|s| s.0 < wanted).min(cells.len() - 1);
            let (_, r, z) = cells[k];
            // Somewhere in the cell, by the plastic number's two fractions; its middle if that is out
            // of the plasma.
            let at = (
                r + (spread(i, 0.754_877_666_246_693) - 0.5) * step[0],
                z + (spread(i, 0.569_840_290_998_053) - 0.5) * step[1],
            );
            let (r_m, z_m) = if equilibrium.contains(at.0, at.1) {
                at
            } else {
                (r, z)
            };
            Birth {
                r_m,
                z_m,
                inside: sums[k].1,
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/tables_tests.rs"]
mod tests;
