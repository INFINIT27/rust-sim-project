//! What holds `experiment_14`'s reactors together, and whether it would: each part that bears a load, as large as it is drawn, against what its steel may take.
//!
//! The parts are those of `tools/blender/reactor.py`: the toroidal coils and the braces between them; the *carrier* under each cassette of a long-legged divertor, a bent plate that stands on a
//! rail on the vessel's wall at either end; the *struts* on it that hold the divertor's parts; and the vessel's inner wall. Nothing in a divertor floats: a test follows each part of it through what it
//! touches to the vessel.
//!
//! [`checks`] loads them with the worst they are made for. The coils pull at themselves as long as there is a field, and are pushed sideways by that of the plasma and of the coils round the axis ([`sway`]). The others are hardly loaded until a plasma is lost and drifts into the
//! wall; then for some hundredths of a second a share of its current goes through them. How a bar bears that is [`structure`](crate::physics_utils::plasma::structure).
//!
//! # What is left out
//!
//! All that `structure` leaves out. Each part of the divertor is taken to carry all the halo current of its cassette, and so is the carrier: more than there is. A short divertor's mounts, on the wall itself, are
//! drawn but not reckoned: ITER's real cassettes are other than ours. So are the blanket's stubs, the vessel's own feet, and what the rings and the solenoid hang from. The braces are plates and keys alone: ITER's bear up to twice as much as ours do by this sum, and so the coils here bear the more.

use crate::physics_utils::plasma::cage::{Bears, Cage};
use crate::physics_utils::plasma::coils::inner_leg_strained_pa;
use crate::physics_utils::plasma::constants::{
    CARRIER_MAY_PA, COIL_CASE_MAY_PA, COIL_LEG_MAY_PA, HALO_SHAKES, ITER, ITER_COIL_LEG_PA,
    LONG_LEG, STEEL_POISSON, STEEL_YOUNGS_PA, VACUUM_PERMEABILITY, VESSEL_WALL_MAY_PA,
};
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::rings::{Rings, Winding};
use crate::physics_utils::plasma::sideways::{together_pa, wrung, Brace, Sideways};
use crate::physics_utils::plasma::structure::{
    borne, borne_all_along, coil_load_n, halo_a, halo_pressure_pa, hoop_pa, unbent, unbent_outer_m,
    Borne, Ends, Pulled, Section,
};
use crate::projects::fluids::constants::*;
use crate::projects::fluids::hybrid;
use crate::projects::fluids::reactor_flow::{Divertor, Vessel};
use crate::projects::fluids::stellarator::used;
use std::f64::consts::{PI, TAU};
use std::sync::LazyLock;

/// Something that bears a load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Member {
    /// The toroidal coils, bent and pulled by their own field.
    Coils,
    /// What carries a cassette of the divertor.
    Carrier,
    /// What stands between that and the divertor's parts.
    Struts,
    /// What braces the coils against one another.
    Braces,
    /// The shell between bent coils.
    Shell,
    /// The coils' inner legs.
    InnerLegs,
    /// The vessel's wall on the inner side.
    InnerWall,
}

impl Member {
    /// What the panel calls it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Coils => "coils",
            Self::Carrier => "divertor's carriers",
            Self::Struts => "their struts",
            Self::Braces => "braces between them",
            Self::Shell => "shell between them",
            Self::InnerLegs => "coils' inner legs",
            Self::InnerWall => "vessel's inner wall",
        }
    }
}

/// How hard one of them is strained at its worst.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Check {
    /// Which.
    pub member: Member,
    /// The most strain in it, in pascals.
    pub most_pa: f64,
    /// The most there may be.
    pub may_pa: f64,
}

impl Check {
    /// What it bears over what it may: `1` or less, and it holds.
    pub fn used(&self) -> f64 {
        self.most_pa / self.may_pa
    }
}

/// One of the parts a long-legged divertor is made of, and what holds it.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    /// From one of its ends to the other, `(R, Z)` in ITER's metres: the current goes through it that way.
    pub from_to: [(f64, f64); 2],
    /// What it stands on.
    pub struts: &'static [Strut],
}

/// A strut under such a part, or a pair of them, one to each side of the cassette: as modelled, its two edges run straight from its foot to its top.
#[derive(Clone, Copy, Debug)]
pub struct Strut {
    /// The two edges of its foot, on the carrier, `(R, Z)` in ITER's metres.
    pub foot: [(f64, f64); 2],
    /// Those of its top, in the part, in the same order.
    pub top: [(f64, f64); 2],
    /// How much of the cassette's share of the ring it and its twin take up.
    pub share: f64,
}

impl Strut {
    /// `share` of the way from its foot up, in `machine`: its middle there, the way up it, and its section.
    fn cut(&self, share: f64, machine: &Tokamak) -> ((f64, f64), (f64, f64), Section) {
        let vessel = Vessel::of(machine);
        let edge = |k: usize| {
            let (foot, top) = (self.foot[k], self.top[k]);
            vessel.place((
                foot.0 + share * (top.0 - foot.0),
                foot.1 + share * (top.1 - foot.1),
            ))
        };
        let (a, b) = (edge(0), edge(1));
        let at = (0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1));
        let deep_m = (b.0 - a.0).hypot(b.1 - a.1);
        let up = (-(b.1 - a.1) / deep_m, (b.0 - a.0) / deep_m);
        let section = Section {
            wide_m: self.share * pitch_m(machine, at.0),
            deep_m,
        };
        (at, up, section)
    }
}

/// At how many places up a strut its strain is looked at, but for its foot.
const STRUT_PLACES: usize = 20; // ALGORITHM CONSTANT: the most is within a hundredth of that at ten times as many

/// `(R, Z)` in ITER's metres and in `machine`'s: the toroidal coils' middle, from the top of the inner leg round the outside to its bottom; with the case's section for each stretch.
pub fn coil(machine: &Tokamak) -> (Vec<(f64, f64)>, Vec<Section>) {
    if machine.is_hybrid() {
        return hybrid::coil();
    }
    let vessel = Vessel::of(machine);
    let modelled = if machine.leg == LONG_LEG {
        LONG_COIL.clone()
    } else {
        short_coil()
    };
    let way: Vec<(f64, f64)> = modelled.iter().map(|&(p, _)| vessel.place(p)).collect();
    let sections = modelled
        .windows(2)
        .zip(way.windows(2))
        .map(|(model, real)| {
            let out = (real[0].0 + real[1].0) / (model[0].0 .0 + model[1].0 .0);
            // It is as deep as the vessel makes what is across it there.
            let (((r0, z0), deep), ((r1, z1), _)) = (model[0], model[1]);
            let long = (r1 - r0).hypot(z1 - z0);
            let side = (
                0.5 * deep * (z1 - z0) / long,
                -0.5 * deep * (r1 - r0) / long,
            );
            let middle = (0.5 * (r0 + r1), 0.5 * (z0 + z1));
            let [a, b] =
                [1.0, -1.0].map(|s| vessel.place((middle.0 + s * side.0, middle.1 + s * side.1)));
            Section {
                wide_m: coil_wide_m(machine, middle.0) * out,
                deep_m: straight_through_m(a, b, (real[1].0 - real[0].0, real[1].1 - real[0].1)),
            }
        })
        .collect();
    (way, sections)
}

/// How wide the case of one of `machine`'s flat coils is round the ring, in metres in ITER, where its middle is `model_r` out in the model.
pub fn coil_wide_m(machine: &Tokamak, model_r: f64) -> f64 {
    if Divertor::of(machine) != &REACTOR_SLIM_DIVERTOR {
        return REACTOR_COIL_WIDE_M;
    }
    let (leg, else_) = REACTOR_SLIM_COIL_WIDE_M;
    leg + (else_ - leg) * from_leg(model_r)
}

/// How far a long-legged machine's coil has come, `model_r` out in the model, from what it is at its inner leg to what it is elsewhere: `0` to `1`, smoothly.
fn from_leg(model_r: f64) -> f64 {
    let t = ((model_r - REACTOR_COIL_LEG_M) / REACTOR_COIL_DEEPENS_M).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How thick what goes `along` is between `a` on one of its faces and `b` on the other: straight through, and not from the one to the other, which may be aslant and so further.
fn straight_through_m(a: (f64, f64), b: (f64, f64), along: (f64, f64)) -> f64 {
    ((a.0 - b.0) * along.1 - (a.1 - b.1) * along.0).abs() / along.0.hypot(along.1)
}

/// A coil's middle in ITER's metres, and how deep its case is there.
type CoilWay = Vec<((f64, f64), f64)>;

/// ITER's, as `reactor.py`'s `d_shape` draws it: from the top of the inner leg to its bottom.
fn short_coil() -> CoilWay {
    let count = REACTOR_COIL_POINTS;
    let shape = |(inner, outer, half_m, lean): (f64, f64, f64, f64), turn: f64| {
        let r =
            0.5 * (inner + outer) + 0.5 * (outer - inner) * (turn + lean.asin() * turn.sin()).cos();
        (r, half_m * turn.sin())
    };
    let step = TAU / count as f64;
    let faces = |turn: f64| REACTOR_COIL_SHORT.map(|s| shape(s, turn));
    let middle = |turn: f64| {
        let [a, b] = faces(turn);
        (0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1))
    };
    let point = |k: usize| {
        let turn = PI - step * k as f64;
        let [a, b] = faces(turn);
        let (p, q) = (middle(turn - 0.5 * step), middle(turn + 0.5 * step));
        let along = (q.0 - p.0, q.1 - p.1);
        (middle(turn), straight_through_m(a, b, along))
    };
    (0..=count)
        .map(point)
        // The straight of the inner leg leans on its neighbours, and is not bent.
        .skip_while(|((_, z), _)| *z < REACTOR_COIL_STRAIGHT_M)
        .take_while(|((r, z), _)| {
            *z > 0.0 || *r > ITER.major_radius_m || *z < -REACTOR_COIL_STRAIGHT_M
        })
        .collect()
}

/// The long-legged machines', in ITER's metres: [`unbent`] in one between them.
static LONG_COIL: LazyLock<CoilWay> = LazyLock::new(|| {
    let vessel = Vessel::of(&REACTOR_COIL_FOR);
    let leg_m = vessel.place((REACTOR_COIL_LEG_M, 0.0)).0;
    let outer_m = unbent_outer_m(leg_m, REACTOR_COIL_HALF_M * vessel.across);
    let half = unbent(leg_m, outer_m, REACTOR_COIL_POINTS / 2);
    let modelled = |r: f64, z: f64| {
        let (r, z) = vessel.model((r, z));
        let (leg, else_) = REACTOR_COIL_DEEP_M;
        let deep = leg + (else_ - leg) * from_leg(r);
        ((r, z - REACTOR_COIL_LOW_M), deep)
    };
    half.iter()
        .rev()
        .map(|&(r, z)| modelled(r, z))
        .chain(half.iter().skip(1).map(|&(r, z)| modelled(r, -z)))
        .collect()
});

/// The middle of what carries a cassette in `machine`, from its inner rail to its outer, and its section for each stretch.
pub fn carrier(machine: &Tokamak) -> (Vec<(f64, f64)>, Vec<Section>) {
    let vessel = Vessel::of(machine);
    let way: Vec<(f64, f64)> = REACTOR_CARRIER_M.iter().map(|&p| vessel.place(p)).collect();
    let sections = way
        .windows(2)
        .enumerate()
        .map(|(k, pair)| {
            let narrow = usize::from(k >= REACTOR_CARRIER_NARROWS);
            let (deep_m, share) = REACTOR_CARRIER_SECTIONS[narrow];
            Section {
                wide_m: share
                    * REACTOR_CARRIER_SOLID
                    * pitch_m(machine, 0.5 * (pair[0].0 + pair[1].0)),
                deep_m: deep_m * vessel.across,
            }
        })
        .collect();
    (way, sections)
}

/// A cassette's share of the ring, `radius_m` from the axis.
fn pitch_m(machine: &Tokamak, radius_m: f64) -> f64 {
    TAU * radius_m / Divertor::of(machine).cassettes as f64
}

/// `machine`'s whole coil, inner leg and all, for being pushed sideways: its joints, from the top of the leg round the outside and up the leg again, a section for each stretch, and what braces it, the leg last.
pub fn braced(machine: &Tokamak) -> (Vec<(f64, f64)>, Vec<Section>, Vec<Brace>) {
    let vessel = Vessel::of(machine);
    let long = machine.leg == LONG_LEG;
    let (way, mut sections) = coil(machine);
    let mut joints = way;
    let bottom = joints.len() - 1;
    let (from, to, leg) = (joints[bottom], joints[0], sections[0]);
    for k in 1..REACTOR_COIL_LEG_PIECES {
        let t = k as f64 / REACTOR_COIL_LEG_PIECES as f64;
        joints.push((from.0 + t * (to.0 - from.0), from.1 + t * (to.1 - from.1)));
    }
    sections.resize(joints.len(), leg);
    let nearest = |at: (f64, f64)| {
        let (r, z) = vessel.place(at);
        (0..=bottom)
            .min_by(|&a, &b| {
                let far = |k: usize| (joints[k].0 - r).hypot(joints[k].1 - z);
                far(a).total_cmp(&far(b))
            })
            .unwrap_or(0)
    };
    let table = if long {
        REACTOR_BRACES_LONG_M
    } else {
        REACTOR_BRACES_SHORT_M
    };
    let mut braces: Vec<Brace> = table
        .iter()
        .map(|&([from, to], thick, leans)| {
            let ends = (nearest(from), nearest(to));
            let middle = (ends.0 + ends.1) / 2;
            let gap = TAU * joints[middle].0 / machine.coils as f64 - sections[middle].wide_m;
            // Straight through where it is, as a coil's case: on the inner side the machine is not stretched evenly.
            let along = (
                joints[middle + 1].0 - joints[middle - 1].0,
                joints[middle + 1].1 - joints[middle - 1].1,
            );
            let model = |k: usize| vessel.model(joints[k]);
            let (at, from, to) = (model(middle), model(middle - 1), model(middle + 1));
            let way = (to.0 - from.0, to.1 - from.1);
            let long = way.0.hypot(way.1);
            let side = (0.5 * thick * way.1 / long, -0.5 * thick * way.0 / long);
            let [a, b] = [1.0, -1.0].map(|s| vessel.place((at.0 + s * side.0, at.1 + s * side.1)));
            Brace {
                joints: ends,
                thick_m: straight_through_m(a, b, along),
                clear_m: if leans { 0.0 } else { gap },
            }
        })
        .collect();
    braces.push(Brace {
        joints: (bottom, 0),
        thick_m: leg.deep_m,
        clear_m: 0.0,
    });
    (joints, sections, braces)
}

/// `machine`'s coils that go round the axis, where they are drawn: its six rings from the top down, then its solenoid's modules from the bottom up.
pub fn windings(machine: &Tokamak) -> Vec<Winding> {
    if machine.is_hybrid() {
        return hybrid::windings(machine);
    }
    let vessel = Vessel::of(machine);
    let (count, first, pitch, gap, short) = REACTOR_MODULES_M;
    let (rings, [inner, outer]) = if machine.leg == LONG_LEG {
        (REACTOR_RINGS_LONG_M, REACTOR_MODULES_LONG_M)
    } else {
        (REACTOR_RINGS_SHORT_M, short)
    };
    let modules = (0..count).map(|k| {
        let up = first + (k as f64 + 0.5) * pitch;
        [0.5 * (inner + outer), up, outer - inner, pitch - gap]
    });
    rings
        .into_iter()
        .chain(modules)
        .map(|[r, z, wide, high]| {
            let [a, b] = [-0.5, 0.5].map(|s| vessel.place((r + s * wide, z)).0);
            Winding {
                // Between its two sides, and not where its middle in the model goes: the inner side of the machine is not stretched as the rest is.
                at_m: (0.5 * (a + b), vessel.place((r, z)).1),
                wide_m: b - a,
                high_m: high * vessel.across,
            }
        })
        .collect()
}

/// The most field in the solenoid's winding, in teslas, and the most any module of it is pulled round the axis, in pascals: spread over all of its winding, of which steel is only some.
/// `rings` is what it and the other coils carry ([`windings`]). What it may bear was not found, nor what holds its modules against each other.
pub fn solenoid_bears(rings: &Rings) -> (f64, f64) {
    let first = rings.coils.len().saturating_sub(REACTOR_MODULES_M.0);
    let (mut most_t, mut most_pa) = (0.0_f64, 0.0_f64);
    for (k, (module, _)) in rings.coils.iter().enumerate().skip(first) {
        let area = module.wide_m * module.high_m;
        most_pa = most_pa.max((rings.pushes_n_m(k).0 * module.at_m.0 / area).abs());
        for i in [-0.5, 0.0, 0.5] {
            for j in [-0.5, 0.0, 0.5] {
                let at = (
                    module.at_m.0 + i * module.wide_m,
                    module.at_m.1 + j * module.high_m,
                );
                let (_, out, up) = rings.field(at);
                most_t = most_t.max(out.hypot(up));
            }
        }
    }
    (most_t, most_pa)
}

/// What pushes on each metre of a cassette when the plasma is lost, times its distance from the axis, in newtons.
pub fn cassette_load_n(machine: &Tokamak) -> f64 {
    HALO_SHAKES * halo_a(machine) / Divertor::of(machine).cassettes as f64
        * machine.field_t
        * machine.major_radius_m
}

/// How the carrier bears that, its ends held as `ends` has it.
pub fn carrier_borne(machine: &Tokamak, ends: Ends) -> Borne {
    let (way, sections) = carrier(machine);
    borne(&way, &sections, cassette_load_n(machine), ends)
}

/// The most strain in what holds `part`, anywhere from its foot to its top: it is turned most at its foot, but is thinnest further up.
pub fn struts_pa(machine: &Tokamak, part: &Held) -> f64 {
    let vessel = Vessel::of(machine);
    let [from, to] = part.from_to.map(|p| vessel.place(p));
    let middle = (0.5 * (from.0 + to.0), 0.5 * (from.1 + to.1));
    let each = cassette_load_n(machine) / middle.0;
    let force = (-(to.1 - from.1) * each, (to.0 - from.0) * each);
    let turning = |at: (f64, f64)| (middle.0 - at.0) * force.1 - (middle.1 - at.1) * force.0;
    let all_up = |strut: &Strut, strained: &dyn Fn((f64, f64), (f64, f64), Section) -> f64| {
        (0..=STRUT_PLACES)
            .map(|k| {
                let (at, up, section) = strut.cut(k as f64 / STRUT_PLACES as f64, machine);
                strained(at, up, section)
            })
            .fold(0.0, f64::max)
    };
    match part.struts {
        [strut] => all_up(strut, &|at, up, section| {
            section.strained_pa(force.0 * up.0 + force.1 * up.1, turning(at))
        }),
        // Two, one behind the other: one is pulled and one pushed, and at worst either bears all the rest.
        [one, two] => {
            let (a, b) = (one.cut(0.0, machine).0, two.cut(0.0, machine).0);
            let between = (0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1));
            let apart = (a.0 - b.0).hypot(a.1 - b.1);
            let pull = turning(between).abs() / apart + force.0.hypot(force.1);
            let pulled = |strut| all_up(strut, &|_, _, section| section.strained_pa(pull, 0.0));
            pulled(one).max(pulled(two))
        }
        _ => unreachable!("a part stands on one strut or two"),
    }
}

/// The strain in the coils' inner legs, which lean on one another like the stones of a vault and are pulled at from above and below: as deep as they are drawn, their windings as ours are designed. ITER's are as published, and go as the field's square.
pub fn inner_leg_pa(machine: &Tokamak) -> f64 {
    if machine.major_radius_m == ITER.major_radius_m {
        return ITER_COIL_LEG_PA * (machine.field_t / ITER.field_t).powi(2);
    }
    let (way, sections) = coil(machine);
    let deep_m = sections[0].deep_m;
    let face_m = way[0].0 + 0.5 * deep_m;
    let outer_m = way.iter().map(|p| p.0).fold(0.0, f64::max);
    inner_leg_strained_pa(
        machine,
        REACTOR_OWN_COILS.design.winding_a_m2,
        (face_m, deep_m, outer_m),
    )
}

/// The strain round the vessel's inner wall when the halo current runs down it: both its shells together.
pub fn inner_wall_pa(machine: &Tokamak) -> f64 {
    let vessel = Vessel::of(machine);
    let (from, thick, apart) = REACTOR_INNER_WALL_M;
    let out = |r: f64| vessel.place((r, 0.0)).0;
    let steel_m = 2.0 * (out(from + thick) - out(from));
    let middle_m = out(from + 0.5 * apart);
    hoop_pa(
        HALO_SHAKES * halo_pressure_pa(machine, middle_m),
        middle_m,
        steel_m,
    )
}

/// What the plasma and all the coils round the axis do to one another and to the toroidal coils, at one moment.
#[derive(Clone, Debug)]
pub struct Sway {
    /// The machine, with the field and the current it has.
    pub machine: Tokamak,
    /// What each coil round the axis carries: [`windings`].
    pub rings: Rings,
    /// The joints of a toroidal coil, a section for each stretch from there on, and its braces: [`braced`].
    pub joints: Vec<(f64, f64)>,
    /// See [`joints`](Self::joints).
    pub sections: Vec<Section>,
    /// See [`joints`](Self::joints).
    pub braces: Vec<Brace>,
    /// What pushes each metre of each stretch along the ring, in newtons.
    pub pushes_n_m: Vec<f64>,
    /// How the coil and the braces bear it.
    pub borne: Sideways,
    /// What each stretch but for the inner leg's bears of its own pull.
    pub pulled: Vec<Pulled>,
    /// The most each of those is bent out of its plane, in newton metres.
    pub bent_over_n_m: Vec<f64>,
    /// The most strain in each stretch but for the inner leg's, in pascals: of its own pull and of this together.
    pub strained_pa: Vec<f64>,
    /// The most in each brace but for the inner leg, in pascals.
    pub braces_pa: Vec<f64>,
    /// How the hybrid's bent coils and the shell between them bear it, in place of all of the above but `machine` and `rings`, which are empty: a coil that is not flat is no beam in a plane.
    pub cage: Option<Cage>,
}

/// The current in a toroidal coil, in amperes: its share of what makes the field.
pub fn coil_a(machine: &Tokamak) -> f64 {
    TAU * machine.field_t * machine.major_radius_m / (VACUUM_PERMEABILITY * machine.coils as f64)
}

/// That, for `equilibrium`'s plasma, when the coils round the axis have `linked_wb` webers through it.
///
/// # Returns
///
/// `None` if the plasma has no edge to follow.
pub fn sway(equilibrium: &Equilibrium, linked_wb: f64) -> Option<Sway> {
    let machine = *equilibrium.machine();
    let rings = Rings::holding(equilibrium, &windings(&machine), linked_wb, &[])?;
    if machine.is_hybrid() {
        return Some(Sway {
            cage: Some(hybrid::cage_of(&machine, Some(&rings))?),
            machine,
            rings,
            joints: Vec::new(),
            sections: Vec::new(),
            braces: Vec::new(),
            pushes_n_m: Vec::new(),
            borne: Sideways {
                stretches: Vec::new(),
                braces_n: Vec::new(),
            },
            pulled: Vec::new(),
            bent_over_n_m: Vec::new(),
            strained_pa: Vec::new(),
            braces_pa: Vec::new(),
        });
    }
    let (joints, sections, braces) = braced(&machine);
    let count = joints.len();
    let amps = coil_a(&machine);
    let flux: Vec<f64> = joints.iter().map(|&at| rings.field(at).0).collect();
    // `−I dΨ / R` on each stretch.
    let pushes_n: Vec<f64> = (0..count)
        .map(|i| {
            let next = (i + 1) % count;
            -amps * (flux[next] - flux[i]) / (0.5 * (joints[i].0 + joints[next].0))
        })
        .collect();
    let steel = (STEEL_YOUNGS_PA, STEEL_POISSON);
    let borne = wrung(&joints, &sections, &pushes_n, &braces, machine.coils, steel)?;
    let long = |i: usize| {
        let (a, b) = (joints[i], joints[(i + 1) % count]);
        (b.0 - a.0).hypot(b.1 - a.1)
    };

    let (way, all) = coil(&machine);
    let load_n = coil_load_n(&machine, machine.coils);
    let (_, pulled) = borne_all_along(&way, &all, load_n, Ends::Clamped);
    let bending = |i: usize| borne.stretches[i % count].bending_n_m;
    // What bends it is known at its middle, and is most at a brace's edge: it is carried on to its ends.
    let bent_over_n_m: Vec<f64> = (0..pulled.len())
        .map(|i| {
            let middle = bending(i);
            [bending(i + count - 1), bending(i + 1)]
                .map(|beside| (1.5 * middle - 0.5 * beside).abs())
                .into_iter()
                .fold(middle.abs(), f64::max)
        })
        .collect();
    let strained_pa = (0..pulled.len())
        .map(|i| {
            let section = &sections[i];
            together_pa(
                pulled[i].most_pa + section.bent_over_pa(bent_over_n_m[i]),
                section.sheared_pa(borne.stretches[i].twist_n_m),
            )
        })
        .collect();
    let leg = braces.len() - 1;
    let braces_pa = braces[..leg]
        .iter()
        .zip(&borne.braces_n)
        .map(|(brace, shear_n)| {
            let high: f64 = (brace.joints.0..brace.joints.1).map(long).sum();
            brace_pa(brace, high, *shear_n)
        })
        .collect();
    let pushes_n_m = (0..count).map(|i| pushes_n[i] / long(i)).collect();
    Some(Sway {
        machine,
        rings,
        joints,
        sections,
        braces,
        pushes_n_m,
        borne,
        pulled,
        bent_over_n_m,
        strained_pa,
        braces_pa,
        cage: None,
    })
}

/// The most strain in `brace`, `high` along the coils, sheared by `shear_n`: bent at the cases, as it is held fast by both, or sheared half-way between its edges, whichever is more by Tresca's measure.
fn brace_pa(brace: &Brace, high: f64, shear_n: f64) -> f64 {
    let area = brace.thick_m * high;
    let bent = 6.0 * (0.5 * shear_n.abs() * brace.clear_m) / (area * high);
    bent.max(together_pa(0.0, 1.5 * shear_n.abs() / area))
}

/// How hard the hybrid's coils and the shell between them are strained, each at its worst.
fn caged(cage: &Cage) -> [Check; 2] {
    let worst = |all: &mut dyn Iterator<Item = &Bears>, member: Member| {
        let hardest = all.max_by(|a, b| used(a).total_cmp(&used(b)));
        Check {
            member,
            // By whichever of its two limits it is nearer to.
            most_pa: hardest.map_or(0.0, used) * COIL_CASE_MAY_PA,
            may_pa: COIL_CASE_MAY_PA,
        }
    };
    [
        worst(&mut cage.cases.iter().flatten(), Member::Coils),
        worst(&mut cage.shells.iter().flatten().flatten(), Member::Shell),
    ]
}

/// Every part of `machine` that is reckoned, at its worst; `sway` for what pushes its coils sideways too, and their braces.
pub fn checks(machine: &Tokamak, sway: Option<&Sway>) -> Vec<Check> {
    if machine.is_hybrid() {
        // Nothing is known of its coils until the cage has been worked out.
        let coils = sway.and_then(|sway| sway.cage.as_ref()).map(caged);
        let flat = checks(
            &Tokamak {
                coils_twist: 0.0,
                ..*machine
            },
            None,
        );
        let rest = flat
            .into_iter()
            .filter(|check| !matches!(check.member, Member::Coils | Member::InnerLegs));
        return coils.into_iter().flatten().chain(rest).collect();
    }
    let (way, sections) = coil(machine);
    let load_n = coil_load_n(machine, machine.coils);
    let most = |all: &[f64]| all.iter().copied().fold(0.0, f64::max);
    let mut all = vec![
        Check {
            member: Member::Coils,
            most_pa: sway.map_or_else(
                || borne(&way, &sections, load_n, Ends::Clamped).most_pa,
                |sway| most(&sway.strained_pa),
            ),
            may_pa: COIL_CASE_MAY_PA,
        },
        Check {
            member: Member::InnerLegs,
            most_pa: inner_leg_pa(machine),
            may_pa: COIL_LEG_MAY_PA,
        },
        Check {
            member: Member::InnerWall,
            most_pa: inner_wall_pa(machine),
            may_pa: VESSEL_WALL_MAY_PA,
        },
    ];
    if let Some(sway) = sway {
        all.insert(
            1,
            Check {
                member: Member::Braces,
                most_pa: most(&sway.braces_pa),
                may_pa: COIL_CASE_MAY_PA,
            },
        );
    }
    if machine.leg == LONG_LEG {
        all.push(Check {
            member: Member::Carrier,
            most_pa: carrier_borne(machine, Ends::Pinned).most_pa,
            may_pa: CARRIER_MAY_PA,
        });
        all.push(Check {
            member: Member::Struts,
            most_pa: REACTOR_HELD
                .iter()
                .map(|part| struts_pa(machine, part))
                .fold(0.0, f64::max),
            may_pa: CARRIER_MAY_PA,
        });
    }
    all
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/reactor_frame_tests.rs"]
mod tests;
