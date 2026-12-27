//! `experiment_14`, a fusion reactor: a tokamak's plasma, held by its field and heated till it burns.
//!
//! Not a fluid as the others are: the plasma's ions hardly collide, and the field steers each on its
//! own ([`crate::physics_utils::plasma`]). It lives here for the app it shares with them.
//!
//! # Two clocks
//!
//! An ion rounds the machine in millionths of a second; the plasma warms and cools in seconds. No one
//! clock shows both, so there are two, and the panel gives each. The **ions** run in slow motion, a few
//! microseconds a second. The **discharge**, the plasma's temperature and power, runs at
//! [`ReactorSettings::discharge_pace`], real time as shipped. The ions drawn are what the discharge says
//! they should be at that moment: as many, as hot, and fusing as often.
//!
//! # What the plasma is made of
//!
//! It starts nearly empty and is filled with fuel, a pellet of ice at a time. The fuel burns to helium, and
//! both leak out to the divertor, where pumps take them away; another pellet is shot whenever the density is
//! half of one short ([`crate::physics_utils::plasma::particles`]). [`super::reactor_flow`] has the ways they
//! go.
//!
//! # What is where
//!
//! [`ReactorSettings`] (`config/reactor.toml`) becomes a [`Lifecycle`] ([`ReactorSettings::lifecycle`]),
//! which [`Burn`] runs: what is in the plasma, how hot, and the [`Discharge`] that makes. [`hold`] gives
//! the [`HeldPlasma`]: the field in balance with its pressure, and all that is drawn from it.
//! [`MassHistory`] remembers what was in it. `render::reactor` runs and draws them.

use crate::physics_utils::plasma::constants::{ITER, JOULES_PER_KEV, SPARC};
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::physics_utils::plasma::fusion::Reaction;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::orbit::{self, Species};
use crate::physics_utils::plasma::particles::{
    gas_atoms_per_s, Contents, Exhaust, Lifecycle, Plasma, Supply, Tally,
};
use crate::physics_utils::plasma::pellet::Pellet;
use crate::physics_utils::plasma::power::{Discharge, PowerFlow};
use crate::physics_utils::plasma::tables::{births, volume_inside, Birth, FieldTable};
use crate::projects::fluids::constants::*;
use crate::projects::fluids::reactor_flow::{exhaust_paths, gas_paths, legs_m, vessel_scale, Path};

/// Which tokamak.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReactorMachine {
    /// ITER.
    #[default]
    Iter,
    /// SPARC.
    Sparc,
}

/// How a machine is run: what choosing it sets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Operation {
    /// The coils' field at the plasma's middle, `T`.
    pub field_t: f64,
    /// The plasma's current, `MA`.
    pub current_ma: f64,
    /// Electrons, `10²⁰` per cubic metre, averaged over the volume.
    pub density_e20: f64,
    /// Heating from outside, `MW`.
    pub heating_mw: f64,
    /// A pellet's volume, `mm³`.
    pub pellet_mm3: f64,
    /// The most pellets a second.
    pub pellets_per_s: f64,
    /// Deuterium let in as gas, `Pa m³/s`.
    pub gas_pa_m3_s: f64,
}

impl ReactorMachine {
    /// Both.
    pub const ALL: [Self; 2] = [Self::Iter, Self::Sparc];

    /// Its name in `reactor.toml`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Iter => "iter",
            Self::Sparc => "sparc",
        }
    }

    /// The machine `reactor.toml`'s `key` names.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.key() == key)
    }

    /// Its name.
    pub fn label(self) -> &'static str {
        match self {
            Self::Iter => "ITER",
            Self::Sparc => "SPARC",
        }
    }

    /// The machine as published.
    pub fn tokamak(self) -> Tokamak {
        match self {
            Self::Iter => ITER,
            Self::Sparc => SPARC,
        }
    }

    /// How it is run as shipped.
    pub fn operation(self) -> Operation {
        let machine = self.tokamak();
        let ((density_e20, heating_mw), (pellet_mm3, pellets_per_s, gas_pa_m3_s)) = match self {
            Self::Iter => (REACTOR_ITER_RUN, REACTOR_ITER_FUEL),
            Self::Sparc => (REACTOR_SPARC_RUN, REACTOR_SPARC_FUEL),
        };
        Operation {
            field_t: machine.field_t,
            current_ma: machine.current_a * 1.0e-6,
            density_e20,
            heating_mw,
            pellet_mm3,
            pellets_per_s,
            gas_pa_m3_s,
        }
    }

    /// The heat its current makes in the plasma, `W`: SPARC's as published. ITER's was not found, and
    /// is left out.
    pub fn ohmic_w(self) -> f64 {
        match self {
            Self::Iter => 0.0,
            Self::Sparc => REACTOR_SPARC_OHMIC_W,
        }
    }
}

/// What the cut through the plasma is coloured by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SectionQuantity {
    /// Its temperature.
    #[default]
    Temperature,
    /// Its fuel's density.
    Density,
    /// How much it fuses.
    Fusion,
}

impl SectionQuantity {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Temperature, Self::Density, Self::Fusion];

    /// Its name in `reactor.toml`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Temperature => "temperature",
            Self::Density => "density",
            Self::Fusion => "fusion",
        }
    }

    /// The quantity `reactor.toml`'s `key` names.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|q| q.key() == key)
    }

    /// Its name for the menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::Temperature => "Temperature",
            Self::Density => "Fuel density",
            Self::Fusion => "Fusion power",
        }
    }
}

/// The reactor, how it is run, and what is drawn: `config/reactor.toml`.
#[derive(Clone, Debug, PartialEq)]
pub struct ReactorSettings {
    /// The machine.
    pub machine: ReactorMachine,
    /// The coils' field, `T`.
    pub field_t: f64,
    /// The plasma's current, `MA`.
    pub current_ma: f64,
    /// Electrons the pellets are to keep up, `10²⁰` per cubic metre.
    pub density_e20: f64,
    /// Heating from outside, `MW`.
    pub heating_mw: f64,
    /// A pellet's volume, `mm³`.
    pub pellet_mm3: f64,
    /// The most pellets a second. `0` shoots none.
    pub pellets_per_s: f64,
    /// The share of them that is tritium.
    pub tritium_share: f64,
    /// Deuterium let in as gas, `Pa m³/s`.
    pub gas_pa_m3_s: f64,
    /// How hard the pumps pull, over what the divertor was designed for. `0`: off.
    pub pumping: f64,
    /// How well the plasma holds its heat, over the usual.
    pub confinement: f64,
    /// The average temperature it starts at, `keV`.
    pub start_kev: f64,
    /// The share of the density asked for that is there at the start.
    pub start_fill: f64,
    /// Seconds of the discharge a real second.
    pub discharge_pace: f64,
    /// Fuel ions followed.
    pub fuel_ions: u32,
    /// Reactions followed at once, at [`REACTOR_FULL_POWER_W`].
    pub reactions: u32,
    /// The ions' steps a frame.
    pub steps_per_frame: u32,
    /// Whether the fuel is drawn.
    pub show_fuel: bool,
    /// Whether the helium nuclei fusion makes are.
    pub show_alphas: bool,
    /// Whether its neutrons are.
    pub show_neutrons: bool,
    /// Whether the pellets, the gas and what leaves for the pumps are.
    pub show_exhaust: bool,
    /// Whether field lines are.
    pub show_field_lines: bool,
    /// Whether the plasma's glow is.
    pub show_glow: bool,
    /// Whether the vessel and the coils are.
    pub show_machine: bool,
    /// Whether the panel with the cut through the whole machine is.
    pub show_cutaway: bool,
    /// Whether the coloured cut through the plasma is.
    pub show_section: bool,
    /// What it is coloured by.
    pub section: SectionQuantity,
    /// The camera's speed, `m/s`.
    pub camera_speed_m_s: f32,
}

impl Default for ReactorSettings {
    fn default() -> Self {
        let machine = ReactorMachine::Iter;
        let run = machine.operation();
        Self {
            machine,
            field_t: run.field_t,
            current_ma: run.current_ma,
            density_e20: run.density_e20,
            heating_mw: run.heating_mw,
            pellet_mm3: run.pellet_mm3,
            pellets_per_s: run.pellets_per_s,
            tritium_share: 0.5,
            gas_pa_m3_s: run.gas_pa_m3_s,
            pumping: 1.0,
            confinement: 1.0,
            start_kev: REACTOR_START_KEV,
            start_fill: REACTOR_START_FILL,
            discharge_pace: 1.0,
            fuel_ions: REACTOR_FUEL_IONS,
            reactions: REACTOR_REACTIONS,
            steps_per_frame: REACTOR_STEPS_PER_FRAME,
            show_fuel: true,
            show_alphas: true,
            show_neutrons: true,
            show_exhaust: true,
            show_field_lines: true,
            show_glow: true,
            show_machine: true,
            show_cutaway: true,
            show_section: true,
            section: SectionQuantity::Temperature,
            camera_speed_m_s: REACTOR_CAMERA_SPEED_M_S,
        }
    }
}

impl ReactorSettings {
    /// With `machine`, run as it is shipped.
    pub fn with_machine(mut self, machine: ReactorMachine) -> Self {
        let run = machine.operation();
        self.machine = machine;
        self.field_t = run.field_t;
        self.current_ma = run.current_ma;
        self.density_e20 = run.density_e20;
        self.heating_mw = run.heating_mw;
        self.pellet_mm3 = run.pellet_mm3;
        self.pellets_per_s = run.pellets_per_s;
        self.gas_pa_m3_s = run.gas_pa_m3_s;
        self
    }

    /// Whether these can be run, or which key is at fault: what `config` reads `reactor.toml` through,
    /// and the menu checks an edit with.
    pub fn check(&self) -> Result<(), String> {
        let within = |name: &str, value: f64, low: f64, high: f64| {
            if value >= low && value <= high {
                Ok(())
            } else {
                Err(format!(
                    "`{name}` must be from {low} to {high}, got {value}"
                ))
            }
        };
        within("field_t", self.field_t, 1.0, 20.0)?;
        within("current_ma", self.current_ma, 0.5, 30.0)?;
        within("density_e20", self.density_e20, 0.05, 10.0)?;
        within("heating_mw", self.heating_mw, 0.0, 200.0)?;
        within("pellet_mm3", self.pellet_mm3, 0.1, 1000.0)?;
        within("pellets_per_s", self.pellets_per_s, 0.0, 50.0)?;
        within("gas_pa_m3_s", self.gas_pa_m3_s, 0.0, 1000.0)?;
        within("pumping", self.pumping, 0.0, 10.0)?;
        within("tritium_share", self.tritium_share, 0.0, 1.0)?;
        within("confinement", self.confinement, 0.1, 3.0)?;
        within("start_kev", self.start_kev, REACTOR_COLDEST_KEV, 20.0)?;
        within("start_fill", self.start_fill, 0.02, 1.0)?;
        within("discharge_pace", self.discharge_pace, 0.0, 20.0)?;
        within("fuel_ions", f64::from(self.fuel_ions), 2.0, 1.0e6)?;
        within("reactions", f64::from(self.reactions), 1.0, 1.0e4)?;
        within(
            "steps_per_frame",
            f64::from(self.steps_per_frame),
            1.0,
            512.0,
        )?;
        within(
            "camera_speed_m_s",
            f64::from(self.camera_speed_m_s),
            0.01,
            1.0e3,
        )
    }

    /// The machine with the field and the current asked for.
    pub fn tokamak(&self) -> Tokamak {
        Tokamak {
            field_t: self.field_t,
            current_a: self.current_ma * 1.0e6,
            ..self.machine.tokamak()
        }
    }

    /// The discharge these make in a plasma of `volume_m3` at the density asked for, with SPARC's published
    /// shares of fuel, helium and impurity: what [`Burn`] starts from, not what it comes to. The peaking
    /// of the profiles and what the impurities radiate are SPARC's too ([`REACTOR_PLASMA`]), for ITER as
    /// well: ITER's were not found in the open.
    pub fn discharge(&self, volume_m3: f64) -> Discharge {
        Discharge {
            machine: self.tokamak(),
            volume_m3,
            electron_density_m3: self.density_e20 * 1.0e20,
            confinement_factor: self.confinement,
            ohmic_w: self.machine.ohmic_w(),
            ..REACTOR_PLASMA
        }
    }

    /// How a plasma of `volume_m3` run by these is filled, burns and empties.
    pub fn lifecycle(&self, volume_m3: f64) -> Lifecycle {
        let usual_m3_s = REACTOR_PUMP_M3_S * vessel_scale(&self.machine.tokamak()).powi(2);
        Lifecycle {
            discharge: self.discharge(volume_m3),
            impurities: REACTOR_IMPURITIES,
            supply: Supply {
                wanted_m3: self.density_e20 * 1.0e20,
                pellet: Pellet {
                    volume_m3: self.pellet_mm3 * 1.0e-9,
                    tritium_share: self.tritium_share,
                },
                most_per_s: self.pellets_per_s,
                gas_per_s: gas_atoms_per_s(self.gas_pa_m3_s),
            },
            exhaust: Exhaust {
                speed_m3_s: self.pumping * usual_m3_s,
                usual_m3_s,
                volume_m3: REACTOR_DIVERTOR_SHARE * volume_m3,
            },
        }
    }

    /// The ions one fuel ion drawn stands for, unless there are more than there is room to draw: at the
    /// density asked for, before there is any helium, [`fuel_ions`](Self::fuel_ions) are drawn.
    pub fn ions_each(&self, volume_m3: f64) -> f64 {
        let life = self.lifecycle(volume_m3);
        life.fuel_for(life.supply.wanted_m3).fuel() / f64::from(self.fuel_ions)
    }
}

/// The plasma as it is filled, burns and empties: what is in it, how hot it is and its power.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burn {
    /// What is in it, and its heat.
    pub plasma: Plasma,
    /// The discharge that makes.
    pub discharge: Discharge,
    /// The average temperature.
    pub kev: f64,
    /// Where the power goes.
    pub flow: PowerFlow,
    /// What has gone in and out since the start. What was there at the start is not in it.
    pub tally: Tally,
    /// How long it has burned.
    pub time_s: f64,
    /// Pellets shot.
    pub pellets: u64,
    /// How long ago the last was.
    pub since_pellet_s: f64,
    /// How long before that the one before was; nothing before there have been two.
    pub between_pellets_s: f64,
}

impl Burn {
    /// Starting at `kev`, with `fill` of the density asked for, all of it fuel. `None` if that is hotter
    /// than the reactivity is known for.
    pub fn new(life: &Lifecycle, fill: f64, kev: f64) -> Option<Self> {
        if kev > life.hottest_kev() {
            return None;
        }
        let plasma = life.plasma_at(life.fuel_for(fill * life.supply.wanted_m3), kev);
        let (discharge, kev, flow) = life.look(&plasma);
        Some(Self {
            plasma,
            discharge,
            kev,
            flow,
            tally: Tally::default(),
            time_s: 0.0,
            pellets: 0,
            since_pellet_s: f64::INFINITY,
            between_pellets_s: 0.0,
        })
    }

    /// Pellets a second lately: by the last two, or how long there has been none.
    pub fn pellets_per_s(&self) -> f64 {
        if self.between_pellets_s > 0.0 {
            1.0 / self.between_pellets_s.max(self.since_pellet_s)
        } else {
            0.0
        }
    }

    /// `span_s` later, with `heating_w` from outside. Never colder than [`REACTOR_COLDEST_KEV`]. `false` if
    /// it would be hotter than the reactivity is known for: its heat is held there, and the rest goes on.
    pub fn advance(&mut self, life: &Lifecycle, heating_w: f64, span_s: f64) -> bool {
        let steps = (span_s / REACTOR_DISCHARGE_STEP_S).ceil().max(1.0);
        let step_s = span_s / steps;
        let mut known = true;
        for _ in 0..steps as usize {
            self.since_pellet_s += step_s;
            // A clock stopped shoots none.
            if step_s > 0.0 && self.since_pellet_s * life.supply.most_per_s >= 1.0 - 1.0e-9 {
                if let Some((next, used)) = life.fire(&self.plasma) {
                    self.plasma = next;
                    self.tally = self.tally.plus(&used);
                    self.between_pellets_s = if self.pellets > 0 {
                        self.since_pellet_s
                    } else {
                        0.0
                    };
                    self.pellets += 1;
                    self.since_pellet_s = 0.0;
                }
            }
            let (next, gone, beyond) =
                life.advance(&self.plasma, heating_w, REACTOR_COLDEST_KEV, step_s);
            self.plasma = next;
            self.tally = self.tally.plus(&gone);
            known = !beyond;
        }
        (self.discharge, self.kev, self.flow) = life.look(&self.plasma);
        self.time_s += span_s;
        known
    }

    /// What is in the plasma.
    pub fn contents(&self) -> &Contents {
        &self.plasma.contents
    }

    /// Reactions a second.
    pub fn reactions_per_s(&self) -> f64 {
        self.flow.fusion_w / Reaction::DeuteriumTritium.energy_j()
    }
}

/// The mass of deuterium, tritium and helium in the plasma since it started, evenly in time and never
/// more than [`REACTOR_HISTORY_POINTS`]: once full, every other is dropped.
#[derive(Clone, Debug, PartialEq)]
pub struct MassHistory {
    points: Vec<(f64, [f64; 3])>,
    every_s: f64,
}

impl Default for MassHistory {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            every_s: REACTOR_HISTORY_EVERY_S,
        }
    }
}

impl MassHistory {
    /// Remember `burn` as it is now, if it is time to.
    pub fn note(&mut self, burn: &Burn) {
        if let Some((last, _)) = self.points.last() {
            if burn.time_s < last + self.every_s {
                return;
            }
        }
        if self.points.len() >= REACTOR_HISTORY_POINTS {
            let mut keep = false;
            self.points.retain(|_| {
                keep = !keep;
                keep
            });
            self.every_s *= 2.0;
        }
        self.points.push((burn.time_s, burn.contents().masses_kg()));
    }

    /// The time, and the kilograms of deuterium, tritium and helium then.
    pub fn points(&self) -> &[(f64, [f64; 3])] {
        &self.points
    }
}

/// How many deuterium, tritium and helium ions to draw of `contents`, with room for `room` of each, and how
/// many each stands for: `each`, or more if there is not the room.
pub fn ions_drawn(contents: &Contents, each: f64, room: [u32; 3]) -> ([u32; 3], f64) {
    let there = [contents.deuterium, contents.tritium, contents.helium];
    let each = there
        .iter()
        .zip(room)
        .map(|(ions, room)| ions / f64::from(room.max(1)))
        .fold(each, f64::max);
    (there.map(|ions| (ions / each).round() as u32), each)
}

/// The field that holds the plasma at one pressure, and what is worked out from it.
#[derive(Clone, Debug)]
pub struct HeldPlasma {
    /// The field.
    pub equilibrium: Equilibrium,
    /// The mean pressure it holds.
    pub pressure_pa: f64,
    /// The field, for the ions.
    pub table: FieldTable,
    /// Where the fuel belongs.
    pub fuel: Vec<Birth>,
    /// Field lines, `[x, y, z]` along each, and how far out each is.
    pub lines: Vec<(f64, Vec<[f64; 3]>)>,
    /// Surfaces from near the axis to the edge, as normalised flux.
    pub levels: Vec<f64>,
    /// The share of the volume inside each.
    pub inside: Vec<f64>,
    /// Each as `(R, Z)` points round it.
    pub surfaces: Vec<Vec<(f64, f64)>>,
    /// Where the fuel fuses, at the temperature this was made for.
    pub reactions: Vec<Birth>,
    /// The safety factor of the surface with 95% of the flux inside, the usual measure of the edge.
    pub q95: f64,
    /// Ways from the plasma's edge to the pumps.
    pub exhaust: Vec<Path>,
    /// Ways from the gas valves to the pumps.
    pub gas: Vec<Path>,
    /// The two legs from the X-point to the plates, `(R, Z)`, the inner first.
    pub legs: [Vec<(f64, f64)>; 2],
}

impl HeldPlasma {
    /// The share of the volume inside the surface at `level`, by [`inside`](Self::inside).
    pub fn inside_at(&self, level: f64) -> f64 {
        let k = self.levels.partition_point(|&l| l < level);
        let node = |k: usize| {
            if k == 0 {
                (0.0, 0.0)
            } else {
                (self.levels[k - 1], self.inside[k - 1].min(1.0))
            }
        };
        if k == self.levels.len() {
            return 1.0;
        }
        let ((l0, x0), (l1, x1)) = (node(k), node(k + 1));
        x0 + (x1 - x0) * (level - l0) / (l1 - l0)
    }
}

/// The field of `discharge`'s machine in balance with its plasma at `kev`. Takes most of a second: do it off
/// the frame.
///
/// # Errors
///
/// If the current cannot hold that pressure.
pub fn hold(discharge: &Discharge, kev: f64) -> Result<HeldPlasma, String> {
    let (machine, pressure_pa) = (discharge.machine, discharge.mean_pressure_pa(kev));
    let equilibrium = Equilibrium::with_mean_pressure(machine, pressure_pa).ok_or_else(|| {
        format!(
            "a current of {:.1} MA cannot hold a plasma at {:.0} kPa: a real one would be lost",
            machine.current_a * 1.0e-6,
            pressure_pa * 1.0e-3
        )
    })?;
    let table = FieldTable::new(&equilibrium, REACTOR_MARGIN * machine.minor_radius_m);
    let fuel = births(&equilibrium, REACTOR_BIRTHS, |x| {
        discharge.fuel_density_at_m3(x)
    });
    let reactions = births(&equilibrium, REACTOR_BIRTHS, |x| {
        fusion_at(discharge, kev, x)
    });
    // Evenly far apart: the flux goes as the square of the way out.
    let levels: Vec<f64> = (1..=REACTOR_SURFACES)
        .map(|k| (k as f64 / REACTOR_SURFACES as f64).powi(2))
        .collect();
    let inside = volume_inside(&equilibrium, &levels);
    let surfaces = levels
        .iter()
        .map(|&level| equilibrium.surface_m(level, REACTOR_SURFACE_POINTS))
        .collect::<Option<Vec<_>>>()
        .ok_or("the plasma's surfaces are not closed")?;
    let q95 = equilibrium
        .safety_factor(0.95)
        .ok_or("the plasma has no edge to follow")?;
    let mut lines = Vec::new();
    for (level, count) in REACTOR_FIELD_LINES {
        let start = equilibrium
            .surface_m(level, 4)
            .ok_or("the plasma's surfaces are not closed")?[0];
        // Once round the ring and a little under half again, whatever the machine's size.
        let step_m = REACTOR_LINE_TURNS * std::f64::consts::TAU * machine.major_radius_m
            / (REACTOR_LINE_POINTS - 1) as f64;
        for k in 0..count {
            let around = std::f64::consts::TAU * k as f64 / count as f64;
            let line = equilibrium.field_line_m(start, around, step_m, REACTOR_LINE_POINTS);
            lines.push((level, line.iter().map(|p| p.to_array()).collect()));
        }
    }
    let (exhaust, gas) = (exhaust_paths(&equilibrium), gas_paths(&equilibrium));
    let legs = legs_m(&equilibrium);
    Ok(HeldPlasma {
        exhaust,
        gas,
        legs,
        equilibrium,
        pressure_pa,
        table,
        fuel,
        lines,
        levels,
        inside,
        surfaces,
        reactions,
        q95,
    })
}

/// Where `species` of the fuel is born, and the spread of its speed there along each axis, in a plasma
/// of average temperature `kev`.
pub fn fuel_births(
    held: &HeldPlasma,
    discharge: &Discharge,
    species: Species,
    kev: f64,
) -> Vec<[f32; 3]> {
    held.fuel
        .iter()
        .map(|b| {
            let here = discharge.temperature_at_kev(kev, b.inside);
            let spread = (here * JOULES_PER_KEV / species.mass_kg).sqrt();
            [b.r_m, b.z_m, spread].map(|v| v as f32)
        })
        .collect()
}

/// How much is fused where `inside` of the volume is further in, in no unit: against elsewhere, whatever
/// the mix of the fuel.
pub fn fusion_at(discharge: &Discharge, kev: f64, inside: f64) -> f64 {
    let here = discharge.temperature_at_kev(kev, inside);
    let reactivity = Reaction::DeuteriumTritium
        .reactivity_m3_s(here)
        .unwrap_or(0.0);
    (discharge.fuel_density_at_m3(inside) * 1.0e-20).powi(2) * reactivity * 1.0e22
}

/// `places`, each with `speed_m_s`.
pub fn at_speed(places: &[Birth], speed_m_s: f64) -> Vec<[f32; 3]> {
    places
        .iter()
        .map(|b| [b.r_m, b.z_m, speed_m_s].map(|v| v as f32))
        .collect()
}

/// The speeds of the helium nucleus and the neutron that deuterium and tritium make.
pub fn product_speeds_m_s() -> [f64; 2] {
    use crate::physics_utils::plasma::constants::{ALPHA, NEUTRON};
    let (alpha, neutron) = Reaction::DeuteriumTritium.product_energies_kev();
    [(ALPHA, alpha), (NEUTRON, neutron)]
        .map(|(species, kev)| orbit::speed_m_s(species, kev * JOULES_PER_KEV))
}

/// `quantity` in the plasma's middle and on each of [`HeldPlasma::surfaces`], over its most; the fuel's
/// density over `full_m3`, so it fades as the fuel goes.
pub fn section_values(
    held: &HeldPlasma,
    discharge: &Discharge,
    kev: f64,
    quantity: SectionQuantity,
    full_m3: f64,
) -> Vec<f64> {
    let at = |x: f64| match quantity {
        SectionQuantity::Temperature => discharge.temperature_at_kev(kev, x),
        SectionQuantity::Density => discharge.fuel_density_at_m3(x),
        SectionQuantity::Fusion => fusion_at(discharge, kev, x),
    };
    let most = match quantity {
        SectionQuantity::Density => full_m3,
        SectionQuantity::Temperature | SectionQuantity::Fusion => at(0.0),
    }
    .max(f64::MIN_POSITIVE);
    std::iter::once(&0.0)
        .chain(&held.inside)
        .map(|x| at(x.min(1.0)) / most)
        .collect()
}

/// Whether the gas under the divertor presses more than a real plasma's edge would bear, and by how much.
pub fn choked(life: &Lifecycle, gas: &Contents) -> Option<String> {
    let pressure = life.exhaust.pressure_pa(gas);
    (pressure > REACTOR_PRESSURE_CAUTION_PA).then(|| {
        format!(
            "{pressure:.0} Pa under the divertor: over some {REACTOR_PRESSURE_CAUTION_PA} Pa a real plasma's \
             edge would be choked with gas."
        )
    })
}

/// What the plasma is near or past that would end a real one. None of it is simulated.
pub fn cautions(
    settings: &ReactorSettings,
    held: &HeldPlasma,
    discharge: &Discharge,
    kev: f64,
) -> Vec<String> {
    let mut said = Vec::new();
    if discharge.electron_density_m3 < REACTOR_GONE * settings.density_e20 * 1.0e20 {
        said.push("The plasma has all but gone: it needs fuel.".into());
    }
    let machine = settings.tokamak();
    let crowded = discharge.line_density_m3() / machine.greenwald_density_m3();
    if crowded > 1.0 {
        said.push(format!(
            "{crowded:.2} of Greenwald's density limit: a real plasma would cool at its edge and end."
        ));
    }
    let beta = normalised_beta(settings, discharge, kev);
    if beta > REACTOR_BETA_CAUTION {
        said.push(format!(
            "Normalised beta {beta:.1}: above about {REACTOR_BETA_CAUTION} a real plasma tends to break up."
        ));
    }
    if held.q95 < REACTOR_Q_CAUTION {
        said.push(format!(
            "Edge safety factor {:.1}: below {REACTOR_Q_CAUTION} a real plasma kinks and ends.",
            held.q95
        ));
    }
    said
}

/// The plasma's normalised beta at `kev`.
pub fn normalised_beta(settings: &ReactorSettings, discharge: &Discharge, kev: f64) -> f64 {
    let magnetic = settings.field_t.powi(2)
        / (2.0 * crate::physics_utils::plasma::constants::VACUUM_PERMEABILITY);
    settings
        .tokamak()
        .normalised_beta(discharge.mean_pressure_pa(kev) / magnetic)
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/reactor_tests.rs"]
mod tests;
