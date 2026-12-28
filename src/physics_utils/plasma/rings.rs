//! The coils round a tokamak that shape its plasma and push its current: what each has to carry, and what the field of all of them, and of the plasma, does to them.
//!
//! [`Equilibrium`] says what field the plasma has to stand in, and not where that field comes from. Outside the plasma it is that of rings of current: the plasma's own, the solenoid's modules
//! and the *poloidal field coils*. [`Rings::holding`] finds what they carry: as little as will make the plasma's edge, its X-point and all, lie where the equilibrium has it, while the solenoid is at the point of its swing that it has come to. That is the
//! usual "inverse" sum of a tokamak's design: a least-squares fit of the flux round the edge, held to small currents.
//!
//! # A ring's field
//!
//! Of a ring of current `I`, `a` in radius, at `(R, z)` from its middle, with `k² = 4aR / ((a + R)² + z²)`:
//!
//! ```text
//! Ψ = R A_φ = μ₀ I √(aR) / (π k) · ((1 − k²/2) K(k) − E(k))                       B_R = −∂Ψ/∂z / R    B_Z = ∂Ψ/∂R / R
//! B_Z = μ₀ I / 2π √((a + R)² + z²) · ( K + (a² − R² − z²) / ((a − R)² + z²) · E)
//! B_R = μ₀ I z / 2πR √((a + R)² + z²) · (−K + (a² + R² + z²) / ((a − R)² + z²) · E)
//! ```
//!
//! `K` and `E` are the complete elliptic integrals, found by the arithmetic–geometric mean. A test holds all of it to the law of Biot and Savart, summed round the ring. A winding is several such rings, side by side.
//!
//! # What pushes on them
//!
//! A metre of a coil is pushed by `I × B` of all the others, and outwards by its own field: `μ₀I²/4πR · (ln(8R/a) − ¾)`, which is `½ I² dL/dR` round the ring for `L = μ₀R (ln(8R/a) − 7/4)`, the inductance of a round wire whose current is even through it
//! (<https://en.wikipedia.org/wiki/Inductance>, read 2026-12-27).
//!
//! # What is left out
//!
//! The currents that come and go in the vessel's walls, and the coils that steady the plasma moment by moment.

use std::f64::consts::{PI, TAU};

use super::constants::VACUUM_PERMEABILITY;
use super::equilibrium::Equilibrium;

/// The complete elliptic integrals `K` and `E` of the modulus whose square is `k2`, under `1`.
pub fn elliptic(k2: f64) -> (f64, f64) {
    let (mut a, mut g, mut power, mut sum) = (1.0, (1.0 - k2).sqrt(), 0.5, 0.5 * k2);
    while (a - g).abs() > 1.0e-14 * a {
        let half = 0.5 * (a - g);
        (a, g) = (0.5 * (a + g), (a * g).sqrt());
        power *= 2.0;
        sum += power * half * half;
    }
    let k = 0.5 * PI / a;
    (k, k * (1.0 - sum))
}

/// `(Ψ, B_R, B_Z)` for each ampere of a ring of radius `radius_m`, at `r_m` from the axis and `z_m` over it: webers a radian, and teslas.
pub fn ring_field(radius_m: f64, r_m: f64, z_m: f64) -> (f64, f64, f64) {
    let far2 = (radius_m + r_m).powi(2) + z_m * z_m;
    let near2 = (radius_m - r_m).powi(2) + z_m * z_m;
    let k2 = 4.0 * radius_m * r_m / far2;
    let (k, e) = elliptic(k2);
    let flux = VACUUM_PERMEABILITY * (radius_m * r_m / k2).sqrt() / PI * ((1.0 - 0.5 * k2) * k - e);
    let each = VACUUM_PERMEABILITY / (TAU * far2.sqrt());
    let (a2, r2, z2) = (radius_m * radius_m, r_m * r_m, z_m * z_m);
    let up = each * (k + (a2 - r2 - z2) / near2 * e);
    let out = each * z_m / r_m * (-k + (a2 + r2 + z2) / near2 * e);
    (flux, out, up)
}

/// [`ring_field`] of a ring that is round and not a line, the square of its thickness from its middle out `thick2`, in square metres. Outside it is a line's. Within, only the current further in counts, as in a straight wire, by Ampère's law: the field falls evenly to nothing at the middle, and the flux rises to there by `μ₀ a (1 − d²/c²) / 4π`.
pub fn thick_ring_field(radius_m: f64, thick2: f64, r_m: f64, z_m: f64) -> (f64, f64, f64) {
    let (out, up) = (r_m - radius_m, z_m);
    let off2 = out * out + up * up;
    if off2 >= thick2 {
        return ring_field(radius_m, r_m, z_m);
    }
    let share = off2 / thick2;
    // On its face, the same way out.
    let (out, up) = if share > 1.0e-12 {
        let grow = share.sqrt().recip();
        (out * grow, up * grow)
    } else {
        (thick2.sqrt(), 0.0)
    };
    let face = ring_field(radius_m, radius_m + out, up);
    let more = VACUUM_PERMEABILITY * radius_m * (1.0 - share) / (4.0 * PI);
    let less = share.sqrt();
    (face.0 + more, less * face.1, less * face.2)
}

/// A coil that goes round the axis: the middle of its winding, and how wide and high that is, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Winding {
    /// `(R, Z)`.
    pub at_m: (f64, f64),
    /// From in to out.
    pub wide_m: f64,
    /// From bottom to top.
    pub high_m: f64,
}

/// How many rings a winding is taken as, across and up.
const RINGS: [usize; 2] = [3, 5]; // ALGORITHM CONSTANT: the coils stand no nearer each other than they are thick

impl Winding {
    /// [`ring_field`] of it, each of its rings filling its share of the winding ([`thick_ring_field`]).
    fn field(&self, (r, z): (f64, f64)) -> (f64, f64, f64) {
        let [across, up] = RINGS;
        let count = (across * up) as f64;
        let thick2 = self.wide_m * self.high_m / (PI * count);
        let mut sum = (0.0, 0.0, 0.0);
        for i in 0..across {
            for j in 0..up {
                let place = |k: usize, of: usize| (k as f64 + 0.5) / of as f64 - 0.5;
                let radius_m = self.at_m.0 + self.wide_m * place(i, across);
                let height_m = self.at_m.1 + self.high_m * place(j, up);
                let one = thick_ring_field(radius_m, thick2, r, z - height_m);
                sum = (sum.0 + one.0, sum.1 + one.1, sum.2 + one.2);
            }
        }
        (sum.0 / count, sum.1 / count, sum.2 / count)
    }

    /// What its own field pushes each metre of it outwards with, carrying `current_a`: as a round one of the same area.
    fn bursts_n_m(&self, current_a: f64) -> f64 {
        let radius = (self.wide_m * self.high_m / PI).sqrt();
        VACUUM_PERMEABILITY * current_a * current_a / (4.0 * PI * self.at_m.0)
            * ((8.0 * self.at_m.0 / radius).ln() - 0.75)
    }
}

/// The plasma's current and that of every coil round the axis.
#[derive(Clone, Debug, PartialEq)]
pub struct Rings {
    /// Each coil, and the amperes round it, with the plasma's current if over nought.
    pub coils: Vec<(Winding, f64)>,
    /// The plasma, as so many rings: `(R, Z)` and amperes.
    plasma: Vec<Line>,
    /// The square of how thick each of those is, from its middle out, in square metres.
    thick2: f64,
    /// How far the flux they make round the plasma's edge is from even, at most, over that between its edge and its middle.
    pub off: f64,
}

/// How closely the plasma's edge is to be held, over the flux between its edge and its middle, against the current it takes: the smaller, the closer, and the larger the currents.
///
/// **Chosen**: so that what ITER's rings carry at the end of its burn is about what they are built for (`11.3`, `4.4`, `8.5`, `7.7`, `9.9` and `19.3 MA`, from the top down: ITER, *Plant Description Document*, G A0 FDR 1 01-07-13 R1.0 (2001), ch. 2.1, Table 2.1.1-3, read
/// 2026-12-27). The equilibrium's corner is sharper than coils so far off can make it: held five times as close, the lowest would carry some `58 MA`.
const HELD_TO: f64 = 0.05; // ALGORITHM CONSTANT: the fit's regularisation
/// How many places of the edge are looked at.
const EDGE_POINTS: usize = 48; // ALGORITHM CONSTANT: where the fit looks
/// How many places across and up a cell of it is looked at, for how much of it is in the plasma.
const CELL_LOOKS: usize = 4; // ALGORITHM CONSTANT: how a cut cell is weighed
/// How many cells the plasma is cut into, across and up.
const PLASMA_CELLS: [usize; 2] = [30, 48]; // ALGORITHM CONSTANT: twice as many change no push by a hundredth of the largest, and the field by some 0.02 T

impl Rings {
    /// What `windings` carry to hold `equilibrium`'s plasma, when all of them together have `linked_wb` webers through it, so that the edge's flux is at `strikes` too, the ends of its legs, `(R, Z)`.
    ///
    /// # Returns
    ///
    /// `None` if the plasma has no edge to follow.
    pub fn holding(
        equilibrium: &Equilibrium,
        windings: &[Winding],
        linked_wb: f64,
        strikes: &[(f64, f64)],
    ) -> Option<Self> {
        Self::holding_by(PLASMA_CELLS, equilibrium, windings, linked_wb, strikes)
    }

    /// [`holding`](Self::holding), with the plasma cut into `cells`, across and up.
    fn holding_by(
        cells: [usize; 2],
        equilibrium: &Equilibrium,
        windings: &[Winding],
        linked_wb: f64,
        strikes: &[(f64, f64)],
    ) -> Option<Self> {
        let machine = equilibrium.machine();
        let (plasma, thick2) = plasma_rings(equilibrium, cells);
        let ring_at = |(r, z): (f64, f64)| {
            plasma.iter().fold((0.0, 0.0, 0.0), |sum, &((a, h), amps)| {
                let one = thick_ring_field(a, thick2, r, z - h);
                (
                    sum.0 + amps * one.0,
                    sum.1 + amps * one.1,
                    sum.2 + amps * one.2,
                )
            })
        };
        let deep = equilibrium.axis_flux();
        // A little inside the edge, where there is no corner. All of it at one flux, whichever: the last of what is sought.
        let edge = equilibrium.surface_m(0.95, EDGE_POINTS)?;
        let count = windings.len() + 1;
        let mut rows: Vec<(Vec<f64>, f64, f64)> = Vec::new();
        for &at in &edge {
            let mut row: Vec<f64> = windings.iter().map(|w| w.field(at).0).collect();
            row.push(-1.0);
            rows.push((row, -ring_at(at).0, 1.0));
        }
        for &at in strikes {
            let mut row: Vec<f64> = windings.iter().map(|w| w.field(at).0).collect();
            row.push(-1.0);
            rows.push((row, -ring_at(at).0 - 0.05 * deep, 4.0));
        }
        // No field at the X-point.
        let x_point = equilibrium.x_point_m();
        let there: Vec<_> = windings.iter().map(|w| w.field(x_point)).collect();
        let own = ring_at(x_point);
        let reach = machine.major_radius_m * machine.minor_radius_m;
        for (row, known) in [
            (there.iter().map(|b| reach * b.1).collect(), reach * own.1),
            (
                there.iter().map(|b| reach * b.2).collect::<Vec<f64>>(),
                reach * own.2,
            ),
        ] {
            let mut row: Vec<f64> = row;
            row.push(0.0);
            rows.push((row, -known, 0.3));
        }
        // What they put through the plasma, as its current sees it.
        let mut row: Vec<f64> = windings
            .iter()
            .map(|w| plasma.iter().map(|p| p.1 * w.field(p.0).0).sum::<f64>() / machine.current_a)
            .collect();
        row.push(0.0);
        rows.push((row, linked_wb / TAU, 10.0));

        // Least squares, by its normal equations.
        let mut matrix = vec![vec![0.0; count]; count];
        let mut right = vec![0.0; count];
        for (row, known, weight) in &rows {
            let weight = weight * weight / (HELD_TO * deep).powi(2) / EDGE_POINTS as f64;
            for i in 0..count {
                right[i] += weight * row[i] * known;
                for j in 0..count {
                    matrix[i][j] += weight * row[i] * row[j];
                }
            }
        }
        let small = 1.0 / (machine.current_a * machine.current_a * windings.len() as f64);
        for (k, line) in matrix.iter_mut().enumerate().take(windings.len()) {
            line[k] += small;
        }
        let found = solved(matrix, right)?;
        let coils: Vec<(Winding, f64)> = windings
            .iter()
            .copied()
            .zip(found.iter().copied())
            .collect();
        let off = rows[..edge.len()]
            .iter()
            .map(|(row, known, _)| {
                let made: f64 = row.iter().zip(&found).map(|(a, b)| a * b).sum();
                (made - known).abs() / deep
            })
            .fold(0.0, f64::max);
        Some(Self {
            coils,
            plasma,
            thick2,
            off,
        })
    }

    /// `(Ψ, B_R, B_Z)` of all of them at `(R, Z)`: webers a radian, and teslas.
    pub fn field(&self, at: (f64, f64)) -> (f64, f64, f64) {
        self.but(usize::MAX, at)
    }

    /// The same without coil `left`.
    fn but(&self, left: usize, at: (f64, f64)) -> (f64, f64, f64) {
        let coils = self
            .coils
            .iter()
            .enumerate()
            .filter(|&(k, _)| k != left)
            .map(|(_, (w, amps))| (w.field(at), *amps));
        let plasma = self
            .plasma
            .iter()
            .map(|&((a, h), amps)| (thick_ring_field(a, self.thick2, at.0, at.1 - h), amps));
        coils
            .chain(plasma)
            .fold((0.0, 0.0, 0.0), |sum, (one, amps)| {
                (
                    sum.0 + amps * one.0,
                    sum.1 + amps * one.1,
                    sum.2 + amps * one.2,
                )
            })
    }

    /// What pushes on each metre of coil `k`, outwards and upwards, in newtons.
    pub fn pushes_n_m(&self, k: usize) -> (f64, f64) {
        let (winding, amps) = self.coils[k];
        // Over its section: the others' field is not the same all through it.
        let quarter = |i: f64, j: f64| {
            (
                winding.at_m.0 + i * 0.25 * winding.wide_m,
                winding.at_m.1 + j * 0.25 * winding.high_m,
            )
        };
        let (mut out, mut up) = (0.0, 0.0);
        for at in [
            quarter(1.0, 1.0),
            quarter(1.0, -1.0),
            quarter(-1.0, 1.0),
            quarter(-1.0, -1.0),
        ] {
            let field = self.but(k, at);
            out += 0.25 * field.2;
            up -= 0.25 * field.1;
        }
        (amps * out + winding.bursts_n_m(amps), amps * up)
    }

    /// What pushes on the plasma's current upwards, all round, in newtons: nought, if they hold it.
    pub fn lifts_n(&self) -> f64 {
        self.plasma
            .iter()
            .map(|&(at, amps)| {
                let out: f64 = self.coils.iter().map(|(w, a)| a * w.field(at).1).sum();
                -TAU * at.0 * amps * out
            })
            .sum()
    }
}

/// A ring's `(R, Z)`, in metres, and its amperes.
type Line = ((f64, f64), f64);

/// `equilibrium`'s plasma as rings, each as thick as a cell of it, and the square of that: its current is `(1 − A) x + A / x` to the square metre, all of it `I_p`. A cell the edge goes through has what is within, where the middle of that is.
fn plasma_rings(equilibrium: &Equilibrium, cells: [usize; 2]) -> (Vec<Line>, f64) {
    let machine = equilibrium.machine();
    let (r0, a) = (machine.major_radius_m, machine.minor_radius_m);
    let [across, up] = cells;
    let wide = 2.0 * a / across as f64;
    let high = 2.0 * a * machine.elongation / up as f64;
    let split = equilibrium.split();
    let mut rings = Vec::new();
    for i in 0..across {
        for j in 0..up {
            // The middle, and what is looked at round it.
            let (mut r_sum, mut z_sum, mut amps) = (0.0, 0.0, 0.0);
            for k in 0..CELL_LOOKS * CELL_LOOKS {
                let part = |n: usize| (n as f64 + 0.5) / CELL_LOOKS as f64;
                let r = r0 - a + wide * (i as f64 + part(k % CELL_LOOKS));
                let z = high * (j as f64 + part(k / CELL_LOOKS)) - a * machine.elongation;
                if equilibrium.contains(r, z) {
                    let x = r / r0;
                    let here = (1.0 - split) * x + split / x;
                    (r_sum, z_sum, amps) = (r_sum + here * r, z_sum + here * z, amps + here);
                }
            }
            if amps > 0.0 {
                rings.push(((r_sum / amps, z_sum / amps), amps));
            }
        }
    }
    let all: f64 = rings.iter().map(|r| r.1).sum();
    for ring in &mut rings {
        ring.1 *= machine.current_a / all;
    }
    (rings, wide * high / PI)
}

/// The solution of `matrix · x = right`, by Gauss's elimination.
pub(super) fn solved(mut matrix: Vec<Vec<f64>>, mut right: Vec<f64>) -> Option<Vec<f64>> {
    let count = right.len();
    for i in 0..count {
        let best = (i..count).max_by(|&p, &q| matrix[p][i].abs().total_cmp(&matrix[q][i].abs()))?;
        matrix.swap(i, best);
        right.swap(i, best);
        if matrix[i][i] == 0.0 {
            return None;
        }
        let (above, below) = matrix.split_at_mut(i + 1);
        let pivot = &above[i];
        for (k, line) in below.iter_mut().enumerate() {
            let share = line[i] / pivot[i];
            if share != 0.0 {
                for (to, from) in line[i..].iter_mut().zip(&pivot[i..]) {
                    *to -= share * from;
                }
                right[i + 1 + k] -= share * right[i];
            }
        }
    }
    for i in (0..count).rev() {
        let known: f64 = (i + 1..count).map(|j| matrix[i][j] * right[j]).sum();
        right[i] = (right[i] - known) / matrix[i][i];
    }
    right.iter().all(|v| v.is_finite()).then_some(right)
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/rings_tests.rs"]
mod tests;
