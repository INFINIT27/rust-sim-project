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
//! [`History`] remembers what it did, and [`super::pulse`] runs it from beginning to end. `render::reactor` runs and draws them.

use crate::physics_utils::plasma::constants::{
    BOLTZMANN_J_K, ITER, JOULES_PER_KEV, LONG_LEG, ROUTE_SALT, SPARC,
};
use crate::physics_utils::plasma::disruption::{Disruption, Limit};
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::physics_utils::plasma::fusion::Reaction;
use crate::physics_utils::plasma::instabilities::{Burst, Bursts, Core, Sawteeth};
use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::orbit::{self, Species};
use crate::physics_utils::plasma::particles::{
    gas_atoms_per_s, Contents, Edge, Exhaust, Lifecycle, Plasma, Supply, Tally, Torque,
};
use crate::physics_utils::plasma::pellet::Pellet;
use crate::physics_utils::plasma::plant::{Plant, Yield};
use crate::physics_utils::plasma::power::{Discharge, Heat, Mode, PowerFlow};
use crate::physics_utils::plasma::tables::{births, volume_inside, Birth, FieldTable};
use crate::projects::fluids::constants::*;
use crate::projects::fluids::hybrid;
use crate::projects::fluids::reactor_design::own_needs_w;
use crate::projects::fluids::reactor_flow::{exhaust_paths, gas_paths, legs_m, vessel_scale, Path};
use crate::projects::fluids::stellarator;

/// How well something that heats a plasma drives its current.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drives {
    /// As published for the machine, in `10²⁰ A/(W m²)`.
    Known(f64),
    /// As lower hybrid waves of [`REACTOR_WAVES_HZ`] do in the plasma at hand.
    LowerHybrid,
}

impl Drives {
    /// In `A/(W m²)`, in `discharge`.
    pub fn a_w_m2(self, discharge: &Discharge) -> f64 {
        match self {
            Self::Known(e20) => e20 * 1.0e20,
            Self::LowerHybrid => discharge.waves_drive_a_w_m2(REACTOR_WAVES_HZ),
        }
    }
}

/// Which tokamak.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReactorMachine {
    /// ITER.
    #[default]
    Iter,
    /// SPARC.
    Sparc,
    /// Our own first design, to burn without end ([`REACTOR_OWN`]). Kept as it is, for later ones to be held against.
    Own,
    /// Our second, which is to feed the grid too ([`REACTOR_LARGE`]).
    Large,
    /// Our third, larger again ([`REACTOR_LARGEST`]).
    Largest,
    /// Our fourth, larger round and slimmer ([`REACTOR_SLIM`]).
    Slim,
    /// The fourth with main coils bent along the ring, which twist its field beside its current ([`REACTOR_HYBRID`]).
    Hybrid,
    /// Our stellarator, whose bent coils twist its field with no current in its plasma ([`REACTOR_STELLARATOR`]).
    Stellarator,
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
    /// How well the plasma holds its heat, over the usual.
    pub confinement: f64,
    /// Whether the heating is aimed to drive the current too.
    pub drives_current: bool,
    /// How big its cooling towers are, over those it is built with.
    pub cooling: f64,
}

/// What carries a machine's heat away: towers that release so much at once, and a basin of water that what is over warms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cooling {
    /// The most heat the towers release.
    pub towers_w: f64,
    /// The heat the basin takes before its water is too warm to cool with.
    pub holds_j: f64,
    /// The heat to carry away with no fusion.
    pub idle_w: f64,
    /// And for each watt of fusion.
    pub each_w: f64,
}

impl Cooling {
    /// The heat that warms the basin at `fusion_w`; negative, and it cools.
    pub fn over_w(&self, fusion_w: f64) -> f64 {
        self.idle_w + self.each_w * fusion_w - self.towers_w
    }

    /// The fusion power that can be cooled for as long as wanted.
    pub fn steady_w(&self) -> f64 {
        ((self.towers_w - self.idle_w) / self.each_w).max(0.0)
    }

    /// How long the basin lasts at `fusion_w` with `warmed_j` in it. `None`: for as long as wanted.
    pub fn lasts_s(&self, fusion_w: f64, warmed_j: f64) -> Option<f64> {
        let over_w = self.over_w(fusion_w);
        (over_w > 0.0).then(|| (self.holds_j - warmed_j).max(0.0) / over_w)
    }
}

/// What a machine is run for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scenario {
    /// The most fusion: all the current, pushed by the coil, which is soon used up.
    #[default]
    Power,
    /// A long pulse: less current, some of it driven by the heating.
    Long,
    /// The longest: less still, most of it driven by the plasma itself and by heating the machine is not built with.
    Longest,
}

impl Scenario {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Power, Self::Long, Self::Longest];

    /// Its name in `reactor.toml`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Power => "power",
            Self::Long => "long",
            Self::Longest => "longest",
        }
    }

    /// The one `reactor.toml`'s `key` names.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }

    /// Its name for the menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::Power => "Full power",
            Self::Long => "Long pulse",
            Self::Longest => "Longest pulse",
        }
    }
}

impl ReactorMachine {
    /// All of them.
    pub const ALL: [Self; 8] = [
        Self::Iter,
        Self::Sparc,
        Self::Own,
        Self::Large,
        Self::Largest,
        Self::Slim,
        Self::Hybrid,
        Self::Stellarator,
    ];

    /// Those that are tokamaks: all but the stellarator, which has no current and is run by [`stellarator_run`](crate::projects::fluids::stellarator_run).
    pub const TOKAMAKS: [Self; 7] = [
        Self::Iter,
        Self::Sparc,
        Self::Own,
        Self::Large,
        Self::Largest,
        Self::Slim,
        Self::Hybrid,
    ];

    /// Whether it is a stellarator.
    pub fn is_stellarator(self) -> bool {
        self == Self::Stellarator
    }

    /// Whether it is a design of our own.
    pub fn is_ours(self) -> bool {
        !matches!(self, Self::Iter | Self::Sparc)
    }

    /// Its name in `reactor.toml`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Iter => "iter",
            Self::Sparc => "sparc",
            Self::Own => "own",
            Self::Large => "own_large",
            Self::Largest => "own_largest",
            Self::Slim => "own_slim",
            Self::Hybrid => "own_hybrid",
            Self::Stellarator => "own_stellarator",
        }
    }

    /// The machine `reactor.toml`'s `key` names.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.key() == key)
    }

    /// Its name. Ours are the **Perenna** series, after Anna Perenna, a Roman goddess of the ring of the year whose name is read as everlasting: rings made to burn without end. The number is how far in metres its
    /// plasma's middle is from the axis; of those of `13 m`, `T` is the tokamak, `H` the hybrid and `S` the stellarator. Their keys are older than their names.
    pub fn label(self) -> &'static str {
        match self {
            Self::Iter => "ITER",
            Self::Sparc => "SPARC",
            Self::Own => "Perenna 7",
            Self::Large => "Perenna 10",
            Self::Largest => "Perenna 12",
            Self::Slim => "Perenna 13-T",
            Self::Hybrid => "Perenna 13-H",
            Self::Stellarator => "Perenna 13-S",
        }
    }

    /// The machine, as published if it is.
    pub fn tokamak(self) -> Tokamak {
        match self {
            Self::Iter => ITER,
            Self::Sparc => SPARC,
            Self::Own => REACTOR_OWN,
            Self::Large => REACTOR_LARGE,
            Self::Largest => REACTOR_LARGEST,
            Self::Slim => REACTOR_SLIM,
            Self::Hybrid => REACTOR_HYBRID,
            Self::Stellarator => REACTOR_STELLARATOR,
        }
    }

    /// How it is run as shipped.
    pub fn operation(self) -> Operation {
        let machine = self.tokamak();
        let ((density_e20, heating_mw), (pellet_mm3, pellets_per_s, gas_pa_m3_s)) = match self {
            Self::Iter => (REACTOR_ITER_RUN, REACTOR_ITER_FUEL),
            Self::Sparc => (REACTOR_SPARC_RUN, REACTOR_SPARC_FUEL),
            Self::Own => (REACTOR_OWN_RUN, REACTOR_OWN_FUEL),
            Self::Large => (REACTOR_LARGE_RUN, REACTOR_LARGE_FUEL),
            Self::Largest => (REACTOR_LARGEST_RUN, REACTOR_LARGEST_FUEL),
            // As many ions and as much surface as the third, to a hundredth.
            Self::Slim => (REACTOR_SLIM_RUN, REACTOR_LARGEST_FUEL),
            Self::Hybrid => (REACTOR_HYBRID_RUN, REACTOR_LARGEST_FUEL),
            Self::Stellarator => (REACTOR_STELLARATOR_RUN, REACTOR_STELLARATOR_FUEL),
        };
        Operation {
            field_t: machine.field_t,
            current_ma: machine.current_a * 1.0e-6,
            density_e20,
            heating_mw,
            pellet_mm3,
            pellets_per_s,
            gas_pa_m3_s,
            confinement: 1.0,
            drives_current: self.is_ours() && !self.is_stellarator(),
            cooling: match self {
                Self::Own => REACTOR_OWN_COOLING,
                Self::Large => REACTOR_LARGE_COOLING,
                Self::Largest | Self::Slim | Self::Hybrid => REACTOR_LARGEST_COOLING,
                Self::Stellarator => REACTOR_STELLARATOR_COOLING,
                Self::Iter | Self::Sparc => 1.0,
            },
        }
    }

    /// How it is run in `scenario`: its own [`operation`](Self::operation), or with less current and what else a longer pulse takes. Ours is
    /// made for the longest there is, and has one way only.
    pub fn run_in(self, scenario: Scenario) -> Operation {
        let (runs, coolings) = match self {
            Self::Iter => (REACTOR_ITER_LONG_RUNS, REACTOR_ITER_LONG_COOLING),
            Self::Sparc => (REACTOR_SPARC_LONG_RUNS, [1.0; 2]),
            Self::Own
            | Self::Large
            | Self::Largest
            | Self::Slim
            | Self::Hybrid
            | Self::Stellarator => return self.operation(),
        };
        let ([current_ma, confinement, density_e20, heating_mw], cooling) = match scenario {
            Scenario::Power => return self.operation(),
            Scenario::Long => (runs[0], coolings[0]),
            Scenario::Longest => (runs[1], coolings[1]),
        };
        Operation {
            current_ma,
            confinement,
            density_e20,
            heating_mw,
            drives_current: true,
            cooling,
            ..self.operation()
        }
    }

    /// What heats it from outside in `scenario`, in the order it is turned on: megawatts, and how well each drives current.
    pub fn drivers(self, scenario: Scenario) -> &'static [(f64, Drives)] {
        match (self, scenario) {
            (Self::Iter, Scenario::Longest) => REACTOR_ITER_MORE_DRIVERS,
            (Self::Iter, _) => REACTOR_ITER_DRIVERS,
            (Self::Sparc, Scenario::Power) => REACTOR_SPARC_DRIVERS,
            (Self::Sparc, _) => REACTOR_SPARC_MORE_DRIVERS,
            // The stellarator has as much, but there is no current for it to drive.
            (Self::Largest | Self::Slim | Self::Hybrid | Self::Stellarator, _) => {
                REACTOR_LARGEST_DRIVERS
            }
            (Self::Own | Self::Large, _) => REACTOR_OWN_DRIVERS,
        }
    }

    /// The flux its coils can give a pulse (none in the stellarator, which has no solenoid; our first, no more than ITER's, though there is room for a larger solenoid), and what of it is gone before there is a plasma to speak of, in webers.
    pub fn flux_wb(self) -> (f64, f64) {
        match self {
            Self::Largest => REACTOR_LARGEST_FLUX_WB,
            Self::Slim | Self::Hybrid => REACTOR_SLIM_FLUX_WB,
            Self::Large => REACTOR_LARGE_FLUX_WB,
            Self::Iter | Self::Own => REACTOR_ITER_FLUX_WB,
            Self::Sparc => REACTOR_SPARC_FLUX_WB,
            Self::Stellarator => (0.0, 0.0),
        }
    }

    /// How fast its current is brought up, and down, in megaamperes a second.
    pub fn ramps_ma_s(self) -> (f64, f64) {
        match self {
            Self::Sparc => REACTOR_SPARC_RAMPS_MA_S,
            _ => REACTOR_ITER_RAMPS_MA_S,
        }
    }

    /// How long its current takes to die when its plasma is ended on purpose, in seconds.
    pub fn mitigated_s(self) -> f64 {
        match self {
            Self::Sparc => REACTOR_SPARC_MITIGATED_S,
            _ => REACTOR_ITER_MITIGATED_S,
        }
    }

    /// The plant it would be.
    pub fn plant(self) -> Plant {
        match self {
            Self::Iter => REACTOR_ITER_PLANT,
            Self::Sparc => REACTOR_SPARC_PLANT,
            Self::Stellarator => stellarator::plant(),
            Self::Own | Self::Large | Self::Largest | Self::Slim | Self::Hybrid => Plant {
                turbine: ROUTE_SALT.efficiency(0.0).unwrap_or_default(),
                breeding: if self.tokamak().leg == LONG_LEG {
                    REACTOR_LEG_BREEDS
                } else {
                    REACTOR_OWN_PLANT.breeding
                },
                own_w: Some(own_needs_w(&self.tokamak())),
                ..REACTOR_OWN_PLANT
            },
        }
    }

    /// All the heating it has in `scenario`, in megawatts.
    pub fn installed_mw(self, scenario: Scenario) -> f64 {
        self.drivers(scenario).iter().map(|&(mw, _)| mw).sum()
    }

    /// The crashes of its core, in a plasma whose edge has a safety factor of `edge_q` when it is run as shipped.
    pub fn sawteeth(self, edge_q: f64) -> Sawteeth {
        let (period_s, inversion) = match self {
            Self::Sparc => REACTOR_SPARC_SAWTEETH,
            _ => REACTOR_ITER_SAWTEETH,
        };
        Sawteeth {
            period_s,
            inversion_q: inversion * edge_q,
        }
    }

    /// The most heat a burst of its edge may take for its divertor to last. SPARC's was not found: it is ITER's, for a divertor
    /// as much shorter round.
    pub fn controlled_j(self) -> f64 {
        REACTOR_BURST_BEARS.0 * vessel_scale(&self.tokamak())
    }

    /// What turns its plasma. Only ITER has beams to.
    pub fn torque(self) -> Torque {
        match self {
            Self::Iter => REACTOR_TORQUE,
            _ => Torque {
                beams_nm_w: 0.0,
                ..REACTOR_TORQUE
            },
        }
    }
}

/// Which mode the plasma is let be in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EdgeChoice {
    /// The one its heating is enough for.
    #[default]
    Auto,
    /// H-mode, whatever its heating.
    High,
    /// L-mode, whatever its heating.
    Low,
}

impl EdgeChoice {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Auto, Self::High, Self::Low];

    /// Its name in `reactor.toml`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::High => "high",
            Self::Low => "low",
        }
    }

    /// The choice `reactor.toml`'s `key` names.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.key() == key)
    }

    /// Its name for the menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "By its heating",
            Self::High => "Always H-mode",
            Self::Low => "Always L-mode",
        }
    }

    /// What that is to the plasma.
    pub fn edge(self) -> Edge {
        match self {
            Self::Auto => Edge::Follows,
            Self::High => Edge::Kept(Mode::High),
            Self::Low => Edge::Kept(Mode::Low),
        }
    }
}

/// What the plasma's edge does with the heat it holds back in H-mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BurstChoice {
    /// It lets it seep out.
    None,
    /// It is made to burst often, so that each is small enough for the divertor: what ITER plans.
    #[default]
    Controlled,
    /// It bursts when it will.
    Natural,
}

impl BurstChoice {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::None, Self::Controlled, Self::Natural];

    /// Its name in `reactor.toml`.
    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Controlled => "controlled",
            Self::Natural => "natural",
        }
    }

    /// The choice `reactor.toml`'s `key` names.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.key() == key)
    }

    /// Its name for the menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Controlled => "Small, set off early",
            Self::Natural => "Left to themselves",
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

/// What the panel with the cut through the machine shows: one of its pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CutPage {
    /// How hot each part is.
    #[default]
    Temperature,
    /// What presses on it.
    Pressure,
    /// How hard its steel is strained.
    Stress,
    /// How strong the magnetic field is in it.
    Field,
}

impl CutPage {
    /// All of them, as their icons stand.
    pub const ALL: [Self; 4] = [Self::Temperature, Self::Pressure, Self::Stress, Self::Field];

    /// Its name in `reactor.toml`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Temperature => "temperature",
            Self::Pressure => "pressure",
            Self::Stress => "stress",
            Self::Field => "field",
        }
    }

    /// The page `reactor.toml`'s `key` names.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|page| page.key() == key)
    }

    /// Its name for the menu and the panel.
    pub fn label(self) -> &'static str {
        match self {
            Self::Temperature => "Temperature",
            Self::Pressure => "Pressure",
            Self::Stress => "Stress",
            Self::Field => "Magnetic field",
        }
    }
}

/// The reactor, how it is run, and what is drawn: `config/reactor.toml`.
#[derive(Clone, Debug, PartialEq)]
pub struct ReactorSettings {
    /// The machine.
    pub machine: ReactorMachine,
    /// What it is run for. Choosing one sets how it is run ([`with_scenario`](Self::with_scenario)).
    pub scenario: Scenario,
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
    /// Whether the heating is aimed to drive the current too, which spares the coils' flux.
    pub drives_current: bool,
    /// How well it does, over what is reckoned or published. `0`: it only heats.
    pub wave_drive: f64,
    /// How big the cooling towers are, over those the machine is built with.
    pub cooling: f64,
    /// Which of its two modes it is in.
    pub edge: EdgeChoice,
    /// The bursts of its edge.
    pub bursts: BurstChoice,
    /// Whether its core crashes every so often.
    pub sawteeth: bool,
    /// Whether it is run as a pulse, its current up from little and down again, or at full current for as long as wanted. For the
    /// next start.
    pub pulse: bool,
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
    /// Whether the field its coils make is.
    pub show_magnetic_field: bool,
    /// Whether the plasma's glow is.
    pub show_glow: bool,
    /// Whether the vessel and the coils are.
    pub show_machine: bool,
    /// Whether the panel with the cut through the whole machine is.
    pub show_cutaway: bool,
    /// Which of its pages.
    pub cut_page: CutPage,
    /// Whether the water that cools the machine is.
    pub show_water: bool,
    /// Whether a plasma past a limit is lost, and not only cautioned about.
    pub disruptions: bool,
    /// Whether the machine is guarded against that: see [`protection`](super::protection). Only where a plasma can be lost.
    pub protection: bool,
    /// Whether the machine is drawn cut open, or whole.
    pub cut_open: bool,
    /// Whether the coloured cut through the plasma is, where the machine is cut open.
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
            scenario: Scenario::Power,
            field_t: run.field_t,
            current_ma: run.current_ma,
            density_e20: run.density_e20,
            heating_mw: run.heating_mw,
            pellet_mm3: run.pellet_mm3,
            pellets_per_s: run.pellets_per_s,
            tritium_share: 0.5,
            gas_pa_m3_s: run.gas_pa_m3_s,
            pumping: 1.0,
            wave_drive: 1.0,
            confinement: run.confinement,
            drives_current: run.drives_current,
            cooling: run.cooling,
            edge: EdgeChoice::Auto,
            bursts: BurstChoice::Controlled,
            sawteeth: true,
            pulse: true,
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
            show_magnetic_field: false,
            show_glow: true,
            show_machine: true,
            show_cutaway: true,
            cut_page: CutPage::Temperature,
            show_water: true,
            disruptions: true,
            protection: true,
            cut_open: true,
            show_section: true,
            section: SectionQuantity::Temperature,
            camera_speed_m_s: REACTOR_CAMERA_SPEED_M_S,
        }
    }
}

impl ReactorSettings {
    /// With `machine`, run as it is in the scenario chosen.
    pub fn with_machine(mut self, machine: ReactorMachine) -> Self {
        self.machine = machine;
        self.run_as_chosen()
    }

    /// With the machine run as it is in `scenario`.
    pub fn with_scenario(mut self, scenario: Scenario) -> Self {
        self.scenario = scenario;
        self.run_as_chosen()
    }

    /// With all that the machine and the scenario set.
    fn run_as_chosen(self) -> Self {
        let run = self.machine.run_in(self.scenario);
        self.with_operation(run)
    }

    /// How it is run.
    pub fn operation(&self) -> Operation {
        Operation {
            field_t: self.field_t,
            current_ma: self.current_ma,
            density_e20: self.density_e20,
            heating_mw: self.heating_mw,
            pellet_mm3: self.pellet_mm3,
            pellets_per_s: self.pellets_per_s,
            gas_pa_m3_s: self.gas_pa_m3_s,
            confinement: self.confinement,
            drives_current: self.drives_current,
            cooling: self.cooling,
        }
    }

    /// Run as `run`.
    pub fn with_operation(mut self, run: Operation) -> Self {
        self.field_t = run.field_t;
        self.current_ma = run.current_ma;
        self.density_e20 = run.density_e20;
        self.heating_mw = run.heating_mw;
        self.pellet_mm3 = run.pellet_mm3;
        self.pellets_per_s = run.pellets_per_s;
        self.gas_pa_m3_s = run.gas_pa_m3_s;
        self.confinement = run.confinement;
        self.drives_current = run.drives_current;
        self.cooling = run.cooling;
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
        if !self.machine.is_stellarator() {
            within("current_ma", self.current_ma, 0.5, 30.0)?;
        }
        within("density_e20", self.density_e20, 0.05, 10.0)?;
        within("heating_mw", self.heating_mw, 0.0, 200.0)?;
        within("pellet_mm3", self.pellet_mm3, 0.1, 1000.0)?;
        within("pellets_per_s", self.pellets_per_s, 0.0, 50.0)?;
        within("gas_pa_m3_s", self.gas_pa_m3_s, 0.0, 1000.0)?;
        within("pumping", self.pumping, 0.0, 10.0)?;
        within("wave_drive", self.wave_drive, 0.0, 2.0)?;
        within("tritium_share", self.tritium_share, 0.0, 1.0)?;
        within("confinement", self.confinement, 0.1, 3.0)?;
        within("cooling", self.cooling, 0.1, 10.0)?;
        within("start_kev", self.start_kev, REACTOR_COLDEST_KEV, 20.0)?;
        within("start_fill", self.start_fill, 0.02, 1.0)?;
        within("discharge_pace", self.discharge_pace, 0.0, 200.0)?;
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

    /// The machine with the field and the current asked for. A stellarator has none, whatever is asked for.
    pub fn tokamak(&self) -> Tokamak {
        Tokamak {
            field_t: self.field_t,
            current_a: if self.machine.is_stellarator() {
                0.0
            } else {
                self.current_ma * 1.0e6
            },
            ..self.machine.tokamak()
        }
    }

    /// What carries its heat away, where that is known.
    pub fn cooling_plant(&self) -> Option<Cooling> {
        (self.machine != ReactorMachine::Sparc).then_some(Cooling {
            towers_w: self.cooling * REACTOR_ITER_COOLING.towers_w,
            ..REACTOR_ITER_COOLING
        })
    }

    /// What the heating pushes `discharge`'s current with ([`Discharge::pushed_a_m2`]): each kind there is, till all that is asked for is used.
    fn pushed_a_m2(&self, discharge: &Discharge) -> f64 {
        if !self.drives_current || self.machine.is_stellarator() {
            return 0.0;
        }
        let mut left_mw = self.heating_mw;
        let mut pushed = 0.0;
        for &(mw, drives) in self.machine.drivers(self.scenario) {
            let used_mw = left_mw.min(mw);
            left_mw -= used_mw;
            pushed += 1.0e6 * drives.a_w_m2(discharge) * used_mw;
        }
        self.wave_drive * pushed
    }

    /// The discharge these make in a plasma of `volume_m3` at the density asked for, with SPARC's published
    /// shares of fuel, helium and impurity: what [`Burn`] starts from, not what it comes to. The peaking
    /// of the profiles and what the impurities radiate are SPARC's too ([`REACTOR_PLASMA`]), for ITER as
    /// well: ITER's were not found in the open.
    pub fn discharge(&self, volume_m3: f64) -> Discharge {
        let discharge = Discharge {
            machine: self.tokamak(),
            volume_m3,
            electron_density_m3: self.density_e20 * 1.0e20,
            confinement_factor: self.confinement,
            ..REACTOR_PLASMA
        };
        Discharge {
            pushed_a_m2: self.pushed_a_m2(&discharge),
            ..discharge
        }
    }

    /// How a plasma of `volume_m3` run by these is filled, burns and empties. A stellarator's core does not crash, which takes a current; that its edge may burst is left out.
    pub fn lifecycle(&self, volume_m3: f64) -> Lifecycle {
        let bent = self.machine.is_stellarator();
        let usual_m3_s = REACTOR_PUMP_M3_S * vessel_scale(&self.machine.tokamak()).powi(2);
        let as_shipped = Discharge {
            machine: self.machine.tokamak(),
            ..self.discharge(volume_m3)
        };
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
            heats_ions: REACTOR_HEATS_IONS,
            torque: self.machine.torque(),
            edge: if bent {
                EdgeChoice::Low.edge()
            } else {
                self.edge.edge()
            },
            sawteeth: (self.sawteeth && !bent)
                .then(|| self.machine.sawteeth(as_shipped.edge_safety_factor())),
            bursts: match self.bursts {
                _ if bent => None,
                BurstChoice::None => None,
                BurstChoice::Controlled => Some(self.machine.controlled_j()),
                BurstChoice::Natural => Some(f64::INFINITY),
            }
            .map(|most_j| Bursts { most_j }),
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
    /// The ions' average temperature: what fuses.
    pub kev: f64,
    /// That, the electrons', and the energy of the helium still slowing down.
    pub heat: Heat,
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
    /// How long ago its core crashed.
    pub since_crash_s: f64,
    /// How long ago its edge burst.
    pub since_burst_s: f64,
    /// How long before that it did before; nothing before there have been two.
    pub between_bursts_s: f64,
    /// The last burst.
    pub last_burst: Burst,
    /// How long it has been past a limit.
    pub past_limit_s: f64,
    /// The heat in the cooling plant's basin since the start, over what it is with none.
    pub warmed_j: f64,
    /// Its end, once one has come.
    pub disruption: Option<Disruption>,
}

impl Burn {
    /// Starting at `kev`, with `fill` of the density asked for, all of it fuel. `None` if that is hotter
    /// than the reactivity is known for.
    pub fn new(life: &Lifecycle, fill: f64, kev: f64) -> Option<Self> {
        if kev > life.hottest_kev() {
            return None;
        }
        let plasma = life.plasma_at(life.fuel_for(fill * life.supply.wanted_m3), kev);
        let (discharge, heat, flow) = life.look(&plasma);
        Some(Self {
            plasma,
            discharge,
            kev: heat.ions_kev,
            heat,
            flow,
            tally: Tally::default(),
            time_s: 0.0,
            pellets: 0,
            since_pellet_s: f64::INFINITY,
            between_pellets_s: 0.0,
            // Half way between two, when its core is as usual.
            since_crash_s: life.sawteeth.map_or(0.0, |s| 0.5 * s.period_s),
            since_burst_s: f64::INFINITY,
            between_bursts_s: 0.0,
            last_burst: Burst::default(),
            past_limit_s: 0.0,
            warmed_j: 0.0,
            disruption: None,
        })
    }

    /// Pellets a second lately: by the last two, or how long there has been none.
    pub fn pellets_per_s(&self) -> f64 {
        if self.between_pellets_s > 0.0 && self.disruption.is_none() {
            1.0 / self.between_pellets_s.max(self.since_pellet_s)
        } else {
            0.0
        }
    }

    /// What `machine`'s plant makes and takes now, with `heating_w` from outside. `None` once the plasma is lost.
    pub fn yields(&self, machine: ReactorMachine, heating_w: f64) -> Option<Yield> {
        let burning = self.disruption.is_none();
        burning.then(|| machine.plant().yields(&self.flow, heating_w))
    }

    /// Bursts of its edge a second lately, as [`pellets_per_s`](Self::pellets_per_s).
    pub fn bursts_per_s(&self) -> f64 {
        if self.between_bursts_s > 0.0 && self.disruption.is_none() {
            1.0 / self.between_bursts_s.max(self.since_burst_s)
        } else {
            0.0
        }
    }

    /// The core's crash and the edge's burst, if either is due `step_s` after the last look.
    fn unsettle(&mut self, life: &Lifecycle, step_s: f64) {
        self.since_crash_s += step_s;
        if let Some(sawteeth) = life.sawteeth {
            if self.since_crash_s >= sawteeth.period_s {
                self.since_crash_s = 0.0;
            }
        }
        self.plasma = life.crashed(&self.plasma, self.since_crash_s);
        self.since_burst_s += step_s;
        if let Some((next, burst)) = life.burst(&self.plasma) {
            self.plasma = next;
            self.between_bursts_s = if self.since_burst_s.is_finite() {
                self.since_burst_s / f64::from(burst.count)
            } else {
                0.0
            };
            self.since_burst_s = 0.0;
            self.last_burst = burst;
        }
    }

    /// The longest step it can be moved by, with `heating_w` from outside: a share of the time its heat is held or, while it warms or cools quicker than
    /// that, of the time in which what it holds would double or be gone.
    fn longest_step_s(&self, heating_w: f64) -> f64 {
        let (least_s, most_s) = REACTOR_DISCHARGE_STEPS_S;
        let flow = &self.flow;
        let gains_w = heating_w + flow.from_helium_w() + flow.driving.ohmic_w
            - flow.leaked_w
            - flow.radiated_w;
        let changes_s = flow.thermal_j / gains_w.abs().max(1.0);
        (REACTOR_DISCHARGE_STEP * flow.confinement_s.min(changes_s)).clamp(least_s, most_s)
    }

    /// `span_s` later, with `heating_w` from outside. Never colder than [`REACTOR_COLDEST_KEV`]. `false` if
    /// it would be hotter than the reactivity is known for: its heat is held there, and the rest goes on. Once it
    /// disrupts it only comes apart, whatever is put in.
    pub fn advance(&mut self, life: &Lifecycle, heating_w: f64, span_s: f64) -> bool {
        if let Some(disruption) = self.disruption {
            self.come_apart(life, disruption, span_s);
            return true;
        }
        let steps = (span_s / self.longest_step_s(heating_w)).ceil().max(1.0);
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
            self.unsettle(life, step_s);
        }
        (self.discharge, self.heat, self.flow) = life.look(&self.plasma);
        self.kev = self.heat.ions_kev;
        self.time_s += span_s;
        known
    }

    /// Warm the basin of `plant` by what its towers do not carry away in `span_s` at the power of the moment, or cool it.
    pub fn soak(&mut self, plant: Option<Cooling>, span_s: f64) {
        if let Some(plant) = plant {
            let over_j = plant.over_w(self.flow.fusion_w) * span_s;
            self.warmed_j = (self.warmed_j + over_j).max(0.0);
        }
    }

    /// Count how long the plasma has been past `limit`, if it is past one, and have it disrupt after
    /// [`REACTOR_LIMIT_GRACE_S`].
    pub fn watch(&mut self, limit: Option<Limit>, span_s: f64) {
        let Some(limit) = limit else {
            self.past_limit_s = 0.0;
            return;
        };
        self.past_limit_s += span_s;
        if self.disruption.is_none() && self.past_limit_s > REACTOR_LIMIT_GRACE_S {
            let d = &self.discharge;
            self.disruption = Some(Disruption::new(limit, &d.machine, d.volume_m3, self.plasma));
        }
    }

    /// End it on purpose as it passes `limit`, so that its current takes `current_s` to go.
    pub fn mitigate(&mut self, limit: Limit, current_s: f64) {
        if self.disruption.is_none() {
            let d = &self.discharge;
            let lost = Disruption::new(limit, &d.machine, d.volume_m3, self.plasma);
            self.disruption = Some(lost.mitigated(current_s));
        }
    }

    /// Let what is left of it go, as at the end of a pulse: it comes apart as one that disrupts does.
    pub fn let_go(&mut self) {
        if self.disruption.is_none() {
            let d = &self.discharge;
            self.disruption = Some(Disruption::new(None, &d.machine, d.volume_m3, self.plasma));
        }
    }

    /// `span_s` more of `disruption`, the pellets and the gas shut off: the heat goes to the walls, and the ions after it, to be pumped away as gas.
    fn come_apart(&mut self, life: &Lifecycle, mut disruption: Disruption, span_s: f64) {
        disruption.since_s += span_s;
        let was = life.discharge_in(&disruption.from);
        let [electrons, ions] = was.heat_capacities_j_kev();
        let contents = disruption.contents();
        let [electrons_now, ions_now] = life.discharge_of(&contents).heat_capacities_j_kev();
        let kev = |heat_j: f64, holds: f64| disruption.kev(heat_j / holds);
        // All that has left it since it began, and what the pumps have taken of the gas in this step.
        let out = self.plasma.contents.plus(&contents.times(-1.0));
        let gas = self.plasma.gas.plus(&out);
        let drawn = -(-span_s * life.exhaust.speed_m3_s / life.exhaust.volume_m3).exp_m1();
        let pumped = gas.times(drawn);
        self.plasma = Plasma {
            contents,
            gas: gas.times(1.0 - drawn),
            electrons_j: kev(disruption.from.electrons_j, electrons) * electrons_now,
            ions_j: kev(disruption.from.ions_j, ions) * ions_now,
            fast_j: disruption.from.fast_j * disruption.heat_left(),
            spin_kg_m2_s: disruption.from.spin_kg_m2_s * contents.fuel()
                / disruption.from.contents.fuel().max(1.0),
            mode: Mode::Low,
            core: Core::default(),
            due_j: 0.0,
        };
        self.tally.pumped = self.tally.pumped.plus(&pumped);
        self.disruption = Some(disruption);
        (self.discharge, self.heat, self.flow) = life.look(&self.plasma);
        self.kev = self.heat.ions_kev;
        self.time_s += span_s;
    }

    /// How fast the ring turns, in radians a second.
    pub fn turning_rad_s(&self) -> f64 {
        self.plasma
            .turning_rad_s(self.discharge.machine.major_radius_m)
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

/// What a [`History`] keeps of one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// When.
    pub time_s: f64,
    /// The kilograms of deuterium, tritium and helium in the plasma.
    pub masses_kg: [f64; 3],
    /// The power fusion makes.
    pub fusion_w: f64,
    /// The power put in: from outside, and to drive the current.
    pub put_in_w: f64,
    /// Whether any of it was from outside.
    pub is_heated: bool,
    /// The temperature of the ions in the middle.
    pub ions_kev: f64,
    /// The electrons'.
    pub electrons_kev: f64,
    /// The plasma's current, in amperes.
    pub current_a: f64,
}

impl Moment {
    /// `burn` now, with `heating_w` from outside.
    pub fn of(burn: &Burn, heating_w: f64) -> Self {
        // Of a plasma let go or lost, nothing is driven or heated.
        let left = burn.disruption.map_or(1.0, |d| d.current_left());
        let put_in_w = if burn.disruption.is_some() {
            0.0
        } else {
            heating_w + burn.flow.driving.ohmic_w
        };
        Self {
            time_s: burn.time_s,
            masses_kg: burn.contents().masses_kg(),
            fusion_w: burn.flow.fusion_w,
            put_in_w,
            is_heated: burn.disruption.is_none() && heating_w > 0.0,
            ions_kev: burn.discharge.temperature_at_kev(burn.heat.ions_kev, 0.0),
            electrons_kev: burn
                .discharge
                .temperature_at_kev(burn.heat.electrons_kev, 0.0),
            current_a: left * burn.discharge.machine.current_a,
        }
    }

    /// `Q`: what fusion makes over what is put in. `0` with no heating from outside, when it says nothing: turned off, it would leap
    /// for the seconds the plasma takes to cool.
    pub fn gain(&self) -> f64 {
        if self.is_heated {
            self.fusion_w / self.put_in_w
        } else {
            0.0
        }
    }
}

/// The plasma since it started, evenly in time and never more than [`REACTOR_HISTORY_POINTS`] moments: once full, every
/// other is dropped.
#[derive(Clone, Debug, PartialEq)]
pub struct History {
    points: Vec<Moment>,
    every_s: f64,
}

impl Default for History {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            every_s: REACTOR_HISTORY_EVERY_S,
        }
    }
}

impl History {
    /// Remember `now`, if it is time to.
    pub fn note(&mut self, now: Moment) {
        if let Some(last) = self.points.last() {
            if now.time_s < last.time_s + self.every_s {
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
        self.points.push(now);
    }

    /// The moments, the first first.
    pub fn points(&self) -> &[Moment] {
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
    /// The edge's safety factor in `discharge`, whose field or current may have moved on since this was worked out: as one over the
    /// other.
    pub fn q95_in(&self, discharge: &Discharge) -> f64 {
        let (then, now) = (self.equilibrium.machine(), &discharge.machine);
        self.q95 * (now.field_t / then.field_t) * (then.current_a / now.current_a)
    }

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

/// The field of `discharge`'s machine in balance with its plasma, as hot as `heat`. Takes most of a second: do it off
/// the frame.
///
/// # Errors
///
/// If the current cannot hold that pressure.
pub fn hold(discharge: &Discharge, heat: impl Into<Heat>) -> Result<HeldPlasma, String> {
    let heat = heat.into();
    let (machine, pressure_pa) = (discharge.machine, discharge.mean_pressure_pa(heat));
    let equilibrium = Equilibrium::with_mean_pressure(machine, pressure_pa).ok_or_else(|| {
        format!(
            "a current of {:.1} MA cannot hold a plasma at {:.0} kPa: a real one would be lost",
            machine.current_a * 1.0e-6,
            pressure_pa * 1.0e-3
        )
    })?;
    let margin_m = REACTOR_MARGIN * machine.minor_radius_m;
    let table = if machine.is_hybrid() {
        hybrid::table(&equilibrium, margin_m, REACTOR_HYBRID_TABLE)
    } else {
        FieldTable::new(&equilibrium, margin_m)
    };
    let fuel = births(&equilibrium, REACTOR_BIRTHS, |x| {
        discharge.fuel_density_at_m3(x)
    });
    let reactions = births(&equilibrium, REACTOR_BIRTHS, |x| {
        fusion_at(discharge, heat.ions_kev, x)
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
    fused(
        discharge.fuel_density_at_m3(inside),
        discharge.temperature_at_kev(kev, inside),
    )
}

/// How much `fuel_m3` fuses at `kev`, in [`fusion_at`]'s measure.
fn fused(fuel_m3: f64, kev: f64) -> f64 {
    let reactivity = Reaction::DeuteriumTritium
        .reactivity_m3_s(kev)
        .unwrap_or(0.0);
    (fuel_m3 * 1.0e-20).powi(2) * reactivity * 1.0e22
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

/// `quantity` in the plasma's middle and on each of [`HeldPlasma::surfaces`], over fixed tops, so that it fades as the
/// plasma does: the temperature over [`REACTOR_HOTTEST_C`], the fuel's density over `full_m3`, and what fuses over
/// what that much fuel would, that hot.
pub fn section_values(
    held: &HeldPlasma,
    discharge: &Discharge,
    kev: f64,
    quantity: SectionQuantity,
    full_m3: f64,
) -> Vec<f64> {
    std::iter::once(&0.0)
        .chain(&held.inside)
        .map(|x| quantity_at(discharge, kev, quantity, full_m3, x.min(1.0)))
        .collect()
}

/// `quantity` where `inside` of the plasma is further in, over its top: as [`section_values`].
pub fn quantity_at(
    discharge: &Discharge,
    kev: f64,
    quantity: SectionQuantity,
    full_m3: f64,
    inside: f64,
) -> f64 {
    let here = match quantity {
        SectionQuantity::Temperature => discharge.temperature_at_kev(kev, inside),
        SectionQuantity::Density => discharge.fuel_density_at_m3(inside),
        SectionQuantity::Fusion => fusion_at(discharge, kev, inside),
    };
    let hottest_kev = REACTOR_HOTTEST_C * BOLTZMANN_J_K / JOULES_PER_KEV;
    let most = match quantity {
        SectionQuantity::Density => full_m3,
        SectionQuantity::Temperature => hottest_kev,
        SectionQuantity::Fusion => fused(full_m3, hottest_kev),
    }
    .max(f64::MIN_POSITIVE);
    here / most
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

/// The first of [`limits_passed`], if any: what ends it, by [`Burn::watch`].
pub fn limit_passed(
    settings: &ReactorSettings,
    held: &HeldPlasma,
    discharge: &Discharge,
    heat: impl Into<Heat>,
) -> Option<Limit> {
    let all = limits_passed(settings, held, discharge, heat);
    all.first().map(|&(limit, _)| limit)
}

/// Whether there is next to nothing left of the plasma, in words.
pub fn starved(settings: &ReactorSettings, discharge: &Discharge) -> Option<String> {
    (discharge.electron_density_m3 < REACTOR_GONE * settings.density_e20 * 1.0e20)
        .then(|| "The plasma has all but gone: it needs fuel.".into())
}

/// Every limit the plasma is past, and by how much: what would end a real one, and ends this one if
/// [`ReactorSettings::disruptions`] says so.
pub fn limits_passed(
    settings: &ReactorSettings,
    held: &HeldPlasma,
    discharge: &Discharge,
    heat: impl Into<Heat>,
) -> Vec<(Limit, String)> {
    let mut said = Vec::new();
    let machine = settings.tokamak();
    let crowded = discharge.line_density_m3() / machine.greenwald_density_m3();
    if crowded > 1.0 {
        let by = format!(
            "{crowded:.2} of Greenwald's density limit: a real plasma would cool at its edge and end."
        );
        said.push((Limit::Density, by));
    }
    let beta = normalised_beta(settings, discharge, heat);
    if beta > REACTOR_BETA_CAUTION {
        let by = format!(
            "Normalised beta {beta:.1}: above about {REACTOR_BETA_CAUTION} a real plasma tends to break up."
        );
        said.push((Limit::Pressure, by));
    }
    let q95 = held.q95_in(discharge);
    if q95 < REACTOR_Q_CAUTION {
        let by = format!(
            "Edge safety factor {q95:.1}: below {REACTOR_Q_CAUTION} a real plasma kinks and ends."
        );
        said.push((Limit::Kink, by));
    }
    said
}

/// The plasma's normalised beta, as hot as `heat`.
pub fn normalised_beta(
    settings: &ReactorSettings,
    discharge: &Discharge,
    heat: impl Into<Heat>,
) -> f64 {
    let magnetic = settings.field_t.powi(2)
        / (2.0 * crate::physics_utils::plasma::constants::VACUUM_PERMEABILITY);
    settings
        .tokamak()
        .normalised_beta(discharge.mean_pressure_pa(heat) / magnetic)
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/reactor_tests.rs"]
mod tests;
