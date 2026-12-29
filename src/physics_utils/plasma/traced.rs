//! Following field lines round a machine that is not the same all the way round: where its middle is, whether its lines keep to surfaces, and how far they wind.
//!
//! A tokamak's surfaces are known from its flux. With coils bent every way there is no such thing to begin with: a line is followed, and each time it has gone round, or through one of the parts that are alike, where it is is marked. If the
//! marks lie on a closed curve the line keeps to a surface, and plasma can be held on it. If they fill an area, or it leaves, it cannot.
//!
//! ```text
//! dR/dφ = R B_R/B_φ        dZ/dφ = R B_Z/B_φ
//! ```
//!
//! stepped by the fourth-order Runge–Kutta method. The *twist*, `ι`, is how many times it winds the short way for each time round the long way: a tokamak's `1/q`.

use super::bent::Place;
use std::f64::consts::{PI, TAU};

/// `(R, Z)`, in metres.
pub type Spot = (f64, f64);

/// A field to follow lines in.
pub struct Traced<'a> {
    /// The field at a place, in teslas.
    pub field: &'a (dyn Fn(Place) -> Place + Sync),
    /// How many parts of the ring are alike.
    pub alike: usize,
    /// How many steps to take through one of them.
    pub steps: usize,
}

/// A line that was followed.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Where it was each time it had gone through one of the parts that are alike.
    pub marks: Vec<Spot>,
    /// How far it winds.
    pub twist: f64,
    /// How far its marks are from a closed curve, over how large that is: near `0`, it keeps to a surface.
    pub rough: f64,
    /// The area within them, in square metres.
    pub area_m2: f64,
}

impl Traced<'_> {
    fn slope(&self, (r, z): Spot, turn: f64) -> Option<Spot> {
        let (s, c) = turn.sin_cos();
        let [x, y, up] = (self.field)([r * c, r * s, z]);
        let round = y * c - x * s;
        // A line that turns back, or has left, is not followed.
        (r > 0.0 && round.abs() > 1.0e-3 * (x * x + y * y + up * up).sqrt())
            .then(|| (r * (x * c + y * s) / round, r * up / round))
    }

    /// Where a line at `at`, `turn` round, is a step on.
    pub fn step(&self, at: Spot, turn: f64) -> Option<Spot> {
        let h = TAU / (self.alike * self.steps) as f64;
        let on = |by: f64, k: Spot| (at.0 + by * k.0, at.1 + by * k.1);
        let a = self.slope(at, turn)?;
        let b = self.slope(on(0.5 * h, a), turn + 0.5 * h)?;
        let c = self.slope(on(0.5 * h, b), turn + 0.5 * h)?;
        let d = self.slope(on(h, c), turn + h)?;
        let sum = |a: f64, b: f64, c: f64, d: f64| h / 6.0 * (a + 2.0 * (b + c) + d);
        Some((
            at.0 + sum(a.0, b.0, c.0, d.0),
            at.1 + sum(a.1, b.1, c.1, d.1),
        ))
    }

    /// The places of a line from `at` through one of the parts that are alike: where it begins, and after each step.
    pub fn through(&self, at: Spot) -> Option<Vec<Spot>> {
        let h = TAU / (self.alike * self.steps) as f64;
        let mut all = vec![at];
        for i in 0..self.steps {
            all.push(self.step(all[i], i as f64 * h)?);
        }
        Some(all)
    }

    /// The line that comes back to where it was after one of the parts that are alike, from a guess: the middle of the surfaces.
    pub fn middle(&self, guess: Spot) -> Option<Spot> {
        let mut at = guess;
        let end = |p: Spot| self.through(p).and_then(|all| all.last().copied());
        for _ in 0..20 {
            let to = end(at)?;
            let e = 1.0e-4;
            let (a, b) = (end((at.0 + e, at.1))?, end((at.0, at.1 + e))?);
            // Newton's method for `end(p) − p = 0`.
            let (m, o) = ((a.0 - to.0) / e - 1.0, (b.0 - to.0) / e);
            let (s, t) = ((a.1 - to.1) / e, (b.1 - to.1) / e - 1.0);
            let det = m * t - o * s;
            if det.abs() < 1.0e-12 {
                return None;
            }
            let (x, y) = (at.0 - to.0, at.1 - to.1);
            let (dx, dy) = ((t * x - o * y) / det, (m * y - s * x) / det);
            let far = dx.hypot(dy);
            let hold = (0.3 / far).min(1.0);
            at = (at.0 + hold * dx, at.1 + hold * dy);
            if far < 1.0e-9 {
                return Some(at);
            }
        }
        None
    }

    /// The line from `at`, `rounds` of the parts that are alike long, about `middle`. `None` if it leaves.
    pub fn line(&self, middle: Spot, at: Spot, rounds: usize) -> Option<Line> {
        let axis = self.through(middle)?;
        let angle = |p: Spot, about: Spot| (p.1 - about.1).atan2(p.0 - about.0);
        let (mut last, mut wound) = (angle(at, middle), 0.0);
        let (mut marks, mut turned) = (vec![at], Vec::with_capacity(rounds));
        for _ in 0..rounds {
            let part = self.through(marks[marks.len() - 1])?;
            for (p, about) in part.iter().zip(&axis).skip(1) {
                let now = angle(*p, *about);
                wound += (now - last + PI).rem_euclid(TAU) - PI;
                last = now;
            }
            marks.push(part[self.steps]);
            turned.push(wound);
        }
        // How fast it winds: the slope through all of it, its middle counting for most, so that where it was in a turn when it ended does not matter.
        let half = 0.5 * rounds as f64;
        let (mut up, mut down) = (0.0, 0.0);
        for (i, angle) in turned.iter().enumerate() {
            let x = (i as f64 + 0.5 - half) / half;
            let weight = (1.0 - x * x) * x;
            up += weight * angle;
            down += weight * x;
        }
        let twist = up / down / half * self.alike as f64 / TAU;
        let (rough, area_m2) = closed(&marks, middle)?;
        Some(Line {
            marks,
            twist,
            rough,
            area_m2,
        })
    }
}

/// How far `marks` are from a closed curve, over its size, and the area in it. They are taken in order round their `middle`: on a curve each is close to the straight line between those beside it, and if they fill an area it is not.
fn closed(marks: &[Spot], middle: Spot) -> Option<(f64, f64)> {
    let mut round: Vec<(f64, Spot)> = marks
        .iter()
        .map(|p| ((p.1 - middle.1).atan2(p.0 - middle.0), *p))
        .collect();
    round.sort_by(|a, b| a.0.total_cmp(&b.0));
    let count = round.len();
    let at = |i: usize| round[i % count].1;
    let area = (0..count)
        .map(|i| {
            let (a, b) = (at(i), at(i + 1));
            0.5 * ((a.0 - middle.0) * (b.1 - middle.1) - (a.1 - middle.1) * (b.0 - middle.0))
        })
        .sum::<f64>();
    let off = (0..count)
        .map(|i| {
            let (a, p, b) = (at(i), at(i + 1), at(i + 2));
            let along = (b.0 - a.0, b.1 - a.1);
            let far = along.0.hypot(along.1).max(1.0e-12);
            (((p.0 - a.0) * along.1 - (p.1 - a.1) * along.0) / far).powi(2)
        })
        .sum::<f64>()
        / count as f64;
    (area > 0.0).then(|| (off.sqrt() / (area / PI).sqrt(), area))
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/traced_tests.rs"]
mod tests;
