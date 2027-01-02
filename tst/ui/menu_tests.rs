//! Unit tests for the [`crate::ui::menu`] module.
//!
//! Compiled as a private `#[cfg(test)] mod tests` inside `src/ui/menu.rs` via `#[path]`,
//! not as a standalone integration test.
//!
//! # Why nothing here calls `menu_system`
//!
//! `EguiContexts::ctx_mut()` requires the primary window to already have an egui context,
//! which needs a real window — the same limitation the overlay, crosshair, and compass
//! tests live with (see `tst/ui/README.md`). So the panel's *content* is produced by pure
//! functions and everything worth asserting is asserted against those: [`settings_rows`]
//! and the bindings rows carry the tests, and the painting is kept thin enough to read.
//!
//! What that does not cover is the layout — whether the two grids line up, whether the
//! panel fits its width. `cargo run --release` is the only thing that answers those.

use super::*;
use crate::projects::fluids::catalog::FluidExperimentId;
use crate::projects::interstellar::catalog::ExperimentId;
use crate::render::trail::TrailConfig;
use crate::time::simulation::SimulationClock;

/// The spec, clock, and trail config for a default two-body run.
fn shipped() -> (ExperimentSpec, SimulationClock, TrailConfig) {
    let spec = ExperimentId::GiantImpact.build_default().spec;
    let clock = SimulationClock::new(spec.time_scale);
    (spec, clock, TrailConfig::default())
}

fn value_of(rows: &[SettingsRow], label: &str) -> String {
    rows.iter()
        .find(|row| row.label == label)
        .unwrap_or_else(|| panic!("no `{label}` row"))
        .value
        .clone()
}

// -----------------------------------------------------------------------
// The settings list.
// -----------------------------------------------------------------------

#[test]
fn the_settings_list_names_the_running_experiment_and_its_seed() {
    // The seed is what makes a run repeatable, so it has to be somewhere you can read it
    // without knowing to look at the overlay's `exp` row.
    let (spec, clock, trails) = shipped();
    let rows = settings_rows(&spec, &clock, &trails);

    let experiment = value_of(&rows, "Experiment");
    assert!(experiment.contains(spec.id.name()));
    assert!(experiment.contains(spec.id.slug()));
    assert_eq!(value_of(&rows, "Seed"), format!("{}", spec.seed));
}

#[test]
fn every_row_has_a_label_and_a_value() {
    let (spec, clock, trails) = shipped();

    for row in settings_rows(&spec, &clock, &trails) {
        assert!(!row.label.trim().is_empty());
        assert!(
            !row.value.trim().is_empty(),
            "`{}` has no value, which draws as an unexplained gap",
            row.label
        );
    }
}

#[test]
fn no_two_rows_share_a_label() {
    // Two rows with one label is a reader's worst case: both look authoritative and only
    // one is the setting they were looking for.
    let (spec, clock, trails) = shipped();
    let rows = settings_rows(&spec, &clock, &trails);

    for (index, row) in rows.iter().enumerate() {
        for other in &rows[index + 1..] {
            assert_ne!(row.label, other.label, "`{}` appears twice", row.label);
        }
    }
}

#[test]
fn the_list_reports_the_pause_state_rather_than_assuming_it() {
    // `P` is easy to hit by accident and its effect is invisible in a still frame, which is
    // the whole reason this row exists.
    let (spec, mut clock, trails) = shipped();
    assert_eq!(
        value_of(&settings_rows(&spec, &clock, &trails), "Simulation"),
        "Running"
    );

    clock.toggle_paused();
    assert_eq!(
        value_of(&settings_rows(&spec, &clock, &trails), "Simulation"),
        "Paused"
    );
}

#[test]
fn the_list_follows_the_clock_scale() {
    // Not a constant: `]` and `[` change it at runtime, and the menu must show what the
    // clock actually holds rather than what the experiment asked for.
    let (spec, mut clock, trails) = shipped();
    let before = value_of(&settings_rows(&spec, &clock, &trails), "Time scale");

    clock.multiply_scale(2.0);
    let after = value_of(&settings_rows(&spec, &clock, &trails), "Time scale");

    assert_ne!(before, after, "the row must track the live scale");
}

#[test]
fn the_list_reports_the_trail_setting_both_ways() {
    // `T` is a toggle with no other on-screen indicator, so this row is the only way to
    // tell "trails are off" from "nothing is moving".
    let (spec, clock, mut trails) = shipped();

    let on = value_of(&settings_rows(&spec, &clock, &trails), "Trails");
    assert!(on.starts_with("On"));
    assert!(
        on.contains(&format!("{}", trails.length_units)),
        "an experiment can change the length, so show it: {on:?}"
    );

    trails.visible = false;
    assert_eq!(
        value_of(&settings_rows(&spec, &clock, &trails), "Trails"),
        "Off"
    );
}

#[test]
fn the_list_states_the_unit_scale() {
    // Every length in the app is in world units, and the grid is measured in them. Without
    // this row the numbers in the overlay have no stated meaning.
    let (spec, clock, trails) = shipped();
    let value = value_of(&settings_rows(&spec, &clock, &trails), "Unit scale");

    assert!(value.contains("1 unit"));
    assert!(
        value.contains('m'),
        "the scale has to name a real unit: {value:?}"
    );
}

#[test]
fn the_list_describes_every_experiment_in_the_catalog() {
    // The menu is per-run, so it must work for whichever experiment is running — including
    // one added later. This is the loop that makes that automatic.
    for id in ExperimentId::ALL {
        let spec = id.build_default().spec;
        let clock = SimulationClock::new(spec.time_scale);
        let rows = settings_rows(&spec, &clock, &TrailConfig::default());

        assert!(
            value_of(&rows, "Experiment").contains(id.slug()),
            "{id:?} is not named in its own menu"
        );
    }
}

// -----------------------------------------------------------------------
// The pages' content and the requests they post.
// -----------------------------------------------------------------------

#[test]
fn the_menu_tells_you_how_to_close_it() {
    // A modal panel that does not say how to dismiss it is a trap, especially here, since the
    // window is full-screen with no chrome to fall back on.
    let rows = crate::bindings::binding_rows(&crate::bindings::KeyMap::default());
    assert!(rows.iter().any(|row| row.keys == "Esc"));
}

#[test]
fn the_panel_is_wide_enough_for_its_longest_line() {
    use crate::ui::constants::{MENU_KEY_COLUMN_PX, MENU_WIDTH_PX};

    // A crude but real check on the one layout number a test can reason about: at egui's
    // default body size a character is roughly 7 px wide, so the longest action has to fit
    // in what is left of the panel after the key column.
    let longest = crate::bindings::binding_rows(&crate::bindings::KeyMap::default())
        .iter()
        .map(|row| row.action.chars().count())
        .max()
        .unwrap_or(0);

    let available = MENU_WIDTH_PX - MENU_KEY_COLUMN_PX;
    assert!(
        (longest as f32) * 7.0 <= available * 1.05,
        "the longest action is {longest} characters but only {available} px are left for it"
    );
}

#[test]
fn a_save_request_is_taken_once_and_its_outcome_reported() {
    let mut requests = MenuRequests::default();
    requests.set_status("old".into());
    requests.request_save(SaveTarget::Trails);
    assert_eq!(
        requests.status(),
        None,
        "a new request clears the last outcome"
    );
    assert_eq!(requests.take_save(), Some(SaveTarget::Trails));
    assert_eq!(requests.take_save(), None, "taken once");
    requests.set_status("Saved".into());
    assert_eq!(requests.status(), Some("Saved"));
}

#[test]
fn an_unchanged_edit_does_not_mark_the_resource_changed() {
    use bevy::app::App;
    use bevy::ecs::change_detection::DetectChanges;
    use bevy::ecs::system::RunSystemOnce;

    // The menu edits copies so that a page merely being open does not mark its settings
    // changed every frame, which would make the camera and video re-apply them every frame.
    let mut app = App::new();
    app.init_resource::<TrailConfig>();
    app.update();
    app.world_mut().clear_trackers();
    let changed = app
        .world_mut()
        .run_system_once(|mut trails: ResMut<TrailConfig>| {
            let before = trails.last_changed();
            edit_copy(&mut trails, |_| {});
            trails.last_changed() != before
        });
    assert!(!changed);
    let changed = app
        .world_mut()
        .run_system_once(|mut trails: ResMut<TrailConfig>| {
            let before = trails.last_changed();
            edit_copy(&mut trails, |trails| trails.visible = !trails.visible);
            trails.last_changed() != before
        });
    assert!(changed);
}

// -----------------------------------------------------------------------
// Starting another run: Restart and the Experiments page.
// -----------------------------------------------------------------------

#[test]
fn restart_keeps_the_seed_so_the_run_replays_and_a_new_seed_drops_it() {
    let spec = ExperimentId::ThreeBodyRing.build(42).spec;
    assert_eq!(
        restart_selection(&spec, false),
        Selection {
            id: ExperimentId::ThreeBodyRing,
            seed: Some(42),
        }
    );
    assert_eq!(
        restart_selection(&spec, true),
        Selection {
            id: ExperimentId::ThreeBodyRing,
            seed: None,
        }
    );
}

#[test]
fn a_relaunch_request_is_taken_once_and_clears_the_last_status() {
    let mut requests = MenuRequests::default();
    requests.set_status("Saved somewhere".to_string());
    let selection = Selection {
        id: ExperimentId::Wormhole,
        seed: None,
    };

    requests.request_relaunch(selection);
    assert_eq!(
        requests.status(),
        None,
        "an old save's outcome would be misleading"
    );
    assert_eq!(requests.take_save(), None, "a relaunch is not a save");
    assert_eq!(
        requests.take_relaunch(),
        Some(Launch::Interstellar(selection))
    );
    assert_eq!(
        requests.take_relaunch(),
        None,
        "taken once, not every frame"
    );
}

#[test]
fn every_page_with_a_file_is_in_save_target_all() {
    // A relaunch writes `SaveTarget::ALL`; a page missing from it would lose its unsaved edits on
    // Restart. The match fails to compile when a target is added, pointing here.
    for target in SaveTarget::ALL {
        match target {
            SaveTarget::Controls
            | SaveTarget::Video
            | SaveTarget::Camera
            | SaveTarget::Interface
            | SaveTarget::Trails
            | SaveTarget::Collisions
            | SaveTarget::Wormhole
            | SaveTarget::Binary
            | SaveTarget::HigherHole
            | SaveTarget::Spacecraft
            | SaveTarget::Stream
            | SaveTarget::Creek
            | SaveTarget::Gas
            | SaveTarget::Reactor => {}
        }
    }
    for (i, a) in SaveTarget::ALL.iter().enumerate() {
        for b in &SaveTarget::ALL[i + 1..] {
            assert_ne!(a, b, "listed twice");
        }
    }
}

#[test]
fn every_settings_tab_saves_its_own_page() {
    for (i, a) in SettingsTab::ALL.iter().enumerate() {
        assert!(SaveTarget::ALL.contains(&SaveTarget::of(*a)), "{a:?}");
        for b in &SettingsTab::ALL[i + 1..] {
            assert_ne!(SaveTarget::of(*a), SaveTarget::of(*b), "{a:?} and {b:?}");
        }
    }
}

#[test]
fn the_running_experiment_is_the_spec_or_else_the_in_place_apps_state() {
    let spec = ExperimentId::Wormhole.build_default().spec;
    let creek = Showing::Fluid(FluidExperimentId::Creek);
    assert_eq!(
        running_entry(Some(&spec), None),
        Some(CatalogEntry::Interstellar(ExperimentId::Wormhole))
    );
    assert_eq!(
        running_entry(None, Some(&creek)),
        Some(CatalogEntry::Fluids(FluidExperimentId::Creek))
    );
    assert_eq!(
        running_entry(None, Some(&Showing::Picker)),
        None,
        "the picker"
    );
    assert_eq!(running_entry(None, None), None);
}

#[test]
fn restart_starts_the_running_experiment_and_nothing_while_the_picker_shows() {
    let spec = ExperimentId::ThreeBodyRing.build(42).spec;
    assert_eq!(
        restart_launch(Some(&spec), None, false),
        Some(Launch::Interstellar(Selection {
            id: ExperimentId::ThreeBodyRing,
            seed: Some(42)
        }))
    );
    let stream = Showing::Fluid(FluidExperimentId::Stream);
    assert_eq!(
        restart_launch(None, Some(&stream), false),
        Some(Launch::Fluids(FluidExperimentId::Stream))
    );
    assert_eq!(restart_launch(None, Some(&Showing::Picker), false), None);
}

#[test]
fn a_run_the_app_can_show_starts_in_place_and_any_other_relaunches() {
    let creek = Launch::Fluids(FluidExperimentId::Creek);
    let wormhole = Launch::Interstellar(Selection {
        id: ExperimentId::Wormhole,
        seed: None,
    });

    // In the in-place app: the creek by its state, the wormhole by a relaunch.
    let mut requests = MenuRequests::default();
    let mut next = NextState::<Showing>::default();
    assert!(start(creek, &mut requests, Some(&mut next)));
    assert!(matches!(
        next,
        NextState::Pending(Showing::Fluid(FluidExperimentId::Creek))
    ));
    assert_eq!(requests.take_relaunch(), None);
    assert!(!start(wormhole, &mut requests, Some(&mut next)));
    assert_eq!(requests.take_relaunch(), Some(wormhole));

    // In the interstellar app, which has no state: everything relaunches.
    assert!(!start(creek, &mut requests, None));
    assert_eq!(requests.take_relaunch(), Some(creek));
}

#[test]
fn a_starting_runs_hover_says_whether_the_app_restarts() {
    assert!(start_note(false).contains("restarts"));
    assert!(!start_note(true).contains("restarts"));
    assert!(start_note(true).contains("carry over"));
}

#[test]
fn a_fluid_experiment_is_relaunched_as_itself() {
    let mut requests = MenuRequests::default();
    requests.request_relaunch(FluidExperimentId::Stream);
    assert_eq!(
        requests.take_relaunch(),
        Some(Launch::Fluids(FluidExperimentId::Stream))
    );
}
