//! Tests for [`crate::projects::launch`], `#[path]`-included into it.

use super::*;
use crate::projects::interstellar::catalog::ExperimentId;

fn run(args: &[&str]) -> Result<LaunchCommand, ParseError> {
    parse_launch(args.iter().copied())
}

#[test]
fn every_name_of_the_stream_launches_it() {
    for token in [
        "experiment_11",
        "11",
        "stream",
        "water",
        "Stream",
        " water ",
    ] {
        assert_eq!(
            run(&[token]),
            Ok(LaunchCommand::Run(Launch::Fluids(
                FluidExperimentId::Stream
            ))),
            "{token:?}"
        );
    }
}

#[test]
fn an_empty_command_line_opens_the_picker() {
    assert_eq!(run(&[]), Ok(LaunchCommand::Pick));
    assert_eq!(
        run(&["", "  "]),
        Ok(LaunchCommand::Pick),
        "blank arguments name nothing"
    );
}

#[test]
fn flags_with_no_experiment_still_run_the_first_one() {
    let expected = match parse_args(["--seed", "7"]) {
        Ok(Command::Run(selection)) => Ok(LaunchCommand::Run(Launch::Interstellar(selection))),
        other => panic!("`--seed 7` should run, got {other:?}"),
    };
    assert_eq!(run(&["--seed", "7"]), expected);
}

#[test]
fn the_help_says_what_an_empty_command_line_opens() {
    let help = launch_help_text();
    assert!(
        help.contains("a picker of every experiment opens"),
        "{help}"
    );
    assert!(!help.contains("With no experiment given"), "{help}");
}

#[test]
fn an_interstellar_command_line_parses_as_it_always_did() {
    for args in [
        &["2", "--seed", "42"][..],
        &["--seed=7", "wormhole"][..],
        &["experiment_10"][..],
    ] {
        let expected = match parse_args(args.iter().copied()) {
            Ok(Command::Run(selection)) => Ok(LaunchCommand::Run(Launch::Interstellar(selection))),
            other => panic!("{args:?} should run, got {other:?}"),
        };
        assert_eq!(run(args), expected, "{args:?}");
    }
    assert_eq!(
        run(&["nonsense"]),
        Err(ParseError::UnknownExperiment("nonsense".to_string()))
    );
}

#[test]
fn flags_beside_the_stream_behave_as_beside_any_experiment() {
    assert_eq!(run(&["stream", "--help"]), Ok(LaunchCommand::Help));
    assert_eq!(run(&["--list", "stream"]), Ok(LaunchCommand::List));
    assert_eq!(
        run(&["stream", "--bogus"]),
        Err(ParseError::UnknownFlag("--bogus".to_string()))
    );
    assert_eq!(
        run(&["stream", "--seed", "x"]),
        Err(ParseError::InvalidSeed("x".to_string()))
    );
    // A good seed has nothing to randomise, and is accepted.
    assert_eq!(
        run(&["stream", "--seed", "3"]),
        Ok(LaunchCommand::Run(Launch::Fluids(
            FluidExperimentId::Stream
        )))
    );
}

#[test]
fn two_experiments_of_either_kind_are_refused_naming_the_second() {
    assert_eq!(
        run(&["stream", "2"]),
        Err(ParseError::TooManyExperiments("2".to_string()))
    );
    assert_eq!(
        run(&["2", "stream"]),
        Err(ParseError::TooManyExperiments("stream".to_string()))
    );
    assert_eq!(
        run(&["stream", "water"]),
        Err(ParseError::TooManyExperiments("water".to_string()))
    );
}

#[test]
fn a_launch_reads_back_from_its_own_arguments() {
    let launches = [
        Launch::Fluids(FluidExperimentId::Stream),
        Launch::Interstellar(Selection {
            id: ExperimentId::ThreeBodyRing,
            seed: Some(9),
        }),
        Launch::Interstellar(Selection {
            id: ExperimentId::Wormhole,
            seed: None,
        }),
    ];
    for launch in launches {
        assert_eq!(
            parse_launch(launch.to_args()),
            Ok(LaunchCommand::Run(launch))
        );
    }
}

#[test]
fn no_name_belongs_to_two_experiments() {
    for fluid in FluidExperimentId::ALL {
        for token in std::iter::once(fluid.slug()).chain(fluid.aliases().iter().copied()) {
            assert!(
                ExperimentId::ALL.iter().all(|id| !id.matches(token)),
                "`{token}` also names an interstellar experiment"
            );
        }
    }
}

#[test]
fn the_list_and_the_help_name_every_experiment() {
    let lines = all_catalog_lines();
    assert_eq!(
        lines.len(),
        ExperimentId::ALL.len() + FluidExperimentId::ALL.len()
    );
    let help = launch_help_text();
    for id in ExperimentId::ALL {
        assert!(help.contains(id.slug()), "{}", id.slug());
    }
    for id in FluidExperimentId::ALL {
        assert!(lines.iter().any(|line| line.starts_with(id.slug())));
        assert!(
            help.contains(&format!("    {} ", id.slug())),
            "{}",
            id.slug()
        );
    }
    // In the experiments list, after the last interstellar one and before the notes.
    let last = ExperimentId::ALL.last().unwrap().slug();
    let stream = help.find("experiment_11").unwrap();
    assert!(help.find(last).unwrap() < stream);
    assert!(stream < help.find("An experiment may be named").unwrap());
}
