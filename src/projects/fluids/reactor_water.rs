//! What cools the reactor, water and in our own the salt of their blanket: which way it goes, how much of it, and how warm it is on the way.
//!
//! # As published
//!
//! ITER's water goes round in three circuits, apart from each other ("ITER Plant Description Document", G A0 FDR 1 01-07-13 R1.0 (2001), read 2026-12-28):
//!
//! - **the vessel's** comes in at the lower ports to a manifold at the bottom, flows up between the vessel's two shells on the inner and the outer side, and leaves by the upper ports: ch. 2.2, §2.2.4 and table 2.2-3;
//! - **the blanket's** comes and goes by the upper ports, through manifolds on the vessel's wall that run down from there past the modules; in a module it cools the wall that faces the plasma first and the
//!   block behind it after: ch. 2.3, §§2.3.2.3 and 2.3.6, table 2.3.2-3;
//! - **the divertor's** comes and goes by the lower ports, and through the cassette's parts one after the other: the outer plate, the inner plate, and what is between them: ch. 2.4, §2.4.8, fig. 2.4-8 and table 2.4-2.
//!
//! Outside the machine each has manifolds like a `C` above or below it: ch. 3.3, §3.3.3.1. [`REACTOR_WATER_KG_S`] has how much goes through each.
//!
//! Our own machines' plates and vessel are taken to be cooled as ITER's, by as much. Their blanket is **molten salt**, as ARC's (B. N. Sorbom et al. (2015), arXiv:1409.3540), and takes all the
//! plasma's heat: [`salt_kg_s`]. SPARC's cooling was not found, and is not drawn.
//!
//! # As drawn
//!
//! In the machine it is always **inside something**: the vessel's between its shells, the blanket's in its modules or against the wall behind them, the divertor's in its plates and what they stand on.
//! None is ever in the plasma's chamber, which is a vacuum: it would boil there at once, and end the plasma. The tests hold it to that on the models themselves.
//!
//! Where the pipes run is **chosen**, between the coils and clear of what braces them, one of each kind in each gap: ITER has more, thinner ones, and three loops for its blanket. Those in the opening
//! are left out. What is beside the opening is brought to the face of what it is in, where it can be seen, with the [`channels`] it goes in. The mains end in the open: ITER's to its cooling towers, and our salt's
//! two at the flanges a power plant would be joined to.
//!
//! What is drawn is **as much as flows**: `G L / k` streaks on a way of length `L` metres that `G` kilograms a second take, `k` being [`REACTOR_WATER_STREAK_KG_M_S`].

use std::f64::consts::{FRAC_PI_4, PI, TAU};

use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::water::boils_c;
use crate::projects::fluids::constants::*;
use crate::projects::fluids::hybrid::gap_at;
use crate::projects::fluids::reactor::ReactorMachine;
use crate::projects::fluids::reactor_flow::{placed, Divertor, Path, Vessel, SEGMENT_FLOATS};
use crate::projects::fluids::reactor_parts::{Loads, Part};

/// What a circuit cools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Circuit {
    /// The vessel, between its shells.
    Vessel,
    /// The divertor.
    Divertor,
    /// The blanket.
    Blanket,
}

impl Circuit {
    /// Those of `machine` whose way is known.
    pub fn of(machine: ReactorMachine) -> &'static [Self] {
        match machine {
            ReactorMachine::Iter => &[Self::Vessel, Self::Divertor, Self::Blanket],
            // The stellarator's salt has ways of its own (`stellarator_parts`); how its plates are cooled has not been designed.
            ReactorMachine::Sparc | ReactorMachine::Stellarator => &[],
            ReactorMachine::Own
            | ReactorMachine::Large
            | ReactorMachine::Largest
            | ReactorMachine::Slim
            | ReactorMachine::Hybrid => &[Self::Vessel, Self::Divertor, Self::Blanket],
        }
    }

    /// Whether it is salt that goes through `machine`'s, not water.
    pub fn is_salt(self, machine: ReactorMachine) -> bool {
        self == Self::Blanket && machine.is_ours()
    }

    /// How much goes through `machine`'s, in kilograms a second: of salt, the most there is room to draw.
    pub fn kg_s(self, machine: ReactorMachine) -> f64 {
        if self.is_salt(machine) {
            REACTOR_SALT_MOST_KG_S
        } else {
            REACTOR_WATER_KG_S[self as usize]
        }
    }

    /// At what temperature its water would boil, in `°C`, under the pressure it is kept at.
    pub fn boils_c(self) -> Option<f64> {
        boils_c(self.pressure_pa())
    }

    /// That pressure, in pascals.
    pub fn pressure_pa(self) -> f64 {
        match self {
            Self::Vessel => REACTOR_VESSEL_WATER.1,
            Self::Divertor => REACTOR_DIVERTOR_WATER.1,
            Self::Blanket => REACTOR_BLANKET_WATER.1,
        }
    }

    /// Where the parts it is in are, round the ring: how far each is from the next, and where the first beside the opening begins, in degrees. `None`: all round.
    fn parts_deg(self, tokamak: &Tokamak) -> Option<(f64, f64)> {
        match self {
            Self::Vessel => None,
            Self::Divertor => Some(Divertor::of(tokamak).cassettes_deg()),
            Self::Blanket => Some(REACTOR_MODULES_DEG),
        }
    }

    /// Where round the ring its water is that comes by the gap at `gap_rad`: in the middle of the part nearest to it, or beside the opening just off the face of the first.
    fn turn(self, gap_rad: f64, tokamak: &Tokamak) -> f64 {
        let from_front = gap_rad.min(TAU - gap_rad);
        let beside =
            from_front < (REACTOR_HALF_CUT_DEG + 360.0 / tokamak.coils as f64).to_radians();
        let turn = match (self.parts_deg(tokamak), beside) {
            (None, false) => from_front,
            (Some((each, _)), false) => {
                let each = each.to_radians();
                ((from_front / each).floor() + 0.5) * each
            }
            (parts, true) => {
                let face = parts.map_or(REACTOR_HALF_CUT_DEG, |(_, first)| first);
                face.to_radians() - REACTOR_WATER_SHOWN_RAD
            }
        };
        if gap_rad < PI {
            turn
        } else {
            TAU - turn
        }
    }

    /// How warm `machine`'s is as it goes in and as it comes out, in `°C`, with what `loads` puts in it.
    pub fn from_to_c(self, machine: ReactorMachine, loads: &Loads) -> (f64, f64) {
        if self.is_salt(machine) {
            return REACTOR_SALT_C;
        }
        let (inlet_c, part) = match self {
            Self::Vessel => {
                let inlet_c = REACTOR_VESSEL_WATER.0;
                return (inlet_c, inlet_c + REACTOR_VESSEL_RISE_C);
            }
            Self::Divertor => (REACTOR_DIVERTOR_WATER.0, Part::Divertor),
            Self::Blanket => (REACTOR_BLANKET_WATER.0, Part::Blanket),
        };
        // What is known of a part is how warm its water is half way.
        let half_way_c = loads.state(part).temperature_c.unwrap_or(inlet_c);
        (inlet_c, 2.0 * half_way_c - inlet_c)
    }
}

/// A way some of a circuit's water takes, from outside the machine and back.
#[derive(Clone, Debug)]
pub struct Course {
    /// Whose water it is.
    pub circuit: Circuit,
    /// Whether that is salt.
    pub salt: bool,
    /// How much goes this way, in kilograms a second.
    pub kg_s: f64,
    /// Its middle, the way it flows, in metres in the world.
    pub path: Path,
    /// At each of its points, how much of the heat it takes up it has.
    pub warmed: Vec<f64>,
}

/// A pipe outside the machine.
#[derive(Clone, Debug)]
pub struct WaterPipe {
    /// Whose water is in it.
    pub circuit: Circuit,
    /// Whether that has been through the machine.
    pub back: bool,
    /// Its middle, in metres in the world.
    pub points: Vec<[f64; 3]>,
    /// In metres.
    pub radius_m: f64,
}

/// What water beside the opening goes in, inside the machine: a band as wide as that, flat against its face.
#[derive(Clone, Debug)]
pub struct Channel {
    /// Whose water is in it.
    pub circuit: Circuit,
    /// Its middle, in metres in the world.
    pub points: Vec<[f64; 3]>,
    /// The way out of the face it is on.
    pub faces: [f64; 3],
    /// In metres.
    pub wide_m: f64,
}

/// A place in the model, and how much of its heat the water has there: `(R, Z)`, share.
type Warmed = ((f64, f64), f64);

/// A place in the model on the way of a pipe: `(R, Z)`, and how far round the ring, in radians.
type Turned = ((f64, f64), f64);

/// The D of `tools/blender/reactor.py`, `d_shape`, at `turn` from the outside up.
fn d_shape([inner, outer, high, lean]: [f64; 4], turn: f64) -> (f64, f64) {
    let around = turn + lean.asin() * turn.sin();
    (
        0.5 * (inner + outer) + 0.5 * (outer - inner) * around.cos(),
        high * turn.sin(),
    )
}

/// The vessel's outside at `turn`, moved in by `deep` metres of the model.
fn vessel_wall(long: bool, turn: f64, deep: f64) -> (f64, f64) {
    let eased = |t: f64| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let at = |turn: f64| {
        let (r, z) = d_shape(REACTOR_VESSEL_D, turn);
        if !long {
            return (r, z);
        }
        let share = eased((-z - 2.2) / 3.45);
        let [down, out] = REACTOR_VESSEL_DEEPER_M;
        (r + out * share * eased((r - 4.0) / 1.5), z - down * share)
    };
    let ((r0, z0), (r1, z1)) = (at(turn - 1e-4), at(turn + 1e-4));
    let long_m = (r1 - r0).hypot(z1 - z0);
    let (r, z) = at(turn);
    (r - deep * (z1 - z0) / long_m, z + deep * (r1 - r0) / long_m)
}

/// Places along the vessel's wall from `from` to `to`, `deep` in, with the heat going evenly from one share to the other.
fn along_wall(long: bool, (from, to): (f64, f64), deep: f64, warm: (f64, f64)) -> Vec<Warmed> {
    let count = ((to - from).abs() / REACTOR_WATER_BEND_RAD).ceil().max(1.0) as usize;
    (0..=count)
        .map(|k| {
            let t = k as f64 / count as f64;
            let place = vessel_wall(long, from + t * (to - from), deep);
            (place, warm.0 + t * (warm.1 - warm.0))
        })
        .collect()
}

/// Where the machine's water goes in it, for each way of it: the share of the circuit's in that gap between two coils, and its places.
fn inside(circuit: Circuit, long: bool) -> Vec<(f64, Vec<Warmed>)> {
    // Where a pipe comes through the wall: at the bottom beside the duct, and at the top.
    let (bottom, top) = (REACTOR_WATER_IN_RAD, FRAC_PI_4);
    match circuit {
        Circuit::Vessel => {
            let gap = REACTOR_VESSEL_SHELL_M + 0.5 * REACTOR_VESSEL_GAP_M;
            let ways = [(bottom, top), (bottom, top - TAU)];
            ways.map(|way| (0.5, along_wall(long, way, gap, (0.0, 1.0))))
                .to_vec()
        }
        Circuit::Divertor => {
            let table: &[Warmed] = if long {
                &REACTOR_LONG_CASSETTE_WATER
            } else {
                &REACTOR_SHORT_CASSETTE_WATER
            };
            vec![(1.0, table.to_vec())]
        }
        Circuit::Blanket => {
            let wall = 2.0 * REACTOR_VESSEL_SHELL_M + REACTOR_VESSEL_GAP_M;
            let (rows, low, high) = REACTOR_BLANKET_ROWS;
            let each = (high - low).to_radians() / rows as f64;
            (0..rows)
                .map(|row| {
                    let middle = low.to_radians() + (row as f64 + 0.5) * each;
                    let [near, far] = [-0.35, 0.35].map(|s| middle + s * each);
                    let [there, back] = REACTOR_MANIFOLDS_M.map(|m| wall + m);
                    // In a module, `deep` of the way from its back to its front.
                    let module = |turn: f64, deep: f64| {
                        let [from, to] = REACTOR_MODULE_D.map(|d| d_shape(d, turn));
                        (
                            from.0 + deep * (to.0 - from.0),
                            from.1 + deep * (to.1 - from.1),
                        )
                    };
                    // Down the manifold, as close behind the modules where the vessel is deeper than ITER's; along the front of the module, back through its block, and up again.
                    let mut way = along_wall(false, (top, near), there, (0.0, 0.0));
                    way.extend((0..=4).map(|k| {
                        let t = f64::from(k) / 4.0;
                        let place = module(near + t * (far - near), REACTOR_MODULE_WATER_DEEP);
                        (place, 0.5 * t)
                    }));
                    way.push((module(far, 0.5), 0.75));
                    way.extend(along_wall(false, (far, top), back, (1.0, 1.0)));
                    (1.0 / rows as f64, way)
                })
                .collect()
        }
    }
}

/// The pipe a circuit's water comes by, or goes back by, in the gap at `gap_rad`: from where it is through the vessel's wall out to its manifold.
fn branch(circuit: Circuit, back: bool, tokamak: &Tokamak, gap_rad: f64) -> Vec<Turned> {
    let above = is_above(circuit, back);
    let long = Divertor::of(tokamak).led_from_m.is_some();
    let by = if above && tokamak.is_hybrid() {
        // Its thicker cases reach higher.
        (0.0, REACTOR_HYBRID_MANIFOLDS_UP_M)
    } else if long && !above {
        let [long, short] = [&REACTOR_LONG_DIVERTOR, &REACTOR_SHORT_DIVERTOR].map(|d| d.duct_m[6]);
        (long.0 - short.0, long.1 - short.1)
    } else {
        (0.0, 0.0)
    };
    let (ring, off_deg, high) = manifold(circuit, back);
    // The narrower the gap, the nearer to its middle.
    let narrower = if tokamak.is_hybrid() {
        1.0
    } else {
        REACTOR_COILS as f64 / tokamak.coils as f64
    };
    let turn = gap_rad + narrower * off_deg.to_radians();
    let ring = (ring.0 + by.0, ring.1 + by.1);
    let places = if above {
        // Out and up at half a right angle, through the coils, and up.
        let wall = vessel_wall(long, FRAC_PI_4, 0.0);
        vec![wall, (ring.0, wall.1 + ring.0 - wall.0), ring]
    } else {
        // Out beside the duct, through the coils, and down.
        let level = REACTOR_SHORT_DIVERTOR.duct_m[6].1 + by.1 + high;
        // As much further out as the duct, or it would first go in again where the vessel is deeper.
        let out = Divertor::of(tokamak).duct_m[4].0 - REACTOR_SHORT_DIVERTOR.duct_m[4].0;
        let start = REACTOR_WATER_LOW_M + out;
        let wall = vessel_wall(long, REACTOR_WATER_IN_RAD + 0.5 * high, 0.0);
        vec![wall, (start, level), (ring.0, level), ring]
    };
    places.into_iter().map(|place| (place, turn)).collect()
}

/// Whether the manifold is above the machine.
fn is_above(circuit: Circuit, back: bool) -> bool {
    match circuit {
        Circuit::Vessel => back,
        Circuit::Divertor => false,
        Circuit::Blanket => true,
    }
}

/// Where a manifold is, `(R, Z)` in the model with the short divertor; how far beside the middle of a gap its pipes are, in degrees; and how much over the duct's middle.
fn manifold(circuit: Circuit, back: bool) -> ((f64, f64), f64, f64) {
    REACTOR_MANIFOLDS[2 * circuit as usize + usize::from(back)]
}

/// Each way `machine`'s pipes come and go between its coils, out of the opening: how far round the ring, in radians, the middle of the gap is that they go through under the plasma, and of the one they go through over it. Between flat coils the two are one.
///
/// Bent ones leave room in some gaps and not in others, and not in the same ones above and below: each wide one below goes with the next above, and the water goes round the ring between them in the wall.
fn gaps(machine: &Tokamak) -> Vec<[f64; 2]> {
    if !machine.is_hybrid() {
        return flat_gaps(machine.coils).map(|gap| [gap; 2]).collect();
    }
    let vessel = Vessel::of(machine);
    let front = REACTOR_HALF_CUT_DEG.to_radians();
    let count = REACTOR_HYBRID_MAINS.count();
    let [under, over] = REACTOR_HYBRID_PIPES_THROUGH_M.map(|through| {
        let through = through.map(|at| vessel.place(at));
        let mut wide: Vec<f64> = (0..count)
            .map(|k| gap_at(TAU * k as f64 / count as f64, through))
            .filter(|&(gap, clear_m)| {
                clear_m > REACTOR_HYBRID_PIPE_M && gap > front && gap < TAU - front
            })
            .map(|(gap, _)| gap)
            .collect();
        wide.sort_by(f64::total_cmp);
        wide
    });
    under.into_iter().zip(over).map(|(a, b)| [a, b]).collect()
}

/// The middles of the gaps between two of so many flat coils that are not in the opening, in radians.
fn flat_gaps(coils: usize) -> impl Iterator<Item = f64> {
    let each = TAU / coils as f64;
    (0..coils).map(move |k| k as f64 * each).filter(|around| {
        let from_front = around.min(TAU - around);
        from_front > REACTOR_HALF_CUT_DEG.to_radians()
    })
}

/// `places` in the world, those far apart round the ring with others between.
fn in_world(vessel: &Vessel, places: &[Turned]) -> Vec<[f64; 3]> {
    let mut all = Vec::new();
    for (k, &((r, z), turn)) in places.iter().enumerate() {
        if let Some(&((r0, z0), turn0)) = k.checked_sub(1).and_then(|k| places.get(k)) {
            let count = ((turn - turn0).abs() / REACTOR_WATER_BEND_RAD).ceil() as usize;
            for i in 1..count {
                let t = i as f64 / count as f64;
                let at = (r0 + t * (r - r0), z0 + t * (z - z0));
                all.push(placed(vessel.place(at), turn0 + t * (turn - turn0)));
            }
        }
        all.push(placed(vessel.place((r, z)), turn));
    }
    all
}

/// The main from the back of a manifold to where its water comes from, or goes: up or down off it, and away.
fn main_of(circuit: Circuit, back: bool, tokamak: &Tokamak) -> Vec<Turned> {
    let pipe = branch(circuit, back, tokamak, PI);
    let ring = pipe[pipe.len() - 1].0;
    let from_m = manifold(circuit, back).0 .0;
    let up = if is_above(circuit, back) { 1.0 } else { -1.0 };
    // The nearer to the machine, the further off its height, so that none meets another.
    let level = ring.1 + up * (REACTOR_MAIN_M.0 - from_m);
    vec![
        (ring, PI),
        ((ring.0, level), PI),
        ((REACTOR_MAIN_M.1, level), PI),
    ]
}

/// The ways of all the water of `machine`, which is `tokamak`.
pub fn courses(machine: ReactorMachine, tokamak: &Tokamak) -> Vec<Course> {
    let vessel = Vessel::of(tokamak);
    let long = Divertor::of(tokamak).led_from_m.is_some();
    let ways = gaps(tokamak);
    // As many as there would be with none in the opening, which has its share.
    let share_of_all = if tokamak.is_hybrid() {
        (1.0 - REACTOR_HALF_CUT_DEG / 180.0) / ways.len() as f64
    } else {
        1.0 / tokamak.coils as f64
    };
    let mut all = Vec::new();
    for &circuit in Circuit::of(machine) {
        let within = inside(circuit, long);
        for gap in &ways {
            let [there, back] = [false, true]
                .map(|b| branch(circuit, b, tokamak, gap[usize::from(is_above(circuit, b))]));
            let turn = circuit.turn(gap[0], tokamak);
            for (share, places) in &within {
                let mut points = Vec::new();
                let mut warmed = Vec::new();
                let mut add = |places: &[Turned], shares: &dyn Fn(usize) -> f64| {
                    points.extend(in_world(&vessel, places));
                    // What `in_world` puts between two places is as warm as the first.
                    warmed.resize(points.len(), shares(places.len() - 1));
                };
                let mut come = main_of(circuit, false, tokamak);
                come.reverse();
                come.extend(there.iter().rev());
                add(&come, &|_| 0.0);
                for &(place, share) in places {
                    add(&[(place, turn)], &|_| share);
                }
                let mut go = back.clone();
                go.extend(main_of(circuit, true, tokamak));
                add(&go, &|_| 1.0);
                all.push(Course {
                    circuit,
                    salt: circuit.is_salt(machine),
                    kg_s: share * circuit.kg_s(machine) * share_of_all,
                    path: Path::new(points),
                    warmed,
                });
            }
        }
    }
    all
}

/// What the water beside the opening of `machine`, which is `tokamak`, goes in there.
pub fn channels(machine: ReactorMachine, tokamak: &Tokamak) -> Vec<Channel> {
    let vessel = Vessel::of(tokamak);
    let long = Divertor::of(tokamak).led_from_m.is_some();
    let first = gaps(tokamak).iter().map(|gap| gap[0]).fold(TAU, f64::min);
    let mut all = Vec::new();
    for &circuit in Circuit::of(machine) {
        let wide_m = vessel.across
            * match circuit {
                Circuit::Vessel => REACTOR_VESSEL_GAP_M,
                _ => REACTOR_CHANNEL_WIDE_M,
            };
        for (_, places) in inside(circuit, long) {
            for gap in [first, TAU - first] {
                let turn = circuit.turn(gap, tokamak);
                let towards = if gap < PI { -1.0 } else { 1.0 };
                let [x, _, z] = placed((1.0, 0.0), turn + towards * 0.5 * PI);
                let places: Vec<Turned> = places.iter().map(|(place, _)| (*place, turn)).collect();
                all.push(Channel {
                    circuit,
                    points: in_world(&vessel, &places),
                    faces: [x, 0.0, z],
                    wide_m,
                });
            }
        }
    }
    all
}

/// The pipes outside `machine`, which is `tokamak`: each circuit's manifolds, the mains to them, and a pipe to and from each gap between two coils.
pub fn water_pipes(machine: ReactorMachine, tokamak: &Tokamak) -> Vec<WaterPipe> {
    let vessel = Vessel::of(tokamak);
    let mut all = Vec::new();
    for &circuit in Circuit::of(machine) {
        let wide = REACTOR_MANIFOLD_WIDE_M[circuit as usize];
        for back in [false, true] {
            let mut add = |places: &[Turned], wide_m: f64| {
                all.push(WaterPipe {
                    circuit,
                    back,
                    points: in_world(&vessel, places),
                    radius_m: 0.5 * wide_m * vessel.across,
                });
            };
            let ends: Vec<Turned> = gaps(tokamak)
                .into_iter()
                .map(|gap| gap[usize::from(is_above(circuit, back))])
                .map(|gap| {
                    let pipe = branch(circuit, back, tokamak, gap);
                    add(&pipe, REACTOR_WATER_BRANCH_M);
                    pipe[pipe.len() - 1]
                })
                .collect();
            add(&[ends[0], ends[ends.len() - 1]], wide);
            let main = main_of(circuit, back, tokamak);
            add(&main, wide);
            if circuit.is_salt(machine) {
                // The flange a power plant would be joined to.
                let ((r, z), turn) = main[main.len() - 1];
                let from = r - REACTOR_FLANGE_M.1;
                add(&[((from, z), turn), ((r, z), turn)], REACTOR_FLANGE_M.0);
            }
        }
    }
    all
}

impl Course {
    /// How many streaks are on it.
    pub fn streaks(&self) -> usize {
        (self.kg_s * self.path.length_m() / REACTOR_WATER_STREAK_KG_M_S).round() as usize
    }

    /// How much of its heat the water has `gone_m` along it.
    pub fn warmed_at(&self, gone_m: f64) -> f64 {
        let (k, t) = self.path.stretch(gone_m);
        self.warmed[k] + t * (self.warmed[(k + 1).min(self.warmed.len() - 1)] - self.warmed[k])
    }
}

/// The salt it takes to carry `heat_w`, in kilograms a second: `P / (c ΔT)`.
pub fn salt_kg_s(heat_w: f64) -> f64 {
    let (cool_c, hot_c) = REACTOR_SALT_C;
    heat_w / (REACTOR_SALT_J_KG_K * (hot_c - cool_c))
}

/// How warm water of `celsius` is drawn: `0` for the coolest, `1` for the warmest.
pub fn warmth(celsius: f64) -> f64 {
    let (cool_c, hot_c) = REACTOR_WATER_SHOWN_C;
    ((celsius - cool_c) / (hot_c - cool_c)).clamp(0.0, 1.0)
}

/// What all of `courses` of `machine` is drawn from at `clock_s`, with what `loads` puts in it: for each piece of each streak its start and brightness, its end and [`warmth`]; for salt, how much of its
/// heat it has. Always as many, but of the salt only those that carry `salt` kilograms a second are bright.
pub fn water_streaks(
    machine: ReactorMachine,
    courses: &[Course],
    loads: &Loads,
    salt: f64,
    clock_s: f64,
) -> Vec<f32> {
    let pieces = REACTOR_WATER_PIECES;
    let count: usize = courses.iter().map(Course::streaks).sum();
    let mut segments = Vec::with_capacity(count * pieces * SEGMENT_FLOATS);
    let long_m = REACTOR_WATER_STREAK_M;
    let mut nth = 0.5;
    for course in courses {
        let (from_c, to_c) = course.circuit.from_to_c(machine, loads);
        let flows = if course.salt {
            (salt / REACTOR_SALT_MOST_KG_S).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let lit = (flows * course.streaks() as f64).round() as usize;
        let length = course.path.length_m();
        for k in 0..course.streaks() {
            if k >= lit {
                segments.resize(segments.len() + pieces * SEGMENT_FLOATS, 0.0);
                continue;
            }
            // Multiples of an irrational number: spread evenly, and unlike each other's.
            let start = (nth * 0.569_840_290_998_053_f64).fract();
            nth += 1.0;
            let gone = (start + clock_s * REACTOR_WATER_M_S / length).fract() * length;
            let at = |k: usize| {
                course
                    .path
                    .at(gone - long_m * (1.0 - k as f64 / pieces as f64))
            };
            let warmed = course.warmed_at(gone);
            let warm = if course.salt {
                warmed
            } else {
                warmth(from_c + warmed * (to_c - from_c))
            };
            let mut from = at(0);
            for k in 1..=pieces {
                let to = at(k);
                let bright = k as f64 / pieces as f64;
                let piece = [from[0], from[1], from[2], bright, to[0], to[1], to[2], warm];
                segments.extend(piece.map(|v| v as f32));
                from = to;
            }
        }
    }
    segments
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/reactor_water_tests.rs"]
mod tests;
