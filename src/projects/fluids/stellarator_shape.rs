//! Our stellarator as it is drawn: its plasma's surfaces and field lines, the steel that holds its coils and how hard each part of it is strained, and two cuts across it.
//!
//! All of it is what [`stellarator`](super::stellarator) and [`crate::physics_utils::plasma`] reckon with: the coils are the ones whose field the ions fly in, the cases and the shell the ones the strain is of. It takes some seconds, once, off the frame.
//! Its field and its pushes are at the field it is run at: another goes as that ([`Shape::pushed`] for the strain).
//!
//! Places are the ring's, `z` up, unless said to be the scene's, whose `y` is ([`in_scene`]).
//!
//! # What is left out
//!
//! The field is that of the coils alone. What the plasma's own currents add to it is of the order of how hard it presses over its field, a hundredth.

use super::constants::*;
use super::stellarator::{strained, used, windings, KINDS};
use super::stellarator_parts::Divertor;
use crate::physics_utils::plasma::bent::{field_t, BentCoil};
use crate::physics_utils::plasma::cage::Cage;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::power::Discharge;
use crate::physics_utils::plasma::stellarator::{edge_m, Inside, ALIKE};
use crate::physics_utils::plasma::strikes::Landed;
use crate::physics_utils::plasma::traced::Traced;
use crate::projects::fluids::reactor::fusion_at;
use std::f64::consts::TAU;
use std::sync::{Arc, Mutex, PoisonError};

type Place = [f64; 3];

/// A stretch of the shell: which corner of which coil it is from and to, and how hard it is strained, over what it may be, at the field it is run at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    /// `(coil, corner)` at each end.
    pub ends: [(usize, usize); 2],
    /// The corners after those.
    pub next: [(usize, usize); 2],
    /// Its strain.
    pub used: f64,
}

/// What a square of a cut is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CutPart {
    /// Nothing that is drawn.
    #[default]
    Nothing,
    /// The plasma.
    Plasma,
    /// A plate of its divertor.
    Plate,
    /// The blanket round it.
    Blanket,
    /// The shell between the coils.
    Shell,
    /// A coil in its case.
    Coil,
}

/// A square of a cut.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CutSquare {
    /// What it is in.
    pub part: CutPart,
    /// The share of the plasma that is further in, if it is in it.
    pub inside: f32,
    /// How hard the steel there is strained, over what it may be. Under nought: not known.
    pub used: f32,
    /// How strong the field is, in teslas.
    pub teslas: f32,
}

/// All of it.
#[derive(Clone, Debug)]
pub struct Shape {
    /// Its coils, the four of each kind one after the other.
    pub coils: Vec<BentCoil>,
    /// Its field in a table and its surfaces.
    pub inside: Inside,
    /// How its steel is strained.
    pub cage: Cage,
    /// The shell, all round.
    pub plates: Vec<Plate>,
    /// Its divertor.
    pub divertor: Divertor,
    /// Where its fuel belongs, `(R, Z, φ)`, and how far out each place is.
    pub fuel: Vec<(Place, f64)>,
    /// Where it fuses.
    pub reactions: Vec<(Place, f64)>,
    /// Field lines, and how far out each is.
    pub lines: Vec<(f64, Vec<Place>)>,
    /// The cuts across it where it is widest up and down, and a quarter of the way round from there, [`REACTOR_STELLARATOR_CUT_SQUARES`] each way, from the lowest row up and from the axis outwards.
    pub cuts: [Vec<CutSquare>; 2],
}

/// `at` in the scene.
pub fn in_scene([x, y, z]: Place) -> [f32; 3] {
    [x as f32, z as f32, -y as f32]
}

/// The place at `(R, Z)` and `phi` round.
pub fn round_ring((r, z): (f64, f64), phi: f64) -> Place {
    [r * phi.cos(), r * phi.sin(), z]
}

/// How thick the case round a coil is: half of it, towards the plasma and towards its neighbours.
pub fn case_half_m(coil: &BentCoil) -> (f64, f64) {
    let (deep, wide) = REACTOR_STELLARATOR_HOLDING.walls_m;
    (0.5 * coil.pack_m.0 + deep, 0.5 * coil.pack_m.1 + wide)
}

/// The shell of `cage` all round: the coils of [`windings`] are the four likenesses of each kind, and so is what is between them.
pub(super) fn plates(cage: &Cage) -> Vec<Plate> {
    let mut all = Vec::new();
    for (gap, row) in cage.shells.iter().enumerate() {
        let corners = row.len();
        // As `coils` has them: itself, turned about the axis, about `x`, and about `y`.
        let pairs: Vec<([usize; 2], bool)> = match gap {
            0 => vec![([0, 2], true), ([1, 3], true)],
            KINDS => [[0, 3], [1, 2]]
                .map(|pair| (pair.map(|copy| 4 * (KINDS - 1) + copy), true))
                .to_vec(),
            _ => (0..4)
                .map(|copy| ([4 * (gap - 1) + copy, 4 * gap + copy], false))
                .collect(),
        };
        for ([a, b], back) in pairs {
            let theirs = |k: usize| {
                if back {
                    (corners - k % corners) % corners
                } else {
                    k % corners
                }
            };
            for (k, bears) in row.iter().enumerate() {
                if let Some(bears) = bears {
                    all.push(Plate {
                        ends: [(a, k), (b, theirs(k))],
                        next: [(a, (k + 1) % corners), (b, theirs(k + 1))],
                        used: used(bears),
                    });
                }
            }
        }
    }
    all
}

/// The field lines that are drawn, followed through the coils' own field.
fn lines(coils: &[BentCoil], inside: &Inside) -> Vec<(f64, Vec<Place>)> {
    let field = |at: Place| field_t(coils, at);
    let steps = REACTOR_STELLARATOR_LINE_STEPS;
    let traced = Traced {
        field: &field,
        alike: ALIKE,
        steps,
    };
    let parts = (REACTOR_LINE_TURNS * ALIKE as f64).ceil() as usize;
    let starts: Vec<(f64, f64)> = REACTOR_FIELD_LINES
        .iter()
        .flat_map(|&(level, count)| (0..count).map(move |k| (level, TAU * k as f64 / count as f64)))
        .collect();
    let follow = |&(level, way): &(f64, f64)| {
        let mut at = inside.spot(level, way, 0.0);
        let mut line = vec![round_ring(at, 0.0)];
        for part in 0..parts {
            let through = traced.through(at)?;
            for (k, spot) in through.iter().enumerate().skip(1) {
                let phi = TAU * (part * steps + k) as f64 / (steps * ALIKE) as f64;
                line.push(round_ring(*spot, phi));
            }
            at = through[steps];
        }
        Some((level, line))
    };
    std::thread::scope(|scope| {
        let all: Vec<_> = starts
            .iter()
            .map(|s| scope.spawn(move || follow(s)))
            .collect();
        all.into_iter()
            .filter_map(|line| line.join().ok().flatten())
            .collect()
    })
}

/// How far `at` is from the piece of line from `a` to `b`.
fn off_m(at: Place, a: Place, b: Place) -> f64 {
    let along = [0, 1, 2].map(|i| b[i] - a[i]);
    let to = [0, 1, 2].map(|i| at[i] - a[i]);
    let dot = |a: Place, b: Place| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let on = (dot(to, along) / dot(along, along).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    let off = [0, 1, 2].map(|i| to[i] - on * along[i]);
    dot(off, off).sqrt()
}

/// The place in a cut's plane of the square `(column, row)`, `(R, Z)`.
pub fn square_m(machine: &Tokamak, column: usize, row: usize) -> (f64, f64) {
    let (wide_m, count) = (
        REACTOR_STELLARATOR_CUT_M,
        REACTOR_STELLARATOR_CUT_SQUARES as f64,
    );
    let from = |k: usize| wide_m * (2.0 * (k as f64 + 0.5) / count - 1.0);
    (machine.major_radius_m + from(column), from(row))
}

/// The last thing worked out and what it was worked out for, so that it is not done twice.
struct Latest<K, V>(Mutex<Option<(K, Arc<V>)>>);

impl<K: PartialEq, V> Latest<K, V> {
    /// What `make` gives for `of`: the last one if it was for the same. Whoever asks while it is being made waits for it.
    fn get(&self, of: K, make: impl FnOnce() -> Option<V>) -> Option<Arc<V>> {
        // One that panicked left what was there before.
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, made)) = last.as_ref().filter(|(was, _)| *was == of) {
            return Some(made.clone());
        }
        let made = Arc::new(make()?);
        *last = Some((of, made.clone()));
        Some(made)
    }
}

impl Shape {
    /// As [`Shape::new`], but the last one is kept: a scene left before it was worked out, and come back to, does not begin anew.
    pub fn kept(machine: &Tokamak, discharge: &Discharge, kev: f64) -> Option<Arc<Self>> {
        static LAST: Latest<(Tokamak, Discharge, f64), Shape> = Latest(Mutex::new(None));
        LAST.get((*machine, *discharge, kev), || {
            Self::new(machine, discharge, kev)
        })
    }

    /// That of `machine`, as it is run in `discharge` at `kev`. `None` if its field does not close on surfaces, or its steel does not hold it.
    pub fn new(machine: &Tokamak, discharge: &Discharge, kev: f64) -> Option<Self> {
        let coils = windings(machine);
        let made = std::thread::scope(|scope| {
            let cage = scope.spawn(|| {
                let corners = REACTOR_STELLARATOR_STRAIN_FINER * coils[0].middle.len();
                let cage = strained(machine, REACTOR_STELLARATOR_HOLDING, corners)?;
                Some(cage.in_fewer(REACTOR_STELLARATOR_STRAIN_FINER))
            });
            let [across, layers] = REACTOR_STELLARATOR_TABLE;
            let inside = Inside::new(
                machine.major_radius_m,
                &|at| field_t(&coils, at),
                [across; 2],
                layers,
                REACTOR_STELLARATOR_MARGIN_M,
            );
            let inside = inside?;
            let (divertor, lines) = std::thread::scope(|scope| {
                let divertor = scope.spawn(|| Divertor::new(&inside));
                let lines = lines(&coils, &inside);
                Some((divertor.join().ok()?, lines))
            })?;
            Some((inside, cage.join().ok().flatten()?, divertor, lines))
        });
        let (inside, cage, divertor, lines) = made?;
        let over = |of: &dyn Fn(f64) -> f64, at: f64| of(at) / of(0.0);
        let fuel = |x: f64| discharge.fuel_density_at_m3(x);
        let fused = |x: f64| fusion_at(discharge, kev, x);
        let mut shape = Self {
            fuel: inside.births(REACTOR_BIRTHS, |x| over(&fuel, x)),
            reactions: inside.births(REACTOR_BIRTHS, |x| over(&fused, x)),
            lines,
            divertor,
            plates: plates(&cage),
            coils,
            inside,
            cage,
            cuts: Default::default(),
        };
        shape.cuts = [0.0, 0.25 * TAU].map(|phi| shape.cut(machine, phi));
        Some(shape)
    }

    /// How hard the piece of `coil`'s case after `corner` is strained, over what it may be.
    pub fn case_used(&self, coil: usize, corner: usize) -> f64 {
        used(&self.cage.cases[coil / 4][corner])
    }

    /// How hard what is between `corner` of `coil` and the hub is, if anything is.
    pub fn hub_used(&self, coil: usize, corner: usize) -> Option<f64> {
        self.cage.hub[coil / 4][corner].as_ref().map(used)
    }

    /// The hardest that the cases, the shell and the hub are.
    pub fn most_used(&self) -> [f64; 3] {
        let most = |all: &mut dyn Iterator<Item = f64>| all.fold(0.0, f64::max);
        let some = |rows: &[Vec<Option<_>>]| most(&mut rows.iter().flatten().flatten().map(used));
        [
            most(&mut self.cage.cases.iter().flatten().map(used)),
            some(&self.cage.shells),
            some(&self.cage.hub),
        ]
    }

    /// How many times as hard as that everything is strained with the coils at `field_t`: all of it is pushed as the field squared.
    pub fn pushed(field_t: f64) -> f64 {
        (field_t / REACTOR_STELLARATOR.field_t).powi(2)
    }

    /// The middle of the way from one end of `plate` to the other.
    fn plate_middle(&self, ends: [(usize, usize); 2]) -> Place {
        let [a, b] = ends.map(|(coil, k)| self.coils[coil].middle[k]);
        [0, 1, 2].map(|i| 0.5 * (a[i] + b[i]))
    }

    /// The cut at `phi`.
    fn cut(&self, machine: &Tokamak, phi: f64) -> Vec<CutSquare> {
        let count = REACTOR_STELLARATOR_CUT_SQUARES;
        let edge: Vec<Place> = (0..=360)
            .map(|k| {
                let way = f64::from(k).to_radians();
                round_ring(edge_m(machine.major_radius_m, way, phi), phi)
            })
            .collect();
        // Only what is near this plane is in it.
        let near = |at: Place| (at[1] * phi.cos() - at[0] * phi.sin()).abs() < 2.0;
        let ahead = |at: Place| at[0] * phi.cos() + at[1] * phi.sin() > 0.0;
        let mut steel: Vec<(CutPart, Place, Place, f64, f64)> = Vec::new();
        for (c, coil) in self.coils.iter().enumerate() {
            let (deep, wide) = case_half_m(coil);
            for (k, (a, b)) in coil.pieces().enumerate() {
                if near(a) && ahead(a) {
                    steel.push((
                        CutPart::Coil,
                        a,
                        b,
                        0.5 * (deep + wide),
                        self.case_used(c, k),
                    ));
                }
            }
        }
        for plate in &self.plates {
            let (a, b) = (self.plate_middle(plate.ends), self.plate_middle(plate.next));
            if near(a) && ahead(a) {
                let half_m = 0.5 * REACTOR_STELLARATOR_HOLDING.shell_m;
                steel.push((CutPart::Shell, a, b, half_m, plate.used));
            }
        }
        let square_wide_m = 2.0 * REACTOR_STELLARATOR_CUT_M / count as f64;
        let square = |row: usize, column: usize| {
            let (r, z) = square_m(machine, column, row);
            let at = round_ring((r, z), phi);
            let level = self.inside.level((r, z), phi);
            let [x, y, up] = field_t(&self.coils, at);
            let mut here = CutSquare {
                part: CutPart::Nothing,
                inside: level as f32,
                used: -1.0,
                teslas: x.hypot(y).hypot(up) as f32,
            };
            if level < 1.0 {
                here.part = CutPart::Plasma;
                return here;
            }
            let from_edge = edge
                .windows(2)
                .map(|p| off_m(at, p[0], p[1]))
                .fold(f64::INFINITY, f64::min);
            if from_edge < machine.gap_m {
                let cell = Landed::cell(&self.divertor.landed.wall, (r, z), phi);
                let front_m =
                    REACTOR_STELLARATOR_WALL_M..REACTOR_STELLARATOR_WALL_M + 1.5 * square_wide_m;
                if self.divertor.is_plate[cell] && front_m.contains(&from_edge) {
                    here.part = CutPart::Plate;
                    return here;
                }
                here.part = CutPart::Blanket;
                return here;
            }
            // The nearest of what it is in: a coil's case before the shell it stands in.
            for wanted in [CutPart::Coil, CutPart::Shell] {
                let nearest = steel
                    .iter()
                    .filter(|s| s.0 == wanted)
                    .map(|s| (off_m(at, s.1, s.2) / s.3, s.4))
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, used)) = nearest.filter(|n| n.0 < 1.0) {
                    here.part = wanted;
                    here.used = used as f32;
                    return here;
                }
            }
            here
        };
        std::thread::scope(|scope| {
            let square = &square;
            let bands: Vec<_> = (0..count)
                .step_by(count / 8)
                .map(|from| {
                    scope.spawn(move || {
                        (from..(from + count / 8).min(count))
                            .flat_map(|row| (0..count).map(move |column| square(row, column)))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            bands
                .into_iter()
                .flat_map(|band| band.join().unwrap_or_default())
                .collect()
        })
    }
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/stellarator_shape_tests.rs"]
mod tests;
