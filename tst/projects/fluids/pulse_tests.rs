//! Tests for [`crate::projects::fluids::pulse`], `#[path]`-included into it: both machines' pulses from beginning to end, as
//! shipped but for being a pulse, which is set here.

use super::*;
use crate::physics_utils::plasma::disruption::Limit;
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::projects::fluids::constants::REACTOR_BETA_CAUTION;
use crate::projects::fluids::reactor::{normalised_beta, EdgeChoice, ReactorMachine};

/// `machine` as shipped, in a pulse, in whichever mode its heating is enough for.
fn settings(machine: ReactorMachine) -> ReactorSettings {
    ReactorSettings {
        pulse: true,
        edge: EdgeChoice::Auto,
        ..ReactorSettings::default().with_machine(machine)
    }
}

/// A pulse and its plasma, as the view starts them.
struct Run {
    settings: ReactorSettings,
    volume_m3: f64,
    pulse: Pulse,
    burn: Burn,
}

impl Run {
    fn new(settings: ReactorSettings) -> Self {
        let volume_m3 = Equilibrium::new(settings.tokamak(), 0.0)
            .unwrap()
            .volume_m3();
        let pulse = Pulse::new(&settings);
        let life = pulse.run(&settings).lifecycle(volume_m3);
        let burn = Burn::new(&life, 1.0, 2.0).unwrap();
        Self {
            settings,
            volume_m3,
            pulse,
            burn,
        }
    }

    /// One frame of `span_s`.
    fn step(&mut self, span_s: f64) {
        let now = self.pulse.run(&self.settings);
        let life = now.lifecycle(self.volume_m3);
        self.burn.advance(&life, now.heating_mw * 1.0e6, span_s);
        self.pulse.advance(&self.settings, &mut self.burn, span_s);
    }

    /// Until `stage`, or a failure; what `each` makes of every frame.
    fn until(&mut self, stage: Stage, mut each: impl FnMut(&Self)) {
        while self.pulse.stage != stage {
            assert!(
                self.burn.time_s < 2000.0,
                "never {stage:?}: {:?}",
                self.pulse
            );
            self.step(0.05);
            each(self);
        }
    }

    /// Whether it is within every limit there is a number for.
    fn is_within_limits(&self) -> bool {
        let now = self.pulse.run(&self.settings);
        let d = &self.burn.discharge;
        d.line_density_m3() < d.machine.greenwald_density_m3()
            && normalised_beta(&now, d, self.burn.heat) < REACTOR_BETA_CAUTION
            && d.edge_safety_factor() > 2.0
    }
}

/// What a whole pulse came to.
struct Came {
    /// The flux used when the current was up, in webers.
    risen_wb: f64,
    /// When it was in H-mode to stay, after the current was up.
    lit_s: f64,
    /// How long it burned.
    burned_s: f64,
    /// The mean fusion power while it did, from when it was lit.
    mean_w: f64,
    /// The share of the current there was when it fell out of H-mode.
    kept: f64,
}

/// `machine`'s pulse from beginning to end, within every limit all the way.
fn whole(machine: ReactorMachine) -> Came {
    let mut run = Run::new(settings(machine));
    let full_ma = run.settings.current_ma;
    let sound = |r: &Run| assert!(r.is_within_limits(), "{:?} {:?}", r.pulse, r.burn.discharge);
    run.until(Stage::Burning, sound);
    let (risen_wb, up_s) = (run.pulse.used_wb, run.burn.time_s);
    assert_eq!(run.pulse.current_ma, full_ma);
    assert_eq!(run.burn.plasma.mode, Mode::Low);
    let (mut lit_s, mut sum, mut count) = (None, 0.0, 0.0);
    run.until(Stage::Falling, |r| {
        sound(r);
        if r.pulse.lit {
            lit_s.get_or_insert(r.burn.time_s - up_s);
            assert_eq!(r.burn.plasma.mode, Mode::High);
            sum += r.burn.flow.fusion_w;
            count += 1.0;
        }
    });
    let mut kept = None;
    run.until(Stage::Over, |r| {
        sound(r);
        if r.burn.plasma.mode == Mode::Low {
            kept.get_or_insert(r.pulse.current_ma / full_ma);
        }
    });
    let end = run.burn.disruption.expect("let go");
    assert_eq!(end.limit, None);
    assert_eq!(run.pulse.ending, Some(Ending::FluxUsed));
    // Hundreds of megajoules in the burn, and hardly any is left to strike the walls.
    assert!(end.heat_j() < 3.0e6, "{:e}", end.heat_j());
    // Over, it stays so, and uses no more.
    let was = run.pulse;
    run.step(1.0);
    assert_eq!(run.pulse, was);
    let came = Came {
        risen_wb,
        lit_s: lit_s.expect("lit"),
        burned_s: was.burned_s,
        mean_w: sum / count,
        kept: kept.expect("fell out"),
    };
    println!(
        "{machine:?}: up in {up_s:.1} s for {:.1} Wb, lit {:.1} s later, burned {:.1} s at {:.1} MW, H-mode kept to {:.2}",
        came.risen_wb,
        came.lit_s,
        came.burned_s,
        came.mean_w * 1.0e-6,
        came.kept
    );
    came
}

#[test]
fn iters_pulse_lasts_as_long_as_published() {
    let came = whole(ReactorMachine::Iter);
    // Sips et al. (2014), §V.A: 20 Wb and then 190 to 225 to bring the current up, and at least 300 s of burning; Creely et al.
    // (2020), Table 1, 400 s. Up to 500 is spoken of.
    assert!(
        (190.0..225.0).contains(&(came.risen_wb - 20.0)),
        "{}",
        came.risen_wb
    );
    assert!((400.0..520.0).contains(&came.burned_s), "{}", came.burned_s);
    assert!(came.lit_s < 5.0);
    assert!((came.mean_w / 500.0e6 - 1.0).abs() < 0.04);
    // H-mode is kept to two thirds or a half of the current, §III.B: here, till the heating goes off at a half.
    assert!((came.kept - 0.5).abs() < 0.03, "{}", came.kept);
}

#[test]
fn sparcs_pulse_lasts_half_as_long_again_as_it_is_designed_to() {
    let came = whole(ReactorMachine::Sparc);
    // Ten seconds of full current are asked of it: Creely et al. (2020), §2. The flux that makes its plasma and its ramps are chosen.
    assert!((14.0..17.0).contains(&came.burned_s), "{}", came.burned_s);
    assert!(came.lit_s < 2.0);
    assert!((1.1e8..1.4e8).contains(&came.mean_w), "{:e}", came.mean_w);
}

#[test]
fn sparc_gets_into_h_mode_thin_and_then_fills_up() {
    let asked = settings(ReactorMachine::Sparc);
    let mut run = Run::new(asked.clone());
    while run.burn.plasma.mode == Mode::Low {
        assert!(run.burn.time_s < 20.0);
        run.step(0.05);
    }
    // Between 1.7e20 and 2.3e20 a cubic metre: Hughes et al. (2020), §2.3.
    let line_e20 = run.burn.discharge.line_density_m3() * 1.0e-20;
    assert!((1.7..2.3).contains(&line_e20), "{line_e20}");
    // The heating stays on until the fuel is in.
    while !run.pulse.lit {
        assert_eq!(run.pulse.run(&asked).heating_mw, 25.0);
        run.step(0.05);
    }
    assert!(run.burn.discharge.electron_density_m3 > 0.9 * 3.1e20);
    assert_eq!(run.pulse.run(&asked).heating_mw, asked.heating_mw);
    // ITER has heating enough as dense as it is asked to be, and is.
    let asked = settings(ReactorMachine::Iter);
    let mut pulse = Pulse::new(&asked);
    pulse.current_ma = asked.current_ma;
    assert_eq!(pulse.run(&asked).density_e20, asked.density_e20);
}

#[test]
fn a_pulse_can_be_ended_and_a_disruption_ends_it() {
    let mut run = Run::new(settings(ReactorMachine::Sparc));
    run.step(1.0);
    let risen = run.pulse.current_ma;
    run.pulse.end(Ending::Asked);
    run.step(0.5);
    assert_eq!(run.pulse.stage, Stage::Falling);
    assert!(run.pulse.current_ma < risen);
    // Its field gives back the flux it took.
    let used = run.pulse.used_wb;
    run.step(0.5);
    assert!(run.pulse.used_wb < used);
    // Ended again, it goes on as it was.
    let was = run.pulse;
    run.pulse.end(Ending::Asked);
    assert_eq!(run.pulse, was);

    let mut lost = Run::new(settings(ReactorMachine::Sparc));
    lost.burn.watch(Some(Limit::Kink), 2.0);
    lost.step(0.01);
    assert_eq!(lost.pulse.stage, Stage::Over);
    assert_eq!(lost.burn.disruption.unwrap().limit, Some(Limit::Kink));
}

#[test]
fn without_heating_there_is_no_h_mode_and_none_is_forced() {
    let mut asked = settings(ReactorMachine::Sparc);
    asked.heating_mw = 0.0;
    let mut run = Run::new(asked);
    run.until(Stage::Falling, |r| {
        assert_eq!(r.pulse.run(&r.settings).heating_mw, 0.0);
        assert_eq!(r.burn.plasma.mode, Mode::Low);
    });
    assert!(!run.pulse.lit);
}

#[test]
fn a_ramp_takes_fifteen_seconds_to_watch_if_it_is_longer_than_that() {
    let s = settings(ReactorMachine::Iter);
    let mut pulse = Pulse::new(&s);
    let rise_s = (s.current_ma - pulse.current_ma) / s.machine.ramps_ma_s().0;
    assert!((rise_s / pulse.quickened(&s) - REACTOR_PULSE_WATCHED_S).abs() < 1.0e-9);
    pulse.stage = Stage::Burning;
    assert_eq!(pulse.quickened(&s), 1.0);
    let s = settings(ReactorMachine::Sparc);
    assert_eq!(Pulse::new(&s).quickened(&s), 1.0);
}

#[test]
fn a_slow_computers_long_frames_make_the_same_pulse() {
    // A tenth of a second is the longest frame the view takes.
    let burn = |frame_s: f64| {
        let mut run = Run::new(settings(ReactorMachine::Sparc));
        let (mut most_w, mut made_j) = (0.0_f64, 0.0);
        while run.pulse.stage != Stage::Over {
            run.step(frame_s);
            most_w = most_w.max(run.burn.flow.fusion_w);
            made_j += run.burn.flow.fusion_w * frame_s;
        }
        println!(
            "{frame_s} s frames: {most_w:e} W at most, {made_j:e} J, burned {}",
            run.pulse.burned_s
        );
        (made_j, run.pulse.burned_s)
    };
    let (fine_j, fine_s) = burn(0.01);
    let (coarse_j, coarse_s) = burn(0.15);
    assert!((coarse_j / fine_j - 1.0).abs() < 0.1);
    assert!((coarse_s / fine_s - 1.0).abs() < 0.1);
}
