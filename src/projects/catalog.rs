//! Every project's experiments in one list: what the picker, the menu, `--list` and `--help` show.
//!
//! Each project keeps its own catalog ([`ExperimentId`] for the interstellar experiments,
//! [`FluidExperimentId`] for the fluid ones), because everything that builds a run is written
//! against it. This module only lists them side by side, grouped by [`Project`], so anything that
//! shows a list of experiments reads one place, in one order, and a new project is added here once.

use crate::projects::fluids::catalog::FluidExperimentId;
use crate::projects::interstellar::catalog::ExperimentId;
use crate::projects::interstellar::selection::Selection;
use crate::projects::launch::Launch;

/// A project: a group of experiments that explore one kind of physics.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Project {
    /// Gravity at astronomical scale, in `10⁹ m` units: `experiment_1` to `experiment_10`, and `experiment_15`.
    Interstellar,
    /// Water and air you could stand in, in metres: `experiment_11` to `experiment_14`.
    Fluids,
}

impl Project {
    /// Every project, in the order the picker and the menu list them.
    pub const ALL: [Self; 2] = [Self::Interstellar, Self::Fluids];

    /// The project's heading in the picker and the menu.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Interstellar => "Interstellar",
            Self::Fluids => "Fluids",
        }
    }

    /// One line on what the project's experiments have in common.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Interstellar => {
                "Gravity at astronomical scale: planets colliding, orbits, black holes and a \
                 wormhole."
            }
            Self::Fluids => {
                "Water and air at the scale you could stand in: streams, creeks, and wind past a \
                 shape."
            }
        }
    }

    /// The project's experiments, in catalog order.
    pub fn experiments(&self) -> Vec<CatalogEntry> {
        match self {
            Self::Interstellar => ExperimentId::ALL
                .into_iter()
                .map(CatalogEntry::Interstellar)
                .collect(),
            Self::Fluids => FluidExperimentId::ALL
                .into_iter()
                .map(CatalogEntry::Fluids)
                .collect(),
        }
    }
}

/// One experiment of any project.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CatalogEntry {
    /// An interstellar experiment.
    Interstellar(ExperimentId),
    /// A fluid experiment.
    Fluids(FluidExperimentId),
}

impl CatalogEntry {
    /// Every experiment of every project, project by project, each in its catalog order.
    ///
    /// # Examples
    ///
    /// ```
    /// use physics_sandbox::{CatalogEntry, Project};
    ///
    /// let all = CatalogEntry::all();
    /// assert_eq!(all.first().map(|entry| entry.slug()), Some("experiment_1"));
    /// assert!(all.iter().any(|entry| entry.project() == Project::Fluids));
    /// ```
    pub fn all() -> Vec<Self> {
        Project::ALL
            .iter()
            .flat_map(|project| project.experiments())
            .collect()
    }

    /// The project it belongs to.
    pub fn project(&self) -> Project {
        match self {
            Self::Interstellar(_) => Project::Interstellar,
            Self::Fluids(_) => Project::Fluids,
        }
    }

    /// Its canonical slug, such as `experiment_11`.
    pub fn slug(&self) -> &'static str {
        match self {
            Self::Interstellar(id) => id.slug(),
            Self::Fluids(id) => id.slug(),
        }
    }

    /// Its short human label.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Interstellar(id) => id.name(),
            Self::Fluids(id) => id.name(),
        }
    }

    /// One line on what it does and what to watch for.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Interstellar(id) => id.description(),
            Self::Fluids(id) => id.description(),
        }
    }

    /// The run that starts it fresh: an interstellar experiment with a new seed, where it has one
    /// to draw.
    pub fn launch(&self) -> Launch {
        match *self {
            Self::Interstellar(id) => Launch::Interstellar(Selection { id, seed: None }),
            Self::Fluids(id) => Launch::Fluids(id),
        }
    }

    /// Whether `R` launches a spacecraft in it. The same as its spec's `launches`, without
    /// building it (`tst/projects/catalog_tests.rs` checks the two agree).
    pub fn flies_spacecraft(&self) -> bool {
        matches!(
            self,
            Self::Interstellar(
                ExperimentId::ThreeBodyRing
                    | ExperimentId::SolarSystem
                    | ExperimentId::Jovian
                    | ExperimentId::EarthMoon
            )
        )
    }

    /// Whether its planets are built from particles, so that the particle count, the planets'
    /// material and the GPU's algorithms shape it.
    pub fn has_particle_planets(&self) -> bool {
        matches!(
            self,
            Self::Interstellar(ExperimentId::GiantImpact | ExperimentId::MoonForming)
        )
    }

    /// Whether it draws a black hole or a wormhole by ray-marching.
    pub fn has_ray_marched_view(&self) -> bool {
        matches!(
            self,
            Self::Interstellar(
                ExperimentId::BlackHole
                    | ExperimentId::Wormhole
                    | ExperimentId::BinaryBlackHole
                    | ExperimentId::HigherBlackHole
            )
        )
    }
}

impl Launch {
    /// The catalog entry this run starts.
    pub fn entry(&self) -> CatalogEntry {
        match *self {
            Self::Interstellar(selection) => CatalogEntry::Interstellar(selection.id),
            Self::Fluids(id) => CatalogEntry::Fluids(id),
        }
    }
}

#[cfg(test)]
#[path = "../../tst/projects/catalog_tests.rs"]
mod tests;
