//! Configuration files: the settings in `config/*.toml`, read once at startup and written back
//! when the menu saves a page ([`ConfigPlugin`]).
//!
//! Each file is optional, and so is each key in it. A missing file or key keeps the built-in
//! value, which is the owning layer's `Default` and the constants behind it, so the app runs the
//! same with no `config/` directory at all. A file that cannot be read, has a key this layer does
//! not know, or has a value out of range is an error: `main.rs` prints it and exits, the same as a
//! bad command-line argument, because a setting that silently did nothing is worse than a refusal.
//!
//! | File | Builds |
//! | --- | --- |
//! | `spacecraft.toml` | [`Fleet`], into the [`Mission`] |
//! | `camera.toml` | [`CameraSettings`] |
//! | `ui.toml` | [`CrosshairConfig`], [`CompassConfig`], [`ArrivalPopupConfig`] |
//! | `trails.toml` | [`TrailConfig`] |
//! | `collision.toml` | [`CollisionSettings`], copied into the scene every frame |
//! | `wormhole.toml` | [`WormholeSettings`] |
//! | `binary.toml` | [`BinarySettings`] |
//! | `higher_hole.toml` | [`HigherHoleSettings`], for `experiment_15` |
//! | `stream.toml` | [`StreamSettings`], for `experiment_11` |
//! | `creek.toml` | [`CreekSettings`], for `experiment_12` |
//! | `gas.toml` | [`GasSettings`], for `experiment_13` |
//! | `reactor.toml` | [`ReactorSettings`], for `experiment_14` |
//! | `performance.toml` | [`PerformanceSettings`], which the `RGA_*` variables override |
//! | `controls.toml` | [`KeyMap`] |
//!
//! # Where it sits
//!
//! Above every other layer, beside `main.rs`: it builds resources that `input`, `ui`, `render`,
//! `spacecraft`, and `performance` own, and none of them depends on it. Each plugin
//! `init_resource`s its own settings, which keeps a value inserted earlier, so
//! [`Config::insert_into`] must run before the plugins are added.

pub mod constants;
pub mod files;
pub mod relaunch;

use std::fmt;
use std::path::{Path, PathBuf};

use bevy::app::{App, AppExit, Plugin, Update};
use bevy::ecs::system::{Res, ResMut, Resource, SystemParam};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::bindings::KeyMap;
use crate::compute::particles::GpuSolver;
use crate::config::constants::{
    BINARY_FILE, CAMERA_FILE, COLLISION_FILE, CONFIG_DIR_NAME, CONFIG_DIR_VAR, CONTROLS_FILE,
    CREEK_FILE, GAS_FILE, HIGHER_HOLE_FILE, PERFORMANCE_FILE, REACTOR_FILE, SAVED_DIR_NAME,
    SAVED_FILE_HEADER, SPACECRAFT_FILE, STREAM_FILE, TRAILS_FILE, UI_FILE, WORMHOLE_FILE,
};
use crate::config::files::{
    BinaryFile, CameraFile, CollisionFile, ControlsFile, CreekFile, GasFile, HigherHoleFile,
    PerformanceFile, ReactorFile, SpacecraftFile, StreamFile, TrailsFile, UiFile, WormholeFile,
};
use crate::core::scene::CollisionSettings;
use crate::input::camera::CameraSettings;
use crate::performance::PerformanceSettings;
use crate::projects::fluids::creek::CreekSettings;
use crate::projects::fluids::gas::GasSettings;
use crate::projects::fluids::reactor::ReactorSettings;
use crate::projects::fluids::stream::StreamSettings;
use crate::projects::interstellar::binary_black_hole::BinarySettings;
use crate::projects::interstellar::higher_black_hole::HigherHoleSettings;
use crate::projects::interstellar::wormhole::WormholeSettings;
use crate::render::mission::Mission;
use crate::render::trail::TrailConfig;
use crate::spacecraft::Fleet;
use crate::ui::arrival::ArrivalPopupConfig;
use crate::ui::compass::CompassConfig;
use crate::ui::crosshair::CrosshairConfig;
use crate::ui::menu::{MenuRequests, SaveTarget};

/// A configuration file that could not be used: which file, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError {
    /// The file.
    pub path: PathBuf,
    /// What is wrong with it.
    pub message: String,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.message)
    }
}

impl std::error::Error for ConfigError {}

/// Every setting the configuration files cover, as the resources the app runs on.
///
/// [`Default`] is the built-in configuration, the same as having no files.
///
/// # Examples
///
/// ```
/// use physics_sandbox::Config;
///
/// // A directory with no files in it is the built-in configuration.
/// let config = Config::load(std::path::Path::new("no/such/directory")).unwrap();
/// assert_eq!(config, Config::default());
/// ```
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Config {
    /// From `spacecraft.toml`.
    pub fleet: Fleet,
    /// From `camera.toml`.
    pub camera: CameraSettings,
    /// From `ui.toml`'s `[crosshair]`.
    pub crosshair: CrosshairConfig,
    /// From `ui.toml`'s `[compass]`.
    pub compass: CompassConfig,
    /// From `ui.toml`'s `[arrival]`.
    pub arrival: ArrivalPopupConfig,
    /// From `collision.toml`.
    pub collision: CollisionSettings,
    /// From `collision.toml`: the GPU's algorithms.
    pub solver: GpuSolver,
    /// From `wormhole.toml`.
    pub wormhole: WormholeSettings,
    /// From `binary.toml`.
    pub binary: BinarySettings,
    /// From `higher_hole.toml`.
    pub higher_hole: HigherHoleSettings,
    /// From `stream.toml`.
    pub stream: StreamSettings,
    /// From `creek.toml`.
    pub creek: CreekSettings,
    /// From `gas.toml`.
    pub gas: GasSettings,
    /// From `reactor.toml`.
    pub reactor: ReactorSettings,
    /// From `trails.toml`.
    pub trails: TrailConfig,
    /// From `performance.toml`, before the environment overrides it.
    pub performance: PerformanceSettings,
    /// From `controls.toml`.
    pub keymap: KeyMap,
}

impl Config {
    /// Read every configuration file in `dir`. A missing file keeps its built-in values.
    pub fn load(dir: &Path) -> Result<Self, ConfigError> {
        Self::load_layered(&[dir])
    }

    /// Read each configuration file from the first of `dirs` that has it. A file none of them has
    /// keeps its built-in values.
    pub fn load_layered(dirs: &[&Path]) -> Result<Self, ConfigError> {
        let file = |name: &str| {
            let found = dirs
                .iter()
                .map(|dir| dir.join(name))
                .find(|path| path.is_file());
            found.unwrap_or_else(|| {
                dirs.first()
                    .map_or_else(|| PathBuf::from(name), |dir| dir.join(name))
            })
        };
        let (crosshair, compass, arrival) =
            read::<UiFile, _>(&file(UI_FILE), UiFile::into_runtime)?;
        let (collision, solver) =
            read::<CollisionFile, _>(&file(COLLISION_FILE), CollisionFile::into_runtime)?;
        Ok(Self {
            fleet: read::<SpacecraftFile, _>(&file(SPACECRAFT_FILE), SpacecraftFile::into_runtime)?,
            camera: read::<CameraFile, _>(&file(CAMERA_FILE), CameraFile::into_runtime)?,
            crosshair,
            compass,
            arrival,
            wormhole: read::<WormholeFile, _>(&file(WORMHOLE_FILE), WormholeFile::into_runtime)?,
            binary: read::<BinaryFile, _>(&file(BINARY_FILE), BinaryFile::into_runtime)?,
            higher_hole: read::<HigherHoleFile, _>(
                &file(HIGHER_HOLE_FILE),
                HigherHoleFile::into_runtime,
            )?,
            stream: read::<StreamFile, _>(&file(STREAM_FILE), StreamFile::into_runtime)?,
            creek: read::<CreekFile, _>(&file(CREEK_FILE), CreekFile::into_runtime)?,
            gas: read::<GasFile, _>(&file(GAS_FILE), GasFile::into_runtime)?,
            reactor: read::<ReactorFile, _>(&file(REACTOR_FILE), ReactorFile::into_runtime)?,
            trails: read::<TrailsFile, _>(&file(TRAILS_FILE), TrailsFile::into_runtime)?,
            collision,
            solver,
            performance: read::<PerformanceFile, _>(
                &file(PERFORMANCE_FILE),
                PerformanceFile::into_runtime,
            )?,
            keymap: read::<ControlsFile, _>(&file(CONTROLS_FILE), ControlsFile::into_runtime)?,
        })
    }

    /// Insert the resources into `app`. Call it before adding the plugins, which keep a resource
    /// that is already there. [`Config::performance`] is not inserted: it is needed before the
    /// `App` exists, to create the window, and goes to `PerformancePlugin` instead.
    pub fn insert_into(self, app: &mut App) {
        app.insert_resource(Mission::with_fleet(self.fleet))
            .insert_resource(self.camera)
            .insert_resource(self.crosshair)
            .insert_resource(self.compass)
            .insert_resource(self.arrival)
            .insert_resource(self.wormhole)
            .insert_resource(self.binary)
            .insert_resource(self.higher_hole)
            .insert_resource(self.stream)
            .insert_resource(self.creek)
            .insert_resource(self.gas)
            .insert_resource(self.reactor)
            .insert_resource(self.trails)
            .insert_resource(self.collision)
            .insert_resource(self.solver)
            .insert_resource(self.keymap);
    }
}

/// The directory the menu saves to: see [`saved_dir`].
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct ConfigDir(pub PathBuf);

/// Saves the configuration when the menu asks: the menu (in `ui`) cannot write files of a layer
/// above it, so it posts a [`SaveTarget`] in [`MenuRequests`] and [`save_requested_system`] writes
/// that page's file and reports back.
pub struct ConfigPlugin {
    dir: PathBuf,
}

impl ConfigPlugin {
    /// Save into `dir`, normally [`saved_dir`].
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }
}

impl Plugin for ConfigPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ConfigDir(self.dir.clone()))
            .init_resource::<MenuRequests>()
            .add_event::<AppExit>()
            .add_systems(
                Update,
                (save_requested_system, relaunch::relaunch_requested_system),
            );
    }
}

/// Every resource a page of the menu can save. Each is optional, so an app without one of the
/// plugins still saves the rest; a missing one saves its defaults.
#[derive(SystemParam)]
pub struct Configured<'w> {
    keymap: Option<Res<'w, KeyMap>>,
    performance: Option<Res<'w, PerformanceSettings>>,
    camera: Option<Res<'w, CameraSettings>>,
    crosshair: Option<Res<'w, CrosshairConfig>>,
    compass: Option<Res<'w, CompassConfig>>,
    arrival: Option<Res<'w, ArrivalPopupConfig>>,
    wormhole: Option<Res<'w, WormholeSettings>>,
    binary: Option<Res<'w, BinarySettings>>,
    higher_hole: Option<Res<'w, HigherHoleSettings>>,
    trails: Option<Res<'w, TrailConfig>>,
    collision: Option<Res<'w, CollisionSettings>>,
    solver: Option<Res<'w, GpuSolver>>,
    mission: Option<Res<'w, Mission>>,
    stream: Option<Res<'w, StreamSettings>>,
    creek: Option<Res<'w, CreekSettings>>,
    gas: Option<Res<'w, GasSettings>>,
    reactor: Option<Res<'w, ReactorSettings>>,
}

/// The value of an optional resource, or its default.
fn or_default<T: Resource + Clone + Default>(resource: &Option<Res<T>>) -> T {
    resource.as_deref().cloned().unwrap_or_default()
}

/// Write the page the menu asked to save, if it asked, and put the outcome in
/// [`MenuRequests::status`] for the menu to show.
pub fn save_requested_system(
    dir: Res<ConfigDir>,
    mut requests: ResMut<MenuRequests>,
    configured: Configured,
) {
    let Some(target) = requests.take_save() else {
        return;
    };
    let result = write_page(&dir.0, target, &configured);
    requests.set_status(match result {
        Ok(path) => format!("Saved {}", path.display()),
        Err(error) => format!("Could not save: {error}"),
    });
}

/// Write `target`'s page of the running configuration to its file in `dir`, returning the path
/// written. Shared by Save and by a relaunch, which writes every page ([`relaunch`]).
fn write_page(dir: &Path, target: SaveTarget, c: &Configured) -> Result<PathBuf, ConfigError> {
    match target {
        SaveTarget::Controls => write_file(
            dir,
            CONTROLS_FILE,
            &ControlsFile::from_runtime(&or_default(&c.keymap)),
        ),
        SaveTarget::Video => write_file(
            dir,
            PERFORMANCE_FILE,
            &PerformanceFile::from_runtime(&or_default(&c.performance)),
        ),
        SaveTarget::Camera => write_file(
            dir,
            CAMERA_FILE,
            &CameraFile::from_runtime(&or_default(&c.camera)),
        ),
        SaveTarget::Interface => write_file(
            dir,
            UI_FILE,
            &UiFile::from_runtime(
                &or_default(&c.crosshair),
                &or_default(&c.compass),
                &or_default(&c.arrival),
            ),
        ),
        SaveTarget::Trails => write_file(
            dir,
            TRAILS_FILE,
            &TrailsFile::from_runtime(&or_default(&c.trails)),
        ),
        SaveTarget::Collisions => write_file(
            dir,
            COLLISION_FILE,
            &CollisionFile::from_runtime(&or_default(&c.collision), &or_default(&c.solver)),
        ),
        SaveTarget::Wormhole => write_file(
            dir,
            WORMHOLE_FILE,
            &WormholeFile::from_runtime(&or_default(&c.wormhole)),
        ),
        SaveTarget::Binary => write_file(
            dir,
            BINARY_FILE,
            &BinaryFile::from_runtime(&or_default(&c.binary)),
        ),
        SaveTarget::HigherHole => write_file(
            dir,
            HIGHER_HOLE_FILE,
            &HigherHoleFile::from_runtime(&or_default(&c.higher_hole)),
        ),
        SaveTarget::Spacecraft => {
            let fleet = c
                .mission
                .as_ref()
                .map_or_else(Fleet::default, |mission| mission.fleet.clone());
            write_file(dir, SPACECRAFT_FILE, &SpacecraftFile::from_runtime(&fleet))
        }
        SaveTarget::Stream => write_file(
            dir,
            STREAM_FILE,
            &StreamFile::from_runtime(&or_default(&c.stream)),
        ),
        SaveTarget::Creek => write_file(
            dir,
            CREEK_FILE,
            &CreekFile::from_runtime(&or_default(&c.creek)),
        ),
        SaveTarget::Gas => write_file(dir, GAS_FILE, &GasFile::from_runtime(&or_default(&c.gas))),
        SaveTarget::Reactor => write_file(
            dir,
            REACTOR_FILE,
            &ReactorFile::from_runtime(&or_default(&c.reactor)),
        ),
    }
}

/// Write `file` as TOML to `dir/name`, after [`SAVED_FILE_HEADER`], creating `dir` if needed.
/// Returns the path written.
pub fn write_file<F: Serialize>(dir: &Path, name: &str, file: &F) -> Result<PathBuf, ConfigError> {
    let path = dir.join(name);
    let error = |message: String| ConfigError {
        path: path.clone(),
        message,
    };
    let text = toml::to_string(file).map_err(|e| error(e.to_string()))?;
    std::fs::create_dir_all(dir).map_err(|e| error(e.to_string()))?;
    std::fs::write(&path, format!("{SAVED_FILE_HEADER}{text}"))
        .map_err(|e| error(e.to_string()))?;
    Ok(path)
}

/// Parse `text` as a configuration file of type `F` and convert it with `into_runtime`. Pure, so
/// a file's contents can be tested without writing it to disk.
pub fn parse<F, T>(text: &str, into_runtime: fn(F) -> Result<T, String>) -> Result<T, String>
where
    F: DeserializeOwned,
{
    let file: F = toml::from_str(text).map_err(|error| error.to_string())?;
    into_runtime(file)
}

/// Read the file at `path` as type `F`, or its defaults when it does not exist.
fn read<F, T>(path: &Path, into_runtime: fn(F) -> Result<T, String>) -> Result<T, ConfigError>
where
    F: DeserializeOwned + Default,
{
    let error = |message: String| ConfigError {
        path: path.to_path_buf(),
        message,
    };
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text, into_runtime).map_err(error),
        Err(missing) if missing.kind() == std::io::ErrorKind::NotFound => {
            into_runtime(F::default()).map_err(error)
        }
        Err(other) => Err(error(other.to_string())),
    }
}

/// The configuration directory: [`CONFIG_DIR_VAR`] when it is set, otherwise `config/` in the
/// crate root when that exists (so `cargo run` and a binary run from `target/` both find it, the
/// same rule `main.rs` uses for `assets/`), otherwise `config/` in the working directory.
pub fn config_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os(CONFIG_DIR_VAR) {
        return PathBuf::from(dir);
    }
    let in_crate = Path::new(env!("CARGO_MANIFEST_DIR")).join(CONFIG_DIR_NAME);
    if in_crate.is_dir() {
        in_crate
    } else {
        PathBuf::from(CONFIG_DIR_NAME)
    }
}

/// Where the menu saves to: the directory named by [`CONFIG_DIR_VAR`] when it is set, which is the
/// user's own; otherwise [`SAVED_DIR_NAME`] inside [`config_dir`], which git ignores, so that saving
/// never changes a shipped file. A file saved there is read instead of the shipped one
/// ([`Config::load_layered`]).
pub fn saved_dir() -> PathBuf {
    if std::env::var_os(CONFIG_DIR_VAR).is_some() {
        config_dir()
    } else {
        config_dir().join(SAVED_DIR_NAME)
    }
}

#[cfg(test)]
#[path = "../../tst/config/config_tests.rs"]
mod tests;
