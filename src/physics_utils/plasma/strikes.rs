//! Where what leaks out of a plasma with bent coils meets the wall round it.
//!
//! A tokamak's field turns down to its divertor under an X-point. Here there is none: a field line just outside the plasma winds on, and what is on it wanders outwards until it meets the wall. Where that is hangs on the shape of the plasma more than on where
//! the wall stands: on a few narrow stripes that wind round with it. A divertor of plates along those is called *non-resonant*, as it needs no islands in the field.
//!
//! The lines are followed with a small step at random across the field after each step along it, as by A. Bader, A. H. Boozer, C. C. Hegna, S. A. Lazerson and J. C. Schmitt (2017), "HSX as an example of a resilient non-resonant divertor", Phys. Plasmas 24, 032506, §III (the
//! "diffusion" method, "a good approximation for calculating locations of peak particle and heat flux"), and by K. A. Garcia et al. (2023), arXiv:2307.10971, §3. What spreads at `χ` across the field while it streams at `v` along it wanders by
//!
//! ```text
//! ⟨x²⟩ = 2 d s        d = χ/v
//! ```
//!
//! each way across, `s` along the line. Both read 2026-12-28.
//!
//! **What is left out:** drifts, what comes back off the wall, light, and that the heat is carried by what is hotter on one side than the other. Where the heat goes is to be trusted more than how narrowly.

use super::bent::Place;
use super::stellarator::{Inside, Wall, ALIKE};
use std::f64::consts::TAU;

/// How far along the field each step is, in metres.
const STEP_M: f64 = 0.2; // ALGORITHM CONSTANT: at half of it the stripes are the same within their scatter

/// How far a line is followed at most, in metres.
const FAR_M: f64 = 60_000.0; // ALGORITHM CONSTANT: some seven hundred times round; next to none goes on so long

/// Where one met the wall: `(R, Z, φ)`.
pub type Strike = [f64; 3];

/// Evenly spread numbers between `0` and `1`, always the same ones (Marsaglia's xorshift).
struct Chance(u64);

impl Chance {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// Two that are spread as a bell is, by Box and Muller.
    fn two(&mut self) -> (f64, f64) {
        let far = (-2.0 * (1.0 - self.next()).ln()).sqrt();
        let (s, c) = (TAU * self.next()).sin_cos();
        (far * c, far * s)
    }
}

/// Where `count` lines that start evenly over the edge of `inside` and wander by `wanders_m2_m` across the field for each metre along it meet the wall, `wall_m` outside the edge. Half go each way.
pub fn strikes(inside: &Inside, wall_m: f64, wanders_m2_m: f64, count: usize) -> Vec<Strike> {
    stepped(inside, wall_m, wanders_m2_m, count, STEP_M)
}

/// [`strikes`] in steps of `step_m`.
fn stepped(
    inside: &Inside,
    wall_m: f64,
    wanders_m2_m: f64,
    count: usize,
    step_m: f64,
) -> Vec<Strike> {
    let wall = inside.outside(wall_m);
    let starts = inside.births(count, |_| 1.0);
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let one = |n: usize, [r, z, phi]: [f64; 3]| -> Option<Strike> {
        let mut chance =
            Chance(0x9E37_79B9_7F4A_7C15 ^ (n as u64 + 1).wrapping_mul(0x2545_F491_4F6C_DD1D));
        let way = inside.way((r, z), phi);
        let (r, z) = inside.spot(1.0, way, phi);
        let mut at: Place = [r, z, phi];
        let on_m = if n.is_multiple_of(2) { step_m } else { -step_m };
        let slope = |[r, z, phi]: Place| {
            let [b, _] = inside.table.between([r, z], phi);
            let size = (b[0] * b[0] + b[1] * b[1] + b[2] * b[2]).sqrt();
            [b[0] / size, b[2] / size, b[1] / size]
        };
        let aside_m = (2.0 * wanders_m2_m * step_m).sqrt();
        for _ in 0..(FAR_M / step_m) as usize {
            let a = slope(at);
            let half = [
                at[0] + 0.5 * on_m * a[0],
                at[1] + 0.5 * on_m * a[1],
                at[2] + 0.5 * on_m * a[2] / at[0],
            ];
            let b = slope(half);
            // Two ways across the field: nearly out and nearly up, as it is nearly all round the ring.
            let (x, y) = chance.two();
            let (x, y) = (aside_m * x, aside_m * y);
            let on = [
                on_m * b[0] + x,
                on_m * b[1] + y,
                on_m * b[2] - (x * b[0] + y * b[1]) / b[2],
            ];
            let next = [at[0] + on[0], at[1] + on[1], at[2] + on[2] / half[0]];
            if wall.is_past((next[0], next[1]), next[2]) {
                return Some([0, 1, 2].map(|i| 0.5 * (at[i] + next[i])));
            }
            at = next;
        }
        None
    };
    std::thread::scope(|scope| {
        let work: Vec<_> = (0..threads)
            .map(|t| {
                let (one, starts) = (&one, &starts);
                scope.spawn(move || {
                    let mine = starts.iter().enumerate().skip(t).step_by(threads);
                    mine.filter_map(|(n, (at, _))| one(n, *at))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        work.into_iter()
            .flat_map(|w| w.join().unwrap_or_default())
            .collect()
    })
}

/// How the wall is cut into cells: along one of the parts that are alike, and about the middle.
pub const CELLS: [usize; 2] = [48, 90]; // ALGORITHM CONSTANT: each some half a metre; two thirds of what is caught in a stripe is within three of them

/// What lands on each cell of the wall.
#[derive(Clone, Debug)]
pub struct Landed {
    /// The wall.
    pub wall: Wall,
    /// Of what leaks out, the share that lands on a square metre there.
    pub share_m2: Vec<f64>,
    /// The area of it in all the parts that are alike, in square metres.
    pub area_m2: Vec<f64>,
}

impl Landed {
    /// Of `hits` on `wall`. Each is counted at its likeness too, half a turn about the line the machine is alike across.
    pub fn of(wall: Wall, hits: &[Strike]) -> Self {
        let [along, about] = CELLS;
        let mut count = vec![0.0; along * about];
        for &[r, z, phi] in hits {
            let cell = Self::cell(&wall, (r, z), phi);
            let (i, j) = (cell / about, cell % about);
            count[cell] += 0.5;
            count[(along - 1 - i) * about + about - 1 - j] += 0.5;
        }
        let corner = |i: usize, j: usize| -> Place {
            let phi = TAU * i as f64 / (ALIKE * along) as f64;
            let (r, z) = wall.spot(TAU * j as f64 / about as f64, phi);
            [r * phi.cos(), r * phi.sin(), z]
        };
        let area_m2: Vec<f64> = (0..along * about)
            .map(|n| {
                let (i, j) = (n / about, n % about);
                let (o, a, b, c) = (
                    corner(i, j),
                    corner(i + 1, j),
                    corner(i, j + 1),
                    corner(i + 1, j + 1),
                );
                let (x, y) = (
                    [0, 1, 2].map(|k| c[k] - o[k]),
                    [0, 1, 2].map(|k| b[k] - a[k]),
                );
                let across = [
                    x[1] * y[2] - x[2] * y[1],
                    x[2] * y[0] - x[0] * y[2],
                    x[0] * y[1] - x[1] * y[0],
                ];
                0.5 * ALIKE as f64 * across.iter().map(|v| v * v).sum::<f64>().sqrt()
            })
            .collect();
        // Spread over a cell and half of each beside it, or its scatter would be taken for its shape.
        let whole = hits.len().max(1) as f64;
        let near = |i: usize, j: usize| {
            [
                (0, 0, 0.5),
                (1, 0, 0.125),
                (along - 1, 0, 0.125),
                (0, 1, 0.125),
                (0, about - 1, 0.125),
            ]
            .map(|(di, dj, part)| part * count[(i + di) % along * about + (j + dj) % about])
            .iter()
            .sum::<f64>()
        };
        let share_m2 = (0..along * about)
            .map(|n| near(n / about, n % about) / whole / area_m2[n])
            .collect();
        Self {
            wall,
            share_m2,
            area_m2,
        }
    }

    /// The cell that `(R, Z)` is before at `phi`.
    pub fn cell(wall: &Wall, (r, z): (f64, f64), phi: f64) -> usize {
        let middle = wall.middle(phi);
        let about = ((z - middle.1).atan2(r - middle.0) / TAU).rem_euclid(1.0);
        let along = (phi / TAU * ALIKE as f64).rem_euclid(1.0);
        let on = |share: f64, count: usize| ((share * count as f64) as usize).min(count - 1);
        on(along, CELLS[0]) * CELLS[1] + on(about, CELLS[1])
    }

    /// The most that lands on a square metre.
    pub fn most_m2(&self) -> f64 {
        self.share_m2.iter().copied().fold(0.0, f64::max)
    }

    /// Whether each cell is one of the fewest that `share` of it all lands on, and the area of those.
    pub fn catching(&self, share: f64) -> (Vec<bool>, f64) {
        let mut order: Vec<usize> = (0..self.share_m2.len()).collect();
        order.sort_by(|a, b| self.share_m2[*b].total_cmp(&self.share_m2[*a]));
        let (mut is_one, mut caught, mut area_m2) = (vec![false; order.len()], 0.0, 0.0);
        for n in order {
            if caught >= share {
                break;
            }
            is_one[n] = true;
            caught += self.share_m2[n] * self.area_m2[n];
            area_m2 += self.area_m2[n];
        }
        (is_one, area_m2)
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/strikes_tests.rs"]
mod tests;
