//! The way into `experiment_14`'s plasma and out of it: pellets shot from the inner wall, gas let in at the
//! top, and what leaves led down to the divertor and off to the pumps.
//!
//! # The way out
//!
//! What crosses the plasma's edge finds itself on a field line that does not close: it winds round the
//! plasma and runs down one of the two legs under the X-point to a plate
//! ([`Equilibrium::open_line_m`](crate::physics_utils::plasma::equilibrium::Equilibrium::open_line_m)). There it
//! becomes gas, and what does not go back slips between the plates and the dome, round the ring in the room under
//! the outer plates, and through a duct in the vessel's wall to a pump: the next one the way round it was going. A real gas soon forgets which way that was
//! and spreads to pumps on both sides; drawn as streaks, that would be some of it turning back on itself. [`exhaust_paths`] are such ways, each a field line of the plasma's own field and
//! then the duct; [`gas_paths`] the same for gas let in at the top, which the plasma's edge stops and carries
//! down.
//!
//! # A third clock
//!
//! A pellet crosses the plasma's edge in a thousandth of a second and what leaves is at the plates in less:
//! too quick to see at the discharge's pace, and too slow at the ions'. So both are drawn at a pace of their
//! own ([`REACTOR_PELLET_DRAWN_M_S`], [`REACTOR_STREAK_M_S`]), as streaks: where they go is worked out, how
//! many there are is the discharge's, how fast is not. What has become gas is drawn slower than what is still
//! plasma ([`REACTOR_GAS_SLOWER`]), so as many a second sit closer together, as the real ones do. [`streaks`] are not simulated particles.

use crate::physics_utils::plasma::constants::ITER;
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::pellet;
use crate::physics_utils::plasma::power::Discharge;
use crate::projects::fluids::constants::*;
use crate::projects::fluids::reactor::HeldPlasma;

/// Numbers a segment is drawn from: its start and brightness, its end and a spare.
pub const SEGMENT_FLOATS: usize = 8; // ALGORITHM CONSTANT: the shader's `Segment`

/// `machine`'s size over ITER's, for which the vessel is modelled.
pub fn vessel_scale(machine: &Tokamak) -> f64 {
    machine.major_radius_m / ITER.major_radius_m
}

/// Where the vessel stands round a plasma that is not ITER's, for which it is modelled.
///
/// Its middle moves to the plasma's, and all that goes round the plasma is as much larger or smaller across as the plasma is. A plasma slim for its size so has a slim vessel, close to it, and not
/// one with room to spare. One that is taller for its size than ITER's, as SPARC's is by a fiftieth, has ITER's proportions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vessel {
    /// The plasma's major radius, in metres.
    pub major_m: f64,
    /// How much larger it is across than ITER's.
    pub across: f64,
}

impl Vessel {
    /// `machine`'s.
    pub fn of(machine: &Tokamak) -> Self {
        let tall = |m: &Tokamak| m.elongation * m.minor_radius_m;
        Self {
            major_m: machine.major_radius_m,
            across: vessel_scale(machine).min(tall(machine) / tall(&ITER)),
        }
    }

    /// Where `(R, Z)` of the model is.
    pub fn place(&self, (r, z): (f64, f64)) -> (f64, f64) {
        (
            self.major_m + self.across * (r - ITER.major_radius_m),
            self.across * z,
        )
    }

    /// Where in the model `(R, Z)` is.
    pub fn model(&self, (r, z): (f64, f64)) -> (f64, f64) {
        (
            ITER.major_radius_m + (r - self.major_m) / self.across,
            z / self.across,
        )
    }
}

/// A way through space, and how far along it each point is: its length in metres, but that a metre gone as gas
/// counts as [`REACTOR_GAS_SLOWER`], as it takes that much longer.
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    points: Vec<[f64; 3]>,
    along_m: Vec<f64>,
    /// Whether it is gas on from each point.
    gas: Vec<bool>,
}

impl Path {
    /// Through `points`, at least one.
    pub fn new(points: Vec<[f64; 3]>) -> Self {
        Self::part_gas(points, |_| false)
    }

    /// Through `points`, as gas on from those that `gas` says.
    pub fn part_gas(points: Vec<[f64; 3]>, gas: impl Fn(usize) -> bool) -> Self {
        let mut gone = 0.0;
        let mut along_m = vec![0.0];
        let gas: Vec<bool> = (0..points.len()).map(gas).collect();
        for (k, pair) in points.windows(2).enumerate() {
            let slower = if gas[k] { REACTOR_GAS_SLOWER } else { 1.0 };
            gone += slower * apart_m(pair[0], pair[1]);
            along_m.push(gone);
        }
        Self {
            points,
            along_m,
            gas,
        }
    }

    /// Its points.
    pub fn points(&self) -> &[[f64; 3]] {
        &self.points
    }

    /// How long it is, by the count of [`Path`].
    pub fn length_m(&self) -> f64 {
        self.along_m[self.along_m.len() - 1]
    }

    /// Whether what is `gone_m` along it is seen: not if it is gas where the machine is cut away, as the room it goes
    /// round in is too.
    pub fn is_seen(&self, gone_m: f64) -> bool {
        let k = self.along_m.partition_point(|&m| m <= gone_m).max(1) - 1;
        let [x, _, z] = self.at(gone_m);
        !self.gas[k] || z.atan2(x).to_degrees().abs() > REACTOR_HALF_CUT_DEG
    }

    /// The place `gone_m` along it; its ends beyond them.
    pub fn at(&self, gone_m: f64) -> [f64; 3] {
        let k = self.along_m.partition_point(|&m| m <= gone_m);
        if k == 0 {
            return self.points[0];
        }
        if k == self.points.len() {
            return self.points[k - 1];
        }
        let (from, to) = (self.along_m[k - 1], self.along_m[k]);
        let t = (gone_m - from) / (to - from);
        std::array::from_fn(|i| {
            self.points[k - 1][i] + t * (self.points[k][i] - self.points[k - 1][i])
        })
    }
}

fn apart_m(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (b[i] - a[i]).powi(2)).sum::<f64>().sqrt()
}

/// `(R, Z)` at the angle `around`, from `x` towards `z`.
fn placed((r, z): (f64, f64), around: f64) -> [f64; 3] {
    [r * around.cos(), z, r * around.sin()]
}

/// Whether `(R, Z)`, in ITER's metres, has met a divertor plate: it is under the line of one, or under both.
pub fn is_at_plate(r: f64, z: f64) -> bool {
    REACTOR_PLATES.iter().any(|&((r0, z0), (r1, z1))| {
        let t = (r - r0) / (r1 - r0);
        (0.0..=1.0).contains(&t) && z <= z0 + t * (z1 - z0)
    }) || z <= REACTOR_PLATES[0].0 .1
}

/// The angle of the first pump on from `around`, the way `sense` (`1` or `-1`) says, and at least
/// [`REACTOR_PUMP_AHEAD_DEG`] on: up to a turn and that away.
fn pump_ahead(around: f64, sense: f64) -> f64 {
    let least = REACTOR_PUMP_AHEAD_DEG.to_radians();
    let on = REACTOR_PUMPS_DEG
        .iter()
        .map(|degrees| {
            let off = (degrees.to_radians() - around) * sense - least;
            least + off.rem_euclid(std::f64::consts::TAU)
        })
        .fold(f64::INFINITY, f64::min);
    around + sense * on
}

/// The way from the open field line at `start`, one way along the field or the other, to a plate and then to
/// a pump; and which point is at the plate. `None` if it meets no plate.
fn way_out(
    equilibrium: &Equilibrium,
    start: (f64, f64),
    around: f64,
    forward: bool,
) -> Option<(Vec<[f64; 3]>, usize)> {
    let machine = equilibrium.machine();
    let vessel = Vessel::of(machine);
    let line = equilibrium.open_line_m(
        start,
        around,
        forward,
        REACTOR_OPEN_LINE_STEP * machine.major_radius_m,
        REACTOR_OPEN_LINE_MOST,
        |r, z| {
            let (r, z) = vessel.model((r, z));
            is_at_plate(r, z)
        },
    )?;
    let last = line.len() - 1;
    // One point in a few is as smooth to the eye, but the plate's.
    let mut way: Vec<[f64; 3]> = line[..last]
        .iter()
        .step_by(REACTOR_OPEN_LINE_KEEP)
        .chain([&line[last]])
        .map(|p| p.to_array())
        .collect();
    let plate = way.len() - 1;
    // On as gas, the way round it was going, for what comes off a plate at a glancing blow keeps some of that:
    // less and less of it, till it goes straight out at the duct's mouth.
    let here = line[last];
    let before = line[last.saturating_sub(1)];
    let strike = here.z.atan2(here.x);
    let sense = (before.x * here.z - before.z * here.x).signum();
    let pump = pump_ahead(strike, sense);
    let here = vessel.model(Equilibrium::cylindrical(here));
    let side = usize::from(here.0 >= REACTOR_DOME_M.0);
    // Square off the plate, towards the dome.
    let ((r0, z0), (r1, z1)) = REACTOR_PLATES[side];
    let off = REACTOR_OFF_PLATE_M / (r1 - r0).hypot(z1 - z0);
    let lifted = (
        here.0 - off * (z1 - z0) * (r1 - r0).signum(),
        here.1 + off * (r1 - r0).abs(),
    );
    // Where it is by which share of the way: most of it goes round the ring in the room under the plates.
    let knots = [
        (0, here),
        (2, lifted),
        (6, REACTOR_LIPS_M[side]),
        (9, REACTOR_GAPS_M[side]),
        (15, REACTOR_PLENUM_M),
        (32, REACTOR_PLENUM_M),
        (44, REACTOR_THROAT_M),
        (REACTOR_TURN_POINTS, REACTOR_DUCT_M[0]),
    ];
    let mut flat = vec![here];
    for pair in knots.windows(2) {
        let ((first, from), (last, to)) = (pair[0], pair[1]);
        flat.extend((first + 1..=last).map(|k| {
            let s = (k - first) as f64 / (last - first) as f64;
            (from.0 + s * (to.0 - from.0), from.1 + s * (to.1 - from.1))
        }));
    }
    // Its corners rounded off.
    for _ in 0..REACTOR_TURN_ROUNDED {
        let was = flat.clone();
        for (at, near) in flat[1..].iter_mut().zip(was.windows(3)) {
            at.0 = 0.25 * near[0].0 + 0.5 * near[1].0 + 0.25 * near[2].0;
            at.1 = 0.25 * near[0].1 + 0.5 * near[1].1 + 0.25 * near[2].1;
        }
    }
    for (k, &at) in flat.iter().enumerate().skip(1) {
        let t = k as f64 / REACTOR_TURN_POINTS as f64;
        let around = strike + t * (2.0 - t) * (pump - strike);
        way.push(placed(vessel.place(at), around));
    }
    let duct = REACTOR_DUCT_M[1..].iter();
    way.extend(duct.map(|&at| placed(vessel.place(at), pump)));
    Some((way, plate))
}

/// Ways out of the plasma, from its outer side just past its edge: half with the field, to one plate, and
/// half against it, to the other.
pub fn exhaust_paths(equilibrium: &Equilibrium) -> Vec<Path> {
    (0..REACTOR_EXHAUST_WAYS)
        .filter_map(|k| {
            let share = (k as f64 + 0.5) / REACTOR_EXHAUST_WAYS as f64;
            let (nearest, furthest) = REACTOR_OPEN_LEVELS;
            // Not the angle's order, or the ways would make a spiral.
            let level = nearest + (furthest - nearest) * (share * 7.0).fract();
            let start = equilibrium.outside_m(level)?;
            let around = std::f64::consts::TAU * share;
            let (way, plate) = way_out(equilibrium, start, around, k % 2 == 0)?;
            Some(Path::part_gas(way, |k| k >= plate))
        })
        .collect()
}

/// Ways of the gas let in at the top: from its valves to the plasma's edge, and with what is there down to a
/// plate and a pump.
pub fn gas_paths(equilibrium: &Equilibrium) -> Vec<Path> {
    let machine = equilibrium.machine();
    let vessel = Vessel::of(machine);
    let (r, z) = equilibrium.x_point_m();
    // Over the top, as high above the middle as the X-point is under it.
    let start = (r, -z + REACTOR_GAS_STOPS * machine.minor_radius_m);
    REACTOR_GAS_VALVES_DEG
        .iter()
        .flat_map(|degrees| [(degrees.to_radians(), true), (degrees.to_radians(), false)])
        .filter_map(|(around, forward)| {
            let mut way = vec![placed(vessel.place(REACTOR_GAS_MOUTH_M), around)];
            let (on, plate) = way_out(equilibrium, start, around, forward)?;
            way.extend(on);
            // Gas till the plasma's edge has it, and again from the plate.
            Some(Path::part_gas(way, |k| k == 0 || k > plate))
        })
        .collect()
}

/// The plasma's edge past the X-point: each leg as `(R, Z)` from there to its plate, the inner first.
pub fn legs_m(equilibrium: &Equilibrium) -> [Vec<(f64, f64)>; 2] {
    let (x_r, x_z) = equilibrium.x_point_m();
    let vessel = Vessel::of(equilibrium.machine());
    let step = 0.02 * vessel.across;
    [-1.0, 1.0].map(|side| {
        let mut leg = vec![(x_r, x_z)];
        let mut z = x_z;
        while leg.len() < 200 {
            z -= step;
            // Between the legs the flux is the plasma's kind, over nothing; past them it is under.
            let (mut near, mut far) = (0.0, 2.0 * (x_z - z) + step);
            for _ in 0..40 {
                let middle = 0.5 * (near + far);
                if equilibrium.flux(x_r + side * middle, z) > 0.0 {
                    near = middle;
                } else {
                    far = middle;
                }
            }
            let r = x_r + side * near;
            leg.push((r, z));
            let (r, z) = vessel.model((r, z));
            if is_at_plate(r, z) {
                break;
            }
        }
        leg
    })
}

/// The way of a pellet of `atoms` out of its guide tube into the plasma `held` holds: its places, and the share
/// of it left at each. It is the electrons' heat that boils it.
pub fn pellet_track(
    held: &HeldPlasma,
    discharge: &Discharge,
    electrons_kev: f64,
    atoms: f64,
) -> (Path, Vec<f64>) {
    let equilibrium = &held.equilibrium;
    let vessel = Vessel::of(&discharge.machine);
    let there = |r: f64, z: f64| {
        let inside = equilibrium
            .contains(r, z)
            .then(|| held.inside_at(equilibrium.normalised_flux(r, z)))?;
        Some((
            discharge.electron_density_at_m3(inside),
            discharge.temperature_at_kev(electrons_kev, inside),
        ))
    };
    let points = pellet::track(
        atoms,
        vessel.place(REACTOR_TUBE_MOUTH_M),
        REACTOR_TUBE_HEADING,
        REACTOR_PELLET_M_S,
        REACTOR_PELLET_STEP_M * vessel.across,
        2.0 * discharge.machine.minor_radius_m,
        there,
    );
    let around = REACTOR_TUBE_DEG.to_radians();
    let left = points.iter().map(|p| p.1).collect();
    let places = points.iter().map(|p| placed(p.0, around)).collect();
    (Path::new(places), left)
}

/// A pellet on its way, as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Flight {
    /// Where it goes.
    pub path: Path,
    /// The share of it left at each of that's points.
    pub left: Vec<f64>,
    /// The ions it brings.
    pub ions: f64,
    /// How far it has gone.
    pub gone_m: f64,
}

impl Flight {
    /// The share of it that has not yet boiled away.
    pub fn share_left(&self) -> f64 {
        let k = self.path.along_m.partition_point(|&m| m < self.gone_m);
        self.left.get(k).copied().unwrap_or(0.0)
    }

    /// Whether it is over.
    pub fn is_over(&self) -> bool {
        self.gone_m >= self.path.length_m()
    }

    /// How far into the plasma it gets: from where it begins to boil to where it ends.
    pub fn depth_m(&self) -> f64 {
        let whole = self.left.iter().take_while(|&&share| share == 1.0).count();
        self.path.length_m() - self.path.along_m[whole.saturating_sub(1)]
    }

    /// It as segments, bright at its head.
    pub fn segments(&self, tail_m: f64) -> Vec<f32> {
        let bright = self.share_left().sqrt();
        tail(&self.path, self.gone_m, tail_m, bright, true)
    }
}

/// A streak ending at `gone_m` along `path`, `long_m` long, as [`REACTOR_STREAK_PIECES`] segments fading
/// towards its tail. `open`: the machine is cut open, and what [`Path::is_seen`] says is not seen is dark.
fn tail(path: &Path, gone_m: f64, long_m: f64, bright: f64, open: bool) -> Vec<f32> {
    let pieces = REACTOR_STREAK_PIECES;
    let along = |k: f64| (gone_m - long_m * (1.0 - k / pieces as f64)).max(0.0);
    let at = |k: usize| path.at(along(k as f64));
    (0..pieces)
        .flat_map(|k| {
            let ([a, b, c], [x, y, z]) = (at(k), at(k + 1));
            let seen = f64::from(u8::from(!open || path.is_seen(along(k as f64 + 0.5))));
            let shine = seen * bright * (k + 1) as f64 / pieces as f64;
            [a, b, c, shine, x, y, z, 1.0].map(|v| v as f32)
        })
        .collect()
}

/// `count` streaks spread along `paths` at `clock_s`, out of `room`, whose segments are all written: those of
/// streaks there are not are dark. Which path streak `k` is on, and how far along at the start, is always the
/// same, and differs between `kind`s. `open` as for [`tail`].
pub fn streaks(
    paths: &[Path],
    count: usize,
    room: usize,
    kind: usize,
    clock_s: f64,
    (speed_m_s, long_m): (f64, f64),
    open: bool,
) -> Vec<f32> {
    let mut segments = Vec::with_capacity(room * REACTOR_STREAK_PIECES * SEGMENT_FLOATS);
    if !paths.is_empty() {
        for k in 0..count.min(room) {
            // Two multiples of irrational numbers: evenly spread, and unlike each other.
            let nth = (k + kind * room) as f64 + 0.5;
            let pick = (nth * 0.754_877_666_246_693).fract() * paths.len() as f64;
            let path = &paths[(pick as usize).min(paths.len() - 1)];
            let length = path.length_m();
            let start = (nth * 0.569_840_290_998_053).fract();
            let gone = (start + clock_s * speed_m_s / length).fract() * length;
            // In and out softly.
            let bright = (gone.min(length - gone) / long_m).min(1.0);
            segments.extend(tail(path, gone, long_m, bright, open));
        }
    }
    segments.resize(room * REACTOR_STREAK_PIECES * SEGMENT_FLOATS, 0.0);
    segments
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/reactor_flow_tests.rs"]
mod tests;
