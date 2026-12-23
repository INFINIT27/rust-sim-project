//! Projects: the simulations, grouped by the kind of physics they explore.
//!
//! Each submodule is one **project**, a bucket of related experiments with its own data, constants,
//! and README. The layers below (`core`, `collision`, `physics_utils`, `time`) are shared by every
//! project. A project builds a world out of them, and `render`, `input` and `ui` show it.
//!
//! | Project | What it holds |
//! | --- | --- |
//! | [`interstellar`] | Gravity at astronomical scale: two- and three-body runs, the solar system, Jupiter's moons, the size ruler, Sgr A*, and the Earth and Moon. It also holds the experiment catalog and the command-line parsing that picks one. |
//! | [`fluids`] | Water and air at the scale you could stand in, in metres: `experiment_11` on, streams, a creek, and wind past a shape. Its worlds are grids of [`crate::fluid`], not scenes. |
//!
//! [`launch`] sits above both: it picks an experiment of either project from the command line,
//! and is what the menu relaunches. [`catalog`] lists every project's experiments together,
//! grouped by project, for the picker, the menu and `--list`.
//!
//! # Import restrictions
//!
//! The same for every project: **`bevy::math` only**. A project describes a world. It may read
//! `core`, `collision`, `fluid`, `physics_utils`, `time`, and `crate::constants`, but not
//! `render`, `input`, or `ui`. Projects do not import each other; only [`launch`] and
//! [`catalog`] read both.

pub mod catalog;
pub mod fluids;
pub mod interstellar;
pub mod launch;
