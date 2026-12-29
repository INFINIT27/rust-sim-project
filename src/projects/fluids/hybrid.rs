//! Perenna 13-H, the hybrid: the slim tokamak's plasma as it is, held by main coils that are bent along the ring and so twist its field beside its current ([`twisters`](crate::physics_utils::plasma::twisters)).
//!
//! It is not to fuse more. It is to be held when its current falters, which is how a tokamak's burn ends at a stroke. All else is kept as [`REACTOR_SLIM`] has it, so that the two can be held side by side and what differs is the coils' doing.
//!
//! What it was hard to do, and how far it falls short of what it is for, is in this directory's `README.md`.

use super::constants::*;
use crate::fluid::gas_mesh::Model;
use crate::physics_utils::plasma::bent::{most_t, pushes_n_m, BentCoil, Place};
use crate::physics_utils::plasma::cage::{cage, Cage, Holding, Likeness};
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::rings::{Rings, Winding};
use crate::physics_utils::plasma::structure::Section;
use crate::physics_utils::plasma::tables::FieldTable;
use crate::physics_utils::plasma::traced::{Line, Spot, Traced};
use crate::physics_utils::plasma::twisters::{surfaces, Evened, Mains};
use crate::projects::fluids::reactor_flow::{fitted, Fitting, Vessel};
use crate::projects::fluids::reactor_frame;
use crate::projects::fluids::reactor_parts::{shells, Part, VesselCut};
use std::f64::consts::{PI, TAU};
use std::sync::{Arc, Mutex, OnceLock};

/// `(B_R, B_φ, B_Z)` at a place `at` as it is across the axes, `z` up.
fn turned([x, y, _]: Place, (radial, round, up): (f64, f64, f64)) -> Place {
    let r = x.hypot(y);
    let (c, s) = (x / r, y / r);
    [radial * c - round * s, radial * s + round * c, up]
}

/// The field of `plasma` and of its tokamak's coils at a place of the ring, `z` up, in teslas.
pub fn tokamaks_t(plasma: &Equilibrium, at: Place) -> Place {
    turned(at, plasma.field_components_t(at[0].hypot(at[1]), at[2]))
}

/// The same without its toroidal coils' own field, `B₀R₀/R`.
fn without_mains_t(plasma: &Equilibrium, at: Place) -> Place {
    let r = at[0].hypot(at[1]);
    let (radial, round, up) = plasma.field_components_t(r, at[2]);
    let m = plasma.machine();
    turned(at, (radial, round - m.field_t * m.major_radius_m / r, up))
}

/// The main coils of `machine`, which carry what its field takes.
pub fn mains(machine: &Tokamak) -> Mains {
    Mains {
        amps: REACTOR_HYBRID_MAINS.amps * machine.field_t / REACTOR_HYBRID.field_t,
        ..REACTOR_HYBRID_MAINS
    }
}

/// The most field in the winding of `machine`'s main coils, in teslas: on its skin, where a coil bends most.
pub fn winding_most_t(machine: &Tokamak) -> f64 {
    static MOST: OnceLock<f64> = OnceLock::new();
    let most = MOST.get_or_init(|| {
        let coils = REACTOR_HYBRID_MAINS.coils();
        (0..REACTOR_HYBRID_MAINS.each)
            .map(|k| most_t(&coils, k))
            .fold(0.0, f64::max)
    });
    most * machine.field_t / REACTOR_HYBRID.field_t
}

/// How thick a main coil's case is: half of it, towards the plasma and towards its neighbours.
pub fn case_half_m() -> (f64, f64) {
    let (deep, wide) = REACTOR_HYBRID_HOLDING.walls_m;
    let pack = REACTOR_HYBRID_MAINS.pack_m;
    (0.5 * pack.0 + deep, 0.5 * pack.1 + wide)
}

/// Its main coil's middle, `(R, Z)` in metres, from the top of the inner leg round the outside to its bottom, with the case's section for each stretch: what [`reactor_frame::coil`] is of a flat one. Where it is led to along the ring is left out.
pub fn coil() -> (Vec<(f64, f64)>, Vec<Section>) {
    let (deep, wide) = case_half_m();
    let count = REACTOR_COIL_POINTS;
    // The inner leg is what is within half a right angle of straight inwards.
    let from = 0.25 * PI;
    let way: Vec<_> = (0..=count)
        .map(|k| from + (TAU - 2.0 * from) * k as f64 / count as f64)
        .map(|u| REACTOR_HYBRID_MAINS.on_surface_m(u))
        .collect();
    let section = Section {
        wide_m: 2.0 * wide,
        deep_m: 2.0 * deep,
    };
    (way, vec![section; count])
}

/// In how many places what goes through a gap is held against its sides.
const THROUGH: usize = 8; // ALGORITHM CONSTANT: some 0.3 m apart, over which a case leans by a few centimetres

/// The gap between the two main coils to either side of `stands`, an angle in the scene (from `+X` towards `+Z`), for something straight that goes through it from `from` to `to`, `(R, Z)` in metres: round where it has most room all the way, and how far it is then from the cases, in metres.
pub fn gap_at(stands: f64, [from, to]: [Spot; 2]) -> (f64, f64) {
    let mains = &REACTOR_HYBRID_MAINS;
    let half = PI / mains.count() as f64;
    let wide = case_half_m().1;
    // Round the ring the scene's angles go the other way.
    let sides: Vec<(f64, f64, f64)> = (0..=THROUGH)
        .map(|k| {
            let t = k as f64 / THROUGH as f64;
            let r = from.0 + t * (to.0 - from.0);
            let up = from.1 + t * (to.1 - from.1);
            let u = (up - mains.about_m.1).atan2(mains.about_m.0 - r);
            let [a, b] = [-half, half].map(|by| -mains.round_at(-(stands + by), u));
            (r, a + wide / r, b - wide / r)
        })
        .collect();
    let least = sides.iter().map(|s| s.1).fold(f64::NEG_INFINITY, f64::max);
    let most = sides.iter().map(|s| s.2).fold(f64::INFINITY, f64::min);
    let middle = 0.5 * (least + most);
    let clear_m = sides
        .iter()
        .map(|&(r, a, b)| r * (middle - a).min(b - middle))
        .fold(f64::INFINITY, f64::min);
    (middle, clear_m)
}

/// The gap between two main coils, open there if any at that height is, in which there is most room near `around`, an angle in the scene (from `+X` towards `+Z`), where something goes through at `at`, `(R, Z)` in metres: the middle of it, and how far from there the cases are to either side, in metres.
///
/// Bent coils leave a gap wide here and narrow there, so what goes through moves to where it is wide: of the gaps within one coil's room of `around`, the widest.
pub fn gap_near(around: f64, through: [Spot; 2]) -> (f64, f64) {
    let count = REACTOR_HYBRID_MAINS.count();
    let each = TAU / count as f64;
    let off = |a: f64| (a - around + PI).rem_euclid(TAU) - PI;
    let up_m = 0.5 * (through[0].1 + through[1].1) - REACTOR_HYBRID_MAINS.about_m.1;
    let ports = REACTOR_HYBRID_HOLDING.ports;
    let is_open = |k: usize| {
        ports
            .iter()
            .any(|p| p.is_at(k % REACTOR_HYBRID_MAINS.each, up_m))
    };
    // A gas pipe has none: it is thin enough to go through the shell.
    let any = (0..count).any(is_open);
    (0..count)
        .filter(|&k| is_open(k) || !any)
        .map(|k| gap_at(each * k as f64, through))
        .filter(|(middle, _)| off(*middle).abs() <= each)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or((around, 0.0), |(middle, clear)| {
            (around + off(middle), clear)
        })
}

/// Each stretch of the shell between two neighbours, all the way round: which coils and which of their corners it is between, for coils cut into `corners`. As [`cage_of`] has it.
pub fn plates(corners: usize) -> Vec<[(usize, usize); 2]> {
    let mains = &REACTOR_HYBRID_MAINS;
    let places: Vec<Spot> = (0..corners)
        .map(|k| mains.on_surface_m(TAU * k as f64 / corners as f64))
        .collect();
    let (least, most) = places.iter().fold((f64::INFINITY, 0.0_f64), |(l, m), p| {
        (l.min(p.0), m.max(p.0))
    });
    let count = mains.count();
    (0..count)
        .flat_map(|coil| (0..corners).map(move |k| (coil, k)))
        .filter(|&(coil, k)| {
            [k, (k + 1) % corners].into_iter().all(|k| {
                let (r, z) = places[k];
                let out = (r - least) / (most - least);
                REACTOR_HYBRID_HOLDING.has_shell(coil % mains.each, out, z - mains.about_m.1)
            })
        })
        .map(|(coil, k)| [((coil + count - 1) % count, k), (coil, k)])
        .collect()
}

/// The slim tokamak's model without its main coils, what braces them, its rings and its solenoid, which are this one's own, and with what goes in and out of the vessel moved to where the bent coils leave room. Of the ports at the middle there is one in every other gap, where the shell is open for it.
pub fn refit(model: &Model, machine: &Tokamak) -> Model {
    let shell_of = shells(model);
    // Of each shell: its material, the most and least `R` and `Z`, and which way it is.
    let mut all = std::collections::BTreeMap::<u32, (u16, [f64; 4], [f64; 2])>::new();
    for (triangle, &material) in model.triangles.iter().zip(&model.material_of) {
        for &k in triangle {
            let [x, y, z] = model.corners[k as usize];
            let r = x.hypot(y);
            let one = all.entry(shell_of[k as usize]).or_insert((
                material,
                [f64::INFINITY, 0.0, f64::INFINITY, f64::NEG_INFINITY],
                [0.0; 2],
            ));
            let e = &mut one.1;
            *e = [e[0].min(r), e[1].max(r), e[2].min(z), e[3].max(z)];
            one.2 = [one.2[0] + x, one.2[1] + y];
        }
    }
    // By how much each is turned, or `None` if it is left out.
    let turned: std::collections::BTreeMap<u32, Option<f64>> = all
        .iter()
        .map(|(&shell, &(material, [near, far, low, high], [x, y]))| {
            let name = model.materials[material as usize].name.as_str();
            let round = y.atan2(x);
            let to = |what: Fitting| {
                // The scene's angles go the other way from the model's.
                -fitted(machine, -round.to_degrees(), what) - round
            };
            let by = match name {
                "winding" | "solenoid" | "brace" => None,
                "coil_case" if near < REACTOR_SOLENOID_OUT_M || far - near > 5.0 => None,
                "port_steel" | "pump_case" | "coil_case" if high < REACTOR_DIVERTOR_TOP_M => {
                    Some(to(Fitting::Duct))
                }
                "port_steel" | "coil_case" => REACTOR_HYBRID_PORTS_DEG
                    .iter()
                    .any(|d| {
                        let off = round - d.to_radians();
                        ((off + PI).rem_euclid(TAU) - PI).abs() < 0.05
                    })
                    .then(|| to(Fitting::Port)),
                "guide_tube" if low < 0.0 => Some(to(Fitting::Tube)),
                "guide_tube" => Some(to(Fitting::Valve)),
                _ => Some(0.0),
            };
            (shell, by)
        })
        .collect();
    let by = |k: u32| turned.get(&shell_of[k as usize]).copied().flatten();
    let corners = model
        .corners
        .iter()
        .enumerate()
        .map(|(k, &[x, y, z])| {
            let (s, c) = by(k as u32).unwrap_or(0.0).sin_cos();
            [c * x - s * y, s * x + c * y, z]
        })
        .collect();
    let kept: Vec<usize> = (0..model.triangles.len())
        .filter(|&t| by(model.triangles[t][0]).is_some())
        .collect();
    Model {
        corners,
        triangles: kept.iter().map(|&t| model.triangles[t]).collect(),
        material_of: kept.iter().map(|&t| model.material_of[t]).collect(),
        ..model.clone()
    }
}

/// Its coils that go round the axis: the slim tokamak's, led clear of the thicker main coils. The solenoid is closer to the axis, and those of the rings that would touch are further out.
pub fn windings(machine: &Tokamak) -> Vec<Winding> {
    let mains = &REACTOR_HYBRID_MAINS;
    let flat = Tokamak {
        coils_twist: 0.0,
        ..*machine
    };
    let (deep, _) = case_half_m();
    // The inner leg is not quite straight.
    let inmost_m = (-40..=40)
        .map(|k| mains.on_surface_m(0.02 * f64::from(k)).0)
        .fold(f64::INFINITY, f64::min);
    let bore_m = inmost_m - deep - REACTOR_HYBRID_CLEAR_M;
    reactor_frame::windings(&flat)
        .into_iter()
        .map(|w| {
            let (r, z) = w.at_m;
            if r + w.wide_m < mains.about_m.0 - mains.out_m(0.0) + deep {
                let out = (r + 0.5 * w.wide_m).min(bore_m);
                return Winding {
                    at_m: (out - 0.5 * w.wide_m, z),
                    ..w
                };
            }
            let (across, up) = (mains.about_m.0 - r, z - mains.about_m.1);
            let far = across.hypot(up);
            let corner = 0.5 * w.wide_m.hypot(w.high_m);
            let least = clear_out_m(up.atan2(across)) + corner + REACTOR_HYBRID_CLEAR_M;
            let by = (least / far).max(1.0);
            Winding {
                at_m: (mains.about_m.0 - by * across, mains.about_m.1 + by * up),
                ..w
            }
        })
        .collect()
}

/// How far from the plasma's middle the outer face of the cases is towards `u`, in metres: the furthest of what is near, as a face is not square to that way everywhere.
fn clear_out_m(u: f64) -> f64 {
    let (deep, _) = case_half_m();
    let mains = &REACTOR_HYBRID_MAINS;
    let near = |k: i32| {
        let on = u + 0.02 * f64::from(k);
        let (a, b) = (
            mains.on_surface_m(on - 1.0e-3),
            mains.on_surface_m(on + 1.0e-3),
        );
        let (dr, dz) = (b.0 - a.0, b.1 - a.1);
        let long = dr.hypot(dz);
        let (r, z) = mains.on_surface_m(on);
        // Outwards, square to the coil.
        let face = (r - deep * dz / long, z + deep * dr / long);
        let (across, up) = (mains.about_m.0 - face.0, face.1 - mains.about_m.1);
        let aside = (up.atan2(across) - u + PI).rem_euclid(TAU) - PI;
        (aside.abs() < 0.03).then(|| across.hypot(up))
    };
    (-20..=20).filter_map(near).fold(0.0, f64::max)
}

/// The cut through the slim tokamak with this one's coils in it instead: `cut` is in ITER's metres, as `vessel` places it. What of the vessel or its fittings is there stays; the coils give way, and none of them should have to.
pub fn recut(cut: &VesselCut, machine: &Tokamak) -> VesselCut {
    let vessel = Vessel::of(machine);
    let rings = windings(machine);
    let (deep, _) = case_half_m();
    let round: Vec<Spot> = (0..REACTOR_COIL_POINTS)
        .map(|k| REACTOR_HYBRID_MAINS.on_surface_m(TAU * k as f64 / REACTOR_COIL_POINTS as f64))
        .collect();
    let modules = rings.len() - REACTOR_MODULES_M.0;
    let of = |at: Spot| {
        let within = |w: &Winding| {
            (at.0 - w.at_m.0).abs() < 0.5 * w.wide_m && (at.1 - w.at_m.1).abs() < 0.5 * w.high_m
        };
        if let Some(k) = rings.iter().position(within) {
            return Some(if k < modules {
                Part::PoloidalCoil
            } else {
                Part::Solenoid
            });
        }
        let (_, _, off_m) =
            crate::projects::fluids::reactor_strain::nearest(&round, round.len(), at)?;
        (off_m < deep).then_some(Part::ToroidalCoil)
    };
    let parts = cut
        .parts
        .iter()
        .enumerate()
        .map(|(k, was)| match was {
            None | Some(Part::ToroidalCoil | Part::PoloidalCoil | Part::Solenoid) => {
                of(vessel.place(VesselCut::place_m(k % cut.wide, k / cut.wide)))
            }
            other => *other,
        })
        .collect();
    VesselCut { parts, ..*cut }
}

/// How its main coils' steel is strained, pushed by the plasma and the coils round the axis, `rings`, too.
pub fn cage_of(machine: &Tokamak, rings: Option<&Rings>) -> Option<Cage> {
    let corners = REACTOR_HYBRID_CORNERS;
    strained(&mains(machine), rings, REACTOR_HYBRID_HOLDING, corners)
}

/// The field of `coils` without what is even of it, wherever `plasma` is.
pub fn evened(coils: &Mains, plasma: &Equilibrium) -> Evened {
    let edge = plasma.surface_m(1.0, 100).unwrap_or_default();
    let far = |pick: fn(&Spot) -> f64, most: fn(f64, f64) -> f64, from: f64| {
        edge.iter().map(pick).fold(from, most)
    };
    let low = (
        far(|p| p.0, f64::min, f64::INFINITY),
        far(|p| p.1, f64::min, f64::INFINITY),
    );
    let high = (
        far(|p| p.0, f64::max, f64::NEG_INFINITY),
        far(|p| p.1, f64::max, f64::NEG_INFINITY),
    );
    Evened::new(coils.coils(), coils.alike, low, high)
}

/// How the steel bears what its coils push with, each cut into `corners` pieces: on each other, and against the field of the plasma and of the coils round the axis, if `rings` has them. `None` if it does not hold them at all.
pub fn strained(
    coils: &Mains,
    rings: Option<&Rings>,
    holding: Holding,
    corners: usize,
) -> Option<Cage> {
    // About the plane they are alike about, which the frame has at nought.
    let up_m = coils.about_m.1;
    let level = Mains {
        about_m: (coils.about_m.0, 0.0),
        ..*coils
    };
    let all = level.coils_cut(corners);
    let beside = |at: Place| {
        rings.map_or([0.0; 3], |rings| {
            let (_, radial, up) = rings.field((at[0].hypot(at[1]), at[2] + up_m));
            turned(at, (radial, 0.0, up))
        })
    };
    let pushes: Vec<Vec<Place>> = std::thread::scope(|scope| {
        let each: Vec<_> = (0..coils.each)
            .map(|k| {
                let (all, beside) = (&all, &beside);
                scope.spawn(move || pushes_n_m(all, k, beside))
            })
            .collect();
        each.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    let ones: Vec<BentCoil> = all.into_iter().take(coils.each).collect();
    cage(&ones, &pushes, [Likeness::X, Likeness::Y], holding)
}

/// What its bent coils' field differs by from flat ones', `(B_R, B_φ, B_Z)` in teslas at the field [`REACTOR_HYBRID`] has: over the box from `low` to `high`, `(R, Z)` in metres, layer by layer round one of the parts of the ring that are alike.
struct Uneven {
    low: Spot,
    spacing_m: Spot,
    layers: usize,
    nodes: Vec<[f64; 3]>,
}

impl Uneven {
    fn new(low: Spot, high: Spot, layers: usize) -> Self {
        let mains = &REACTOR_HYBRID_MAINS;
        let [wide, tall] = REACTOR_HYBRID_UNEVEN;
        let spacing_m = (
            (high.0 - low.0) / (wide - 1) as f64,
            (high.1 - low.1) / (tall - 1) as f64,
        );
        let m = &REACTOR_HYBRID;
        let theirs = Evened::new(mains.coils(), mains.alike, low, high);
        let layer = |k: usize| -> Vec<[f64; 3]> {
            let (s, c) = (TAU * k as f64 / (layers * mains.alike) as f64).sin_cos();
            (0..wide * tall)
                .map(|n| {
                    let r = low.0 + (n % wide) as f64 * spacing_m.0;
                    let z = low.1 + (n / wide) as f64 * spacing_m.1;
                    let (across, up) = (mains.about_m.0 - r, z - mains.about_m.1);
                    if across.hypot(up) > mains.out_m(up.atan2(across)) - REACTOR_HYBRID_WALL_M {
                        return [0.0; 3];
                    }
                    let [x, y, up] = theirs.field_t([r * c, r * s, z]);
                    let flat = m.field_t * m.major_radius_m / r;
                    [x * c + y * s, y * c - x * s - flat, up]
                })
                .collect()
        };
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let numbers: Vec<usize> = (0..layers).collect();
        let nodes = std::thread::scope(|scope| {
            let work: Vec<_> = numbers
                .chunks(layers.div_ceil(threads))
                .map(|part| {
                    let layer = &layer;
                    scope.spawn(move || part.iter().flat_map(|k| layer(*k)).collect::<Vec<_>>())
                })
                .collect();
            work.into_iter()
                .flat_map(|w| w.join().unwrap_or_default())
                .collect()
        });
        Self {
            low,
            spacing_m,
            layers,
            nodes,
        }
    }

    /// Layer `k`'s at `(R, Z)`, in straight lines between its nodes.
    fn at(&self, k: usize, (r, z): Spot) -> [f64; 3] {
        let [wide, tall] = REACTOR_HYBRID_UNEVEN;
        let place = |at: f64, from: f64, apart: f64, count: usize| {
            let nodes = (at - from) / apart;
            let first = nodes.floor().clamp(0.0, (count - 2) as f64);
            (first as usize, (nodes - first).clamp(0.0, 1.0))
        };
        let (i, x) = place(r, self.low.0, self.spacing_m.0, wide);
        let (j, y) = place(z, self.low.1, self.spacing_m.1, tall);
        let first = (k * tall + j) * wide + i;
        let [a, b, c, d] = [0, 1, wide, wide + 1].map(|on| self.nodes[first + on]);
        std::array::from_fn(|n| {
            (1.0 - y) * ((1.0 - x) * a[n] + x * b[n]) + y * ((1.0 - x) * c[n] + x * d[n])
        })
    }
}

/// The field its ions fly in: `plasma`'s own over the box round it and `margin_m` more, with what the bent coils make uneven. `size` is the nodes along `R` and `Z`, and the layers.
///
/// How far out a place is is the plasma's own measure, as if the coils were flat: its surfaces are not reckoned anew.
pub fn table(plasma: &Equilibrium, margin_m: f64, size: [usize; 3]) -> FieldTable {
    let [wide, tall, layers] = size;
    let even = FieldTable::of_size(plasma, margin_m, [wide, tall]);
    let [low, high] = [0.0, 1.0].map(|t| {
        (
            even.corner_m[0] + t * (wide - 1) as f64 * even.spacing_m[0],
            even.corner_m[1] + t * (tall - 1) as f64 * even.spacing_m[1],
        )
    });
    // The coils stand where they do whatever the plasma is, and so does the box.
    static KEPT: Mutex<Option<Arc<Uneven>>> = Mutex::new(None);
    let uneven = {
        let mut kept = KEPT.lock().unwrap_or_else(|broken| broken.into_inner());
        match &*kept {
            Some(one) if one.low == low && one.layers == layers => one.clone(),
            _ => kept
                .insert(Arc::new(Uneven::new(low, high, layers)))
                .clone(),
        }
    };
    let stronger = plasma.machine().field_t / REACTOR_HYBRID.field_t;
    let nodes = (0..layers)
        .flat_map(|k| (0..wide * tall).map(move |n| (k, n)))
        .map(|(k, n)| {
            let at = (
                low.0 + (n % wide) as f64 * even.spacing_m[0],
                low.1 + (n / wide) as f64 * even.spacing_m[1],
            );
            let add = uneven.at(k, at);
            let [out, round, up, level] = even.nodes[n];
            let with = |b: f32, i: usize| b + (stronger * add[i]) as f32;
            [with(out, 0), with(round, 1), with(up, 2), level]
        })
        .collect();
    FieldTable {
        layers,
        alike: REACTOR_HYBRID_MAINS.alike,
        nodes,
        ..even
    }
}

/// The closed surfaces of `plasma`, held by `mains` or, without any, by a tokamak's, from its middle out, and where that is.
pub fn closed(plasma: &Equilibrium, mains: Option<&Evened>) -> Option<(Spot, Vec<Line>)> {
    let field = |at: Place| {
        let Some(mains) = mains else {
            return tokamaks_t(plasma, at);
        };
        let (rest, theirs) = (without_mains_t(plasma, at), mains.field_t(at));
        [0, 1, 2].map(|i| rest[i] + theirs[i])
    };
    let alike = REACTOR_HYBRID_MAINS.alike;
    let traced = Traced {
        field: &field,
        alike,
        steps: REACTOR_TWISTED_STEPS / alike,
    };
    let (count, apart_m) = REACTOR_TWISTED_SURFACES;
    let steps_m: Vec<f64> = (1..=count).map(|k| apart_m * k as f64).collect();
    let middle = (plasma.axis_radius_m(), plasma.axis_height_m());
    surfaces(
        &traced,
        middle,
        &steps_m,
        REACTOR_TWISTED_ROUNDS,
        REACTOR_TWISTED_ROUGH,
    )
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/hybrid_tests.rs"]
mod tests;
