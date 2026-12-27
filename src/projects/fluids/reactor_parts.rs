//! The parts of `experiment_14`'s machine: where each is in a cut through it ([`VesselCut`]), and how hot and how
//! hard pressed each is as the plasma burns ([`loads`]).
//!
//! # What is known of which machine
//!
//! ITER's water, helium and design loads are its own, from its *Design Requirements and Guidelines, Level 2*
//! (2001-07-19): chapter 14, table 14-1 (the water), chapter 2, §2.1 (the coils), chapter 12 (what is behind the
//! thermal shields is at `4.5 K`) and chapter 6, §6.2 (the divertor),
//! <https://www.fusion.qst.go.jp/ITER/FDR/DRG2/>, read 2026-12-26. That design has since changed in places.
//!
//! SPARC's divertor has no water: its heat is swept to and fro over `0.3` to `0.4 m` of tile that soaks it up for
//! the `10 s` a shot lasts (A. Q. Kuang et al. (2020), "Divertor heat flux challenge and mitigation in SPARC",
//! J. Plasma Phys. 86, 865860505, abstract; the lengths and the `50 %` radiated from a summary of its text).
//! What of SPARC was not found is `None`, not a guess: the panel shows it grey.

use crate::fluid::gas_mesh::Model;
use crate::physics_utils::plasma::constants::ITER;
use crate::physics_utils::plasma::fusion::Reaction;
use crate::physics_utils::plasma::particles::Lifecycle;
use crate::physics_utils::plasma::vessel::{
    cooled_surface_c, magnetic_pressure_pa, soaking_surface_c,
};
use crate::projects::fluids::constants::*;
use crate::projects::fluids::reactor::{
    limits_passed, Burn, HeldPlasma, ReactorMachine, ReactorSettings,
};
use crate::projects::fluids::reactor_flow::vessel_scale;

/// A part of the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// The face of the blocks round the plasma.
    FirstWall,
    /// The blocks behind it.
    Blanket,
    /// The face of the divertor.
    Target,
    /// The divertor behind it.
    Divertor,
    /// The vacuum vessel's two shells.
    Vessel,
    /// The coils that stand round the plasma, and their cases.
    ToroidalCoil,
    /// The rings outside those.
    PoloidalCoil,
    /// The stack in the middle.
    Solenoid,
    /// The ducts from the divertor, and the pumps.
    Pump,
    /// Everything else: ports, the pellets' tube, the gas pipes.
    Other,
}

impl Part {
    /// Every part the panel gives figures for, from the plasma outwards.
    pub const NAMED: [Self; 9] = [
        Self::FirstWall,
        Self::Blanket,
        Self::Target,
        Self::Divertor,
        Self::Vessel,
        Self::ToroidalCoil,
        Self::PoloidalCoil,
        Self::Solenoid,
        Self::Pump,
    ];

    /// What the panel calls it.
    pub fn label(self) -> &'static str {
        match self {
            Self::FirstWall => "First wall",
            Self::Blanket => "Blanket's water",
            Self::Target => "Divertor's plates",
            Self::Divertor => "Divertor's water",
            Self::Vessel => "Vessel's water",
            Self::ToroidalCoil => "Toroidal coils",
            Self::PoloidalCoil => "Poloidal coils",
            Self::Solenoid => "Solenoid",
            Self::Pump => "Pumps",
            Self::Other => "Other",
        }
    }
}

/// How hot a part is, and what presses on it. `None`: not known.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PartState {
    /// Its temperature, `°C`.
    pub temperature_c: Option<f64>,
    /// The pressure in it: of its water, of its gas, or for a coil of its own field.
    pub pressure_pa: Option<f64>,
}

/// What the plasma does to the machine.
#[derive(Clone, Debug, PartialEq)]
pub struct Loads {
    /// Light and X-rays on the first wall, a square metre.
    pub wall_w_m2: f64,
    /// Neutrons through it, a square metre.
    pub neutrons_w_m2: f64,
    /// Heat on the divertor's plates where the plasma's legs strike them, a square metre.
    pub target_w_m2: f64,
    /// How hot the divertor's plates are where they do not.
    pub target_edge_c: f64,
    /// Each of [`Part::NAMED`].
    pub states: [PartState; Part::NAMED.len()],
}

impl Loads {
    /// How `part` is.
    pub fn state(&self, part: Part) -> PartState {
        let k = Part::NAMED.iter().position(|&p| p == part);
        k.map_or(PartState::default(), |k| self.states[k])
    }
}

/// Something that would end a real machine's shot, or the machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Critical {
    /// What it is, to follow "Critical State: ".
    pub cause: String,
    /// By how much, or what it does.
    pub detail: String,
}

/// All that is critical now, the worst first: a plasma that is lost, what has melted, coils pushed past what their
/// steel bears, the limits the plasma is past, and more heat on the divertor than it is made for.
///
/// Only a limit of the plasma ends the run; the machine here is not harmed. That a coil would stop
/// superconducting, perhaps before its steel yields, is not worked out.
pub fn criticals(
    settings: &ReactorSettings,
    held: &HeldPlasma,
    burn: &Burn,
    loads: &Loads,
) -> Vec<Critical> {
    let mut all = Vec::new();
    let mut add = |cause: String, detail: String| all.push(Critical { cause, detail });
    // One let go at the end of its pulse is not.
    if let Some((lost, limit)) = burn.disruption.as_ref().and_then(|d| Some((d, d.limit?))) {
        add(
            format!("the plasma disrupted: {}", limit.told()),
            format!(
                "{:.0} MJ struck the walls in {:.1} ms.",
                lost.heat_j() * 1.0e-6,
                lost.thermal_s * 1.0e3
            ),
        );
    }
    for (part, name) in [
        (Part::FirstWall, "inner wall"),
        (Part::Target, "divertor's plates"),
    ] {
        let hot = loads.state(part).temperature_c;
        if let Some(hot) = hot.filter(|&c| c > REACTOR_TUNGSTEN_MELTS_C) {
            add(
                format!("temperature melts the {name}"),
                format!(
                    "{hot:.0} °C at the surface: tungsten melts at {REACTOR_TUNGSTEN_MELTS_C:.0} °C."
                ),
            );
        }
    }
    // The push on a coil, and so the stress in it, goes as the square of its field.
    let designed_t = settings.machine.operation().field_t;
    let pushed = (settings.field_t / designed_t).powi(2);
    if pushed > REACTOR_COIL_MARGIN {
        let detail = match settings.machine {
            ReactorMachine::Iter => format!(
                "About {:.0} MPa in their steel at {:.1} T: it yields at some {:.0} MPa.",
                pushed * REACTOR_ITER_COIL_PA * 1.0e-6,
                settings.field_t,
                REACTOR_COIL_MARGIN * REACTOR_ITER_COIL_PA * 1.0e-6
            ),
            ReactorMachine::Sparc => format!(
                "{pushed:.1} times the force they have at {designed_t:.1} T: ITER's yield at \
                 {REACTOR_COIL_MARGIN} times, and SPARC's own margin is not known."
            ),
        };
        add(
            "structural stress, the magnet coils' steel gives way".into(),
            detail,
        );
    }
    // Of a plasma that is lost there is nothing left to pass a limit.
    if burn.disruption.is_none() {
        for (limit, by) in limits_passed(settings, held, &burn.discharge, burn.heat) {
            add(limit.threatens().into(), by);
        }
    }
    if loads.target_w_m2 > REACTOR_TARGET_MOST_W_M2 {
        add(
            "too much heat on the divertor's plates".into(),
            format!(
                "{:.0} MW/m²: ITER's are to bear {:.0} for ten seconds.",
                loads.target_w_m2 * 1.0e-6,
                REACTOR_TARGET_MOST_W_M2 * 1.0e-6
            ),
        );
    }
    all
}

/// How `burn` loads the machine.
pub fn loads(
    settings: &ReactorSettings,
    held: &HeldPlasma,
    life: &Lifecycle,
    burn: &Burn,
) -> Loads {
    let machine = &burn.discharge.machine;
    let scale = vessel_scale(machine);
    let flow = &burn.flow;
    // The wall stands just off the plasma's edge: as large as that.
    let edge = &held.surfaces[held.surfaces.len() - 1];
    let area: f64 = (0..edge.len())
        .map(|i| {
            let ((r0, z0), (r1, z1)) = (edge[i], edge[(i + 1) % edge.len()]);
            std::f64::consts::PI * (r0 + r1) * (r1 - r0).hypot(z1 - z0)
        })
        .sum();
    let neutrons_w = flow.fusion_w * (1.0 - Reaction::DeuteriumTritium.charged_fraction());
    let wall_w_m2 = flow.radiated_w / area;
    // What crosses the edge comes down the two legs, half of it radiated on the way.
    let down_w = flow.leaked_w * (1.0 - REACTOR_LEGS_RADIATE);
    let round: f64 = held
        .legs
        .iter()
        .filter_map(|leg| leg.last())
        .map(|end| std::f64::consts::TAU * end.0)
        .sum();
    let sparc = settings.machine == ReactorMachine::Sparc;
    let width_m = if sparc {
        REACTOR_SWEPT_M
    } else {
        REACTOR_WETTED_M
    };
    let target_w_m2 = down_w / (round * width_m);

    // The coils: by the field at the plasma's side of the inner leg, and by ITER's own most in the others,
    // which follow the plasma's current as they shape and drive it.
    let inner_t = settings.field_t * machine.major_radius_m / (scale * REACTOR_COIL_FACE_M);
    let of_current = settings.current_ma * 1.0e6 / ITER.current_a;
    let coil = |kelvin: f64, field_t: Option<f64>| PartState {
        temperature_c: Some(kelvin - 273.15),
        pressure_pa: field_t.map(magnetic_pressure_pa),
    };
    let water = |(inlet_c, pascals): (f64, f64), taken_w: f64, design_w: f64| PartState {
        temperature_c: Some(inlet_c + 0.5 * REACTOR_WATER_RISE_C * taken_w / design_w),
        pressure_pa: Some(pascals),
    };
    let pumps = PartState {
        temperature_c: None,
        pressure_pa: Some(life.exhaust.pressure_pa(&burn.plasma.gas)),
    };
    let unknown = PartState::default();
    let face = |temperature_c: f64| PartState {
        temperature_c: Some(temperature_c),
        pressure_pa: None,
    };
    let (states, target_edge_c) = if sparc {
        let tile = |heat| soaking_surface_c(heat, REACTOR_TILES_START_C, burn.time_s);
        let states = [
            face(tile(wall_w_m2)),
            unknown,
            face(tile(target_w_m2)),
            unknown,
            unknown,
            coil(REACTOR_SPARC_COIL_K, Some(inner_t)),
            coil(REACTOR_SPARC_COIL_K, None),
            coil(REACTOR_SPARC_COIL_K, None),
            pumps,
        ];
        (states, tile(wall_w_m2))
    } else {
        let blanket = water(
            REACTOR_BLANKET_WATER,
            neutrons_w + flow.radiated_w,
            REACTOR_WATER_LOADS_W.0,
        );
        let divertor = water(
            REACTOR_DIVERTOR_WATER,
            flow.leaked_w,
            REACTOR_WATER_LOADS_W.1,
        );
        let over = |heat, behind: PartState| {
            cooled_surface_c(heat, behind.temperature_c.unwrap_or_default())
        };
        let (poloidal_t, solenoid_t) = REACTOR_ITER_COILS_T;
        let states = [
            face(over(wall_w_m2, blanket)),
            blanket,
            face(over(target_w_m2, divertor)),
            divertor,
            PartState {
                temperature_c: Some(REACTOR_VESSEL_WATER.0),
                pressure_pa: Some(REACTOR_VESSEL_WATER.1),
            },
            coil(REACTOR_ITER_COIL_K, Some(inner_t)),
            coil(REACTOR_ITER_COIL_K, Some(poloidal_t * of_current)),
            coil(REACTOR_ITER_COIL_K, Some(solenoid_t * of_current)),
            pumps,
        ];
        (states, over(wall_w_m2, divertor))
    };
    Loads {
        wall_w_m2,
        neutrons_w_m2: neutrons_w / area,
        target_w_m2,
        target_edge_c,
        states,
    }
}

/// Which part is where in a half cut through the machine, from its axis outwards: a grid of
/// [`REACTOR_CUT_CELL_M`] squares, in ITER's metres, the top row first.
#[derive(Clone, Debug, PartialEq)]
pub struct VesselCut {
    /// Squares across.
    pub wide: usize,
    /// Squares up.
    pub high: usize,
    /// What is in each; `None` for nothing.
    pub parts: Vec<Option<Part>>,
}

/// A closed shell of the model where a plane cuts it: its material, and the pieces of its outline `(R, Z)`.
type Outline = (u16, Vec<[(f64, f64); 2]>);

/// The shells of `model` that the plane through its axis at `degrees` cuts.
fn outlines(model: &Model, shell_of: &[u32], degrees: f64) -> Vec<Outline> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let mut cut = std::collections::BTreeMap::<u32, Outline>::new();
    for (triangle, &material) in model.triangles.iter().zip(&model.material_of) {
        let at = triangle.map(|k| {
            let [x, y, z] = model.corners[k as usize];
            (y * cos - x * sin, x * cos + y * sin, z)
        });
        let mut crossings = (0..3).filter_map(|i| {
            let ((d0, r0, z0), (d1, r1, z1)) = (at[i], at[(i + 1) % 3]);
            ((d0 >= 0.0) != (d1 >= 0.0)).then(|| {
                let t = d0 / (d0 - d1);
                (r0 + t * (r1 - r0), z0 + t * (z1 - z0))
            })
        });
        if let (Some(from), Some(to)) = (crossings.next(), crossings.next()) {
            let shell = shell_of[triangle[0] as usize];
            let entry = cut.entry(shell).or_insert((material, Vec::new()));
            entry.1.push([from, to]);
        }
    }
    cut.into_values().collect()
}

/// How low `outline` goes.
fn z_low(outline: &[[(f64, f64); 2]]) -> f64 {
    outline
        .iter()
        .flatten()
        .map(|p| p.1)
        .fold(f64::INFINITY, f64::min)
}

/// The least and the most `z` of `outline` at `r`: the wrong way about if it does not go there.
fn reach(outline: &[[(f64, f64); 2]], r: f64) -> (f64, f64) {
    outline
        .iter()
        .filter(|[a, b]| (a.0 >= r) != (b.0 >= r))
        .map(|[a, b]| a.1 + (r - a.0) / (b.0 - a.0) * (b.1 - a.1))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), z| {
            (low.min(z), high.max(z))
        })
}

/// Which shell each corner of `model` is of: the least corner its triangles join it to.
fn shells(model: &Model) -> Vec<u32> {
    fn root(of: &mut [u32], mut k: u32) -> u32 {
        while of[k as usize] != k {
            of[k as usize] = of[of[k as usize] as usize];
            k = of[k as usize];
        }
        k
    }
    let mut of: Vec<u32> = (0..model.corners.len() as u32).collect();
    for &[a, b, c] in &model.triangles {
        for other in [b, c] {
            let (one, two) = (root(&mut of, a), root(&mut of, other));
            of[one.max(two) as usize] = one.min(two);
        }
    }
    (0..of.len() as u32).map(|k| root(&mut of, k)).collect()
}

/// What a square of `material` at `(R, Z)` is part of. `coils`: it was cut where a toroidal coil stands.
fn part_of(material: &str, coils: bool, r: f64, z: f64) -> Part {
    match material {
        "vessel_steel" => Part::Vessel,
        "tungsten" | "tungsten_dark" if z < REACTOR_DIVERTOR_TOP_M => Part::Divertor,
        "tungsten" | "tungsten_dark" => Part::Blanket,
        "winding" | "coil_case" if coils => Part::ToroidalCoil,
        "winding" => Part::PoloidalCoil,
        "solenoid" => Part::Solenoid,
        "coil_case" if r < REACTOR_SOLENOID_OUT_M => Part::Solenoid,
        "pump_case" => Part::Pump,
        "port_steel" | "coil_case" if z < REACTOR_DIVERTOR_TOP_M => Part::Pump,
        _ => Part::Other,
    }
}

impl VesselCut {
    /// The middle of square `(column, row)`, `(R, Z)` in ITER's metres.
    pub fn place_m(column: usize, row: usize) -> (f64, f64) {
        (
            (column as f64 + 0.5) * REACTOR_CUT_CELL_M,
            REACTOR_CUT_M.1 - (row as f64 + 0.5) * REACTOR_CUT_CELL_M,
        )
    }

    /// What is at `(R, Z)`, in ITER's metres.
    pub fn at(&self, r: f64, z: f64) -> Option<Part> {
        let column = (r / REACTOR_CUT_CELL_M) as usize;
        let row = ((REACTOR_CUT_M.1 - z) / REACTOR_CUT_CELL_M).max(0.0) as usize;
        if r < 0.0 || column >= self.wide || row >= self.high {
            return None;
        }
        self.parts[row * self.wide + column]
    }

    /// The cut through `model`, the reactor as `tools/blender/reactor.py` makes it. No one plane goes through all
    /// there is, so what stands at a few angles near each other is brought into one ([`REACTOR_CUT_DEG`]).
    pub fn new(model: &Model) -> Self {
        let wide = (REACTOR_CUT_M.0 / REACTOR_CUT_CELL_M).round() as usize;
        let high = (2.0 * REACTOR_CUT_M.1 / REACTOR_CUT_CELL_M).round() as usize;
        let mut parts = vec![None; wide * high];
        let shell_of = shells(model);
        for (degrees, only) in REACTOR_CUT_DEG {
            let coils = only == "coils";
            for (material, outline) in outlines(model, &shell_of, degrees) {
                let name = model.materials[material as usize].name.as_str();
                let farthest = outline.iter().flatten().map(|p| p.0).fold(0.0, f64::max);
                let wanted = match only {
                    "coils" => {
                        matches!(name, "winding" | "coil_case")
                            && farthest > REACTOR_SOLENOID_OUT_M
                            && farthest < REACTOR_RINGS_FROM_M
                            && outline.len() > 8
                    }
                    "" => true,
                    only => name == only,
                };
                if !wanted {
                    continue;
                }
                let piped = !coils
                    && z_low(&outline) < REACTOR_DIVERTOR_TOP_M
                    && matches!(name, "port_steel" | "pump_case" | "coil_case")
                    && farthest > REACTOR_SOLENOID_OUT_M;
                if piped {
                    // Hollow, and open at its ends: all that is between its walls, up and down or across.
                    let turned: Vec<_> = outline
                        .iter()
                        .map(|piece| piece.map(|(r, z)| (z, r)))
                        .collect();
                    for column in 0..wide {
                        let (under, over) = reach(&outline, Self::place_m(column, 0).0);
                        for row in 0..high {
                            if (under..=over).contains(&Self::place_m(0, row).1) {
                                parts[row * wide + column] = Some(Part::Pump);
                            }
                        }
                    }
                    for row in 0..high {
                        let (from, to) = reach(&turned, Self::place_m(0, row).1);
                        for column in 0..wide {
                            if (from..=to).contains(&Self::place_m(column, 0).0) {
                                parts[row * wide + column] = Some(Part::Pump);
                            }
                        }
                    }
                    continue;
                }
                for row in 0..high {
                    let z = Self::place_m(0, row).1;
                    let mut crossings: Vec<f64> = outline
                        .iter()
                        .filter(|[a, b]| (a.1 >= z) != (b.1 >= z))
                        .map(|[a, b]| a.0 + (z - a.1) / (b.1 - a.1) * (b.0 - a.0))
                        .collect();
                    crossings.sort_by(f64::total_cmp);
                    for pair in crossings.chunks_exact(2) {
                        let first = (pair[0] / REACTOR_CUT_CELL_M - 0.5).ceil().max(0.0) as usize;
                        let past = (pair[1] / REACTOR_CUT_CELL_M + 0.5).floor().max(0.0) as usize;
                        for column in first..past.min(wide) {
                            let (r, z) = Self::place_m(column, row);
                            parts[row * wide + column] = Some(part_of(name, coils, r, z));
                        }
                    }
                }
            }
        }
        let mut cut = Self { wide, high, parts };
        cut.mark_faces();
        cut
    }

    /// Tell the faces that look on the plasma, [`REACTOR_FACE_CELLS`] deep, from what is behind them.
    fn mark_faces(&mut self) {
        let was = self.clone();
        for row in 0..self.high {
            for column in 0..self.wide {
                let part = was.parts[row * self.wide + column];
                let (face, (to_r, to_z)) = match part {
                    Some(Part::Blanket) => (Part::FirstWall, (ITER.major_radius_m, 0.0)),
                    Some(Part::Divertor) => (Part::Target, REACTOR_FACED_M),
                    _ => continue,
                };
                let (r, z) = Self::place_m(column, row);
                let far = (to_r - r).hypot(to_z - z);
                let sees = (1..=REACTOR_FACE_CELLS).any(|k| {
                    let t = k as f64 * REACTOR_CUT_CELL_M / far;
                    was.at(r + t * (to_r - r), z + t * (to_z - z)) != part
                });
                if sees {
                    self.parts[row * self.wide + column] = Some(face);
                }
            }
        }
    }
}

/// The share of a leg's heat that falls `away_m` from where it strikes its plate, for a plasma `scale` times
/// ITER's size: as wide as it is drawn, not as it is.
pub fn struck(away_m: f64, scale: f64) -> f64 {
    (-(away_m / (scale * REACTOR_STRIKE_DRAWN_M)).powi(2)).exp()
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/reactor_parts_tests.rs"]
mod tests;
