//! Unit tests for `src/ui/settings.rs`: the settings described as data.
//!
//! A `#[path]`-included unit-test module (see `tst/README.md`), not an integration test. The
//! drawing needs a window and is not tested; the tables it draws from are, field by field.

use std::collections::HashSet;
use std::fmt::Debug;

use super::*;
use crate::config::constants::{
    BINARY_FILE, CAMERA_FILE, COLLISION_FILE, CONTROLS_FILE, CREEK_FILE, GAS_FILE,
    PERFORMANCE_FILE, REACTOR_FILE, SPACECRAFT_FILE, STREAM_FILE, TRAILS_FILE, UI_FILE,
    WORMHOLE_FILE,
};
use crate::ui::menu::SaveTarget;

/// Check every field of `group` against `value`: `value` lies in each range, each control reads
/// and writes its own setting (writing what it read changes nothing; writing something else
/// changes the value), and each choice's every option reads back as itself.
fn check_fields<T: Clone + PartialEq + Debug + 'static>(group: &Group<T>, value: &T) {
    for field in &group.fields {
        let label = field.label;
        match &field.kind {
            Kind::Number {
                get, set, range, ..
            }
            | Kind::Slider {
                get, set, range, ..
            } => {
                let now = get(value);
                assert!(range.contains(&now), "{label}: {now} outside {range:?}");
                let mut copy = value.clone();
                set(&mut copy, now);
                assert_eq!(&copy, value, "{label}: writing what it read changed it");
                let other = if now == *range.end() {
                    *range.start()
                } else {
                    *range.end()
                };
                set(&mut copy, other);
                assert_ne!(&copy, value, "{label}: writing {other} changed nothing");
                assert!(
                    (get(&copy) - other).abs() <= 1e-6 * other.abs().max(1.0),
                    "{label}: wrote {other}, read {}",
                    get(&copy)
                );
            }
            Kind::Toggle { get, set, .. } => {
                let mut copy = value.clone();
                set(&mut copy, !get(value));
                assert_eq!(get(&copy), !get(value), "{label}");
                assert_ne!(&copy, value, "{label}");
                set(&mut copy, get(value));
                assert_eq!(&copy, value, "{label}");
            }
            Kind::Choice { get, set, options } => {
                assert!(get(value) < options.len(), "{label}");
                assert_eq!(
                    options.iter().collect::<HashSet<_>>().len(),
                    options.len(),
                    "{label}: two options share a name"
                );
                for index in 0..options.len() {
                    let mut copy = value.clone();
                    set(&mut copy, index);
                    assert_eq!(get(&copy), index, "{label}: option {index}");
                }
            }
            Kind::Colour { get, set } => {
                let mut copy = value.clone();
                set(&mut copy, [1, 2, 3, 4]);
                assert_eq!(get(&copy), [1, 2, 3, 4], "{label}");
            }
        }
    }
}

/// Every label in `groups` once: two rows of one page called the same would be ambiguous.
fn assert_unique_labels(labels: impl IntoIterator<Item = &'static str>, page: &str) {
    let mut seen = HashSet::new();
    for label in labels {
        assert!(seen.insert(label), "{page}: `{label}` twice");
    }
}

/// A stream with every setting given.
fn stream_settings() -> StreamSettings {
    StreamSettings {
        length_m: 60.0,
        width_m: 8.0,
        cell_m: 0.1,
        slope: 0.004,
        discharge_m3_s: 4.0,
        manning: 0.035,
        sill_x_m: 30.0,
        sill_height_m: 0.6,
        sill_length_m: 4.0,
        rocks: Vec::new(),
        time_scale: 1.0,
        tracers: 200,
        camera_speed_m_s: 6.0,
    }
}

/// A creek with every setting given.
fn creek_settings() -> CreekSettings {
    CreekSettings {
        length_m: 100.0,
        width_m: 40.0,
        cell_m: 0.1,
        discharge_m3_s: 2.0,
        manning: 0.04,
        slope: 0.01,
        channel_width_m: 5.0,
        bank_height_m: 0.8,
        meander_amplitude_m: 6.0,
        meander_wavelength_m: 50.0,
        riffle_height_m: 0.1,
        bar_height_m: 0.3,
        pebble_relief_m: 0.02,
        pebble_size_m: 0.5,
        waterfall_x_m: 60.0,
        waterfall_drop_m: 1.0,
        steps: Vec::new(),
        narrows_from_m: 75.0,
        narrows_to_m: 85.0,
        narrows_width_m: 3.0,
        narrows_bank_height_m: 1.5,
        boulders: 80,
        boulder_seed: 7,
        start_dry: false,
        time_scale: 1.0,
        tracers: 100,
        camera_speed_m_s: 8.0,
    }
}

#[test]
fn every_field_reads_and_writes_its_own_setting() {
    check_fields(
        &camera_group(),
        &CameraSettings {
            move_speed: 20.0,
            boost_mult: 3.0,
            precision_mult: 0.25,
            look_sensitivity: 0.002,
        },
    );
    check_fields(
        &crosshair_group(),
        &CrosshairConfig {
            arm_length_px: 8.0,
            gap_px: 3.0,
            thickness_px: 1.5,
            color: [255, 255, 255, 200],
        },
    );
    check_fields(
        &compass_group(),
        &CompassConfig {
            radius_px: 40.0,
            margin_px: 20.0,
            thickness_px: 2.0,
            label_size_px: 14.0,
        },
    );
    check_fields(
        &arrival_group(),
        &ArrivalPopupConfig {
            width_px: 420.0,
            label_column_px: 160.0,
        },
    );
    check_fields(
        &trails_group(),
        &TrailConfig {
            visible: true,
            length_units: 10.0,
            min_spacing_units: 0.05,
            max_samples: 600,
            head_alpha: 0.9,
            tail_alpha: 0.0,
        },
    );
    check_fields(
        &collision_group(),
        &CollisionSettings {
            particles_per_body: 1000,
            debris_fragments: 4,
            planet_model: PlanetModel::Fluid,
        },
    );
    check_fields(
        &solver_group(),
        &GpuSolver {
            gravity: GravitySolver::BarnesHut,
            neighbours: NeighbourSearch::Tree,
            opening_angle: 0.9,
            gravity_interval: 8,
        },
    );
    check_fields(
        &wormhole_group(),
        &WormholeSettings {
            form: WormholeForm::Dneg,
            throat_units: WORMHOLE_THROAT_RANGE_UNITS.0 * 2.0,
            half_length: WORMHOLE_HALF_LENGTH_RANGE.0 * 2.0,
            lensing_width: WORMHOLE_LENSING_WIDTH_RANGE.0 * 2.0,
        },
    );
    check_fields(
        &video_group(),
        &PerformanceSettings {
            anti_aliasing: AntiAliasing::Smaa,
            floor_eclipse: true,
            vsync: false,
            black_hole: true,
            black_hole_quality: BlackHoleQuality::High,
            sky: SkyMode::Off,
            sky_detail: SkyDetail::K16,
            bench: None,
        },
    );
    for group in stream_groups() {
        check_fields(&group, &stream_settings());
    }
    for group in creek_groups() {
        check_fields(&group, &creek_settings());
    }
}

/// The menu must be able to show and keep whatever the app starts with: every built-in value lies
/// within its control's range. (A property of the defaults, whatever they are, not a pin on them.)
#[test]
fn every_built_in_value_lies_within_its_controls_range() {
    check_fields(&camera_group(), &CameraSettings::default());
    check_fields(&crosshair_group(), &CrosshairConfig::default());
    check_fields(&compass_group(), &CompassConfig::default());
    check_fields(&arrival_group(), &ArrivalPopupConfig::default());
    check_fields(&trails_group(), &TrailConfig::default());
    check_fields(&collision_group(), &CollisionSettings::default());
    check_fields(&solver_group(), &GpuSolver::DEFAULT);
    check_fields(&wormhole_group(), &WormholeSettings::default());
    check_fields(&binary_group(), &BinarySettings::default());
    check_fields(&binary_group(), &BinarySettings { eccentricity: 0.2 });
    check_fields(&video_group(), &PerformanceSettings::default());
    for group in stream_groups() {
        check_fields(&group, &StreamSettings::default());
    }
    for group in creek_groups() {
        check_fields(&group, &CreekSettings::default());
    }
}

#[test]
fn no_page_has_two_settings_of_the_same_name() {
    let labels = |fields: Vec<&'static str>| fields;
    assert_unique_labels(
        labels(video_group().fields.iter().map(|f| f.label).collect()),
        "Video",
    );
    assert_unique_labels(
        labels(camera_group().fields.iter().map(|f| f.label).collect()),
        "Camera",
    );
    assert_unique_labels(
        labels(trails_group().fields.iter().map(|f| f.label).collect()),
        "Trails",
    );
    assert_unique_labels(
        collision_group()
            .fields
            .iter()
            .map(|f| f.label)
            .chain(solver_group().fields.iter().map(|f| f.label)),
        "Collisions",
    );
    assert_unique_labels(
        stream_groups()
            .iter()
            .flat_map(|g| g.fields.iter().map(|f| f.label).collect::<Vec<_>>()),
        "Stream",
    );
    assert_unique_labels(
        creek_groups()
            .iter()
            .flat_map(|g| g.fields.iter().map(|f| f.label).collect::<Vec<_>>()),
        "Creek",
    );
}

#[test]
fn the_fluid_pages_check_an_edit_as_their_files_are_checked() {
    for group in stream_groups() {
        let check = group.check.expect("every stream group is checked");
        assert_eq!(check(&stream_settings()), Ok(()));
        let too_fine = StreamSettings {
            cell_m: 0.001,
            ..stream_settings()
        };
        assert!(check(&too_fine).unwrap_err().contains("cell_m"));
    }
    for group in creek_groups() {
        let check = group.check.expect("every creek group is checked");
        assert_eq!(check(&creek_settings()), Ok(()));
        let swinging = CreekSettings {
            meander_amplitude_m: 30.0,
            ..creek_settings()
        };
        assert!(check(&swinging)
            .unwrap_err()
            .contains("meander_amplitude_m"));
    }
}

#[test]
fn a_fluid_setting_applies_when_the_experiment_next_starts() {
    for group in stream_groups() {
        for field in &group.fields {
            assert_eq!(field.applies, Applies::OnRestart, "{}", field.label);
        }
    }
    for group in creek_groups() {
        for field in &group.fields {
            assert_eq!(field.applies, Applies::OnRestart, "{}", field.label);
        }
    }
}

#[test]
fn every_tab_has_a_title_a_file_and_a_save_target_of_its_own() {
    let files: HashSet<&str> = SettingsTab::ALL.iter().map(|&tab| tab_file(tab)).collect();
    assert_eq!(files.len(), SettingsTab::ALL.len());
    let expected: HashSet<&str> = [
        CONTROLS_FILE,
        PERFORMANCE_FILE,
        CAMERA_FILE,
        UI_FILE,
        TRAILS_FILE,
        COLLISION_FILE,
        WORMHOLE_FILE,
        BINARY_FILE,
        SPACECRAFT_FILE,
        STREAM_FILE,
        CREEK_FILE,
        GAS_FILE,
        REACTOR_FILE,
    ]
    .into_iter()
    .collect();
    assert_eq!(
        files, expected,
        "one tab a file in config/, each named as config names it"
    );
    let targets: HashSet<String> = SettingsTab::ALL
        .iter()
        .map(|&tab| format!("{:?}", SaveTarget::of(tab)))
        .collect();
    assert_eq!(targets.len(), SaveTarget::ALL.len());
    let titles: HashSet<&str> = SettingsTab::ALL.iter().map(|&tab| tab_title(tab)).collect();
    assert_eq!(titles.len(), SettingsTab::ALL.len());
}

#[test]
fn a_projects_pages_are_in_use_only_in_its_experiments() {
    for entry in CatalogEntry::all() {
        for tab in SettingsTab::ALL {
            let used = in_use(tab_uses(tab), Some(entry));
            match tab_project(tab) {
                // A page every project shares is in use everywhere.
                None => assert!(used, "{tab:?} in {entry:?}"),
                Some(project) if project != entry.project() => {
                    assert!(!used, "{tab:?} in {entry:?}")
                }
                Some(_) => {}
            }
        }
    }
    let stream = Some(CatalogEntry::Fluids(FluidExperimentId::Stream));
    assert!(in_use(tab_uses(SettingsTab::Stream), stream));
    assert!(!in_use(tab_uses(SettingsTab::Creek), stream));
    let wormhole = Some(CatalogEntry::Interstellar(ExperimentId::Wormhole));
    assert!(in_use(tab_uses(SettingsTab::Wormhole), wormhole));
    assert!(!in_use(tab_uses(SettingsTab::Spacecraft), wormhole));
}

#[test]
fn with_nothing_running_every_setting_is_in_use() {
    for tab in SettingsTab::ALL {
        assert!(in_use(tab_uses(tab), None), "{tab:?}");
    }
    assert_eq!(unused_note(None), "");
}

#[test]
fn a_setting_not_in_use_says_so_and_when_it_would_apply() {
    let field = &collision_group().fields[0];
    let stream = Some(CatalogEntry::Fluids(FluidExperimentId::Stream));
    let hover = field.hover(false, stream);
    assert!(hover.contains("Not used by Water in a stream"), "{hover}");
    assert!(hover.contains(field.applies.note()), "{hover}");
    let hover = field.hover(true, stream);
    assert!(!hover.contains("Not used"), "{hover}");
}

#[test]
fn a_field_used_more_narrowly_than_its_page_is_marked_by_its_own_use() {
    let giant = Some(CatalogEntry::Interstellar(ExperimentId::GiantImpact));
    let ring = Some(CatalogEntry::Interstellar(ExperimentId::ThreeBodyRing));
    let particles = collision_group().fields[0]
        .uses
        .expect("narrower than its page");
    assert!(in_use(particles, giant));
    assert!(!in_use(particles, ring));
    // The camera's speed is the space experiments'; the fluids fly at their own.
    let speed = camera_group().fields[0]
        .uses
        .expect("narrower than its page");
    assert!(!in_use(
        speed,
        Some(CatalogEntry::Fluids(FluidExperimentId::Creek))
    ));
}

#[test]
fn the_gravity_intervals_offered_are_the_powers_of_two_up_to_the_limit() {
    let offered = gravity_intervals();
    assert_eq!(offered.first(), Some(&1));
    assert_eq!(offered.last(), Some(&MAX_GRAVITY_INTERVAL));
    for pair in offered.windows(2) {
        assert_eq!(pair[1], 2 * pair[0]);
    }
}

#[test]
fn every_anti_aliasing_mode_has_a_label() {
    for mode in ANTI_ALIASING_MODES {
        assert!(!anti_aliasing_label(mode).is_empty());
    }
}

#[test]
fn an_experiments_own_controls_are_all_drawn_and_change_nothing_untouched() {
    use crate::projects::fluids::reactor::ReactorSettings;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::prelude::{DetectChanges, World};
    let mut world = World::new();
    world.insert_resource(ReactorSettings::default());
    let groups = reactor_groups();
    // What acts at once is what the reactor's panel has: the controls and the views.
    let titles: Vec<_> = groups
        .iter()
        .filter(|g| g.fields.iter().all(|f| f.applies == Applies::Now))
        .map(|g| g.title)
        .collect();
    assert_eq!(titles, ["Controls", "Views"]);
    let words = world.run_system_once(move |mut value: ResMut<ReactorSettings>| {
        let (context, before) = (egui::Context::default(), value.last_changed());
        let mut words = String::new();
        // Twice: a grid finds its columns the first time.
        for _ in 0..2 {
            let output = context.run(egui::RawInput::default(), |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    for group in &groups {
                        draw_controls(ui, &mut value, group);
                    }
                });
            });
            for shape in &output.shapes {
                if let egui::Shape::Text(text) = &shape.shape {
                    words.push_str(text.galley.text());
                    words.push('\n');
                }
            }
        }
        assert_eq!(
            value.last_changed(),
            before,
            "left alone, it is not written"
        );
        words
    });
    assert!(
        words.contains("Pumping") && words.contains("Cut-through panel"),
        "{words}"
    );
}

#[test]
fn the_reactors_sliders_keep_within_what_may_be_typed_and_hold_what_is_shipped() {
    use crate::projects::fluids::reactor::{ReactorMachine, ReactorSettings, Scenario};
    let controls = &reactor_groups()[0];
    let numbers: Vec<_> = controls
        .fields
        .iter()
        .filter(|f| matches!(f.kind, Kind::Number { .. }))
        .collect();
    assert_eq!(numbers.len(), 13);
    assert!(numbers.iter().all(|f| f.slide.is_some()));
    let runs = ReactorMachine::ALL
        .into_iter()
        .flat_map(|machine| Scenario::ALL.map(|scenario| (machine, scenario)));
    for (machine, scenario) in runs {
        let settings = ReactorSettings::default()
            .with_machine(machine)
            .with_scenario(scenario);
        for field in &numbers {
            let Kind::Number { get, range, .. } = &field.kind else {
                unreachable!()
            };
            let usual = field.slide.unwrap()(&settings);
            assert!(usual.start() < usual.end(), "{}", field.label);
            assert!(range.contains(usual.start()) && range.contains(usual.end()));
            assert!(usual.contains(&get(&settings)), "{}", field.label);
        }
    }
}

#[test]
fn what_is_about_a_tokamaks_current_is_greyed_for_the_stellarator_and_for_it_alone() {
    use crate::projects::fluids::reactor::{ReactorMachine, ReactorSettings};
    let greyed = |machine: ReactorMachine| -> Vec<&str> {
        let settings = ReactorSettings::default().with_machine(machine);
        let groups = reactor_groups();
        groups
            .iter()
            .flat_map(|group| &group.fields)
            .filter(|field| field.enabled.is_some_and(|enabled| !enabled(&settings)))
            .map(|field| field.label)
            .collect()
    };
    for machine in ReactorMachine::TOKAMAKS {
        assert!(greyed(machine).is_empty(), "{}", machine.label());
    }
    let expected = [
        "Plasma current (MA)",
        "Drive the current",
        "How well it drives it",
        "Confinement mode",
        "Bursts of its edge",
        "Sawteeth",
        "Run for",
        "Run as a pulse",
    ];
    assert_eq!(greyed(ReactorMachine::Stellarator), expected);
}

#[test]
fn a_number_past_its_sliders_end_is_left_as_it_was_typed() {
    use crate::projects::fluids::reactor::ReactorSettings;
    let group = &reactor_groups()[0];
    // The slider ends at 100.
    let mut settings = ReactorSettings {
        heating_mw: 170.0,
        ..ReactorSettings::default()
    };
    let context = egui::Context::default();
    for _ in 0..2 {
        let _ = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                draw_field(ui, ui.id(), &mut settings, &group.fields[0], true, None);
            });
        });
    }
    assert_eq!(settings.heating_mw, 170.0);
}
