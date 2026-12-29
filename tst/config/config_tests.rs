//! Tests for [`crate::config`], `#[path]`-included as a unit-test module of it: the shipped files,
//! defaults for anything left out, and an error naming the key for anything wrong.

use super::*;
use crate::compute::particles::{GravitySolver, NeighbourSearch};
use crate::config::files::{
    BinaryFile, CameraFile, CollisionFile, CreekFile, PerformanceFile, SpacecraftFile, StreamFile,
    TrailsFile, UiFile, WormholeFile,
};
use crate::performance::{AntiAliasing, SkyDetail, SkyMode};
use crate::projects::fluids::creek::Step;
use crate::projects::fluids::stream::Rock;
use crate::projects::interstellar::wormhole::WormholeForm;
use crate::spacecraft::{Propulsion, Spacecraft, Trip};
use bevy::input::keyboard::KeyCode;

/// The shipped `config/` directory.
fn shipped() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(CONFIG_DIR_NAME)
}

/// A fresh, empty directory under the target directory, for files written by a test.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("config-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_shipped_files_are_the_built_in_configuration() {
    // Every value in `config/` is the built-in default, so shipping the files changes nothing
    // until someone edits them, and a default changed in code without the file fails here.
    let config = Config::load(&shipped()).expect("the shipped files must load");
    assert_eq!(config.fleet, Fleet::default());
    assert_eq!(config.camera, CameraSettings::default());
    assert_eq!(config.crosshair, CrosshairConfig::default());
    assert_eq!(config.compass, CompassConfig::default());
    assert_eq!(config.arrival, ArrivalPopupConfig::default());
    assert_eq!(config.trails, TrailConfig::default());
    assert_eq!(config.wormhole, WormholeSettings::default());
    assert_eq!(config.binary, BinarySettings::default());
    assert_eq!(config.stream, StreamSettings::default());
    assert_eq!(config.creek, CreekSettings::default());
    assert_eq!(config.gas, GasSettings::default());
    assert_eq!(config.reactor, ReactorSettings::default());
    assert_eq!(config.collision, CollisionSettings::default());
    assert_eq!(config.performance, PerformanceSettings::default());
    assert_eq!(config.keymap, KeyMap::default());
}

#[test]
fn every_file_is_optional() {
    let config = Config::load(Path::new("no/such/directory")).unwrap();
    assert_eq!(config, Config::default());
}

#[test]
fn an_empty_file_changes_nothing() {
    assert_eq!(
        parse("", CameraFile::into_runtime).unwrap(),
        CameraSettings::default()
    );
    assert_eq!(
        parse("", UiFile::into_runtime).unwrap(),
        (
            CrosshairConfig::default(),
            CompassConfig::default(),
            ArrivalPopupConfig::default()
        )
    );
    assert_eq!(
        parse("", TrailsFile::into_runtime).unwrap(),
        TrailConfig::default()
    );
    assert_eq!(
        parse("", PerformanceFile::into_runtime).unwrap(),
        PerformanceSettings::default()
    );
    assert_eq!(
        parse("", SpacecraftFile::into_runtime).unwrap(),
        Fleet::default(),
        "a file with no [[craft]] keeps the built-in fleet"
    );
}

#[test]
fn a_key_changes_only_its_own_setting() {
    let camera = parse("move_speed_units_s = 75.0", CameraFile::into_runtime).unwrap();
    assert_eq!(
        camera,
        CameraSettings {
            move_speed: 75.0,
            ..CameraSettings::default()
        }
    );

    let (crosshair, compass, _) = parse(
        "[crosshair]\ncolor_srgba = [255, 0, 0, 255]",
        UiFile::into_runtime,
    )
    .unwrap();
    assert_eq!(crosshair.color, [255, 0, 0, 255]);
    assert_eq!(crosshair.gap_px, CrosshairConfig::default().gap_px);
    assert_eq!(compass, CompassConfig::default());

    let performance = parse(
        "anti_aliasing = \"FXAA\"\nvsync = false",
        PerformanceFile::into_runtime,
    )
    .unwrap();
    assert_eq!(performance.anti_aliasing, AntiAliasing::Fxaa);
    assert!(!performance.vsync);
    assert_eq!(
        performance.floor_eclipse,
        PerformanceSettings::default().floor_eclipse
    );
}

#[test]
fn the_sky_is_read_and_an_older_files_stars_switch_still_loads() {
    let performance = parse(
        "sky = \"generated\"\nsky_detail = \"16k\"",
        PerformanceFile::into_runtime,
    )
    .unwrap();
    assert_eq!(performance.sky, SkyMode::Generated);
    assert_eq!(performance.sky_detail, SkyDetail::K16);

    // Before 2026-12-21 the sky was a switch, `black_hole_stars`; off is still off.
    let older = parse(
        "sky = \"real\"\nblack_hole_stars = false",
        PerformanceFile::into_runtime,
    )
    .unwrap();
    assert_eq!(older.sky, SkyMode::Off);
    let on = parse(
        "sky = \"real\"\nblack_hole_stars = true",
        PerformanceFile::into_runtime,
    )
    .unwrap();
    assert_eq!(on.sky, SkyMode::Real);
    // Saving writes the new keys only.
    let saved = toml::to_string(&PerformanceFile::from_runtime(&older)).unwrap();
    assert!(saved.contains("sky = \"off\"") && !saved.contains("black_hole_stars"));

    let error = parse("sky = \"stars\"", PerformanceFile::into_runtime).unwrap_err();
    assert!(error.contains("`sky`"), "{error}");
    let error = parse("sky_detail = \"2k\"", PerformanceFile::into_runtime).unwrap_err();
    assert!(error.contains("sky_detail"), "{error}");
}

#[test]
fn a_misspelt_key_is_an_error_naming_it() {
    let error = parse("move_sped_units_s = 75.0", CameraFile::into_runtime).unwrap_err();
    assert!(error.contains("move_sped_units_s"), "{error}");

    let error = parse("[crosshiar]\ngap_px = 1.0", UiFile::into_runtime).unwrap_err();
    assert!(error.contains("crosshiar"), "{error}");
}

#[test]
fn a_value_out_of_range_is_an_error_naming_its_key() {
    let error = parse(
        "look_sensitivity_rad_per_px = -1.0",
        CameraFile::into_runtime,
    )
    .unwrap_err();
    assert!(error.contains("look_sensitivity_rad_per_px"), "{error}");

    let error = parse("tail_alpha = 2.0", TrailsFile::into_runtime).unwrap_err();
    assert!(error.contains("tail_alpha"), "{error}");

    let error = parse("max_samples = 1", TrailsFile::into_runtime).unwrap_err();
    assert!(error.contains("max_samples"), "{error}");

    let error = parse("[compass]\nradius_px = 0.0", UiFile::into_runtime).unwrap_err();
    assert!(error.contains("compass.radius_px"), "{error}");

    let error = parse("anti_aliasing = \"ssaa\"", PerformanceFile::into_runtime).unwrap_err();
    assert!(error.contains("anti_aliasing"), "{error}");

    let error = parse("move_speed_units_s = \"fast\"", CameraFile::into_runtime).unwrap_err();
    assert!(
        error.contains("move_speed_units_s"),
        "a wrong type names its key too: {error}"
    );
}

const ONE_PROBE: &str = r#"
[[craft]]
name = "Pathfinder"
mass_kg = 500.0

[craft.propulsion]
kind = "coasting"
max_departure_speed_m_s = 12000.0
"#;

#[test]
fn a_fleet_can_be_replaced_and_optional_craft_keys_take_the_built_in_values() {
    let fleet = parse(ONE_PROBE, SpacecraftFile::into_runtime).unwrap();
    assert_eq!(fleet.craft().len(), 1);
    let probe = fleet.selected();
    let built_in = Spacecraft::coasting_probe();
    assert_eq!(probe.name, "Pathfinder");
    assert_eq!(probe.mass_kg, 500.0);
    assert_eq!(probe.radius_m, built_in.radius_m);
    assert_eq!(probe.color, built_in.color);
    assert_eq!(probe.launch_altitude_m, built_in.launch_altitude_m);
    assert_eq!(
        probe.propulsion,
        Propulsion::Coasting {
            max_departure_speed_m_s: 12_000.0
        }
    );
}

#[test]
fn an_engine_limit_left_out_is_full_thrust_and_one_given_is_in_g() {
    let text = r#"
[[craft]]
name = "Tug"
mass_kg = 1000.0
[craft.propulsion]
kind = "direct"
[craft.propulsion.engine]
name = "Small"
thrust_n = 20000.0
specific_impulse_s = 300.0

[[craft]]
name = "Liner"
mass_kg = 1000.0
[craft.propulsion]
kind = "transfer"
max_acceleration_g = 2.0
[craft.propulsion.engine]
name = "Small"
thrust_n = 20000.0
specific_impulse_s = 300.0
"#;
    let fleet = parse(text, SpacecraftFile::into_runtime).unwrap();
    let [tug, liner] = fleet.craft() else {
        panic!("two craft expected");
    };
    let g = crate::physics_utils::physics_constants::STANDARD_GRAVITY_M_S2;
    assert_eq!(tug.acceleration_m_s2(), Some(20.0), "20 kN on 1 t");
    assert_eq!(liner.acceleration_m_s2(), Some(2.0 * g));
    assert_eq!(liner.engine().unwrap().exhaust_speed_m_s, 300.0 * g);
}

#[test]
fn an_invalid_craft_is_an_error_naming_it() {
    let error = parse(
        &ONE_PROBE.replace("mass_kg = 500.0", "mass_kg = 0.0"),
        SpacecraftFile::into_runtime,
    )
    .unwrap_err();
    assert!(error.contains("Pathfinder"), "{error}");

    let error = parse(
        &ONE_PROBE.replace("kind = \"coasting\"", "kind = \"warp\""),
        SpacecraftFile::into_runtime,
    )
    .unwrap_err();
    assert!(error.contains("warp"), "{error}");

    let error = parse(
        &ONE_PROBE.replace(
            "mass_kg = 500.0",
            "mass_kg = 500.0\ncolor = [2.0, 0.0, 0.0, 1.0]",
        ),
        SpacecraftFile::into_runtime,
    )
    .unwrap_err();
    assert!(error.contains("color"), "{error}");
}

#[test]
fn a_bad_file_on_disk_is_an_error_naming_the_file() {
    let dir = scratch("bad_file");
    std::fs::write(dir.join(TRAILS_FILE), "length_units = -3.0").unwrap();
    let error = Config::load(&dir).unwrap_err();
    assert_eq!(error.path, dir.join(TRAILS_FILE));
    assert!(error.to_string().contains("length_units"), "{error}");
}

#[test]
fn files_on_disk_are_read() {
    let dir = scratch("good_files");
    std::fs::write(dir.join(SPACECRAFT_FILE), ONE_PROBE).unwrap();
    std::fs::write(dir.join(TRAILS_FILE), "visible = false").unwrap();
    let config = Config::load(&dir).unwrap();
    assert_eq!(config.fleet.selected().name, "Pathfinder");
    assert!(!config.trails.visible);
    assert_eq!(
        config.camera,
        CameraSettings::default(),
        "an absent file is still optional"
    );
}

#[test]
fn the_environment_overrides_the_performance_file() {
    let file = parse(
        "anti_aliasing = \"smaa\"\nvsync = false",
        PerformanceFile::into_runtime,
    )
    .unwrap();
    let env = |key: &str| {
        (key == crate::performance::constants::ANTI_ALIASING_VAR).then(|| "off".to_string())
    };
    let settings = PerformanceSettings::from_lookup_over(file, env).unwrap();
    assert_eq!(
        settings.anti_aliasing,
        AntiAliasing::Off,
        "the variable wins"
    );
    assert!(
        !settings.vsync,
        "and the file holds where no variable is set"
    );
}

#[test]
fn inserted_settings_survive_the_plugins_that_own_them() {
    use bevy::MinimalPlugins;

    let config = Config {
        fleet: parse(ONE_PROBE, SpacecraftFile::into_runtime).unwrap(),
        camera: CameraSettings {
            move_speed: 99.0,
            ..CameraSettings::default()
        },
        ..Config::default()
    };
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    config.insert_into(&mut app);
    app.add_plugins(crate::render::mission::MissionPlugin);
    app.add_plugins(crate::input::camera::FreeFlyCameraPlugin);

    assert_eq!(
        app.world().resource::<Mission>().fleet.selected().name,
        "Pathfinder"
    );
    assert_eq!(app.world().resource::<CameraSettings>().move_speed, 99.0);
}

// -----------------------------------------------------------------------
// Saving: what the menu's Save writes reads back as what it saved.
// -----------------------------------------------------------------------

/// Write `file` the way the menu's Save does, and read the directory back.
fn save_and_reload<F: serde::Serialize>(name: &str, file: &F) -> Config {
    let dir = scratch(&format!("save_{name}"));
    write_file(&dir, name, file).expect("writes");
    let text = std::fs::read_to_string(dir.join(name)).unwrap();
    assert!(
        text.starts_with(SAVED_FILE_HEADER),
        "a saved file says it was generated"
    );
    Config::load(&dir).expect("a saved file loads")
}

#[test]
fn a_stream_file_loads_back_as_written_and_refuses_a_bad_value_by_name() {
    let stream = StreamSettings {
        length_m: 30.0,
        width_m: 5.0,
        cell_m: 0.25,
        slope: 0.004,
        discharge_m3_s: 2.5,
        manning: 0.025,
        sill_x_m: 18.0,
        sill_height_m: 0.0,
        sill_length_m: 2.0,
        rocks: vec![Rock {
            x_m: 8.0,
            y_m: 2.5,
            radius_m: 0.7,
            height_m: 1.1,
        }],
        time_scale: 2.0,
        tracers: 120,
        camera_speed_m_s: 4.0,
    };
    let reloaded = save_and_reload(STREAM_FILE, &StreamFile::from_runtime(&stream));
    assert_eq!(reloaded.stream, stream);

    for (bad, key) in [
        ("length_m = 0.0", "`length_m`"),
        ("slope = 0.5", "`slope`"),
        ("manning = -0.01", "`manning`"),
        ("time_scale = 100.0", "`time_scale`"),
        ("discharge_m3_s = nan", "`discharge_m3_s`"),
        ("tracers = 50000", "`tracers`"),
        ("cell_m = 0.001", "`cell_m`"),
        ("sill_x_m = 999.0", "`sill_x_m`"),
    ] {
        let error = parse(bad, StreamFile::into_runtime).unwrap_err();
        assert!(error.contains(key), "{bad}: {error}");
    }
    let off_the_bank = "[[rocks]]\nx_m = 10.0\ny_m = 40.0\nradius_m = 1.0\nheight_m = 1.0\n";
    let error = parse(off_the_bank, StreamFile::into_runtime).unwrap_err();
    assert!(error.contains("rock 1"), "{error}");
    let error = parse("rocks = [{ x_m = 1.0 }]", StreamFile::into_runtime).unwrap_err();
    assert!(
        error.contains("y_m"),
        "a rock must say where it is: {error}"
    );
}

#[test]
fn a_creek_file_loads_back_as_written_and_refuses_a_bad_value_by_name() {
    let creek = CreekSettings {
        length_m: 120.0,
        width_m: 24.0,
        cell_m: 0.1,
        discharge_m3_s: 1.5,
        manning: 0.04,
        slope: 0.02,
        channel_width_m: 7.0,
        bank_height_m: 0.8,
        meander_amplitude_m: 4.0,
        meander_wavelength_m: 60.0,
        riffle_height_m: 0.1,
        bar_height_m: 0.25,
        pebble_relief_m: 0.03,
        pebble_size_m: 0.5,
        waterfall_x_m: 60.0,
        waterfall_drop_m: 2.0,
        steps: vec![
            Step {
                x_m: 40.0,
                drop_m: 0.4,
            },
            Step {
                x_m: 80.0,
                drop_m: 0.2,
            },
        ],
        narrows_from_m: 90.0,
        narrows_to_m: 105.0,
        narrows_width_m: 4.0,
        narrows_bank_height_m: 1.5,
        boulders: 20,
        boulder_seed: 99,
        start_dry: true,
        time_scale: 2.0,
        tracers: 800,
        camera_speed_m_s: 5.0,
    };
    let reloaded = save_and_reload(CREEK_FILE, &CreekFile::from_runtime(&creek));
    assert_eq!(reloaded.creek, creek);

    for (bad, key) in [
        ("length_m = 0.0", "`length_m`"),
        ("slope = 0.5", "`slope`"),
        ("manning = 0.0", "`manning`"),
        ("time_scale = 100.0", "`time_scale`"),
        ("discharge_m3_s = nan", "`discharge_m3_s`"),
        ("tracers = 50000", "`tracers`"),
        ("boulders = 5000", "`boulders`"),
        ("cell_m = 0.001", "`cell_m`"),
        ("cell_m = 3.0", "`cell_m`"),
        ("narrows_to_m = 10.0", "`narrows_to_m`"),
        ("meander_amplitude_m = 30.0", "`meander_amplitude_m`"),
        ("riffle_height_m = 5.0", "`riffle_height_m`"),
        ("bar_height_m = -0.1", "`bar_height_m`"),
        ("pebble_size_m = 0.0", "`pebble_size_m`"),
        ("waterfall_x_m = 500.0", "`waterfall_x_m`"),
        ("waterfall_drop_m = 20.0", "`waterfall_drop_m`"),
    ] {
        let error = parse(bad, CreekFile::into_runtime).unwrap_err();
        assert!(error.contains(key), "{bad}: {error}");
    }
    let off_the_valley = "[[steps]]\nx_m = 999.0\ndrop_m = 0.3\n";
    let error = parse(off_the_valley, CreekFile::into_runtime).unwrap_err();
    assert!(error.contains("step 1"), "{error}");
}

#[test]
fn every_page_saves_a_file_that_loads_back_as_what_was_saved() {
    use crate::bindings::Action;
    use crate::config::files::ControlsFile;

    let mut keymap = KeyMap::default();
    keymap.set(Action::Pause, KeyCode::KeyK);
    let reloaded = save_and_reload(CONTROLS_FILE, &ControlsFile::from_runtime(&keymap));
    assert_eq!(reloaded.keymap, keymap);

    let camera = CameraSettings {
        move_speed: 42.5,
        ..CameraSettings::default()
    };
    let reloaded = save_and_reload(CAMERA_FILE, &CameraFile::from_runtime(&camera));
    assert_eq!(reloaded.camera, camera);

    let crosshair = CrosshairConfig {
        color: [10, 20, 30, 40],
        ..CrosshairConfig::default()
    };
    let compass = CompassConfig {
        radius_px: 50.0,
        ..CompassConfig::default()
    };
    let arrival = ArrivalPopupConfig::default();
    let reloaded = save_and_reload(
        UI_FILE,
        &UiFile::from_runtime(&crosshair, &compass, &arrival),
    );
    assert_eq!(
        (reloaded.crosshair, reloaded.compass, reloaded.arrival),
        (crosshair, compass, arrival)
    );

    let trails = TrailConfig {
        visible: false,
        max_samples: 99,
        ..TrailConfig::default()
    };
    let reloaded = save_and_reload(TRAILS_FILE, &TrailsFile::from_runtime(&trails));
    assert_eq!(reloaded.trails, trails);

    let wormhole = WormholeSettings {
        form: WormholeForm::Ellis,
        throat_units: 12.5,
        half_length: 2.0,
        lensing_width: 0.2,
    };
    let reloaded = save_and_reload(WORMHOLE_FILE, &WormholeFile::from_runtime(&wormhole));
    assert_eq!(reloaded.wormhole, wormhole);
    for bad in [
        "throat_units = 0.0",
        "half_length = 9.0",
        "lensing_width = nan",
    ] {
        let error = parse(bad, WormholeFile::into_runtime).unwrap_err();
        assert!(error.contains(&bad[..8]), "{error}");
    }
    let binary = BinarySettings { eccentricity: 0.25 };
    let reloaded = save_and_reload(BINARY_FILE, &BinaryFile::from_runtime(&binary));
    assert_eq!(reloaded.binary, binary);
    for bad in ["eccentricity = 0.9", "eccentricity = nan"] {
        let error = parse(bad, BinaryFile::into_runtime).unwrap_err();
        assert!(error.contains("`eccentricity`"), "{error}");
    }
    let error = parse("form = \"morris\"", WormholeFile::into_runtime).unwrap_err();
    assert!(error.contains("`form`"), "{error}");

    let performance = PerformanceSettings {
        anti_aliasing: AntiAliasing::Fxaa,
        vsync: false,
        ..PerformanceSettings::default()
    };
    let reloaded = save_and_reload(
        PERFORMANCE_FILE,
        &PerformanceFile::from_runtime(&performance),
    );
    assert_eq!(reloaded.performance, performance);
}

#[test]
fn the_built_in_fleet_saves_and_loads_back_unchanged() {
    // The file states engines by specific impulse and limits in g, so saving converts and
    // loading converts back; the built-in values survive both ways exactly.
    let reloaded = save_and_reload(
        SPACECRAFT_FILE,
        &SpacecraftFile::from_runtime(&Fleet::default()),
    );
    assert_eq!(reloaded.fleet, Fleet::default());
}

#[test]
fn a_controls_file_naming_an_unknown_action_or_key_is_an_error() {
    use crate::config::files::ControlsFile;

    let error = parse("[keys]\nwarp = \"KeyK\"", ControlsFile::into_runtime).unwrap_err();
    assert!(error.contains("warp"), "{error}");
    let error = parse("[keys]\npause = \"Escape\"", ControlsFile::into_runtime).unwrap_err();
    assert!(error.contains("pause"), "{error}");
    let error = parse("[keys]\npause = \"KeyT\"", ControlsFile::into_runtime).unwrap_err();
    assert!(
        error.contains("toggle_trails"),
        "two actions on one key: {error}"
    );
}

#[test]
fn the_save_system_writes_the_requested_page_and_reports_where() {
    use crate::ui::menu::{MenuRequests, SaveTarget};
    use bevy::MinimalPlugins;

    let dir = scratch("save_system");
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(ConfigPlugin::new(dir.clone()));
    app.insert_resource(TrailConfig {
        visible: false,
        ..TrailConfig::default()
    });
    app.world_mut()
        .resource_mut::<MenuRequests>()
        .request_save(SaveTarget::Trails);
    app.update();

    let status = app
        .world()
        .resource::<MenuRequests>()
        .status()
        .unwrap()
        .to_string();
    assert!(status.starts_with("Saved"), "{status}");
    assert!(!Config::load(&dir).unwrap().trails.visible);
}

/// The fluid experiments' pages, new to the menu, save as the others do: edited in the menu,
/// written to their files, read back the same.
#[test]
fn the_stream_and_creek_pages_save_to_their_files_and_read_back() {
    use crate::ui::menu::{MenuRequests, SaveTarget};
    use bevy::MinimalPlugins;

    let dir = scratch("save_fluids");
    let stream = StreamSettings {
        discharge_m3_s: 3.25,
        tracers: 17,
        ..StreamSettings::default()
    };
    let creek = CreekSettings {
        waterfall_drop_m: 2.5,
        start_dry: true,
        ..CreekSettings::default()
    };
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(ConfigPlugin::new(dir.clone()));
    app.insert_resource(stream.clone());
    app.insert_resource(creek.clone());
    for target in [SaveTarget::Stream, SaveTarget::Creek] {
        app.world_mut()
            .resource_mut::<MenuRequests>()
            .request_save(target);
        app.update();
        let status = app.world().resource::<MenuRequests>().status().unwrap();
        assert!(status.starts_with("Saved"), "{target:?}: {status}");
    }
    let loaded = Config::load(&dir).unwrap();
    assert_eq!(loaded.stream, stream);
    assert_eq!(loaded.creek, creek);
}

// ---------------------------------------------------------------------------------------------
// spacecraft.toml: which craft is selected, and the kind of trip
// ---------------------------------------------------------------------------------------------

#[test]
fn a_fleet_file_with_neither_key_selects_the_first_craft_and_lands() {
    let fleet = parse(ONE_PROBE, SpacecraftFile::into_runtime).unwrap();
    assert_eq!(fleet.selected_index(), 0);
    assert_eq!(fleet.trip(), Trip::Land);
}

#[test]
fn a_fleet_file_can_name_the_selected_craft_and_the_trip() {
    // With no `[[craft]]` the built-in fleet is kept, and the two keys still apply to it.
    let fleet = parse(
        "selected = \"Saturn V lander (staged)\"\ntrip = \"return\"",
        SpacecraftFile::into_runtime,
    )
    .unwrap();
    assert_eq!(fleet.selected(), &Spacecraft::saturn_v_lander());
    assert_eq!(fleet.trip(), Trip::Return);
    assert_eq!(fleet.craft(), Fleet::default().craft());
}

#[test]
fn a_fleet_file_naming_no_such_craft_or_trip_is_an_error() {
    let error = parse("selected = \"Nostromo\"", SpacecraftFile::into_runtime).unwrap_err();
    assert!(
        error.contains("selected") && error.contains("Nostromo"),
        "{error}"
    );

    let error = parse("trip = \"orbit\"", SpacecraftFile::into_runtime).unwrap_err();
    assert!(error.contains("trip") && error.contains("orbit"), "{error}");
}

#[test]
fn the_selected_craft_and_the_trip_save_and_load_back() {
    let mut fleet = Fleet::default();
    fleet.select(3);
    fleet.set_trip(Trip::Return);
    // Its own directory: `save_and_reload` names one after the file, which the built-in fleet's
    // test is writing to at the same time.
    let dir = scratch("save_selected_craft_and_trip");
    write_file(&dir, SPACECRAFT_FILE, &SpacecraftFile::from_runtime(&fleet)).expect("writes");
    let reloaded = Config::load(&dir).expect("a saved file loads");
    assert_eq!(reloaded.fleet, fleet);
    assert_eq!(reloaded.fleet.selected_index(), 3);
    assert_eq!(reloaded.fleet.trip(), Trip::Return);
}

#[test]
fn the_collision_detail_loads_saves_and_refuses_too_many_fragments() {
    let (settings, _) = parse("debris_fragments = 64", CollisionFile::into_runtime).unwrap();
    assert_eq!(settings.debris_fragments, 64);
    assert_eq!(
        parse("", CollisionFile::into_runtime).unwrap(),
        (CollisionSettings::default(), GpuSolver::DEFAULT)
    );

    let error = parse("debris_fragments = 513", CollisionFile::into_runtime).unwrap_err();
    assert!(error.contains("debris_fragments"), "{error}");
    let error = parse("debris_fragmnets = 4", CollisionFile::into_runtime).unwrap_err();
    assert!(error.contains("debris_fragmnets"), "{error}");

    let wanted = CollisionSettings {
        debris_fragments: 0,
        ..CollisionSettings::default()
    };
    let reloaded = save_and_reload(
        COLLISION_FILE,
        &CollisionFile::from_runtime(&wanted, &GpuSolver::SCALABLE),
    );
    assert_eq!(reloaded.collision, wanted);
    assert_eq!(reloaded.solver, GpuSolver::SCALABLE);
}

#[test]
fn the_planet_material_loads_by_name_saves_and_a_bad_name_is_an_error_naming_it() {
    use crate::core::scene::PlanetModel;
    assert_eq!(
        CollisionSettings::default().planet_model,
        PlanetModel::Fluid
    );
    let (settings, _) = parse("planet_model = \"rubble\"", CollisionFile::into_runtime).unwrap();
    assert_eq!(settings.planet_model, PlanetModel::Rubble);
    let error = parse("planet_model = \"lava\"", CollisionFile::into_runtime).unwrap_err();
    assert!(error.contains("planet_model"), "{error}");
    // Through the file's text rather than `save_and_reload`, whose scratch directory is shared by
    // every test saving `collision.toml`.
    for model in PlanetModel::ALL {
        let wanted = CollisionSettings {
            planet_model: model,
            ..CollisionSettings::default()
        };
        let text = toml::to_string(&CollisionFile::from_runtime(&wanted, &GpuSolver::DEFAULT))
            .expect("serialises");
        assert!(text.contains(model.name()), "{text}");
        let (reloaded, _) = parse(&text, CollisionFile::into_runtime).unwrap();
        assert_eq!(reloaded, wanted);
    }
}

#[test]
fn the_particle_count_loads_and_out_of_range_is_an_error_naming_it() {
    let (settings, _) = parse("particles_per_body = 800", CollisionFile::into_runtime).unwrap();
    assert_eq!(settings.particles_per_body, 800);
    for bad in ["particles_per_body = 0", "particles_per_body = 200001"] {
        let error = parse(bad, CollisionFile::into_runtime).unwrap_err();
        assert!(error.contains("particles_per_body"), "{error}");
    }
}

#[test]
fn the_gpu_algorithms_load_by_name_and_a_bad_name_or_angle_is_an_error_naming_it() {
    let (_, solver) = parse(
        "gravity = \"barnes-hut\"\nneighbours = \"tree\"\nopening_angle = 0.7",
        CollisionFile::into_runtime,
    )
    .unwrap();
    assert_eq!(solver.gravity, GravitySolver::BarnesHut);
    assert_eq!(solver.neighbours, NeighbourSearch::Tree);
    assert_eq!(solver.opening_angle, 0.7);
    let (_, grid) = parse("neighbours = \"grid\"", CollisionFile::into_runtime).unwrap();
    assert_eq!(grid.neighbours, NeighbourSearch::Grid);
    for (bad, key) in [
        ("gravity = \"fmm\"", "gravity"),
        ("neighbours = \"octree\"", "neighbours"),
        ("opening_angle = 1.5", "opening_angle"),
        ("opening_angle = 0.0", "opening_angle"),
    ] {
        let error = parse(bad, CollisionFile::into_runtime).unwrap_err();
        assert!(error.contains(key), "{bad}: {error}");
    }
}

#[test]
fn the_gravity_interval_loads_saves_and_must_be_a_power_of_two_up_to_sixteen() {
    let (_, solver) = parse("gravity_interval = 8", CollisionFile::into_runtime).unwrap();
    assert_eq!(solver.gravity_interval, 8);
    let wanted = GpuSolver {
        gravity: GravitySolver::BarnesHut,
        neighbours: NeighbourSearch::Tree,
        opening_angle: 0.9,
        gravity_interval: 4,
    };
    // A directory of its own: `save_and_reload` names one after the file, which the collision
    // detail's test also saves, and tests run at once.
    let dir = scratch("save_gravity_interval");
    let file = CollisionFile::from_runtime(&CollisionSettings::default(), &wanted);
    write_file(&dir, COLLISION_FILE, &file).expect("writes");
    assert_eq!(Config::load(&dir).unwrap().solver, wanted);
    for bad in [
        "gravity_interval = 0",
        "gravity_interval = 3",
        "gravity_interval = 32",
    ] {
        let error = parse(bad, CollisionFile::into_runtime).unwrap_err();
        assert!(error.contains("gravity_interval"), "{bad}: {error}");
    }
}

#[test]
fn a_saved_file_is_read_over_the_shipped_one_and_the_rest_are_still_read() {
    let (saved, base) = (scratch("layer_saved"), scratch("layer_base"));
    std::fs::write(base.join(TRAILS_FILE), "visible = false").unwrap();
    std::fs::write(base.join(CAMERA_FILE), "move_speed_units_s = 7.0").unwrap();
    std::fs::write(saved.join(CAMERA_FILE), "move_speed_units_s = 9.0").unwrap();
    let config = Config::load_layered(&[&saved, &base]).unwrap();
    assert_eq!(config.camera.move_speed, 9.0);
    assert!(!config.trails.visible);
    // With no directory for saved settings yet, the shipped ones.
    let config = Config::load_layered(&[Path::new("no/such/directory"), &base]).unwrap();
    assert_eq!(config.camera.move_speed, 7.0);
}

#[test]
fn saved_settings_go_where_git_does_not_look() {
    let ignored = std::fs::read_to_string(shipped().parent().unwrap().join(".gitignore")).unwrap();
    let line = format!("/{CONFIG_DIR_NAME}/{SAVED_DIR_NAME}/");
    assert!(ignored.lines().any(|found| found.trim() == line));
}

#[test]
fn a_gas_file_naming_a_shape_but_no_box_gets_the_box_that_fits_it() {
    use crate::config::files::GasFile;
    use crate::projects::fluids::gas::GasShapeKind;

    let base = "wind_m_s = 10.0\nsize_m = 1.0\n";
    let rocket = parse(&format!("{base}shape = \"rocket\""), GasFile::into_runtime).unwrap();
    let fit = GasShapeKind::Rocket.fit();
    assert_eq!(
        (rocket.box_sizes, rocket.upstream_sizes, rocket.cells_across),
        (fit.box_sizes, fit.upstream_sizes, fit.cells_across)
    );
    // Given, they are kept.
    let given = parse(
        &format!("{base}shape = \"rocket\"\nbox_sizes = [5.0, 0.8, 0.8]\nupstream_sizes = 1.5"),
        GasFile::into_runtime,
    )
    .unwrap();
    assert_eq!(
        (given.box_sizes, given.upstream_sizes),
        ([5.0, 0.8, 0.8], 1.5)
    );
    // A shape it does not know is named with every one it does.
    let error = parse(&format!("{base}shape = \"plane\""), GasFile::into_runtime).unwrap_err();
    assert!(
        error.contains("airliner") && error.contains("or model"),
        "{error}"
    );
    // A saved file says its box, and loads back as it was.
    let mut saved = rocket.clone();
    saved.pitch_deg = 5.0;
    saved.exhaust_winds = 1.5;
    let reloaded = save_and_reload(GAS_FILE, &GasFile::from_runtime(&saved));
    assert_eq!(reloaded.gas, saved);
}

#[test]
fn a_reactor_file_that_names_a_machine_runs_it_as_it_is_run() {
    use crate::projects::fluids::reactor::{
        BurstChoice, CutPage, EdgeChoice, ReactorMachine, Scenario, SectionQuantity,
    };
    let read = |text: &str| {
        toml::from_str::<ReactorFile>(text)
            .map_err(|e| e.to_string())
            .and_then(ReactorFile::into_runtime)
    };
    let sparc = read("machine = \"sparc\"").unwrap();
    let run = ReactorMachine::Sparc.operation();
    assert_eq!(sparc.machine, ReactorMachine::Sparc);
    assert_eq!(
        [
            sparc.field_t,
            sparc.current_ma,
            sparc.density_e20,
            sparc.heating_mw
        ],
        [run.field_t, run.current_ma, run.density_e20, run.heating_mw]
    );
    assert_eq!(
        [sparc.pellet_mm3, sparc.pellets_per_s, sparc.gas_pa_m3_s],
        [run.pellet_mm3, run.pellets_per_s, run.gas_pa_m3_s]
    );
    // A key given is kept.
    let own =
        read("machine = \"sparc\"\nheating_mw = 25.0\npellet_mm3 = 5.0\nsection = \"fusion\"")
            .unwrap();
    assert_eq!((own.heating_mw, own.field_t), (25.0, run.field_t));
    assert_eq!(
        (own.pellet_mm3, own.pellets_per_s),
        (5.0, run.pellets_per_s)
    );
    assert_eq!(own.section, SectionQuantity::Fusion);
    // A scenario sets how it is run too, but for what is given.
    let long = read("scenario = \"long\"\nmachine = \"iter\"\ncurrent_ma = 11.0").unwrap();
    let run = ReactorMachine::Iter.run_in(Scenario::Long);
    assert_eq!((long.scenario, long.current_ma), (Scenario::Long, 11.0));
    assert_eq!(
        (long.confinement, long.heating_mw, long.drives_current),
        (run.confinement, run.heating_mw, true)
    );
    // What cannot be run is named.
    for (text, key) in [
        ("machine = \"jet\"", "machine"),
        ("scenario = \"for ever\"", "scenario"),
        ("section = \"colour\"", "section"),
        ("cut_page = \"last\"", "cut_page"),
        ("edge = \"middle\"", "edge"),
        ("bursts = \"huge\"", "bursts"),
        ("density_e20 = 0.0", "density_e20"),
        ("start_kev = 90.0", "start_kev"),
        ("pumping = -1.0", "pumping"),
        ("wave_drive = 2.5", "wave_drive"),
        ("pellet_mm3 = 0.0", "pellet_mm3"),
        ("heat = 1.0", "heat"),
    ] {
        let error = read(text).unwrap_err();
        assert!(error.contains(key), "{text}: {error}");
    }
    let mut saved = own.clone();
    saved.density_e20 = 2.0;
    saved.show_glow = false;
    saved.show_exhaust = false;
    saved.show_cutaway = false;
    saved.cut_page = CutPage::Field;
    saved.show_water = false;
    saved.show_magnetic_field = true;
    saved.cut_open = false;
    saved.disruptions = false;
    saved.protection = false;
    saved.edge = EdgeChoice::Low;
    saved.bursts = BurstChoice::Natural;
    saved.sawteeth = false;
    saved.pulse = false;
    saved.pumping = 0.5;
    saved.wave_drive = 0.8;
    saved.scenario = Scenario::Longest;
    saved.drives_current = true;
    saved.cooling = 1.5;
    let reloaded = save_and_reload(REACTOR_FILE, &ReactorFile::from_runtime(&saved));
    assert_eq!(reloaded.reactor, saved);
}
