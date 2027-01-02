//! Unit tests for `src/projects/catalog.rs`: every project's experiments in one list.
//!
//! A `#[path]`-included unit-test module (see `tst/README.md`), not an integration test.

use super::*;
use crate::projects::fluids::catalog::FluidExperimentId;
use crate::projects::interstellar::catalog::ExperimentId;
use crate::projects::launch::all_catalog_lines;

#[test]
fn the_list_holds_every_experiment_of_every_project_once_in_catalog_order() {
    let all = CatalogEntry::all();
    assert_eq!(
        all.len(),
        ExperimentId::ALL.len() + FluidExperimentId::ALL.len()
    );
    let slugs: Vec<&str> = all.iter().map(CatalogEntry::slug).collect();
    let expected: Vec<String> = (1..=all.len()).map(|n| format!("experiment_{n}")).collect();
    // Each number once. The numbers go by when an experiment was added, so a project's own are in order but need not follow on.
    for slug in &expected {
        assert!(slugs.contains(&slug.as_str()), "{slug} is missing");
    }
    for project in Project::ALL {
        let numbers: Vec<u32> = project
            .experiments()
            .iter()
            .map(|entry| entry.slug().rsplit('_').next().unwrap().parse().unwrap())
            .collect();
        assert!(numbers.is_sorted(), "{project:?}: {numbers:?}");
    }
}

#[test]
fn each_entry_belongs_to_the_project_that_lists_it() {
    for project in Project::ALL {
        let experiments = project.experiments();
        assert!(!experiments.is_empty(), "{project:?}");
        for entry in experiments {
            assert_eq!(entry.project(), project, "{entry:?}");
        }
        assert!(!project.name().is_empty());
        assert!(!project.description().is_empty());
    }
}

#[test]
fn an_entry_names_and_describes_its_experiment_as_its_project_does() {
    for id in ExperimentId::ALL {
        let entry = CatalogEntry::Interstellar(id);
        assert_eq!(
            (entry.slug(), entry.name(), entry.description()),
            (id.slug(), id.name(), id.description())
        );
    }
    for id in FluidExperimentId::ALL {
        let entry = CatalogEntry::Fluids(id);
        assert_eq!(
            (entry.slug(), entry.name(), entry.description()),
            (id.slug(), id.name(), id.description())
        );
    }
}

#[test]
fn an_entry_launches_itself_with_a_fresh_seed() {
    for entry in CatalogEntry::all() {
        let launch = entry.launch();
        assert_eq!(launch.entry(), entry);
        if let Launch::Interstellar(selection) = launch {
            assert_eq!(selection.seed, None, "{entry:?}");
        }
    }
}

#[test]
fn the_list_printed_by_list_follows_the_catalog() {
    let lines = all_catalog_lines();
    let all = CatalogEntry::all();
    assert_eq!(lines.len(), all.len());
    for (line, entry) in lines.iter().zip(&all) {
        assert!(line.starts_with(entry.slug()), "{line}");
        assert!(line.contains(entry.name()), "{line}");
    }
}

/// `flies_spacecraft` is a shortcut for the spec's `launches`, which takes building the
/// experiment to read.
#[test]
fn an_entry_flies_spacecraft_exactly_where_its_spec_launches_them() {
    for id in ExperimentId::ALL {
        let launches = id.build_default().spec.launches;
        assert_eq!(
            CatalogEntry::Interstellar(id).flies_spacecraft(),
            launches,
            "{id:?}"
        );
    }
    for id in FluidExperimentId::ALL {
        assert!(!CatalogEntry::Fluids(id).flies_spacecraft());
    }
}

#[test]
fn only_the_impacts_build_planets_from_particles() {
    let with: Vec<CatalogEntry> = CatalogEntry::all()
        .into_iter()
        .filter(CatalogEntry::has_particle_planets)
        .collect();
    assert_eq!(
        with,
        [
            CatalogEntry::Interstellar(ExperimentId::GiantImpact),
            CatalogEntry::Interstellar(ExperimentId::MoonForming)
        ]
    );
}
