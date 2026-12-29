//! Tests for [`crate::projects::fluids::stellarator_run`], `#[path]`-included into it: it lights itself, burns on within its limits, and is shut down or lost as it should be.

use super::*;
use crate::projects::fluids::reactor::ReactorMachine;
use crate::projects::fluids::stellarator::settled;

/// The shipped run.
fn shipped() -> ReactorSettings {
    ReactorSettings::default().with_machine(ReactorMachine::Stellarator)
}

/// `run` after `span_s` more.
fn on(run: &mut Run, span_s: f64) {
    for _ in 0..(span_s / 0.25).round() as usize {
        run.advance(0.25);
    }
}

#[test]
fn it_lights_itself_and_then_burns_on_as_designed() {
    let mut run = Run::new(&shipped()).unwrap();
    let mut lit_s = None;
    let mut nearest: (f64, Option<Limit>) = (0.0, None);
    for k in 0..2400 {
        run.advance(0.25);
        if lit_s.is_none() && run.stage == Stage::Burning {
            lit_s = Some(0.25 * f64::from(k));
        }
        for (limit, share) in nearness(&run.settings, &run.burn, &run.loads, run.into_w()) {
            if share > nearest.0 {
                nearest = (share, Some(limit));
            }
        }
        assert!(run.criticals().is_empty(), "{k}: {:?}", run.criticals());
        assert!(run.burn.disruption.is_none() && run.protection.shut_down.is_none());
    }
    println!(
        "lit in {lit_s:?} s, nearest {nearest:?}, {:.0} MW",
        run.burn.flow.fusion_w * 1.0e-6
    );
    assert!(
        lit_s.unwrap() < 0.5 * REACTOR_STELLARATOR_LIT_S,
        "{lit_s:?}"
    );
    // Its plates are given what its plasma lets out, and bear it.
    let plates = run.loads.target_w_m2;
    println!("{:.1} MW/m² on its plates", plates * 1.0e-6);
    assert_eq!(plates, plates_w_m2(&run.burn.flow));
    assert!((0.3..0.95).contains(&(plates / REACTOR_PLATES_BEAR_W_M2)));
    // What the design was reckoned at, by another way of running it.
    let designed = settled(&REACTOR_STELLARATOR, REACTOR_STELLARATOR_RUN, 1.0).unwrap();
    let ratio = run.burn.flow.fusion_w / designed.fusion_w;
    assert!((ratio - 1.0).abs() < 0.02, "{ratio}");
    assert!(nearest.0 < 0.95 && run.protection.turns_down.is_none());
}

#[test]
fn it_is_shut_down_without_passing_a_limit_and_with_little_heat_left() {
    let mut run = Run::new(&shipped()).unwrap();
    on(&mut run, 200.0);
    let held_j = run.burn.flow.thermal_j;
    run.stop();
    let mut took_s = 0.0;
    while run.burn.disruption.is_none() && took_s < 600.0 {
        run.advance(0.25);
        took_s += 0.25;
        assert!(run.criticals().is_empty(), "{:?}", run.criticals());
    }
    let end = run.burn.disruption.unwrap();
    println!("{took_s} s, {:.2} of its heat left", end.heat_j() / held_j);
    assert!(end.limit.is_none() && end.heat_j() < 0.5 * held_j);
    on(&mut run, 2.0);
    assert!(run.burn.disruption.unwrap().is_over() && run.burn.flow.fusion_w < 1.0);
    assert!(run.harm.is_empty());
}

#[test]
fn too_much_fuel_is_held_back_or_puts_it_out() {
    let much = ReactorSettings {
        density_e20: 3.0,
        ..shipped()
    };
    let mut guarded = Run::new(&much).unwrap();
    on(&mut guarded, 200.0);
    println!("{:?}", guarded.criticals());
    assert!(
        guarded.protection.holds_fuel && guarded.burn.disruption.is_none_or(|d| d.limit.is_none())
    );
    let mut bare = Run::new(&ReactorSettings {
        protection: false,
        ..much
    })
    .unwrap();
    on(&mut bare, 200.0);
    let lost = bare.burn.disruption.unwrap();
    assert_eq!(lost.limit, Some(Limit::Density));
    assert!(lost.thermal_s > 0.1 && lost.is_over());
}

#[test]
fn more_field_than_its_coils_bear_ends_it() {
    let mut run = Run::new(&ReactorSettings {
        field_t: 1.3 * REACTOR_STELLARATOR.field_t,
        protection: false,
        ..shipped()
    })
    .unwrap();
    on(&mut run, 5.0);
    assert_eq!(run.burn.disruption.unwrap().limit, Some(Limit::Steel));
    assert_eq!(run.harm, [Harm::Coil]);
    // Guarded, it is let down before.
    let mut run = Run::new(&ReactorSettings {
        field_t: 1.3 * REACTOR_STELLARATOR.field_t,
        ..shipped()
    })
    .unwrap();
    on(&mut run, 5.0);
    assert!(run.burn.disruption.unwrap().is_mitigated && run.harm.is_empty());
}

#[test]
fn no_current_is_run_in_it_whatever_is_asked() {
    let settings = ReactorSettings {
        current_ma: 10.0,
        drives_current: true,
        ..shipped()
    };
    let run = Run::new(&settings).unwrap();
    let life = settings.lifecycle(run.volume_m3);
    assert_eq!(life.discharge.machine.current_a, 0.0);
    assert_eq!(life.discharge.pushed_a_m2, 0.0);
    assert!(life.sawteeth.is_none() && life.bursts.is_none());
}

#[test]
fn no_limit_is_passed_however_short_a_frame_is() {
    // As long as its limits are looked at, and as short as a frame: a pellet lands within one.
    std::thread::scope(|s| {
        for step_s in [0.1, 0.05, 1.0 / 60.0, 1.0 / 144.0] {
            s.spawn(move || {
                let mut run = Run::new(&shipped()).unwrap();
                let (mut most, mut run_s) = (0.0_f64, 0.0);
                while run_s < 100.0 {
                    run.advance(step_s);
                    run_s += step_s;
                    let all = run.criticals();
                    assert!(all.is_empty(), "{step_s} {run_s}: {all:?}");
                    most = most.max(on_divertor(&run.burn.discharge.machine, run.into_w()));
                }
                println!(
                    "{step_s:.4}: {most:.3}, {:.0} MW",
                    run.burn.flow.fusion_w * 1.0e-6
                );
            });
        }
    });
}
