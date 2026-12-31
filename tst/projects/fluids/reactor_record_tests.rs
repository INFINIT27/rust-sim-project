//! Tests for [`crate::projects::fluids::reactor_record`], `#[path]`-included into it: what is written down is what the reactor does. And the survey that writes the three of `13 m` down side by side.

use super::*;
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::projects::fluids::constants::REACTOR_WAVES_MEASURED_A_W_M2;
use crate::projects::fluids::reactor::{hold, HeldPlasma, ReactorMachine};

/// The run that suits `machine` best (`each_run_as_suits_it` in `reactor_compare`'s tests), its waves driving no better than has been measured.
fn as_suits(machine: ReactorMachine) -> ReactorSettings {
    let shipped = ReactorSettings::default().with_machine(machine);
    match machine {
        ReactorMachine::Stellarator => shipped,
        ReactorMachine::Hybrid => as_measured(ReactorSettings {
            current_ma: 10.5,
            density_e20: shipped.density_e20 * 10.5 / shipped.current_ma,
            heating_mw: 170.0,
            ..shipped
        }),
        _ => as_measured(shipped),
    }
}

/// `asked` with its waves driving what has been measured once it burns.
fn as_measured(asked: ReactorSettings) -> ReactorSettings {
    let volume_m3 = Equilibrium::new(asked.tokamak(), 0.0).unwrap().volume_m3();
    let life = asked.lifecycle(volume_m3);
    let heating_w = asked.heating_mw * 1.0e6;
    let mut burn = Burn::new(&life, 1.0, 8.0).unwrap();
    burn.advance(&life, heating_w, 240.0);
    let wave_drive = REACTOR_WAVES_MEASURED_A_W_M2 * heating_w / burn.discharge.pushed_a_m2;
    ReactorSettings {
        wave_drive,
        ..asked
    }
}

/// The field of `asked`, a tokamak.
fn field(asked: &ReactorSettings) -> HeldPlasma {
    let volume_m3 = Equilibrium::new(asked.tokamak(), 0.0).unwrap().volume_m3();
    hold(&asked.discharge(volume_m3), 8.0).unwrap()
}

/// `asked` about to begin, in `held` if it is a tokamak.
fn begun<'a>(asked: &ReactorSettings, held: Option<&'a HeldPlasma>) -> Running<'a> {
    match held {
        Some(held) => Running::Tokamak(Box::new(Tokamak::new(asked.clone(), held))),
        None => Running::Stellarator(Box::new(Stellarator::new(asked).unwrap())),
    }
}

#[test]
fn what_is_noted_is_the_mean_of_what_the_reactor_did() {
    let asked = as_suits(ReactorMachine::Stellarator);
    let mut run = begun(&asked, None);
    let mut same = run.clone();
    let noted = run.record(Happening::Nothing, 3.0, 1.0);
    assert_eq!(noted.len(), 3);
    for (k, sample) in noted.iter().enumerate() {
        let mut fused = 0.0;
        for _ in 0..20 {
            same.step();
            fused += same.burn().flow.fusion_w / 20.0;
        }
        assert!((sample.time_s - (k as f64 + 1.0)).abs() < 1.0e-9);
        assert!((sample.fusion_w - fused).abs() <= 1.0e-9 * fused);
    }
    assert_eq!(noted[0].each().len(), Sample::NAMES.len());
}

#[test]
fn what_is_taken_away_for_a_while_is_given_back_as_it_was() {
    let asked = as_suits(ReactorMachine::Stellarator);
    let mut run = begun(&asked, None);
    run.record(Happening::Nothing, 60.0, 1.0);
    let noted = run.record(Happening::HeatingOff(2.0), 4.0, 1.0);
    assert_eq!(run.asked(), &asked);
    // Lit, it is heated with more than it is asked for: with none asked for, no more than that.
    assert!(noted[1].heating_w <= noted[3].heating_w);
    let mut run = begun(&asked, None);
    run.record(Happening::HoldsHeat(0.9), 1.0, 1.0);
    assert!((run.asked().confinement - 0.9 * asked.confinement).abs() < 1.0e-12);
}

/// The three compared, by their names.
const THREE: [(&str, ReactorMachine); 3] = [
    ("13-T", ReactorMachine::Slim),
    ("13-H", ReactorMachine::Hybrid),
    ("13-S", ReactorMachine::Stellarator),
];

/// How long each is left to settle from cold, and then recorded for, in seconds.
const RECORDED_S: f64 = 900.0;

/// Its plasma holds its heat `tenths` tenths as well, and a minute later `machine` is run as gives the grid most then, with nothing to spare: the tokamaks as `how_much_worse_each_could_hold_its_heat` in `reactor_compare`'s tests has it, and the stellarator as was found best with its guard on.
fn answered(machine: ReactorMachine, tenths: u8) -> Happening {
    let (current_ma, density_e20, heating_mw) = match (machine, tenths) {
        (ReactorMachine::Stellarator, 10) => (0.0, 1.3, 110.0),
        (ReactorMachine::Stellarator, 9) => (0.0, 1.3, 143.0),
        (ReactorMachine::Stellarator, _) => (0.0, 1.3, 160.0),
        (ReactorMachine::Hybrid, 9 | 10) => (10.5, 0.477, 160.0),
        (ReactorMachine::Hybrid, _) => (10.5, 0.477, 170.0),
        (_, 10) => (10.25, 0.465, 140.0),
        (_, 9) => (10.5, 0.476, 150.0),
        (_, _) => (10.5, 0.476, 160.0),
    };
    let share = f64::from(tenths) / 10.0;
    Happening::Answered {
        share,
        after_s: 60.0,
        current_ma,
        density_e20,
        heating_mw,
    }
}

/// What is done to `machine`, and the start of its line in the README's table.
fn happenings(machine: ReactorMachine) -> [(&'static str, &'static str, Happening); 11] {
    [
        ("steady", "Nothing happens", Happening::Nothing),
        ("pushed", "…but a minute later", answered(machine, 10)),
        (
            "heat_held_0.9",
            "It holds its heat `0.9`",
            Happening::HoldsHeat(0.9),
        ),
        (
            "heat_held_0.9_answered",
            "…`0.9`, and a minute later",
            answered(machine, 9),
        ),
        ("heat_held_0.8", "…`0.8` times", Happening::HoldsHeat(0.8)),
        (
            "heat_held_0.8_answered",
            "…`0.8`, and a minute later",
            answered(machine, 8),
        ),
        (
            "heating_0.8",
            "A fifth of its heating",
            Happening::HeatingShare(0.8),
        ),
        (
            "heating_off_5s",
            "All of it is, for `5 s`",
            Happening::HeatingOff(5.0),
        ),
        (
            "heating_off_60s",
            "…for `60 s`",
            Happening::HeatingOff(60.0),
        ),
        ("no_pellets_30s", "No pellets", Happening::NoPellets(30.0)),
        ("stop", "It is asked to stop", Happening::Stop),
    ]
}

/// `machine` from cold, and then through each of [`happenings`] from the same moment: what was noted a second, and the limit it was lost to.
fn recorded(machine: ReactorMachine) -> Vec<(&'static str, Vec<Sample>, Option<Limit>)> {
    let asked = as_suits(machine);
    let held = (!machine.is_stellarator()).then(|| field(&asked));
    let mut run = begun(&asked, held.as_ref());
    let start = run.record(Happening::Nothing, RECORDED_S, 1.0);
    assert!(run.burn().disruption.is_none());
    let mut all = vec![("start", start, None)];
    all.extend(std::thread::scope(|scope| {
        let parts: Vec<_> = happenings(machine)
            .into_iter()
            .map(|(what, _, happens)| {
                let mut run = run.clone();
                scope.spawn(move || {
                    let noted = run.record(happens, RECORDED_S, 1.0);
                    (what, noted, run.burn().disruption.and_then(|d| d.limit))
                })
            })
            .collect();
        parts
            .into_iter()
            .map(|p| p.join().unwrap())
            .collect::<Vec<_>>()
    }));
    all
}

#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn the_readmes_table_is_what_was_recorded() {
    let readme = include_str!("../../../src/projects/fluids/README.md");
    std::thread::scope(|scope| {
        for (column, (name, machine)) in THREE.into_iter().enumerate() {
            scope.spawn(move || {
                for (what, _, limit, mean_mw) in means(machine) {
                    let line = happenings(machine).iter().find(|h| h.0 == what).unwrap().1;
                    let row = readme
                        .lines()
                        .find(|l| l.trim_start().starts_with(&format!("| {line}")))
                        .unwrap_or_else(|| panic!("no line for {what}"));
                    let cell = row.split('|').nth(column + 2).unwrap().trim();
                    if let Some(limit) = limit {
                        assert_eq!(limit, Limit::Density, "{name} {what}");
                        assert_eq!(cell, "lost", "{name} {what}");
                    } else {
                        let said: f64 = cell
                            .trim_matches('`')
                            .trim_end_matches(" MW")
                            .replace('−', "-")
                            .parse()
                            .unwrap();
                        assert!((said - mean_mw).abs() < 1.0, "{name} {what}: {mean_mw} MW");
                    }
                }
            });
        }
    });
}

/// Of each happening to `machine`: what was noted, what it was lost to, and what it gave the grid on average, in megawatts.
fn means(machine: ReactorMachine) -> Vec<(&'static str, Vec<Sample>, Option<Limit>, f64)> {
    let all = recorded(machine).into_iter().skip(1);
    all.map(|(what, noted, limit)| {
        let grid_mw = Sample::mean(&noted).grid_w * 1.0e-6;
        (what, noted, limit, grid_mw)
    })
    .collect()
}

#[test]
fn the_stellarator_rides_out_half_its_heating_lost_but_not_all_of_it() {
    let asked = as_suits(ReactorMachine::Stellarator);
    let mut lit = begun(&asked, None);
    lit.record(Happening::Nothing, 100.0, 1.0);
    let lost_to = |happens: Happening| {
        let mut run = lit.clone();
        run.record(happens, 200.0, 1.0);
        run.burn().disruption.and_then(|d| d.limit)
    };
    assert_eq!(lost_to(Happening::HeatingShare(0.5)), None);
    assert_eq!(lost_to(Happening::HeatingShare(0.1)), Some(Limit::Density));
    // Its limit falls with its heating, and it is let be past one for half a second.
    assert_eq!(lost_to(Happening::HeatingOff(0.4)), None);
    assert_eq!(lost_to(Happening::HeatingOff(1.0)), Some(Limit::Density));
}

#[test]
fn the_slim_tokamak_rides_out_what_ends_the_stellarator() {
    let asked = as_suits(ReactorMachine::Slim);
    let held = field(&asked);
    let mut run = begun(&asked, Some(&held));
    let before = *run.record(Happening::Nothing, 150.0, 1.0).last().unwrap();
    let after = run.record(Happening::HeatingOff(5.0), 60.0, 1.0);
    assert!(run.burn().disruption.is_none());
    let used_wb = after.last().unwrap().used_wb - before.used_wb;
    assert!((0.05..1.0).contains(&used_wb), "{used_wb} Wb");
    let settled = Sample::mean(&after[30..]);
    assert!((settled.fusion_w / before.fusion_w - 1.0).abs() < 0.05);
}

#[test]
fn a_finer_step_gives_the_same() {
    let fuses = |machine: ReactorMachine, step_s: f64| {
        let asked = as_suits(machine);
        let held = (!machine.is_stellarator()).then(|| field(&asked));
        let mut run = begun(&asked, held.as_ref());
        let mut step = |span_s: f64| {
            let count = (span_s / step_s).round() as usize;
            let mut sum_w = 0.0;
            for _ in 0..count {
                match &mut run {
                    Running::Tokamak(run) => run.step(step_s),
                    Running::Stellarator(run) => drop(run.advance(step_s)),
                }
                sum_w += run.burn().flow.fusion_w;
            }
            sum_w / count as f64
        };
        step(150.0);
        step(150.0)
    };
    for machine in [ReactorMachine::Slim, ReactorMachine::Stellarator] {
        let [usual_w, finer_w] =
            [REACTOR_RUN_STEP_S, REACTOR_RUN_STEP_S / 3.0].map(|step_s| fuses(machine, step_s));
        println!("{machine:?}: {usual_w:e} W, {finer_w:e} W");
        assert!((finer_w / usual_w - 1.0).abs() < 0.02, "{machine:?}");
    }
}

/// The three of `13 m`, brought up from cold, left to settle, and then each done the same to: `target/reactor-records/*.csv`, a line a second.
/// `cargo test --release -- --ignored each_is_written_down --nocapture`, under a minute.
#[test]
#[ignore = "a survey, not a check"]
fn each_is_written_down_through_the_same() {
    let to = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/reactor-records");
    std::fs::create_dir_all(&to).unwrap();
    std::thread::scope(|scope| {
        for (name, machine) in THREE {
            let to = &to;
            scope.spawn(move || {
                let asked = as_suits(machine);
                println!(
                    "{name}: {} MA, {:.3}, {} MW, waves {:.3}, solenoid {:.0} Wb",
                    asked.current_ma,
                    asked.density_e20,
                    asked.heating_mw,
                    asked.wave_drive,
                    if machine.is_stellarator() { 0.0 } else { machine.flux_wb().0 },
                );
                for (what, noted, limit) in recorded(machine) {
                    let mut text = Sample::NAMES.join(",") + "\n";
                    for sample in &noted {
                        let cells = sample.each().map(|v| format!("{v:.5}"));
                        text += &(cells.join(",") + "\n");
                    }
                    std::fs::write(to.join(format!("{name}_{what}.csv")), text).unwrap();
                    let mean = |all: &[Sample]| Sample::mean(all).grid_w * 1.0e-6;
                    println!(
                        "{name} {what}: grid {:.1} MW all told, {:.1} in the last minute, lost to {limit:?}",
                        mean(&noted),
                        mean(&noted[noted.len() - 60..]),
                    );
                }
            });
        }
    });
}
