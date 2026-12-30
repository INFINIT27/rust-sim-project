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

use crate::physics_utils::plasma::constants::{ITER, LONG_LEG};
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::pellet;
use crate::physics_utils::plasma::power::Discharge;
use crate::projects::fluids::constants::*;
use crate::projects::fluids::hybrid::gap_near;
use crate::projects::fluids::reactor::HeldPlasma;
use bevy::math::DVec3;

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
///
/// What is between the plasma and the coils on the inner side is as thick as the machine has it ([`Tokamak::gap_m`]), so that the coils stand where they are reckoned to; what is further in keeps its thickness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vessel {
    /// The plasma's major radius, in metres.
    pub major_m: f64,
    /// How much larger it is across than ITER's.
    pub across: f64,
    /// Where the coils' inner leg ends towards the plasma, in metres.
    pub face_m: f64,
}

impl Vessel {
    /// Where the plasma's inner side is in the model.
    const INNER_M: f64 = ITER.major_radius_m - ITER.minor_radius_m; // ALGORITHM CONSTANT: ITER's own, worked out

    /// `machine`'s.
    pub fn of(machine: &Tokamak) -> Self {
        let tall = |m: &Tokamak| m.elongation * m.minor_radius_m;
        Self {
            major_m: machine.major_radius_m,
            across: vessel_scale(machine).min(tall(machine) / tall(&ITER)),
            face_m: machine.coil_face_m(),
        }
    }

    /// Where the plasma's inner side is.
    fn inner_m(&self) -> f64 {
        self.major_m - self.across * ITER.minor_radius_m
    }

    /// Where `(R, Z)` of the model is.
    pub fn place(&self, (r, z): (f64, f64)) -> (f64, f64) {
        let r = if r >= Self::INNER_M {
            self.major_m + self.across * (r - ITER.major_radius_m)
        } else if r >= REACTOR_COIL_FACE_M {
            let along = (r - REACTOR_COIL_FACE_M) / (Self::INNER_M - REACTOR_COIL_FACE_M);
            self.face_m + along * (self.inner_m() - self.face_m)
        } else {
            (self.face_m + self.across * (r - REACTOR_COIL_FACE_M)).max(0.0)
        };
        (r, self.across * z)
    }

    /// Where in the model `(R, Z)` is.
    pub fn model(&self, (r, z): (f64, f64)) -> (f64, f64) {
        let r = if r >= self.inner_m() {
            ITER.major_radius_m + (r - self.major_m) / self.across
        } else if r >= self.face_m {
            let along = (r - self.face_m) / (self.inner_m() - self.face_m);
            REACTOR_COIL_FACE_M + along * (Self::INNER_M - REACTOR_COIL_FACE_M)
        } else {
            REACTOR_COIL_FACE_M + (r - self.face_m) / self.across
        };
        (r, z / self.across)
    }
}

/// A place on the way of gas from a plate to a pump: after how many of [`REACTOR_TURN_POINTS`] it is there, and where, `(R, Z)` in the model's metres.
pub type Stage = (usize, (f64, f64));

/// Where a machine's divertor is, in the metres of the model it is drawn by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Divertor {
    /// The model's files: the machine cut open, and what is cut out of it.
    pub models: [&'static str; 2],
    /// How far out the ends of the model's ports are, in ITER's metres: past its coils.
    pub port_m: f64,
    /// Its two plates, the inner first: each from its lower end up.
    pub plates: [((f64, f64), (f64, f64)); 2],
    /// How high the outer leg stands where it leaves the plasma's own field, to be led on by coils that field does not have. `None`: it does not.
    pub led_from_m: Option<f64>,
    /// The way of the gas from each plate to the duct's mouth.
    pub ways: [&'static [Stage]; 2],
    /// The duct, from its mouth to a pump.
    pub duct_m: [(f64, f64); 7],
    /// Where round the ring the pumps are, in degrees: each between two of the model's coils.
    pub pumps_deg: [f64; 6],
    /// Where the gas valves are.
    pub valves_deg: [f64; 4],
    /// Where the pellets' tube is.
    pub tube_deg: f64,
    /// How many cassettes it is made of. The ducts go by between them, and so as many are to each coil.
    pub cassettes: usize,
}

impl Divertor {
    /// `machine`'s.
    pub fn of(machine: &Tokamak) -> &'static Self {
        if machine.leg == LONG_LEG && machine.coils == REACTOR_SLIM.coils {
            &REACTOR_SLIM_DIVERTOR
        } else if machine.leg == LONG_LEG {
            &REACTOR_LONG_DIVERTOR
        } else {
            &REACTOR_SHORT_DIVERTOR
        }
    }

    /// How far one cassette is from the next round the ring, and where the first beside the opening begins, in degrees.
    pub fn cassettes_deg(&self) -> (f64, f64) {
        let each = 360.0 / self.cassettes as f64;
        let first = (REACTOR_HALF_CUT_DEG / each - REACTOR_CASSETTES_APART).ceil();
        (each, (first + REACTOR_CASSETTES_APART) * each)
    }

    /// Whether `(R, Z)` has met a plate: it is under the line of one, or on the inner side under both.
    pub fn is_at_plate(&self, r: f64, z: f64) -> bool {
        let under = |((r0, z0), (r1, z1)): ((f64, f64), (f64, f64))| {
            let t = (r - r0) / (r1 - r0);
            (0.0..=1.0).contains(&t) && z <= z0 + t * (z1 - z0)
        };
        self.plates.into_iter().any(under)
            || z <= self.plates[usize::from(r >= REACTOR_DOME_M.0)].0 .1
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

    /// Which of its points is the last before `gone_m` along it, and how far on to the next that is, as a share; its ends beyond them.
    pub fn stretch(&self, gone_m: f64) -> (usize, f64) {
        let k = self.along_m.partition_point(|&m| m <= gone_m);
        if k == 0 {
            return (0, 0.0);
        }
        if k == self.points.len() {
            return (k - 1, 0.0);
        }
        let (from, to) = (self.along_m[k - 1], self.along_m[k]);
        (k - 1, (gone_m - from) / (to - from))
    }

    /// The place `gone_m` along it; its ends beyond them.
    pub fn at(&self, gone_m: f64) -> [f64; 3] {
        let (k, t) = self.stretch(gone_m);
        let from = self.points[k];
        let to = self.points[(k + 1).min(self.points.len() - 1)];
        std::array::from_fn(|i| from[i] + t * (to[i] - from[i]))
    }
}

fn apart_m(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (b[i] - a[i]).powi(2)).sum::<f64>().sqrt()
}

/// `(R, Z)` at the angle `around`, from `x` towards `z`.
pub(super) fn placed((r, z): (f64, f64), around: f64) -> [f64; 3] {
    [r * around.cos(), z, r * around.sin()]
}

/// Where round the ring `machine`'s pumps are, in radians. The hybrid's bent coils leave other gaps than flat ones do.
pub fn pumps_rad(machine: &Tokamak) -> [f64; 6] {
    Divertor::of(machine)
        .pumps_deg
        .map(|degrees| fitted(machine, degrees, Fitting::Duct))
}

/// Where its gas valves are, the same way.
pub fn valves_rad(machine: &Tokamak) -> [f64; 4] {
    let valves = Divertor::of(machine).valves_deg;
    valves.map(|degrees| fitted(machine, degrees, Fitting::Valve))
}

/// Where the tube its pellets come by is.
pub fn tube_rad(machine: &Tokamak) -> f64 {
    fitted(machine, Divertor::of(machine).tube_deg, Fitting::Tube)
}

/// What goes through between two of its main coils.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fitting {
    /// A port at the middle.
    Port,
    /// A duct from the divertor to a pump.
    Duct,
    /// A pipe that lets gas in at the top.
    Valve,
    /// The pellets' tube.
    Tube,
}

/// Where what stands at `degrees` round a machine with flat coils does round `machine`.
pub(super) fn fitted(machine: &Tokamak, degrees: f64, what: Fitting) -> f64 {
    let around = degrees.to_radians();
    if !machine.is_hybrid() {
        return around;
    }
    let vessel = Vessel::of(machine);
    let through = REACTOR_HYBRID_THROUGH_M[what as usize].map(|at| vessel.place(at));
    gap_near(around, through).0
}

/// The angle of the first pump on from `around`, the way `sense` (`1` or `-1`) says, and at least
/// [`REACTOR_PUMP_AHEAD_DEG`] on: up to a turn and that away.
fn pump_ahead(machine: &Tokamak, around: f64, sense: f64) -> f64 {
    let least = REACTOR_PUMP_AHEAD_DEG.to_radians();
    let on = pumps_rad(machine)
        .iter()
        .map(|pump| {
            let off = (pump - around) * sense - least;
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
    let (vessel, divertor) = (Vessel::of(machine), Divertor::of(machine));
    let mut line = equilibrium.open_line_m(
        start,
        around,
        forward,
        REACTOR_OPEN_LINE_STEP * machine.major_radius_m,
        REACTOR_OPEN_LINE_MOST,
        |r, z| {
            let (r, z) = vessel.model((r, z));
            let led = divertor.led_from_m.is_some_and(|from| z <= from);
            divertor.is_at_plate(r, z) || (led && r >= REACTOR_DOME_M.0)
        },
    )?;
    if divertor.led_from_m.is_some() {
        led_on(equilibrium, &mut line);
    }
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
    let pump = pump_ahead(machine, strike, sense);
    let here = vessel.model(Equilibrium::cylindrical(here));
    let side = usize::from(here.0 >= REACTOR_DOME_M.0);
    // Square off the plate, towards the dome.
    let ((r0, z0), (r1, z1)) = divertor.plates[side];
    let off = REACTOR_OFF_PLATE_M / (r1 - r0).hypot(z1 - z0);
    let lifted = (
        here.0 - off * (z1 - z0) * (r1 - r0).signum(),
        here.1 + off * (r1 - r0).abs(),
    );
    // Where it is by which share of the way: most of it goes round the ring in the room under the plates.
    let mut knots = vec![(0, here), (2, lifted)];
    knots.extend(divertor.ways[side]);
    knots.push((REACTOR_TURN_POINTS, divertor.duct_m[0]));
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
    let duct = divertor.duct_m[1..].iter();
    way.extend(duct.map(|&at| placed(vessel.place(at), pump)));
    Some((way, plate))
}

/// Take `line`, an open field line that has come some way down the outer side, on beside the long leg to its plate. It winds on round the ring as it did: how the coils that lead it there would have it wind is not worked out.
fn led_on(equilibrium: &Equilibrium, line: &mut Vec<DVec3>) {
    let machine = equilibrium.machine();
    let (vessel, divertor) = (Vessel::of(machine), Divertor::of(machine));
    let [Some(&before), Some(&last)] =
        [line.len().wrapping_sub(2), line.len() - 1].map(|k| line.get(k))
    else {
        return;
    };
    let flat = Equilibrium::cylindrical;
    let (model_r, model_z) = vessel.model(flat(last));
    if model_r < REACTOR_DOME_M.0 || divertor.is_at_plate(model_r, model_z) {
        return;
    }
    let (from, here) = (flat(before), flat(last));
    let turned =
        (before.x * last.z - before.z * last.x).atan2(before.x * last.x + before.z * last.z);
    let winds = turned / (here.0 - from.0).hypot(here.1 - from.1);
    let leg = long_leg_m(equilibrium);
    let k = leg
        .partition_point(|p| p.1 > here.1)
        .clamp(1, leg.len() - 1);
    let (above, under) = (leg[k - 1], leg[k]);
    let t = (above.1 - here.1) / (above.1 - under.1);
    let beside = here.0 - (above.0 + t * (under.0 - above.0));
    let (mut at, mut around) = (here, last.z.atan2(last.x));
    // On past the leg's own end too, for what goes beside it may meet the plate a little lower.
    let end = leg[leg.len() - 1];
    let past = (
        2.0 * end.0 - leg[leg.len() - 4].0,
        2.0 * end.1 - leg[leg.len() - 4].1,
    );
    for &(r, z) in leg[k..].iter().chain([&past]) {
        let next = (r + beside, z);
        around += winds * (next.0 - at.0).hypot(next.1 - at.1);
        at = next;
        line.push(DVec3::from_array(placed(at, around)));
        let (r, z) = vessel.model(at);
        if divertor.is_at_plate(r, z) {
            break;
        }
    }
}

/// The middle of the long outer leg as `(R, Z)`, from the X-point to its plate: it leaves along the plasma's own edge, and bends to end as far out, and to be as long, as [`OuterLeg`](crate::physics_utils::plasma::edge::OuterLeg) says.
fn long_leg_m(equilibrium: &Equilibrium) -> Vec<(f64, f64)> {
    let machine = equilibrium.machine();
    let (x_r, x_z) = equilibrium.x_point_m();
    let half_m = machine.minor_radius_m;
    let (long_m, out_m) = (machine.leg.length * half_m, machine.leg.outwards * half_m);
    let first_m = 0.06 * half_m;
    let side_m = separatrix_beside_m(equilibrium, 1.0, x_z - first_m);
    let (sin, cos) = side_m.atan2(first_m).sin_cos();
    let bend_m = REACTOR_LEG_BENDS * long_m;
    let turn = (x_r + bend_m * sin, x_z - bend_m * cos);
    let curve = |down_m: f64| -> Vec<(f64, f64)> {
        (0..=REACTOR_LEG_POINTS)
            .map(|k| {
                let t = k as f64 / REACTOR_LEG_POINTS as f64;
                let (a, b, c) = ((1.0 - t).powi(2), 2.0 * t * (1.0 - t), t * t);
                (
                    a * x_r + b * turn.0 + c * (x_r + out_m),
                    a * x_z + b * turn.1 + c * (x_z - down_m),
                )
            })
            .collect()
    };
    let (mut short, mut deep) = (0.0, long_m);
    for _ in 0..50 {
        let middle = 0.5 * (short + deep);
        let length: f64 = curve(middle)
            .windows(2)
            .map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1))
            .sum();
        if length < long_m {
            short = middle;
        } else {
            deep = middle;
        }
    }
    curve(short)
}

/// How far to `side` (`-1` inwards, `1` outwards) of the X-point the plasma's edge is where it has gone on down to height `z`.
fn separatrix_beside_m(equilibrium: &Equilibrium, side: f64, z: f64) -> f64 {
    let (x_r, x_z) = equilibrium.x_point_m();
    // Between the legs the flux is the plasma's kind, over nothing; past them it is under.
    let (mut near, mut far) = (
        0.0,
        2.0 * (x_z - z) + 0.02 * equilibrium.machine().minor_radius_m,
    );
    for _ in 0..40 {
        let middle = 0.5 * (near + far);
        if equilibrium.flux(x_r + side * middle, z) > 0.0 {
            near = middle;
        } else {
            far = middle;
        }
    }
    near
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
    valves_rad(machine)
        .into_iter()
        .flat_map(|around| [(around, true), (around, false)])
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
    let machine = equilibrium.machine();
    let (vessel, divertor) = (Vessel::of(machine), Divertor::of(machine));
    let step = 0.02 * vessel.across;
    [-1.0, 1.0].map(|side| {
        if side > 0.0 && divertor.led_from_m.is_some() {
            return long_leg_m(equilibrium);
        }
        let mut leg = vec![(x_r, x_z)];
        let mut z = x_z;
        while leg.len() < 200 {
            z -= step;
            let r = x_r + side * separatrix_beside_m(equilibrium, side, z);
            leg.push((r, z));
            let (r, z) = vessel.model((r, z));
            if divertor.is_at_plate(r, z) {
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
    let around = tube_rad(&discharge.machine);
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
/// same, and differs between `kind`s. `open` as for `tail`.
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
