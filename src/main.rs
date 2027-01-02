//! `physics-sandbox` binary entry point.
//!
//! Parses the command line into a [`LaunchCommand`](physics_sandbox::LaunchCommand) — run an
//! experiment, open the picker, list every project's catalog, or print usage. A run of an
//! interstellar experiment hands its [`Selection`](physics_sandbox::Selection) to `ScenePlugin`
//! ([`run`]). The picker and the fluid experiments run in the in-place app instead
//! ([`run_in_place`]), which switches between them without a restart. The parse itself lives in
//! `projects::launch` so it is testable without launching a window; this file only decides what
//! to do with the result.
//!
//! Wires a Bevy [`App`] with `DefaultPlugins` (configured with a **borderless
//! full-screen** primary window titled `"physics-sandbox"` — see
//! [`WINDOW_MODE`](physics_sandbox::constants::WINDOW_MODE) and amendment A12) plus the
//! app-level plugins in the
//! order mandated by the design: `ScenePlugin`, `FreeFlyCameraPlugin`, and
//! `DebugUiPlugin`, followed by `CrosshairPlugin`. The crosshair goes last
//! because `DebugUiPlugin` installs `EguiPlugin` first and both plugins guard
//! against double-adding it; the order is otherwise immaterial, since the two
//! draw to different egui layers. Any Bevy initialization panic (e.g. the wgpu backend
//! fails to create a window) is allowed to propagate out of `app.run()` so
//! the process exits non-zero with the Bevy diagnostic on stderr, per
//! Requirement 1.3.

use std::path::PathBuf;

use bevy::prelude::*;
use physics_sandbox::constants::{WINDOW_HEIGHT_PX, WINDOW_MODE, WINDOW_TITLE, WINDOW_WIDTH_PX};
use physics_sandbox::icon::WindowIconPlugin;
use physics_sandbox::{
    all_catalog_lines, config_dir, discard_relaunch_dir, launch_help_text, parse_launch, saved_dir,
    take_relaunch_dir, AccretionDiscPlugin, ArrivalPopupPlugin, BinaryDiscPlugin, BinaryViewPlugin,
    BlackHoleViewPlugin, CompassPlugin, Config, ConfigPlugin, CrosshairPlugin, DebugUiPlugin,
    DemoOverlayPlugin, DemoPlugin, DrawOriginPlugin, ExposurePlugin, FloorGridPlugin,
    FreeFlyCameraPlugin, GasHudPlugin, GasViewPlugin, GpuPhysicsPlugin, HigherHoleHudPlugin,
    HigherHoleViewPlugin, HudPlugin, Launch, LaunchCommand, LaunchInputPlugin, MenuInputPlugin,
    MenuPanelPlugin, MissionPlugin, PerformancePlugin, PerformanceSettings, PickerPlugin,
    PlacementInputPlugin, PlacementPanelPlugin, PlacementPlugin, ReactorHudPlugin,
    ReactorViewPlugin, ScenePlugin, Selection, Showing, ShowingPlugin, SimulationControlsPlugin,
    StreamGpuPlugin, StreamHudPlugin, StreamViewPlugin, SurfacesPlugin, TrailPlugin, WeatherPlugin,
    WormholeMapPlugin, WormholeViewPlugin,
};

fn main() {
    // `skip(1)` drops the program name. A parse error is a usage mistake, not a crash:
    // print it and the usage text to stderr and exit non-zero, which is what a shell
    // expects.
    let launch = match parse_launch(std::env::args().skip(1)) {
        Ok(LaunchCommand::Run(launch)) => Some(launch),
        // Nothing named: the picker.
        Ok(LaunchCommand::Pick) => None,
        Ok(LaunchCommand::List) => {
            for line in all_catalog_lines() {
                println!("{line}");
            }
            return;
        }
        Ok(LaunchCommand::Help) => {
            print!("{}", launch_help_text());
            return;
        }
        Err(error) => {
            eprintln!("error: {error}\n");
            eprint!("{}", launch_help_text());
            std::process::exit(2);
        }
    };

    // The configuration files (`config/*.toml`; see `src/config/`). Same contract again: a bad
    // file stops the run, naming the file and the key, rather than running on a setting that
    // silently did nothing.
    // A run started from the menu (Restart, or the Experiments page) is handed the settings the
    // last run had, saved or not, in a directory read ahead of the others and deleted once read.
    // See `src/config/relaunch.rs`.
    let shipped = config_dir();
    let dir = saved_dir();
    let relaunched = take_relaunch_dir();
    let layers: Vec<&std::path::Path> = relaunched
        .iter()
        .map(PathBuf::as_path)
        .chain([dir.as_path(), shipped.as_path()])
        .collect();
    let loaded = Config::load_layered(&layers);
    if let Some(relaunched) = &relaunched {
        discard_relaunch_dir(relaunched);
    }
    let config = match loaded {
        Ok(config) => config,
        Err(error) => {
            eprintln!("error: {error}");
            std::process::exit(2);
        }
    };

    // Same contract as a bad argument: a misspelt switch stops the run rather than quietly
    // benchmarking a configuration nobody asked for. The variables override
    // `config/performance.toml` for this run.
    let performance = match PerformanceSettings::from_env_over(config.performance) {
        Ok(performance) => performance,
        Err(error) => {
            eprintln!("error: {error}");
            std::process::exit(2);
        }
    };

    let demo = match DemoPlugin::from_env() {
        Ok(demo) => demo,
        Err(error) => {
            eprintln!("error: {error}");
            std::process::exit(2);
        }
    };

    point_bevy_at_the_assets_directory();
    match launch {
        Some(Launch::Interstellar(selection)) => run(selection, dir, config, performance, demo),
        Some(Launch::Fluids(choice)) => {
            run_in_place(Showing::Fluid(choice), dir, config, performance, demo)
        }
        None => run_in_place(Showing::Picker, dir, config, performance, demo),
    }
}

/// Build and run the in-place app, opening on `start`: the experiment picker, or a fluid
/// experiment (`experiment_11`, the stream, `experiment_12`, the creek, `experiment_13`, the gas, or
/// `experiment_14`, the fusion reactor). It switches between
/// them without a restart (`render::showing`): a window, the free-fly camera in metres, the water
/// and its panel, the picker, and the menu every experiment shares. None of the space experiments'
/// plugins: there is no `Scene`, and picking a space experiment starts the program again.
///
/// The camera keeps `config/camera.toml`'s look sensitivity and speed multipliers, but each fluid
/// experiment flies it at its own speed (`camera_speed_m_s` in its file), since the space
/// camera's would cross the channel in three seconds.
fn run_in_place(
    start: Showing,
    dir: PathBuf,
    config: Config,
    performance: PerformanceSettings,
    demo: DemoPlugin,
) {
    let mut app = App::new();
    config.insert_into(&mut app);
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: WINDOW_TITLE.into(),
            present_mode: performance.present_mode(),
            mode: WINDOW_MODE,
            resolution: (WINDOW_WIDTH_PX, WINDOW_HEIGHT_PX).into(),
            ..default()
        }),
        ..default()
    }))
    // The logo on the window and its taskbar button.
    .add_plugins(WindowIconPlugin)
    // What the window shows, and the switch between the picker and the experiments.
    .add_plugins(ShowingPlugin { start })
    .add_plugins(StreamViewPlugin)
    // Steps the water on the GPU when there is one; on the CPU otherwise.
    .add_plugins(StreamGpuPlugin)
    .add_plugins(FreeFlyCameraPlugin)
    // `Esc` opens the menu, and stands the camera down while it is open.
    .add_plugins(MenuInputPlugin)
    .add_plugins(MenuPanelPlugin)
    // `H` hides the panels.
    .add_plugins(HudPlugin)
    .add_plugins(StreamHudPlugin)
    .add_plugins(GasViewPlugin)
    .add_plugins(GasHudPlugin)
    .add_plugins(ReactorViewPlugin)
    .add_plugins(ReactorHudPlugin)
    .add_plugins(PickerPlugin)
    // Saves a page of the menu, and carries out a relaunch for a space experiment.
    .add_plugins(ConfigPlugin::new(dir))
    // Anti-aliasing and vsync, as in the space app.
    .add_plugins(PerformancePlugin::new(performance))
    // Plays and films a demo when `RGA_DEMO` names one; see `src/demo/`.
    .add_plugins(demo)
    .add_plugins(DemoOverlayPlugin)
    .run();
}

/// Make `assets/` findable however the binary was started.
///
/// # The bug this fixes
///
/// Bevy resolves its asset root **relative to the executable**, so `./target/release/physics-sandbox`
/// looks for `target/release/assets/shaders/eclipse.wgsl`, does not find it, and logs
/// `Path not found`. `cargo run` happens to work because it sets the working directory to the crate
/// root — so the eclipse shader loaded for every test and every launch during development and failed
/// only when the binary was run directly. That is the worst shape a path bug can have.
///
/// Worse, it fails *quietly* from the window's point of view: a material whose fragment shader never
/// loads still draws, so the symptom is "the shadows stopped working" with the reason in a log line
/// nobody was reading.
///
/// # Why an environment variable
///
/// `BEVY_ASSET_ROOT` is the documented override and `AssetPlugin` reads it at build time, so setting
/// it here — before `App::new` — needs no change to the plugin configuration and cannot disagree with
/// it. The alternative, `AssetPlugin { file_path }`, would bake one absolute path into the binary.
///
/// Only set when [`CARGO_MANIFEST_DIR`](std::env) actually contains an `assets` directory, and never
/// when the caller has already set the variable: an explicit choice by whoever ran the program
/// outranks a compile-time guess, and a binary copied away from its source tree should fall back to
/// Bevy's own exe-relative behaviour rather than to a path that no longer exists.
fn point_bevy_at_the_assets_directory() {
    if std::env::var_os("BEVY_ASSET_ROOT").is_some() {
        return;
    }

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));

    if root.join("assets").is_dir() {
        // SAFETY: in `main`, before the app and so any other thread is started.
        unsafe { std::env::set_var("BEVY_ASSET_ROOT", root) };
    }
}

/// Build and run the app for `selection`, with the settings in `config` and the switches in
/// `performance`.
///
/// Split from `main` so the argument handling above reads as a decision and this reads
/// as the wiring it always was.
fn run(
    selection: Selection,
    dir: PathBuf,
    config: Config,
    performance: PerformanceSettings,
    demo: DemoPlugin,
) {
    let mut app = App::new();
    // Before any plugin: each one `init_resource`s its settings, which keeps a resource that is
    // already there, so inserting the configured ones first is what makes them take effect.
    config.insert_into(&mut app);
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: WINDOW_TITLE.into(),
            present_mode: performance.present_mode(),
            // Full-screen on launch. `resolution` still matters: it is the size the
            // window takes if `WINDOW_MODE` is ever set back to `Windowed`, and it is
            // the aspect ratio every camera-framing constant was derived against.
            mode: WINDOW_MODE,
            resolution: (WINDOW_WIDTH_PX, WINDOW_HEIGHT_PX).into(),
            ..default()
        }),
        ..default()
    }))
    // The logo on the window and its taskbar button.
    .add_plugins(WindowIconPlugin)
    // Before the scene is stepped: finds a GPU for scenes made of particles, or settles on the CPU.
    .add_plugins(GpuPhysicsPlugin)
    .add_plugins(ScenePlugin::new(selection))
    // The Sun, the planets and their moons, in place of the plain balls `ScenePlugin` makes.
    .add_plugins(SurfacesPlugin)
    // The Earth's clouds, carried by winds worked out as they go.
    .add_plugins(WeatherPlugin)
    // The camera adapts to the light of the scene's star.
    .add_plugins((ExposurePlugin, DrawOriginPlugin))
    // The tracing grid goes after `ScenePlugin`, which inserts the `Scene` the grid
    // measures its floor from.
    .add_plugins(FloorGridPlugin)
    // Motion trails, after `ScenePlugin` for the same reason as the grid: it reads the
    // `Scene` that plugin inserts.
    .add_plugins(TrailPlugin)
    // The HUD as a whole: `H` hides the panels, crosshair, compass, and picker.
    .add_plugins(HudPlugin)
    .add_plugins(AccretionDiscPlugin)
    // The hole ray-marched on the GPU, after the disc, whose CPU drawing it switches off.
    .add_plugins(BlackHoleViewPlugin)
    // The binary black hole, after the single hole, whose view switch it reads.
    .add_plugins(BinaryDiscPlugin)
    .add_plugins(BinaryViewPlugin)
    // The wormhole, after the black hole, whose view and star keys it shares.
    .add_plugins(WormholeViewPlugin)
    // The black hole with more dimensions, which shares them too, and its panel.
    .add_plugins((HigherHoleViewPlugin, HigherHoleHudPlugin))
    .add_plugins(FreeFlyCameraPlugin)
    .add_plugins(DebugUiPlugin)
    .add_plugins(CrosshairPlugin)
    // The orientation compass, top-right. Like the crosshair, it guards against
    // double-adding `EguiPlugin`, so plugin order among the egui users is free.
    .add_plugins(CompassPlugin)
    // The geometry view of the wormhole, bottom-right, in its experiment.
    .add_plugins(WormholeMapPlugin)
    // Clock control (pause, single-step, speed) goes after `ScenePlugin`, which is
    // what inserts the `SimulationClock` these keys mutate.
    .add_plugins(SimulationControlsPlugin)
    // The `Esc` menu, in two halves: the input mode and the key binding, then the panel
    // that draws it. `MenuInputPlugin` goes before the camera's plugin only for
    // readability — it declares its own ordering against `free_fly_camera_system`, so
    // the gate closes on the same frame as the keypress whatever order these are added.
    .add_plugins(MenuInputPlugin)
    .add_plugins(MenuPanelPlugin)
    // The object placer, in three halves for the same reason the menu is in two: the
    // keys are input, the picker is UI, and only `render` may write to the `Scene`.
    .add_plugins(PlacementInputPlugin)
    .add_plugins(PlacementPanelPlugin)
    .add_plugins(PlacementPlugin)
    .add_plugins(LaunchInputPlugin)
    .add_plugins(MissionPlugin)
    // The report shown when a spacecraft lands, after the mission that flies it.
    .add_plugins(ArrivalPopupPlugin)
    // Writes a page of the menu to its file in `config/` when the menu asks.
    .add_plugins(ConfigPlugin::new(dir))
    // Anti-aliasing, the floor-eclipse switch, and the benchmark; see `src/performance/`.
    .add_plugins(PerformancePlugin::new(performance))
    // Plays and films a demo when `RGA_DEMO` names one; see `src/demo/`.
    .add_plugins(demo)
    .add_plugins(DemoOverlayPlugin)
    .run();
}
