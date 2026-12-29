//! Our stellarator run in `experiment_14`: lit, held for as long as wanted, and let go; what limits it, and what guards it. No Bevy, as the rest of the project; `render::stellarator` draws it.
//!
//! Its plasma is the tokamaks' ([`Burn`]), and so is its guard ([`Protection`]). What is its own:
//!
//! * There is no current: nothing to bring up, to drive, or to be lost all at once, and no flux that runs out. It is **lit** on all the heating it has, less as its helium takes over so that its divertor is not given too much, until that is what it is then to be heated with ([`Stage::Lighting`]).
//! * How dense it may be goes with what heats it ([`Tokamak::density_limit_m3`]). So it is filled as it catches, and one that is shut down has its fuel run down first and its heating off last ([`Stage::Stopping`]).
//! * Its guard also turns its heating down before its divertor is given more than it may be.
//! * Past a limit it goes out in about a second ([`REACTOR_STELLARATOR_COLLAPSE_S`]), not in a thousandth of one.
//!
//! What is not here: where on the wall the helium lands that gets out: it is spread over all of it.

use super::constants::*;
use super::protection::{Order, Protection};
use super::reactor::{Burn, ReactorSettings};
use super::reactor_parts::{harms, machine_failed, pushed, Critical, Harm, Loads, Part, PartState};
use super::stellarator::{beta, surface_m2, volume_m3};
use super::stellarator_parts::plates_w_m2;
use crate::physics_utils::plasma::disruption::Limit;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::particles::Lifecycle;
use crate::physics_utils::plasma::power::Discharge;
use crate::physics_utils::plasma::vessel::{
    cooled_surface_c, flashed_rise_c, magnetic_pressure_pa,
};

/// Where it is between being lit and let go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// Heated with more than is asked for, for so many seconds now.
    Lighting(f64),
    /// Held.
    Burning,
    /// Its fuel left to run down: as asked, or for the limit it came too near.
    Stopping(Option<Limit>),
}

/// The running stellarator.
#[derive(Clone, Debug)]
pub struct Run {
    /// The settings asked for.
    pub asked: ReactorSettings,
    /// Those it runs by at this moment.
    pub settings: ReactorSettings,
    /// Where it is.
    pub stage: Stage,
    /// Its plasma.
    pub burn: Burn,
    /// What guards it.
    pub protection: Protection,
    /// What the plasma does to the machine now.
    pub loads: Loads,
    /// The harm done to it since it was last mended.
    pub harm: Vec<Harm>,
    /// Whether it is too hot for what is known of fusion: its temperature is held there.
    pub beyond: bool,
    /// Its plasma's volume, in cubic metres.
    pub volume_m3: f64,
    /// The area of its plasma's surface, in square metres.
    pub surface_m2: f64,
}

/// The heat that goes into `burn`'s plasma, with `heating_w` from outside.
pub fn into_w(burn: &Burn, heating_w: f64) -> f64 {
    heating_w + burn.flow.from_helium_w()
}

/// Its density over the most it can hold, heated by `into_w`.
pub fn crowded(discharge: &Discharge, into_w: f64) -> f64 {
    let most_m3 = discharge.machine.density_limit_m3(into_w);
    discharge.line_density_m3() / most_m3.max(f64::MIN_POSITIVE)
}

/// How hard its plasma presses, over the most it may.
pub fn pressed(burn: &Burn) -> f64 {
    let d = &burn.discharge;
    beta(&d.machine, d.mean_pressure_pa(burn.heat)) / REACTOR_STELLARATOR_BETA
}

/// The heat on its divertor, over the most one is taken to bear.
pub fn on_divertor(machine: &Tokamak, into_w: f64) -> f64 {
    into_w / machine.major_radius_m / REACTOR_STELLARATOR_HEAT_W_M
}

/// Every limit `burn`'s plasma is past, and by how much.
pub fn limits_passed(burn: &Burn, into_w: f64) -> Vec<(Limit, String)> {
    let mut said = Vec::new();
    let crowded = crowded(&burn.discharge, into_w);
    if crowded > 1.0 {
        let by = format!("{crowded:.2} of what its heating can keep from being radiated away (Sudo's limit): a real plasma would go out.");
        said.push((Limit::Density, by));
    }
    let pressed = pressed(burn);
    if pressed > 1.0 {
        let by = format!(
            "{:.1} % of its field's: over the {:.1} % chosen as the most.",
            100.0 * pressed * REACTOR_STELLARATOR_BETA,
            100.0 * REACTOR_STELLARATOR_BETA
        );
        said.push((Limit::Pressure, by));
    }
    said
}

/// How near each limit is: `0` far off, `1` there.
pub fn nearness(
    settings: &ReactorSettings,
    burn: &Burn,
    loads: &Loads,
    into_w: f64,
) -> Vec<(Limit, f64)> {
    let hot_c = loads
        .state(Part::FirstWall)
        .temperature_c
        .unwrap_or_default();
    let mut all = vec![
        (Limit::Density, crowded(&burn.discharge, into_w)),
        (Limit::Pressure, pressed(burn)),
        (Limit::Steel, pushed(settings) / REACTOR_COIL_MARGIN),
        (Limit::Melt, hot_c / REACTOR_TUNGSTEN_MELTS_C),
    ];
    all.extend(loads.basin.map(|full| (Limit::Cooling, full)));
    all
}

/// How `burn` loads the machine, whose plasma has a surface of `surface_m2`. What is not known of it is left so.
pub fn loads(settings: &ReactorSettings, burn: &Burn, surface_m2: f64) -> Loads {
    let flow = &burn.flow;
    let wall_w_m2 = (flow.radiated_w + flow.escaped_w) / surface_m2;
    let target_w_m2 = plates_w_m2(flow);
    let salt_c = 0.5 * (REACTOR_SALT_C.0 + REACTOR_SALT_C.1);
    let struck_c = burn.disruption.map_or(0.0, |lost| {
        flashed_rise_c(lost.heat_w() / surface_m2, lost.thermal_s, lost.since_s)
    });
    let coil_t = REACTOR_STELLARATOR_COIL_T * settings.field_t / REACTOR_STELLARATOR.field_t;
    let states = Part::NAMED.map(|part| match part {
        Part::FirstWall => PartState {
            temperature_c: Some(cooled_surface_c(wall_w_m2, salt_c) + struck_c),
            pressure_pa: None,
        },
        // Cooled by water, as the tokamaks'.
        Part::Target => PartState {
            temperature_c: Some(cooled_surface_c(target_w_m2, REACTOR_DIVERTOR_WATER.0)),
            pressure_pa: None,
        },
        Part::Blanket => PartState {
            temperature_c: Some(salt_c),
            pressure_pa: None,
        },
        Part::ToroidalCoil => PartState {
            temperature_c: Some(REACTOR_ITER_COIL_K - 273.15),
            pressure_pa: Some(magnetic_pressure_pa(coil_t)),
        },
        _ => PartState::default(),
    });
    Loads {
        wall_w_m2,
        neutrons_w_m2: (flow.fusion_w - flow.charged_w) / surface_m2,
        target_w_m2,
        target_edge_c: salt_c,
        coil_margin_k: None,
        designed_margin_k: None,
        basin: settings
            .cooling_plant()
            .map(|plant| burn.warmed_j / plant.holds_j),
        burst: None,
        states,
    }
}

impl Run {
    /// One about to be lit.
    ///
    /// # Errors
    ///
    /// If `asked` cannot be run.
    pub fn new(asked: &ReactorSettings) -> Result<Self, String> {
        asked.check()?;
        let machine = asked.tokamak();
        let (volume_m3, surface_m2) = (volume_m3(&machine), surface_m2(&machine));
        let life = asked.lifecycle(volume_m3);
        let burn =
            Burn::new(&life, asked.start_fill, asked.start_kev).ok_or("`start_kev` is too hot")?;
        Ok(Self {
            asked: asked.clone(),
            settings: asked.clone(),
            stage: Stage::Lighting(0.0),
            loads: loads(asked, &burn, surface_m2),
            burn,
            protection: Protection::default(),
            harm: Vec::new(),
            beyond: false,
            volume_m3,
            surface_m2,
        })
    }

    /// The heating from outside now, in watts.
    pub fn heating_w(&self) -> f64 {
        self.settings.heating_mw * 1.0e6
    }

    /// The heat that goes into its plasma now.
    pub fn into_w(&self) -> f64 {
        into_w(&self.burn, self.heating_w())
    }

    /// The heating that lights it, in megawatts: all there is, or what its helium leaves of the heat its divertor is to be kept to.
    fn lighting_mw(&self) -> f64 {
        let all_mw = self.asked.machine.installed_mw(self.asked.scenario);
        self.room_mw(REACTOR_HOLDS_AT).min(all_mw)
    }

    /// The heating, in megawatts, that with its helium's comes to `share` of what its divertor may be given.
    fn room_mw(&self, share: f64) -> f64 {
        let ring_m = self.burn.discharge.machine.major_radius_m;
        let most_w = share * REACTOR_STELLARATOR_HEAT_W_M * ring_m;
        (1.0e-6 * (most_w - self.burn.flow.from_helium_w())).max(0.0)
    }

    /// `heating_mw`, or as much of it as leaves room for its helium's heat on its divertor.
    fn leaving_room(&self, heating_mw: f64) -> f64 {
        heating_mw.min(self.room_mw(REACTOR_SHUTS_AT))
    }

    /// Whether it is guarded.
    pub fn is_guarded(&self) -> bool {
        self.asked.protection && self.asked.disruptions
    }

    /// Have its fuel run down, and let it go.
    pub fn stop(&mut self) {
        if !matches!(self.stage, Stage::Stopping(_)) {
            self.stage = Stage::Stopping(None);
        }
    }

    /// Set what is run at this moment, by where it is and what the guard lets through: its plasma's life by it.
    pub fn settle(&mut self) -> Lifecycle {
        let mut now = self.asked.clone();
        match self.stage {
            Stage::Lighting(_) => {
                now.heating_mw = now.heating_mw.max(self.lighting_mw());
            }
            Stage::Burning => {}
            Stage::Stopping(_) => now.pellets_per_s = 0.0,
        }
        if self.is_guarded() {
            let into_w = into_w(&self.burn, now.heating_mw * 1.0e6);
            now = self.protection.hold_back(now, into_w);
            // Just lit, there is no spent helium in its way yet and it fuses more than it will.
            now.heating_mw = self.leaving_room(now.heating_mw);
        } else {
            self.protection = Protection::default();
        }
        self.settings = now;
        self.settings.lifecycle(self.volume_m3)
    }

    /// `span_s` on, no longer than [`REACTOR_LOOKED_AT_S`] for its limits to be seen to. Gives its plasma's life as it was run.
    pub fn advance(&mut self, span_s: f64) -> Lifecycle {
        let life = self.settle();
        let heating_w = self.heating_w();
        self.beyond = !self.burn.advance(&life, heating_w, span_s);
        if self.is_guarded() {
            // A pellet makes its helium slow down at once: its heating is turned down as soon.
            self.settings.heating_mw = self.leaving_room(self.settings.heating_mw);
        }
        let plant = self.settings.cooling_plant();
        self.burn.soak(plant, span_s);
        self.loads = loads(&self.settings, &self.burn, self.surface_m2);
        if self.burn.disruption.is_some() {
            return life;
        }
        self.go_on(span_s);
        if self.settings.disruptions {
            let into_w = self.into_w();
            let passed = limits_passed(&self.burn, into_w);
            let limit = passed
                .first()
                .map(|p| p.0)
                .or_else(|| machine_failed(&self.settings, &self.loads));
            if self.is_guarded() {
                let near = nearness(&self.settings, &self.burn, &self.loads, into_w);
                self.protection.ease(&near, &self.burn, plant);
                match self.protection.watch(&near, limit, span_s) {
                    Some(Order::ShutDown(limit)) => self.stage = Stage::Stopping(Some(limit)),
                    Some(Order::Mitigate(limit)) => self.burn.mitigate(limit, 0.0),
                    None => {}
                }
            }
            self.burn.watch(limit, span_s);
        }
        // There is no current to throw its heat out: it cools, and what is left drifts out.
        if let Some(lost) = &mut self.burn.disruption {
            (lost.thermal_s, lost.current_s) = REACTOR_STELLARATOR_COLLAPSE_S;
        }
        for harm in harms(&self.burn, &self.loads) {
            if !self.harm.contains(&harm) {
                self.harm.push(harm);
            }
        }
        life
    }

    /// Go over to what comes next, if it is time.
    fn go_on(&mut self, span_s: f64) {
        match self.stage {
            Stage::Lighting(lit_s) => {
                let burns = self.lighting_mw() <= self.asked.heating_mw;
                self.stage = if burns || lit_s > REACTOR_STELLARATOR_LIT_S {
                    Stage::Burning
                } else {
                    Stage::Lighting(lit_s + span_s)
                };
            }
            Stage::Burning => {}
            Stage::Stopping(_) => {
                let least_m3 = REACTOR_STELLARATOR_LET_GO * self.asked.density_e20 * 1.0e20;
                if self.burn.discharge.electron_density_m3 < least_m3 {
                    self.burn.let_go();
                }
            }
        }
    }

    /// All that is critical now, the worst first.
    pub fn criticals(&self) -> Vec<Critical> {
        let mut all = Vec::new();
        let mut add = |cause: String, detail: String| all.push(Critical { cause, detail });
        let lost = self.burn.disruption.filter(|d| !d.is_mitigated);
        if let Some((lost, limit)) = lost.and_then(|d| Some((d, d.limit?))) {
            add(
                format!("the plasma went out: {}", limit.told()),
                format!(
                    "{:.0} MJ went to the walls in {:.1} s.",
                    lost.heat_j() * 1.0e-6,
                    lost.thermal_s
                ),
            );
            return all;
        }
        if self.burn.disruption.is_some() {
            return all;
        }
        let into_w = self.into_w();
        for (limit, by) in limits_passed(&self.burn, into_w) {
            add(limit.threatens().into(), by);
        }
        if let Some(limit) = machine_failed(&self.settings, &self.loads) {
            let detail = match limit {
                Limit::Steel => format!(
                    "{:.1} times the push they are made for.",
                    pushed(&self.settings)
                ),
                Limit::Cooling => "The basin that takes what the cooling towers cannot carry away at once is full of heat.".into(),
                _ => String::new(),
            };
            add(limit.threatens().into(), detail);
        }
        let struck_w_m2 = self.loads.target_w_m2;
        if struck_w_m2 > REACTOR_PLATES_BEAR_W_M2 {
            add(
                "too much heat on its plates".into(),
                format!(
                    "{:.1} MW/m² where it is most: they bear {:.0} without end.",
                    struck_w_m2 * 1.0e-6,
                    REACTOR_PLATES_BEAR_W_M2 * 1.0e-6
                ),
            );
        }
        let borne = on_divertor(&self.burn.discharge.machine, into_w);
        if borne > 1.0 {
            add(
                "too much heat for its divertor".into(),
                format!(
                    "{:.0} MW for each metre of its ring: it is taken to bear {:.0}.",
                    borne * REACTOR_STELLARATOR_HEAT_W_M * 1.0e-6,
                    REACTOR_STELLARATOR_HEAT_W_M * 1.0e-6
                ),
            );
        }
        all
    }
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/stellarator_run_tests.rs"]
mod tests;
