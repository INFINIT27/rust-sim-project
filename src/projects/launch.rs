//! What to launch: an experiment of any project, picked on the command line or from the menu.
//!
//! The interstellar project's [`parse_args`] and [`Selection`] predate a second project, and
//! everything that runs a [`Scene`](crate::core::scene::Scene) is built on them. This module sits
//! above both projects and adds the fluid ones beside them, rather than reworking that:
//! [`parse_launch`] reads a fluid experiment's name itself and hands every other command line to
//! [`parse_args`] unchanged. [`Launch`] is what `main.rs` runs and what the menu relaunches.
//!
//! A command line with nothing on it opens the experiment picker ([`LaunchCommand::Pick`]), from
//! which any experiment of any project starts. Anything else parses as it always has: `--seed 7`
//! alone still runs `experiment_1`.

use crate::projects::catalog::CatalogEntry;
use crate::projects::fluids::catalog::FluidExperimentId;
use crate::projects::interstellar::catalog::catalog_lines;
use crate::projects::interstellar::selection::{
    help_text, parse_args, Command, ParseError, Selection,
};

/// One run: which project's app to build, and what to build in it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Launch {
    /// An interstellar experiment: a [`Scene`](crate::core::scene::Scene), and its seed.
    Interstellar(Selection),
    /// A fluid experiment: a grid of water in metres. It has nothing to randomise.
    Fluids(FluidExperimentId),
}

impl From<Selection> for Launch {
    fn from(selection: Selection) -> Self {
        Self::Interstellar(selection)
    }
}

impl From<FluidExperimentId> for Launch {
    fn from(id: FluidExperimentId) -> Self {
        Self::Fluids(id)
    }
}

impl Launch {
    /// The command-line arguments that launch this again; [`parse_launch`] reads them back.
    ///
    /// # Examples
    ///
    /// ```
    /// use physics_sandbox::{parse_launch, FluidExperimentId, Launch, LaunchCommand};
    ///
    /// let launch = Launch::Fluids(FluidExperimentId::Stream);
    /// assert_eq!(launch.to_args(), ["experiment_11"]);
    /// assert_eq!(parse_launch(launch.to_args()), Ok(LaunchCommand::Run(launch)));
    /// ```
    pub fn to_args(&self) -> Vec<String> {
        match self {
            Self::Interstellar(selection) => selection.to_args(),
            Self::Fluids(id) => vec![id.slug().to_string()],
        }
    }

    /// The experiment's human label.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Interstellar(selection) => selection.id.name(),
            Self::Fluids(id) => id.name(),
        }
    }
}

/// What `main.rs` should do: [`Command`] with a [`Launch`] in place of a [`Selection`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LaunchCommand {
    /// Open the window and run this.
    Run(Launch),
    /// Open the window on the experiment picker: the command line named nothing.
    Pick,
    /// Print every project's catalog and exit.
    List,
    /// Print usage and exit.
    Help,
}

/// Parse the arguments after the program name, as [`parse_args`] does, but knowing every
/// project's experiments.
///
/// No arguments at all (or only blank ones) is [`LaunchCommand::Pick`]: the picker opens.
///
/// A fluid experiment's name is taken out first. What remains is parsed by [`parse_args`], so
/// `--help`, `--list`, a bad flag or a bad seed behave exactly as they do for any experiment. A
/// `--seed` beside a fluid experiment is accepted and ignored, as it is by every experiment with
/// nothing to randomise.
///
/// # Examples
///
/// ```
/// use physics_sandbox::{parse_launch, ExperimentId, FluidExperimentId, Launch, LaunchCommand};
///
/// assert_eq!(
///     parse_launch(["stream"]),
///     Ok(LaunchCommand::Run(Launch::Fluids(FluidExperimentId::Stream)))
/// );
/// match parse_launch(["2"]) {
///     Ok(LaunchCommand::Run(Launch::Interstellar(selection))) => {
///         assert_eq!(selection.id, ExperimentId::ThreeBodyRing)
///     }
///     other => panic!("expected the three-body ring, got {other:?}"),
/// }
/// ```
pub fn parse_launch<I, S>(args: I) -> Result<LaunchCommand, ParseError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let args: Vec<String> = args
        .into_iter()
        .map(|arg| arg.as_ref().to_string())
        .collect();
    if args.iter().all(|arg| arg.trim().is_empty()) {
        return Ok(LaunchCommand::Pick);
    }

    // The positional arguments, as `parse_args` reads them: not a flag, not the value after
    // `--seed`, and not the bare words `help` and `list`.
    let mut positional = Vec::new();
    let mut after_seed = false;
    for (index, arg) in args.iter().enumerate() {
        let token = arg.trim();
        if after_seed {
            after_seed = false;
            continue;
        }
        if token == "--seed" {
            after_seed = true;
            continue;
        }
        if token.is_empty() || token.starts_with('-') || matches!(token, "help" | "list") {
            continue;
        }
        positional.push(index);
    }

    let fluid = positional
        .iter()
        .find_map(|&index| FluidExperimentId::find(&args[index]).map(|id| (index, id)));
    let Some((at, id)) = fluid else {
        return Ok(match parse_args(&args)? {
            Command::Run(selection) => LaunchCommand::Run(Launch::Interstellar(selection)),
            Command::List => LaunchCommand::List,
            Command::Help => LaunchCommand::Help,
        });
    };

    let rest: Vec<&String> = args
        .iter()
        .enumerate()
        .filter(|&(index, _)| index != at)
        .map(|(_, arg)| arg)
        .collect();
    match parse_args(&rest) {
        Ok(Command::Help) => Ok(LaunchCommand::Help),
        Ok(Command::List) => Ok(LaunchCommand::List),
        // A bad flag or seed, as for any experiment.
        Err(error) if !matches!(error, ParseError::UnknownExperiment(_)) => Err(error),
        // A second experiment of either kind, known or not (`parse_args` has just called a
        // second fluid name unknown): refused, naming the second, as `parse_args` refuses two
        // of its own.
        _ => match positional.get(1) {
            Some(&second) => Err(ParseError::TooManyExperiments(
                args[second].trim().to_string(),
            )),
            None => Ok(LaunchCommand::Run(Launch::Fluids(id))),
        },
    }
}

/// Every project's experiments, one line each, in catalog order: what `--list` prints.
pub fn all_catalog_lines() -> Vec<String> {
    CatalogEntry::all()
        .iter()
        .map(|entry| {
            format!(
                "{:<14} {} — {}",
                entry.slug(),
                entry.name(),
                entry.description()
            )
        })
        .collect()
}

/// The usage text `--help` prints: [`help_text`], with the fluid experiments listed after the
/// interstellar ones, and the picker named as what an empty command line opens.
pub fn launch_help_text() -> String {
    let text = help_text().replace(
        "With no experiment given, `experiment_1` runs.",
        "With no arguments at all, a picker of every experiment opens;\nwith only flags, \
         `experiment_1` runs.",
    );
    let interstellar = catalog_lines();
    let Some(last) = interstellar.last() else {
        return text;
    };
    let line = format!("    {last}\n");
    let Some(at) = text.find(&line).map(|start| start + line.len()) else {
        return text;
    };
    let fluids: String = all_catalog_lines()[interstellar.len()..]
        .iter()
        .map(|line| format!("    {line}\n"))
        .collect();
    format!("{}{fluids}{}", &text[..at], &text[at..])
}

#[cfg(test)]
#[path = "../../tst/projects/launch_tests.rs"]
mod tests;
