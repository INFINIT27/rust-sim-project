//! Tests for [`crate::projects::fluids::protection`], `#[path]`-included into it: that it leaves an ordinary pulse alone, and
//! what it does nearer and nearer a limit.

use super::*;
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::projects::fluids::pulse::{Ending, Pulse, Stage};
use crate::projects::fluids::reactor::{
    hold, limit_passed, BurstChoice, EdgeChoice, ReactorMachine, Scenario,
};
use crate::projects::fluids::reactor_parts::{harms, loads, machine_failed};
use std::sync::OnceLock;

fn settings(machine: ReactorMachine) -> ReactorSettings {
    ReactorSettings {
        pulse: true,
        disruptions: true,
        protection: true,
        edge: EdgeChoice::Auto,
        bursts: BurstChoice::Controlled,
        sawteeth: true,
        ..ReactorSettings::default().with_machine(machine)
    }
}

/// `machine`'s field at full current: made once, as working it out takes a while. Its safety factor goes by the plasma of the moment.
fn field(machine: ReactorMachine) -> &'static HeldPlasma {
    static FIELDS: [OnceLock<HeldPlasma>; ReactorMachine::TOKAMAKS.len()] =
        [const { OnceLock::new() }; ReactorMachine::TOKAMAKS.len()];
    FIELDS[machine as usize].get_or_init(|| {
        let asked = settings(machine);
        let volume_m3 = Equilibrium::new(asked.tokamak(), 0.0).unwrap().volume_m3();
        hold(&asked.discharge(volume_m3), 8.0).unwrap()
    })
}

/// A guarded reactor, run as the view runs it, but for its field, which stays as it is.
struct Run {
    asked: ReactorSettings,
    now: ReactorSettings,
    volume_m3: f64,
    pulse: Option<Pulse>,
    burn: Burn,
    held: &'static HeldPlasma,
    guard: Protection,
    loads: Loads,
    /// The nearest it came to each limit.
    most: Vec<(Limit, f64)>,
}

impl Run {
    fn new(asked: ReactorSettings) -> Self {
        let volume_m3 = Equilibrium::new(asked.tokamak(), 0.0).unwrap().volume_m3();
        let pulse = asked.pulse.then(|| Pulse::new(&asked));
        let now = pulse.map_or_else(|| asked.clone(), |p| p.run(&asked));
        let life = now.lifecycle(volume_m3);
        let burn = Burn::new(&life, 1.0, 2.0).unwrap();
        let held = field(asked.machine);
        let loads = loads(&now, held, &life, &burn);
        Self {
            asked,
            now,
            volume_m3,
            pulse,
            burn,
            held,
            guard: Protection::default(),
            loads,
            most: Vec::new(),
        }
    }

    fn step(&mut self, span_s: f64) {
        let run = self
            .pulse
            .map_or_else(|| self.asked.clone(), |p| p.run(&self.asked));
        self.now = self.guard.hold_back(run, 0.0);
        let life = self.now.lifecycle(self.volume_m3);
        self.burn
            .advance(&life, self.now.heating_mw * 1.0e6, span_s);
        let plant = self.now.cooling_plant();
        self.burn.soak(plant, span_s);
        self.loads = loads(&self.now, self.held, &life, &self.burn);
        if self.burn.disruption.is_none() {
            let near = nearness(&self.now, self.held, &self.burn, &self.loads);
            if self.most.len() != near.len() {
                self.most.clone_from(&near);
            }
            for (most, now) in self.most.iter_mut().zip(&near) {
                most.1 = most.1.max(now.1);
            }
            let limit = limit_passed(&self.now, self.held, &self.burn.discharge, self.burn.heat)
                .or_else(|| machine_failed(&self.now, &self.loads));
            self.guard.ease(&near, &self.burn, plant);
            match self.guard.watch(&near, limit, span_s) {
                Some(Order::ShutDown(limit)) => self
                    .pulse
                    .get_or_insert_with(|| Pulse::of_held(&self.asked, self.burn.time_s))
                    .end(Ending::Protected(limit)),
                Some(Order::Mitigate(limit)) => {
                    self.burn.mitigate(limit, self.asked.machine.mitigated_s());
                }
                None => {}
            }
            self.burn.watch(limit, span_s);
        }
        if let Some(pulse) = &mut self.pulse {
            pulse.advance(&self.asked, &mut self.burn, span_s);
        }
    }

    /// `span_s` more, or until its plasma is gone.
    fn go(&mut self, span_s: f64) {
        let until = self.burn.time_s + span_s;
        while self.burn.time_s < until && self.burn.disruption.is_none() {
            self.step(0.05);
        }
    }
}

#[test]
fn an_ordinary_pulse_is_left_alone() {
    for machine in [ReactorMachine::Iter, ReactorMachine::Sparc] {
        let mut run = Run::new(settings(machine));
        let mut held_back = false;
        while run.burn.disruption.is_none() {
            run.step(0.05);
            held_back |= run.guard.holds_fuel
                || run.guard.holds_heat.is_some()
                || run.guard.turns_down.is_some();
            assert!(run.burn.time_s < 2000.0);
        }
        println!("{machine:?}: {:?}", run.most);
        assert!(!held_back);
        assert_eq!(run.pulse.unwrap().ending, Some(Ending::FluxUsed));
        assert_eq!(run.burn.disruption.unwrap().limit, None);
    }
}

/// `machine` held at full current for as long as wanted, warmed for `span_s`.
fn held_for(machine: ReactorMachine, span_s: f64) -> Run {
    let mut run = Run::new(ReactorSettings {
        pulse: false,
        ..settings(machine)
    });
    run.go(span_s);
    assert!(run.burn.disruption.is_none() && run.guard.shut_down.is_none());
    run
}

fn share(run: &Run, of: Limit) -> f64 {
    let near = nearness(&run.now, run.held, &run.burn, &run.loads);
    near.iter().find(|n| n.0 == of).unwrap().1
}

#[test]
fn too_much_fuel_is_kept_out() {
    let mut run = held_for(ReactorMachine::Iter, 30.0);
    run.asked.density_e20 = 2.0;
    run.most.clear();
    run.go(60.0);
    assert!(run.guard.holds_fuel);
    assert!(run.guard.shut_down.is_none() && run.burn.disruption.is_none());
    assert!((0.85..REACTOR_SHUTS_AT).contains(&share(&run, Limit::Density)));
    // Without the guard it is lost.
    let mut bare = held_for(ReactorMachine::Iter, 30.0);
    bare.asked.density_e20 = 2.0;
    while bare.burn.disruption.is_none() {
        assert!(bare.burn.time_s < 200.0);
        let life = bare.asked.lifecycle(bare.volume_m3);
        bare.burn.advance(&life, 5.0e7, 0.05);
        let limit = limit_passed(&bare.asked, bare.held, &bare.burn.discharge, bare.burn.heat);
        bare.burn.watch(limit, 0.05);
    }
    assert_eq!(bare.burn.disruption.unwrap().limit, Some(Limit::Density));
}

#[test]
fn too_much_current_shuts_it_down_before_it_kinks() {
    let mut run = held_for(ReactorMachine::Iter, 20.0);
    // Little enough field that it is within a twentieth of the limit, and not past it.
    let q95 = run.held.q95_in(&run.burn.discharge);
    run.asked.field_t *= REACTOR_Q_CAUTION / q95 / 0.97;
    run.go(1.0);
    assert_eq!(run.guard.shut_down, Some(Limit::Kink));
    let pulse = run.pulse.unwrap();
    assert_eq!(pulse.stage, Stage::Falling);
    assert_eq!(pulse.ending, Some(Ending::Protected(Limit::Kink)));
    // It comes down as at the end of a pulse, and is let go.
    run.go(400.0);
    assert_eq!(run.pulse.unwrap().stage, Stage::Over);
    let end = run.burn.disruption.unwrap();
    assert_eq!((end.limit, end.is_mitigated), (None, false));
}

#[test]
fn what_cannot_be_saved_is_ended_gently_and_in_time() {
    for machine in [ReactorMachine::Iter, ReactorMachine::Sparc] {
        let mut run = held_for(machine, 5.0);
        let from_s = run.burn.time_s;
        run.asked.field_t *= 0.5;
        run.go(5.0);
        let end = run.burn.disruption.unwrap();
        assert_eq!(end.limit, Some(Limit::Kink));
        assert!(end.is_mitigated);
        assert!(run.burn.time_s - from_s < 0.7);
        // Its current dies as slowly as it is to, and more slowly than by itself.
        let d = &run.burn.discharge;
        let bare = crate::physics_utils::plasma::disruption::Disruption::new(
            Limit::Kink,
            &d.machine,
            d.volume_m3,
            run.burn.plasma,
        );
        let window = match machine {
            ReactorMachine::Sparc => 3.2e-3..0.04,
            _ => 0.05..0.15,
        };
        assert!(window.contains(&end.current_s), "{}", end.current_s);
        assert!(end.current_s > 2.0 * bare.current_s);
    }
}

#[test]
fn a_coil_is_saved_from_its_own_push_but_not_from_warming() {
    let mut run = held_for(ReactorMachine::Sparc, 5.0);
    run.asked.field_t *= 1.3;
    run.go(5.0);
    assert_eq!(run.burn.disruption.unwrap().limit, Some(Limit::Steel));
    assert_eq!(harms(&run.burn, &run.loads), []);
    let mut run = held_for(ReactorMachine::Iter, 5.0);
    run.asked.field_t = 5.8;
    run.go(5.0);
    assert_eq!(run.burn.disruption.unwrap().limit, Some(Limit::Quench));
    assert_eq!(
        harms(&run.burn, &run.loads),
        [crate::projects::fluids::reactor_parts::Harm::Quenched]
    );
}

#[test]
fn natural_bursts_shut_it_down() {
    let mut run = Run::new(ReactorSettings {
        pulse: false,
        bursts: BurstChoice::Natural,
        ..settings(ReactorMachine::Iter)
    });
    run.go(120.0);
    assert_eq!(run.guard.shut_down, Some(Limit::Melt));
}

#[test]
fn the_heating_is_held_off_while_it_is_near_and_let_on_again_well_under() {
    let mut guard = Protection::default();
    let asked = settings(ReactorMachine::Iter);
    let heated = |guard: &mut Protection, share: f64| {
        assert_eq!(guard.watch(&[(Limit::Pressure, share)], None, 1.0), None);
        guard.hold_back(asked.clone(), 0.0).heating_mw > 0.0
    };
    assert!(heated(&mut guard, 0.88));
    assert!(!heated(&mut guard, 0.92));
    assert!(!heated(&mut guard, 0.85));
    assert!(heated(&mut guard, 0.79));
    // The current's limit is none of the heating's doing.
    guard.watch(&[(Limit::Kink, 0.93)], None, 1.0);
    assert_eq!(guard.holds_heat, None);
}

#[test]
fn a_moment_too_near_is_let_off() {
    let mut guard = Protection::default();
    let near = [(Limit::Kink, 0.97)];
    assert_eq!(guard.watch(&near, None, 0.4), None);
    assert_eq!(guard.watch(&[(Limit::Kink, 0.7)], None, 0.1), None);
    assert_eq!(guard.watch(&near, None, 0.4), None);
    assert_eq!(
        guard.watch(&near, None, 0.2),
        Some(Order::ShutDown(Limit::Kink))
    );
    // Once is enough.
    assert_eq!(guard.watch(&near, None, 0.6), None);
    // Past it, it is ended all the same.
    let past = [(Limit::Kink, 1.1)];
    assert_eq!(guard.watch(&past, Some(Limit::Kink), 0.4), None);
    assert_eq!(
        guard.watch(&past, Some(Limit::Kink), 0.2),
        Some(Order::Mitigate(Limit::Kink))
    );
}

#[test]
fn a_plasma_that_heats_itself_too_much_is_turned_down_and_burns_on() {
    // Its heat is held half as well again, at once.
    let mut run = held_for(ReactorMachine::Iter, 30.0);
    run.asked.confinement = 1.5;
    run.most.clear();
    let mut was_turned_down = false;
    for _ in 0..100 {
        run.go(1.0);
        was_turned_down |= run.guard.turns_down == Some(Limit::Pressure);
    }
    assert!(was_turned_down);
    assert!(run.guard.shut_down.is_none() && run.burn.disruption.is_none());
    assert!(run.burn.flow.fusion_w > 2.0e8);
}

#[test]
fn one_that_warms_faster_than_its_fuel_runs_down_is_ended_gently() {
    let mut run = held_for(ReactorMachine::Iter, 30.0);
    run.asked.confinement = 1.8;
    run.go(100.0);
    assert_eq!(run.guard.shut_down, Some(Limit::Pressure));
    let end = run.burn.disruption.unwrap();
    assert_eq!((end.limit, end.is_mitigated), (Some(Limit::Pressure), true));
}

/// A whole pulse of `machine` in `scenario`, guarded: how long it burned, and its average fusion power in megawatts.
fn burned(machine: ReactorMachine, scenario: Scenario, span_s: f64) -> (f64, f64) {
    let mut run = Run::new(settings(machine).with_scenario(scenario));
    let (mut made_j, mut held_back) = (0.0, false);
    while run.burn.disruption.is_none() {
        run.step(span_s);
        held_back |= run.guard.holds_fuel
            || run.guard.holds_heat.is_some()
            || run.guard.turns_down.is_some();
        assert!(run.burn.time_s < 40_000.0, "{:?}", run.pulse);
        if run.pulse.unwrap().stage == Stage::Burning {
            made_j += span_s * run.burn.flow.fusion_w;
        }
    }
    let pulse = run.pulse.unwrap();
    let came = (pulse.burned_s, made_j * 1.0e-6 / pulse.burned_s);
    println!(
        "{machine:?} {scenario:?}: {came:?} s and MW, {:?}",
        run.most
    );
    assert!(!held_back, "{:?}", run.most);
    assert_eq!(pulse.ending, Some(Ending::FluxUsed));
    assert_eq!(run.burn.disruption.unwrap().limit, None);
    came
}

/// ITER in `scenario`, guarded, till its helium has settled, and then with little flux left: how long the whole would have burned at the
/// rate it settled to, and its average fusion power in megawatts since. The whole takes minutes to work through.
fn settled_burn(scenario: Scenario) -> (f64, f64) {
    let mut run = Run::new(settings(ReactorMachine::Iter).with_scenario(scenario));
    let mut held_back = false;
    let mut go = |run: &mut Run, until: &dyn Fn(&Pulse) -> bool| {
        let mut made_j = 0.0;
        while run.burn.disruption.is_none() && !until(&run.pulse.unwrap()) {
            run.step(0.2);
            held_back |= run.guard.holds_fuel
                || run.guard.holds_heat.is_some()
                || run.guard.turns_down.is_some();
            made_j += 0.2 * run.burn.flow.fusion_w;
        }
        made_j
    };
    go(&mut run, &|p| p.burned_s >= 200.0);
    let from = run.pulse.unwrap();
    let made_j = go(&mut run, &|p| p.burned_s >= 400.0);
    let to = run.pulse.unwrap();
    let span_s = to.burned_s - from.burned_s;
    let rate = (to.used_wb - from.used_wb) / span_s;
    let whole_s = to.burned_s + to.left_wb(&run.asked) / rate;
    // Its end is as any other's.
    run.pulse.as_mut().unwrap().used_wb += to.left_wb(&run.asked) - 0.05;
    go(&mut run, &|_| false);
    println!("Iter {scenario:?}: {whole_s} s, {rate} V, {:?}", run.most);
    assert!(!held_back, "{:?}", run.most);
    assert_eq!(run.pulse.unwrap().ending, Some(Ending::FluxUsed));
    assert_eq!(run.burn.disruption.unwrap().limit, None);
    (whole_s, made_j * 1.0e-6 / span_s)
}

#[test]
fn iters_long_pulse_burns_over_an_hour() {
    // Run whole it burns for 4504 s, at 436 MW.
    let (s, mw) = settled_burn(Scenario::Long);
    assert!((s / 4504.0 - 1.0).abs() < 0.1, "{s}");
    assert!((mw / 436.0 - 1.0).abs() < 0.03, "{mw}");
}

#[test]
fn iters_longest_pulse_burns_for_hours() {
    let (s, mw) = settled_burn(Scenario::Longest);
    assert!((8000.0..13_000.0).contains(&s), "{s}");
    assert!((310.0..370.0).contains(&mw), "{mw}");
}

#[test]
fn sparcs_longer_pulses_burn_for_minutes() {
    let (long_s, long_mw) = burned(ReactorMachine::Sparc, Scenario::Long, 0.05);
    let (longest_s, longest_mw) = burned(ReactorMachine::Sparc, Scenario::Longest, 0.05);
    assert!((130.0..230.0).contains(&long_s), "{long_s}");
    assert!((280.0..450.0).contains(&longest_s), "{longest_s}");
    assert!(longest_mw < long_mw && long_mw < 123.0);
}

#[test]
fn sparcs_tiles_would_come_near_melting_in_a_long_pulse_without_water() {
    // As built they soak the heat up, for the ten seconds they are made for. With flux to spare they warm until the bursts of the plasma's
    // edge all but melt them, and the guard turns the heating off.
    let mut asked = settings(ReactorMachine::Sparc).with_scenario(Scenario::Long);
    asked.scenario = Scenario::Power;
    let mut run = Run::new(asked);
    run.pulse.as_mut().unwrap().used_wb = f64::NEG_INFINITY;
    while run.guard.holds_heat.is_none() {
        run.step(0.05);
        assert!(run.burn.time_s < 200.0, "{:?}", run.most);
    }
    let burned_s = run.pulse.unwrap().burned_s;
    println!("held back after {burned_s} s, {:?}", run.most);
    assert_eq!(run.guard.holds_heat, Some(Limit::Melt));
    assert!((20.0..100.0).contains(&burned_s), "{burned_s}");
}

/// ITER's long run with the cooling towers it is built with, its basin nearly full.
fn nearly_full() -> Run {
    let mut asked = settings(ReactorMachine::Iter).with_scenario(Scenario::Long);
    asked.cooling = 1.0;
    let mut run = Run::new(asked);
    run.go(200.0);
    run.burn.warmed_j = 0.89 * run.asked.cooling_plant().unwrap().holds_j;
    run
}

#[test]
fn a_full_basin_turns_the_plasma_down_and_it_burns_on() {
    let mut run = nearly_full();
    let (full_w, mut most) = (run.burn.flow.fusion_w, 0.0_f64);
    let steady_w = run.asked.cooling_plant().unwrap().steady_w();
    for _ in 0..600 {
        run.go(1.0);
        most = most.max(share(&run, Limit::Cooling));
    }
    println!("{full_w} W to {} W, {most} at most", run.burn.flow.fusion_w);
    assert!(full_w > 2.0 * steady_w);
    assert!(run.burn.flow.fusion_w < 1.05 * steady_w);
    assert!(most < REACTOR_SHUTS_AT, "{most}");
    assert_eq!(run.guard.turns_down, Some(Limit::Cooling));
    assert!(run.guard.shut_down.is_none() && run.burn.disruption.is_none());
    assert_eq!(run.pulse.unwrap().stage, Stage::Burning);
}

#[test]
fn without_the_guard_a_full_basin_ends_it() {
    let mut run = nearly_full();
    run.burn.warmed_j = 1.01 * run.asked.cooling_plant().unwrap().holds_j;
    let life = run.now.lifecycle(run.volume_m3);
    let full = loads(&run.now, run.held, &life, &run.burn);
    assert_eq!(machine_failed(&run.now, &full), Some(Limit::Cooling));
    run.burn.watch(Some(Limit::Cooling), 1.1);
    assert_eq!(run.burn.disruption.unwrap().limit, Some(Limit::Cooling));
    assert_eq!(harms(&run.burn, &full), []);
}

#[test]
fn our_own_burn_on_without_using_any_flux_or_filling_anything() {
    burns_on(ReactorMachine::Own, 1.8e8..3.2e8, 0.8);
    // Denser by design, 0.85 of what it can be, and a little over that after each pellet: under where its fuel is held back.
    burns_on(ReactorMachine::Large, 4.0e8..6.0e8, REACTOR_HOLDS_AT);
    burns_on(ReactorMachine::Largest, 5.2e8..6.8e8, REACTOR_HOLDS_AT);
    burns_on(ReactorMachine::Slim, 5.8e8..7.6e8, REACTOR_HOLDS_AT);
}

/// `machine`, once up, goes on as it is, fusing between `fuses` watts and no denser than `dense` of the limit.
fn burns_on(machine: ReactorMachine, fuses: std::ops::Range<f64>, dense: f64) {
    let mut run = Run::new(settings(machine));
    // Up, into H-mode, and settled.
    run.go(400.0);
    let pulse = run.pulse.unwrap();
    assert_eq!(pulse.stage, Stage::Burning);
    assert!(pulse.lit, "{pulse:?}");
    let used_wb = pulse.used_wb;
    run.most.clear();
    let (mut fusion_w, mut plates, mut count) = (0.0, 0.0, 0.0);
    for _ in 0..1200 {
        run.step(0.25);
        fusion_w += run.burn.flow.fusion_w;
        plates += run.loads.target_w_m2;
        count += 1.0;
    }
    let (fusion_w, plates) = (fusion_w / count, plates / count);
    // Five minutes on, not a thousandth of a weber more has gone, and the basin is as cool as it was.
    assert!(run.pulse.unwrap().used_wb - used_wb < 1.0e-3);
    assert_eq!(run.burn.warmed_j, 0.0);
    assert!(plates < 10.0e6, "{plates:e}");
    assert!(fuses.contains(&fusion_w), "{fusion_w:e}");
    // And it is nowhere near a limit.
    for (limit, share) in &run.most {
        let most = if *limit == Limit::Density { dense } else { 0.8 };
        assert!(*share < most, "{limit:?} {share}");
    }
    assert!(run.guard.shut_down.is_none() && run.guard.turns_down.is_none());
}

/// `machine` as it burns once settled.
fn settled(machine: ReactorMachine) -> Run {
    let mut run = Run::new(settings(machine));
    run.go(400.0);
    assert_eq!(run.pulse.unwrap().stage, Stage::Burning);
    run
}

#[test]
fn what_the_waves_do_not_drive_uses_the_solenoid_up_over_hours() {
    // How long the third burns, in hours, if its waves drive its current so many times as well as reckoned and heat it as they did.
    let lasts_h = |drive: f64| {
        let mut run = settled(ReactorMachine::Largest);
        run.asked.wave_drive = drive;
        run.go(30.0);
        let from_wb = run.pulse.unwrap().used_wb;
        run.go(270.0);
        let pulse = run.pulse.unwrap();
        assert_eq!(pulse.stage, Stage::Burning);
        assert!(run.burn.flow.fusion_w > 5.2e8);
        pulse.left_wb(&run.asked) / ((pulse.used_wb - from_wb) / 270.0).max(1.0e-9) / 3600.0
    };
    let [spare, short, half, none] = [0.6, 0.55, 0.4, 0.0].map(lasts_h);
    println!("0.6: {spare:.0} h, 0.55: {short:.0}, 0.4: {half:.1}, 0: {none:.1}");
    // Two fifths less is spared; past that the solenoid makes it up.
    assert!(spare > 1.0e4);
    assert!((100.0..1.0e3).contains(&short));
    assert!((9.0..18.0).contains(&half));
    assert!((3.0..4.5).contains(&none));
}

/// `run` with its waves off for `off_s`, and then on again for as long as it takes to settle. Returns the webers it used meanwhile.
fn without_waves(run: &mut Run, off_s: f64) -> f64 {
    let (waves_mw, used_wb) = (run.asked.heating_mw, run.pulse.unwrap().used_wb);
    run.asked.heating_mw = 0.0;
    run.go(off_s);
    let used_wb = run.pulse.unwrap().used_wb - used_wb;
    run.asked.heating_mw = waves_mw;
    run.go(100.0);
    used_wb
}

#[test]
fn the_third_burns_on_after_a_minute_without_waves() {
    let mut run = settled(ReactorMachine::Largest);
    // For some seconds its own heat keeps it in H-mode.
    assert!(without_waves(&mut run, 5.0) < 1.0);
    assert!(run.burn.flow.fusion_w > 5.2e8);
    // In a minute its fusion has long stopped, and cold plasma takes some fifty times the volts.
    let used_wb = without_waves(&mut run, 60.0);
    println!("a minute: {used_wb} Wb");
    assert!((40.0..80.0).contains(&used_wb));
    assert_eq!(run.pulse.unwrap().stage, Stage::Burning);
    assert!(run.burn.flow.fusion_w > 5.2e8);
}

#[test]
fn without_waves_for_good_the_solenoid_carries_the_third_for_minutes() {
    let mut run = settled(ReactorMachine::Largest);
    run.asked.heating_mw = 0.0;
    let from_s = run.burn.time_s;
    while run.pulse.unwrap().stage == Stage::Burning {
        run.step(0.05);
        assert!(run.burn.time_s < from_s + 1000.0);
    }
    let held_s = run.burn.time_s - from_s;
    println!("held for {held_s} s");
    assert_eq!(run.pulse.unwrap().ending, Some(Ending::FluxUsed));
    assert!((150.0..300.0).contains(&held_s));
}

#[test]
fn the_second_has_flux_to_spare_for_a_minute_without_waves() {
    let mut run = settled(ReactorMachine::Large);
    let left = run.pulse.unwrap().left_wb(&run.asked) / run.asked.machine.flux_wb().0;
    let used_wb = without_waves(&mut run, 60.0);
    println!("{left} left, a minute: {used_wb} Wb");
    assert!(left > 0.3);
    assert_eq!(run.pulse.unwrap().stage, Stage::Burning);
    assert!(run.burn.flow.fusion_w > 4.0e8);
}

#[test]
fn all_come_down_gently_when_asked_to() {
    for machine in ReactorMachine::TOKAMAKS {
        let mut run = if machine == ReactorMachine::Sparc {
            held_for(machine, 5.0)
        } else {
            settled(machine)
        };
        run.most.clear();
        run.pulse
            .get_or_insert_with(|| Pulse::of_held(&run.asked, run.burn.time_s))
            .end(Ending::Asked);
        let from_s = run.burn.time_s;
        while run.burn.disruption.is_none() {
            run.step(0.05);
            assert!(run.burn.time_s < from_s + 400.0);
        }
        println!(
            "{machine:?}: {:?}, {:.2} MA",
            run.most,
            run.pulse.unwrap().current_ma
        );
        assert!(run.guard.shut_down.is_none(), "{machine:?}");
        let end = run.burn.disruption.unwrap();
        assert_eq!((end.limit, end.is_mitigated), (None, false), "{machine:?}");
    }
}
