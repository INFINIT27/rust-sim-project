//! What bears a load in a tokamak, and how hard it is strained: a bent bar pushed sideways by a magnetic field.
//!
//! Two very different things in a reactor are the same sum. A toroidal coil carries its current across the field it makes itself. What holds the divertor's
//! plates carries, for the moment in which a plasma that is lost touches them, a share of the plasma's own current: the *halo current*. Each is a bar in the plane
//! of the axis, with a current along it, and the toroidal field, which goes as `1/R`, pushes every metre of it square to itself:
//!
//! ```text
//! p = I B / 1 m = load / R          load = I B₀ R₀   (half that in a coil, whose field is all on one side of it)
//! ```
//!
//! [`borne`] is how such a bar is bent and pulled: a thin one, by the theorem of least work. What is not settled by the balance of forces, the thrust between two hinges or
//! the grip of two clamped ends, is what makes the work of bending it, `½ ∫ M²/EI ds`, least. The strain is then that of the pull and of the bending, at the bar's skin:
//!
//! ```text
//! σ = |N| / (w d) + 6 |M| / (w d²)
//! ```
//!
//! Those are a beam's equations as any textbook has them; that they are right here is for the tests, which hold them to a straight beam, to a hoop, and to the forces ITER's design documents give.
//! What follows from them for any numbers at all is proved in Lean: `proofs/Reactor/Structure.lean`.
//!
//! [`unbent`] is the one shape its own pull does not bend: at every place as curved as the push there asks for. It is why coils are D-shaped.
//!
//! # Sources
//!
//! ITER, *Plant Description Document*, G A0 FDR 1 01-07-13 R1.0 (2001): chapters 2.1 (magnets), 2.2 (vacuum vessel) and 2.4 (divertor), read 2026-12-27. The limits, the halo current and what the results are held to are from there:
//! see [`constants`](super::constants).
//!
//! # What is left out
//!
//! A bar as deep as it is curved bends a little otherwise than a thin one. What pushes a coil out of its plane is [`sideways`](super::sideways)'s. Fatigue; buckling; the shaking of a sudden load but for a factor; the
//! forces of eddy currents; earthquakes; what neutrons do to steel over years; and every bolt, weld and hole.

use super::constants::{HALO_SHARE, VACUUM_PERMEABILITY};
use super::machine::Tokamak;
use std::f64::consts::PI;

/// A bar's section: how wide it is, square to the plane it is bent in, and how deep, in that plane; in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    /// Square to the plane of the axis.
    pub wide_m: f64,
    /// Across the bar, in the plane of the axis.
    pub deep_m: f64,
}

impl Section {
    /// The strain at its skin of a pull of `pull_n` along it and a bending moment of `bending_n_m`, in pascals.
    pub fn strained_pa(&self, pull_n: f64, bending_n_m: f64) -> f64 {
        let area = self.wide_m * self.deep_m;
        pull_n.abs() / area + 6.0 * bending_n_m.abs() / (area * self.deep_m)
    }

    /// The pull along it at `left_m` to the left of its middle, of a pull of `pull_n` and a bending moment of `bending_n_m` as [`borne`] has it, in pascals; under nought, it is squeezed there.
    pub fn along_pa(&self, pull_n: f64, bending_n_m: f64, left_m: f64) -> f64 {
        pull_n / (self.wide_m * self.deep_m) + LEFT * bending_n_m * left_m / self.stiff_m4()
    }

    /// Its second moment of area.
    fn stiff_m4(&self) -> f64 {
        self.wide_m * self.deep_m.powi(3) / 12.0
    }
}

/// ALGORITHM CONSTANT: which face a bending moment over nought stretches: `1`, that to the left of the way the bar goes.
const LEFT: f64 = 1.0;

/// What one stretch of a bar bears where it is strained most.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pulled {
    /// The most strain in it, at its skin, in pascals.
    pub most_pa: f64,
    /// The pull along it there, in newtons; under nought, it is squeezed.
    pub pull_n: f64,
    /// The bending moment there, in newton metres.
    pub bending_n_m: f64,
}

/// How a bar's two ends are held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ends {
    /// Both on hinges that cannot move.
    Pinned,
    /// On hinges, one of them free to slide towards the other.
    Sliding,
    /// Both held fast, and not free to turn.
    Clamped,
}

/// How a bar bears its load.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Borne {
    /// The most strain anywhere in it, in pascals.
    pub most_pa: f64,
    /// Where that is, `(R, Z)`.
    pub at_m: (f64, f64),
    /// The bending moment there, in newton metres.
    pub bending_n_m: f64,
    /// The pull along it there, in newtons; under nought, it is squeezed.
    pub pull_n: f64,
    /// The force on it at its first end and at its last, in newtons.
    pub held_n: [f64; 2],
}

fn cross(a: (f64, f64), b: (f64, f64)) -> f64 {
    a.0 * b.1 - a.1 * b.0
}

fn dot(a: (f64, f64), b: (f64, f64)) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

fn less(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 - b.0, a.1 - b.1)
}

/// What there is to know of a bar before it is loaded: its pieces, and how each bends.
struct Pieces {
    /// Each one's middle.
    middle: Vec<(f64, f64)>,
    /// The way it goes, as long as it is.
    along: Vec<(f64, f64)>,
    section: Vec<Section>,
    /// How far each is along the line from end to end, and how far off it.
    from_line: Vec<(f64, f64)>,
    /// How long that line is, and the way it goes.
    span_m: f64,
    line: (f64, f64),
}

/// How many pieces each stretch between two points given is cut into.
const CUT: usize = 12; // ALGORITHM CONSTANT: the moment is taken to be even over each piece

impl Pieces {
    fn of(way: &[(f64, f64)], sections: &[Section]) -> Self {
        assert!(way.len() > 1 && sections.len() + 1 == way.len());
        let (first, last) = (way[0], way[way.len() - 1]);
        let end = less(last, first);
        let span_m = end.0.hypot(end.1);
        let line = (end.0 / span_m, end.1 / span_m);
        let mut pieces = Self {
            middle: Vec::new(),
            along: Vec::new(),
            section: Vec::new(),
            from_line: Vec::new(),
            span_m,
            line,
        };
        for (pair, section) in way.windows(2).zip(sections) {
            let step = less(pair[1], pair[0]);
            for k in 0..CUT {
                let t = (k as f64 + 0.5) / CUT as f64;
                let middle = (pair[0].0 + t * step.0, pair[0].1 + t * step.1);
                let from = less(middle, first);
                pieces.middle.push(middle);
                pieces
                    .along
                    .push((step.0 / CUT as f64, step.1 / CUT as f64));
                pieces.section.push(*section);
                pieces.from_line.push((dot(line, from), cross(line, from)));
            }
        }
        pieces
    }

    /// `∫ a b / I ds` over the bar.
    fn work(&self, a: &[f64], b: &[f64]) -> f64 {
        (0..self.middle.len())
            .map(|i| {
                let long = self.along[i].0.hypot(self.along[i].1);
                a[i] * b[i] * long / self.section[i].stiff_m4()
            })
            .sum()
    }
}

/// How a bar along `way`, `(R, Z)`, with a section for each stretch of it, bears a push of `load_n / R` on every metre, to the left of the way it goes.
pub fn borne(way: &[(f64, f64)], sections: &[Section], load_n: f64, ends: Ends) -> Borne {
    borne_all_along(way, sections, load_n, ends).0
}

/// [`borne`], and what each stretch bears.
pub fn borne_all_along(
    way: &[(f64, f64)],
    sections: &[Section],
    load_n: f64,
    ends: Ends,
) -> (Borne, Vec<Pulled>) {
    let bar = Pieces::of(way, sections);
    let count = bar.middle.len();
    let pushes: Vec<(f64, f64)> = (0..count)
        .map(|i| {
            let each = load_n / bar.middle[i].0;
            (-bar.along[i].1 * each, bar.along[i].0 * each)
        })
        .collect();
    // As one that slides: its first end is held square to the line between the ends, by as much as keeps it from turning about the last.
    let (first, last) = (way[0], way[way.len() - 1]);
    let turning: f64 = (0..count)
        .map(|i| cross(less(bar.middle[i], last), pushes[i]))
        .sum();
    let square = (-bar.line.1, bar.line.0);
    let held = turning / bar.span_m;
    let mut force = (square.0 * held, square.1 * held);
    let mut turned = cross(first, force);
    let (mut bending, mut passed) = (Vec::with_capacity(count), Vec::with_capacity(count));
    for i in 0..count {
        bending.push(turned - cross(bar.middle[i], force));
        passed.push(force);
        turned += cross(bar.middle[i], pushes[i]);
        force = (force.0 + pushes[i].0, force.1 + pushes[i].1);
    }
    // What else its ends may do to it: a thrust along that line, a moment, and more or less of that force square to it. As much of each as makes the work least.
    let (thrust, moment, more): (Vec<f64>, Vec<f64>, Vec<f64>) = (
        bar.from_line.iter().map(|p| p.1).collect(),
        vec![1.0; count],
        bar.from_line.iter().map(|p| p.0).collect(),
    );
    let free: Vec<Vec<f64>> = match ends {
        Ends::Sliding => vec![],
        Ends::Pinned => vec![thrust],
        Ends::Clamped => vec![thrust, moment, more],
    };
    let mut taken = [0.0; 3];
    let mut apart: Vec<(Vec<f64>, [f64; 3])> = Vec::new();
    for (k, field) in free.into_iter().enumerate() {
        let (whole, mut field) = (bar.work(&field, &field), field);
        let mut made_of = [0.0; 3];
        made_of[k] = 1.0;
        for (other, of) in &apart {
            let share = bar.work(&field, other) / bar.work(other, other);
            field
                .iter_mut()
                .zip(other)
                .for_each(|(f, o)| *f -= share * o);
            made_of
                .iter_mut()
                .zip(of)
                .for_each(|(m, o)| *m -= share * o);
        }
        // A straight bar is not bent by a thrust along it.
        if bar.work(&field, &field) > 1.0e-12 * whole && whole > 0.0 {
            apart.push((field, made_of));
        }
    }
    for (field, of) in &apart {
        let share = -bar.work(&bending, field) / bar.work(field, field);
        bending
            .iter_mut()
            .zip(field)
            .for_each(|(b, f)| *b += share * f);
        taken.iter_mut().zip(of).for_each(|(t, o)| *t += share * o);
    }
    let extra = (
        bar.line.0 * taken[0] - square.0 * taken[2],
        bar.line.1 * taken[0] - square.1 * taken[2],
    );
    let mut found = Borne {
        most_pa: 0.0,
        at_m: first,
        bending_n_m: 0.0,
        pull_n: 0.0,
        held_n: [passed[0], force].map(|f| (f.0 + extra.0).hypot(f.1 + extra.1)),
    };
    let mut each = vec![Pulled::default(); sections.len()];
    for i in 0..count {
        let long = bar.along[i].0.hypot(bar.along[i].1);
        let force = (passed[i].0 + extra.0, passed[i].1 + extra.1);
        let pull_n = -dot(force, bar.along[i]) / long;
        let most_pa = bar.section[i].strained_pa(pull_n, bending[i]);
        if most_pa > each[i / CUT].most_pa {
            each[i / CUT] = Pulled {
                most_pa,
                pull_n,
                bending_n_m: bending[i],
            };
        }
        if most_pa > found.most_pa {
            found = Borne {
                most_pa,
                at_m: bar.middle[i],
                bending_n_m: bending[i],
                pull_n,
                ..found
            };
        }
    }
    (found, each)
}

/// The most strain in a bar between two hinges for each metre they are moved apart, in pascals, if it is made of what is as stiff as `youngs_pa`.
pub fn moved_apart_pa_m(way: &[(f64, f64)], sections: &[Section], youngs_pa: f64) -> f64 {
    let bar = Pieces::of(way, sections);
    let off: Vec<f64> = bar.from_line.iter().map(|p| p.1).collect();
    let thrust_n = youngs_pa / bar.work(&off, &off);
    (0..off.len())
        .map(|i| {
            let along = dot(bar.line, bar.along[i]) / bar.along[i].0.hypot(bar.along[i].1);
            bar.section[i].strained_pa(thrust_n * along, thrust_n * off[i])
        })
        .fold(0.0, f64::max)
}

/// Half of the coil that its own pull does not bend, from `outer_m` at its middle up and round to its straight inner leg at `leg_m`, in `steps`: `(R, Z)`, its middle at `Z = 0`.
///
/// Where the push is `load / R` and the pull along it everywhere `T`, it has to be as curved as `load / (R T)`. Turning as it goes by the angle `θ`, from straight up at the outside, that is
/// `R = R_outer exp(k (sin θ − 1))` with `k = T / load = ½ ln (R_outer / R_leg)`; and `Z` is summed.
pub fn unbent(leg_m: f64, outer_m: f64, steps: usize) -> Vec<(f64, f64)> {
    let k = 0.5 * (outer_m / leg_m).ln();
    let out = |angle: f64| outer_m * (k * (angle.sin() - 1.0)).exp();
    let turn = PI / steps as f64;
    let mut up = 0.0;
    let mut way = vec![(outer_m, 0.0)];
    for i in 0..steps {
        let angle = 0.5 * PI + (i as f64 + 0.5) * turn;
        up += turn * k * out(angle) * angle.sin();
        way.push((out(angle + 0.5 * turn), up));
    }
    way
}

/// How far out the coil goes that is [`unbent`], has its inner leg at `leg_m` and is `half_m` high over its middle.
pub fn unbent_outer_m(leg_m: f64, half_m: f64) -> f64 {
    let high = |outer_m: f64| {
        unbent(leg_m, outer_m, 400)
            .iter()
            .map(|p| p.1)
            .fold(0.0, f64::max)
    };
    let (mut low, mut most) = (1.01 * leg_m, 20.0 * leg_m);
    for _ in 0..50 {
        let outer_m = 0.5 * (low + most);
        if high(outer_m) < half_m {
            low = outer_m;
        } else {
            most = outer_m;
        }
    }
    0.5 * (low + most)
}

/// The most halo current there is where it is strongest round the ring, if all of it went that thick: amperes, all the way round.
pub fn halo_a(machine: &Tokamak) -> f64 {
    HALO_SHARE * machine.current_a
}

/// How hard that pushes on a wall it runs along, up and down, `radius_m` from the axis: `I_h B₀ R₀ / 2π R²`, in pascals.
pub fn halo_pressure_pa(machine: &Tokamak, radius_m: f64) -> f64 {
    halo_a(machine) * machine.field_t * machine.major_radius_m / (2.0 * PI * radius_m * radius_m)
}

/// The strain round a cylinder of `radius_m` whose wall is `thick_m`, squeezed by `pressure_pa`.
pub fn hoop_pa(pressure_pa: f64, radius_m: f64, thick_m: f64) -> f64 {
    pressure_pa * radius_m / thick_m
}

/// The push on a metre of one of `coils` toroidal coils, times its distance from the axis: half of `I B R`, as the field is all on its inside.
pub fn coil_load_n(machine: &Tokamak, coils: usize) -> f64 {
    let field_m = machine.field_t * machine.major_radius_m;
    PI * field_m * field_m / (VACUUM_PERMEABILITY * coils as f64)
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/structure_tests.rs"]
mod tests;
