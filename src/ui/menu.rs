//! The menu panel: what `Esc` puts on screen, the same in every app and for every experiment.
//!
//! Two halves in two layers, and this is the second one. [`crate::input::menu`] owns whether the
//! menu is open, which page it shows, and the keys (including the capture of a key being
//! rebound); this module draws the pages and edits the settings they show.
//!
//! # One menu for every experiment
//!
//! The interstellar app and the in-place app (the picker and the fluid experiments, see
//! [`crate::render::showing`]) draw this same menu. What differs between experiments is data,
//! not a second menu: the rows of "This run" on the first page, and which settings are in use.
//!
//! # The pages
//!
//! - **Main**, where the menu always opens: Restart (and, for a randomised experiment, Restart
//!   with a new seed), Experiments, Settings, Exit, the "Show the debug panel" box (off at start,
//!   for this session only), and a read-only summary of the run.
//! - **Experiments**: every experiment of every project, under its project's heading, with its
//!   description; clicking one starts it in place of the current run ([`experiment_list`], which
//!   the start-up picker draws too).
//! - **Settings**: one tab per configuration file, in rows by project (shared, Interstellar,
//!   Fluids). Every tab and every setting is always there and editable; one the running experiment
//!   does not use is drawn faint in its place ([`crate::ui::settings`]). The settings that are
//!   fixed fields are tables in `ui::settings`, drawn by its one renderer; the key bindings and
//!   the spacecraft fleet, which are lists, are drawn here.
//!
//! Every Settings page has **Reset**, which puts that page's settings back to the built-in
//! defaults, and **Save**, which writes that page's file in `config/`. Changes apply as they are
//! made, or as each setting's hover text says; Save only makes them survive a restart. Saving is
//! done by the `config` layer, which this one may not import: the page posts a [`SaveTarget`] in
//! [`MenuRequests`] and shows the [`MenuRequests::status`] it gets back.
//!
//! # Starting another run: in place, or by a relaunch
//!
//! Restart and the Experiments page start a [`Launch`]. In the in-place app, a run it can show
//! (a fluid experiment) is started by setting its [`Showing`] state: the same window builds it
//! in a moment, and Restart is the same state set again. Anything else is posted in
//! [`MenuRequests`], and the `config` layer starts the program again with it and closes this one
//! (`config::relaunch`), carrying the settings changed in the menu, saved or not. A new process,
//! because an interstellar run's state is spread over two dozen plugins' resources, entities,
//! GPU buffers and startup systems, each written to be built once.
//!
//! # Edits are written back only when they change something
//!
//! Each page edits a copy of its resource and assigns it back only if it differs. Handing egui the
//! resource itself would mark it changed every frame the page is open, and the systems that apply
//! a change (the camera's tuning, the anti-aliasing mode) would redo their work every frame.
//!
//! # Interactive widgets are safe here
//!
//! Every other module in this layer is careful *not* to claim input, because the camera needs it.
//! The menu takes clicks and keys, and that is safe because **while the menu is open, every other
//! binding is inert** (amendment A13): the two are never live at the same time.
//!
//! # Testing
//!
//! `EguiContexts::ctx_mut` needs a real window, so the painting is not tested headlessly. What
//! the pages show comes from pure functions ([`settings_rows`], [`crate::bindings::binding_rows`],
//! the tables of `ui::settings`) and what they change is plain data, both of which are tested.
//! See `tst/ui/README.md`.

use bevy::app::{App, AppExit, Plugin, Update};
use bevy::ecs::event::EventWriter;
use bevy::ecs::system::{Res, ResMut, Resource, SystemParam};
use bevy::state::state::{NextState, State};
use bevy_egui::{egui, EguiContexts, EguiPlugin};

use crate::bindings::{binding_rows, BindingGroup, KeyMap};
use crate::compute::particles::GpuSolver;
use crate::constants::METRES_PER_UNIT;
use crate::core::scene::CollisionSettings;
use crate::input::camera::CameraSettings;
use crate::input::menu::{MenuPage, MenuState, SettingsTab};
use crate::performance::PerformanceSettings;
use crate::physics_utils::physics_constants::STANDARD_GRAVITY_M_S2;
use crate::projects::catalog::{CatalogEntry, Project};
use crate::projects::fluids::creek::CreekSettings;
use crate::projects::fluids::gas::GasSettings;
use crate::projects::fluids::reactor::ReactorSettings;
use crate::projects::fluids::stream::StreamSettings;
use crate::projects::interstellar::binary_black_hole::BinarySettings;
use crate::projects::interstellar::catalog::ExperimentSpec;
use crate::projects::interstellar::higher_black_hole::HigherHoleSettings;
use crate::projects::interstellar::selection::Selection;
use crate::projects::interstellar::wormhole::WormholeSettings;
use crate::projects::launch::Launch;
use crate::render::mission::Mission;
use crate::render::plugin::PhysicsBackend;
use crate::render::showing::Showing;
use crate::render::stream::Stream;
use crate::render::stream_gpu::StreamBackend;
use crate::render::trail::TrailConfig;
use crate::spacecraft::{Fleet, Propulsion, Trip};
use crate::time::simulation::SimulationClock;
use crate::ui::arrival::ArrivalPopupConfig;
use crate::ui::compass::CompassConfig;
use crate::ui::constants::{
    MENU_KEY_COLUMN_PX, MENU_MAIN_BUTTON_WIDTH_PX, MENU_SCROLL_HEIGHT_PX, MENU_SECTION_GAP_PX,
    MENU_WIDTH_PX,
};
use crate::ui::crosshair::CrosshairConfig;
use crate::ui::hud::DebugPanel;
use crate::ui::settings::{
    arrival_group, binary_group, camera_group, collision_group, compass_group, creek_groups,
    crosshair_group, draw_group, gas_groups, higher_hole_group, in_use, interstellar, marked,
    reactor_groups, solver_group, stream_groups, tab_file, tab_project, tab_title, tab_uses,
    trails_group, unused_note, video_group, wormhole_group,
};
use crate::ui::stream_hud::stream_rows;

pub use crate::ui::settings::{anti_aliasing_label, gravity_interval_label};

/// One row of the settings list: a label and its current value.
///
/// A pair of owned `String`s rather than `&'static str`, because the values are formatted
/// numbers — the point of the list is that it shows what the app is doing *now*.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsRow {
    /// What the setting is called.
    pub label: &'static str,
    /// Its current value, formatted for display.
    pub value: String,
}

/// The settings list of an interstellar run: what is running, how fast, and what is being drawn.
///
/// Pure, so the whole content of the panel is testable without a window. Reads the same
/// resources the app runs on, so a row cannot disagree with reality.
///
/// # Why these rows
///
/// They are the answers to the questions the overlay does not already answer, plus the two
/// a user is most likely to have changed by accident with a stray keypress. `Time scale` and
/// `Simulation` are here because `]`, `[`, and `P` are easy to hit and their effect is
/// invisible in a still frame; `Trails` because `T` is a toggle with no other indicator;
/// `Seed` because it is what makes a run repeatable and it is otherwise only in the overlay.
///
/// # Examples
///
/// ```
/// use physics_sandbox::{settings_rows, ExperimentId, SimulationClock, TrailConfig};
///
/// let spec = ExperimentId::GiantImpact.build_default().spec;
/// let clock = SimulationClock::new(spec.time_scale);
/// let rows = settings_rows(&spec, &clock, &TrailConfig::default());
///
/// assert!(rows.iter().any(|row| row.label == "Experiment"));
/// assert!(rows.iter().any(|row| row.value == "Running"));
/// ```
pub fn settings_rows(
    spec: &ExperimentSpec,
    clock: &SimulationClock,
    trails: &TrailConfig,
) -> Vec<SettingsRow> {
    let row = |label: &'static str, value: String| SettingsRow { label, value };

    vec![
        row(
            "Experiment",
            format!("{} ({})", spec.id.name(), spec.id.slug()),
        ),
        row("Seed", format!("{}", spec.seed)),
        row(
            "Time scale",
            format!("{:.3e} simulated seconds per real second", clock.scale()),
        ),
        row(
            "Simulation",
            if clock.is_held() {
                "Held for a flight plan".to_string()
            } else if clock.is_paused() {
                "Paused".to_string()
            } else {
                "Running".to_string()
            },
        ),
        row(
            "Elapsed",
            format!("{:.3e} simulated seconds", clock.elapsed_seconds()),
        ),
        row(
            "Trails",
            if trails.visible {
                format!("On, {} units of path", trails.length_units)
            } else {
                "Off".to_string()
            },
        ),
        row("Unit scale", format!("1 unit = {:.0e} m", METRES_PER_UNIT)),
    ]
}

/// A page whose settings the menu can save: one configuration file each.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SaveTarget {
    /// The key bindings: `controls.toml`.
    Controls,
    /// The video settings: `performance.toml`.
    Video,
    /// `camera.toml`.
    Camera,
    /// `ui.toml`.
    Interface,
    /// `trails.toml`.
    Trails,
    /// `collision.toml`.
    Collisions,
    /// `wormhole.toml`: the shape of the wormhole.
    Wormhole,
    /// `binary.toml`: the two black holes' orbit.
    Binary,
    /// `higher_hole.toml`: the black hole with more dimensions.
    HigherHole,
    /// `spacecraft.toml`.
    Spacecraft,
    /// `stream.toml`.
    Stream,
    /// `creek.toml`.
    Creek,
    /// `gas.toml`.
    Gas,
    /// `reactor.toml`.
    Reactor,
}

impl SaveTarget {
    /// Every page that has a file, so the whole configuration can be written at once (which is
    /// what a relaunch does, to carry unsaved changes into the new run).
    pub const ALL: [Self; 14] = [
        Self::Controls,
        Self::Video,
        Self::Camera,
        Self::Interface,
        Self::Trails,
        Self::Collisions,
        Self::Wormhole,
        Self::Binary,
        Self::HigherHole,
        Self::Spacecraft,
        Self::Stream,
        Self::Creek,
        Self::Gas,
        Self::Reactor,
    ];

    /// The file a Settings tab saves.
    pub fn of(tab: SettingsTab) -> Self {
        match tab {
            SettingsTab::Controls => Self::Controls,
            SettingsTab::Video => Self::Video,
            SettingsTab::Camera => Self::Camera,
            SettingsTab::Interface => Self::Interface,
            SettingsTab::Trails => Self::Trails,
            SettingsTab::Collisions => Self::Collisions,
            SettingsTab::Wormhole => Self::Wormhole,
            SettingsTab::Binary => Self::Binary,
            SettingsTab::HigherHole => Self::HigherHole,
            SettingsTab::Spacecraft => Self::Spacecraft,
            SettingsTab::Stream => Self::Stream,
            SettingsTab::Creek => Self::Creek,
            SettingsTab::Gas => Self::Gas,
            SettingsTab::Reactor => Self::Reactor,
        }
    }
}

/// What the menu has asked of the layer that writes files, and what it heard back.
///
/// The menu sets a save request; `config::save_requested_system` takes it, writes the file, and
/// sets the status the menu then shows under its buttons. A relaunch request (a run the app
/// cannot start in place) goes the same way, to `config::relaunch_requested_system`, because
/// starting a run means writing the configuration for it and this layer may not.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct MenuRequests {
    save: Option<SaveTarget>,
    relaunch: Option<Launch>,
    status: Option<String>,
}

impl MenuRequests {
    /// Ask for `target`'s file to be saved.
    pub fn request_save(&mut self, target: SaveTarget) {
        self.save = Some(target);
        self.status = None;
    }

    /// The save asked for, if any, clearing it. Taken by whoever writes the file.
    pub fn take_save(&mut self) -> Option<SaveTarget> {
        self.save.take()
    }

    /// Ask for the app to start `launch` (a [`Selection`], or a fluid experiment) in place of the
    /// current run, by starting the program again.
    pub fn request_relaunch(&mut self, launch: impl Into<Launch>) {
        self.relaunch = Some(launch.into());
        self.status = None;
    }

    /// The run asked for, if any, clearing it. Taken by whoever starts it.
    pub fn take_relaunch(&mut self) -> Option<Launch> {
        self.relaunch.take()
    }

    /// Report the outcome of the last save.
    pub fn set_status(&mut self, status: String) {
        self.status = Some(status);
    }

    /// The outcome of the last save, for the menu to show.
    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    /// Forget the last outcome, as moving to another page does.
    pub fn clear_status(&mut self) {
        self.status = None;
    }
}

/// What is running, read from whichever app this is: an interstellar run's spec and clock, or the
/// in-place app's state and its fluid experiment. All optional, so one menu serves every app.
#[derive(SystemParam)]
pub struct RunInfo<'w> {
    spec: Option<Res<'w, ExperimentSpec>>,
    clock: Option<Res<'w, SimulationClock>>,
    physics: Option<Res<'w, PhysicsBackend>>,
    showing: Option<Res<'w, State<Showing>>>,
    next: Option<ResMut<'w, NextState<Showing>>>,
    stream: Option<Res<'w, Stream>>,
    backend: Option<Res<'w, StreamBackend>>,
}

impl RunInfo<'_> {
    /// The experiment running, if one is: none while the picker shows.
    pub fn running(&self) -> Option<CatalogEntry> {
        running_entry(
            self.spec.as_deref(),
            self.showing.as_deref().map(State::get),
        )
    }

    /// Whether this app can start `entry` in place, without starting the program again.
    pub fn in_place(&self, entry: CatalogEntry) -> bool {
        self.next.is_some() && Showing::of(entry.launch()).is_some()
    }
}

/// The experiment running: the interstellar spec's, or the in-place app's state's.
pub fn running_entry(
    spec: Option<&ExperimentSpec>,
    showing: Option<&Showing>,
) -> Option<CatalogEntry> {
    spec.map(|spec| CatalogEntry::Interstellar(spec.id))
        .or_else(|| showing.and_then(Showing::entry))
}

/// The run that starts the running experiment again: an interstellar one with its seed, so a
/// randomised one replays exactly, or a fresh seed when `new_seed` is set.
pub fn restart_launch(
    spec: Option<&ExperimentSpec>,
    showing: Option<&Showing>,
    new_seed: bool,
) -> Option<Launch> {
    match spec {
        Some(spec) => Some(Launch::Interstellar(restart_selection(spec, new_seed))),
        None => showing.and_then(Showing::entry).map(|entry| entry.launch()),
    }
}

/// The selection that runs an interstellar experiment again: the same seed, so a randomised one
/// replays exactly, or a fresh seed when `new_seed` is set.
pub fn restart_selection(spec: &ExperimentSpec, new_seed: bool) -> Selection {
    Selection {
        id: spec.id,
        seed: if new_seed { None } else { Some(spec.seed) },
    }
}

/// Start `launch`: in place when `next` can show it (the in-place app and a fluid experiment),
/// by starting the program again otherwise. Returns whether it started in place.
pub fn start(
    launch: Launch,
    requests: &mut MenuRequests,
    next: Option<&mut NextState<Showing>>,
) -> bool {
    match (Showing::of(launch), next) {
        (Some(showing), Some(next)) => {
            next.set(showing);
            requests.clear_status();
            true
        }
        _ => {
            requests.request_relaunch(launch);
            false
        }
    }
}

/// Every setting the menu edits. In every app, inserted with its defaults when the config has not
/// inserted it already; the video settings and the mission are optional, for an app without
/// `PerformancePlugin` or one without `Config::insert_into`.
#[derive(SystemParam)]
pub struct MenuSettings<'w> {
    keymap: ResMut<'w, KeyMap>,
    trails: ResMut<'w, TrailConfig>,
    collision: ResMut<'w, CollisionSettings>,
    wormhole: ResMut<'w, WormholeSettings>,
    binary: ResMut<'w, BinarySettings>,
    higher_hole: ResMut<'w, HigherHoleSettings>,
    solver: ResMut<'w, GpuSolver>,
    camera: ResMut<'w, CameraSettings>,
    crosshair: ResMut<'w, CrosshairConfig>,
    compass: ResMut<'w, CompassConfig>,
    arrival: ResMut<'w, ArrivalPopupConfig>,
    stream: ResMut<'w, StreamSettings>,
    creek: ResMut<'w, CreekSettings>,
    gas: ResMut<'w, GasSettings>,
    reactor: ResMut<'w, ReactorSettings>,
    performance: Option<ResMut<'w, PerformanceSettings>>,
    mission: Option<ResMut<'w, Mission>>,
    debug_panel: ResMut<'w, DebugPanel>,
}

/// Every resource the menu reads or edits. Grouped so the system stays within Bevy's and clippy's
/// argument limits.
#[derive(SystemParam)]
pub struct MenuResources<'w> {
    run: RunInfo<'w>,
    settings: MenuSettings<'w>,
    requests: ResMut<'w, MenuRequests>,
}

/// Edit a copy of `value` with `edit`, and write it back only if it changed, so a page that is
/// merely open does not mark its resource changed every frame.
fn edit_copy<T: Resource + Clone + PartialEq>(value: &mut ResMut<T>, edit: impl FnOnce(&mut T)) {
    let mut copy = (**value).clone();
    edit(&mut copy);
    if copy != **value {
        **value = copy;
    }
}

/// Paint the menu, when it is open.
///
/// Draws nothing at all while [`MenuState::is_open`] is `false`, which is the common case.
///
/// # Panics
///
/// Inherits `EguiContexts::ctx_mut()`'s requirement that the primary window already has an
/// egui context, so this system needs a real windowed app. See `tst/ui/README.md`.
pub fn menu_system(
    mut contexts: EguiContexts,
    mut menu: ResMut<MenuState>,
    mut resources: MenuResources,
    mut exit: EventWriter<AppExit>,
) {
    if !menu.is_open() {
        return;
    }

    let ctx = contexts.ctx_mut();
    let page = menu.page();
    let title = match page {
        MenuPage::Main => "Menu",
        MenuPage::Experiments => "Experiments",
        MenuPage::Settings(_) => "Settings",
    };

    egui::Window::new(title)
        .id(egui::Id::new("physics_sandbox_menu"))
        .default_width(MENU_WIDTH_PX)
        .collapsible(false)
        .resizable(false)
        // Anchored to the centre: this is a modal panel, not a tool window, and the corners
        // are taken by the overlay (top-left) and the compass (top-right).
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| match page {
            MenuPage::Main => main_page(ui, &mut menu, &mut resources, &mut exit),
            MenuPage::Experiments => {
                let back = back_button(ui);
                let running = resources.run.running();
                let chosen = body(ui, |ui| {
                    experiment_list(ui, running, |entry| resources.run.in_place(entry))
                });
                if let Some(entry) = chosen {
                    let in_place = start(
                        entry.launch(),
                        &mut resources.requests,
                        resources.run.next.as_deref_mut(),
                    );
                    if in_place {
                        menu.close();
                    }
                }
                footer(ui, &mut resources.requests);
                if back {
                    resources.requests.clear_status();
                    menu.show(MenuPage::Main);
                }
            }
            MenuPage::Settings(tab) => {
                let back = back_button(ui);
                let running = resources.run.running();
                let next = settings_tabs(ui, tab, running);
                let editable = body(ui, |ui| settings_page(ui, tab, &mut menu, &mut resources));
                // Under the scroll area, so they are in reach however long the page is.
                if editable && reset_and_save(ui, tab, &mut resources.requests) {
                    reset_tab(tab, &mut menu, &mut resources.settings);
                }
                footer(ui, &mut resources.requests);
                if back {
                    resources.requests.clear_status();
                    menu.show(MenuPage::Main);
                } else if let Some(next) = next {
                    resources.requests.clear_status();
                    menu.show(MenuPage::Settings(next));
                }
            }
        });
}

/// What the hover text of a button that starts a run says it keeps and loses: `in_place` for one
/// the app starts in its own window.
pub fn start_note(in_place: bool) -> &'static str {
    if in_place {
        "It starts in this window. Settings changed in this menu carry over, saved or not."
    } else {
        "The app restarts. Settings changed in this menu carry over, saved or not; spacecraft in \
         flight and the clock do not."
    }
}

/// The first page: Restart, the way into everything else, Exit, and what the run is doing.
fn main_page(
    ui: &mut egui::Ui,
    menu: &mut MenuState,
    resources: &mut MenuResources,
    exit: &mut EventWriter<AppExit>,
) {
    let size = egui::vec2(MENU_MAIN_BUTTON_WIDTH_PX, 0.0);
    let running = resources.run.running();
    let spec = resources.run.spec.as_deref();
    let showing = resources.run.showing.as_deref().map(State::get);
    let restart = restart_launch(spec, showing, false);
    let reseed = restart_launch(spec, showing, true);
    let randomised = spec.is_some_and(|spec| spec.id.is_randomised());
    let in_place = running.is_some_and(|entry| resources.run.in_place(entry));
    let mut start_launch = None;
    ui.vertical_centered(|ui| {
        let name = running.map_or("the experiment", |entry| entry.name());
        let restart_button = ui
            .add_enabled(
                restart.is_some(),
                egui::Button::new("Restart").min_size(size),
            )
            .on_hover_text(format!(
                "Start {name} again from the beginning, with the same seed. {}",
                start_note(in_place)
            ))
            .on_disabled_hover_text("No experiment is running: pick one under Experiments.");
        if restart_button.clicked() {
            start_launch = restart;
        }
        if randomised
            && ui
                .add(egui::Button::new("Restart with a new seed").min_size(size))
                .on_hover_text(format!(
                    "Start {name} again with new random initial conditions. {}",
                    start_note(in_place)
                ))
                .clicked()
        {
            start_launch = reseed;
        }
        if ui
            .add(egui::Button::new("Experiments").min_size(size))
            .on_hover_text("Switch to another experiment")
            .clicked()
        {
            resources.requests.clear_status();
            menu.show(MenuPage::Experiments);
        }
        if ui
            .add(egui::Button::new("Settings").min_size(size))
            .clicked()
        {
            resources.requests.clear_status();
            menu.show(MenuPage::Settings(SettingsTab::default()));
        }
        if ui.add(egui::Button::new("Exit").min_size(size)).clicked() {
            exit.send(AppExit::Success);
        }
        ui.add_space(MENU_SECTION_GAP_PX);
        let used = in_use(interstellar, running);
        let hover =
            format!(
            "FPS, the clocks, the camera, and every body's state. For this session only: it is \
             off again at the next launch. {}",
            if used { String::new() } else { unused_note(running) }
        );
        marked(ui, used, |ui| {
            edit_copy(&mut resources.settings.debug_panel, |panel| {
                ui.checkbox(&mut panel.visible, "Show the debug panel")
                    .on_hover_text(hover);
            });
        });
    });
    if let Some(launch) = start_launch {
        if start(
            launch,
            &mut resources.requests,
            resources.run.next.as_deref_mut(),
        ) {
            menu.close();
        }
    }

    let rows = run_rows(&resources.run, &resources.settings.trails);
    if !rows.is_empty() {
        ui.add_space(MENU_SECTION_GAP_PX);
        ui.separator();
        ui.label(egui::RichText::new("This run").strong());
        egui::Grid::new("menu_settings")
            .num_columns(2)
            .min_col_width(MENU_KEY_COLUMN_PX)
            .show(ui, |ui| {
                for row in rows {
                    ui.label(row.label);
                    ui.label(row.value);
                    ui.end_row();
                }
            });
    }
    ui.add_space(MENU_SECTION_GAP_PX);
    footer(ui, &mut resources.requests);
    ui.label(egui::RichText::new("Esc closes the menu.").weak());
}

/// The rows of "This run": an interstellar run's [`settings_rows`], or a fluid experiment's
/// figures; none while the picker shows.
fn run_rows(run: &RunInfo, trails: &TrailConfig) -> Vec<SettingsRow> {
    if let (Some(spec), Some(clock)) = (run.spec.as_deref(), run.clock.as_deref()) {
        let mut rows = settings_rows(spec, clock, trails);
        // Where the physics runs, when the app looked for a GPU at all.
        if let Some(backend) = run.physics.as_deref() {
            rows.push(SettingsRow {
                label: "Physics",
                value: backend.label(),
            });
        }
        return rows;
    }
    match run.stream.as_deref() {
        Some(stream) => stream_rows(stream, run.backend.as_deref()),
        None => Vec::new(),
    }
}

/// Every experiment of every project, under its project's heading, each with its description.
/// Returns the one clicked, if one was. `in_place` says which the app starts in its own window,
/// for the hover text. The running one is marked. Shared by the Experiments page and the picker.
pub fn experiment_list(
    ui: &mut egui::Ui,
    running: Option<CatalogEntry>,
    in_place: impl Fn(CatalogEntry) -> bool,
) -> Option<CatalogEntry> {
    let mut chosen = None;
    for project in Project::ALL {
        ui.label(egui::RichText::new(project.name()).heading());
        ui.label(egui::RichText::new(project.description()).weak());
        ui.add_space(0.5 * MENU_SECTION_GAP_PX);
        for entry in project.experiments() {
            let is_running = running == Some(entry);
            let label = if is_running {
                format!("{} (running)", entry.name())
            } else {
                entry.name().to_string()
            };
            let hover = if is_running {
                format!(
                    "Start {} again from the beginning. {}",
                    entry.name(),
                    start_note(in_place(entry))
                )
            } else {
                format!(
                    "Switch to {}. {}",
                    entry.name(),
                    start_note(in_place(entry))
                )
            };
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(is_running, egui::RichText::new(label).strong())
                    .on_hover_text(hover)
                    .clicked()
                {
                    chosen = Some(entry);
                }
                ui.label(egui::RichText::new(entry.slug()).weak());
            });
            ui.label(entry.description());
            ui.add_space(MENU_SECTION_GAP_PX);
        }
    }
    chosen
}

/// A sub-page's Back button. Returns whether it was clicked.
fn back_button(ui: &mut egui::Ui) -> bool {
    let back = ui.button("< Back").clicked();
    ui.separator();
    back
}

/// The Settings page's tabs, in a row for each project: the shared pages, then each project's.
/// A tab the running experiment does not use is drawn faint. Returns the tab clicked, if any.
fn settings_tabs(
    ui: &mut egui::Ui,
    current: SettingsTab,
    running: Option<CatalogEntry>,
) -> Option<SettingsTab> {
    let mut next = None;
    let sections = [None].into_iter().chain(Project::ALL.into_iter().map(Some));
    egui::Grid::new("menu_settings_tabs")
        .num_columns(2)
        .show(ui, |ui| {
            for section in sections {
                ui.label(
                    egui::RichText::new(section.map_or("General", |project| project.name())).weak(),
                );
                ui.horizontal(|ui| {
                    for tab in SettingsTab::ALL {
                        if tab_project(tab) != section {
                            continue;
                        }
                        let used = in_use(tab_uses(tab), running);
                        marked(ui, used, |ui| {
                            let response = ui.selectable_label(current == tab, tab_title(tab));
                            let response = if used {
                                response
                            } else {
                                response.on_hover_text(unused_note(running))
                            };
                            if response.clicked() && current != tab {
                                next = Some(tab);
                            }
                        });
                    }
                });
                ui.end_row();
            }
        });
    ui.separator();
    next
}

/// One Settings tab's contents: a line if the running experiment does not use it, then its
/// settings. Returns whether the page has settings to reset and save (not when this app lacks
/// them).
fn settings_page(
    ui: &mut egui::Ui,
    tab: SettingsTab,
    menu: &mut MenuState,
    resources: &mut MenuResources,
) -> bool {
    let running = resources.run.running();
    let page = tab_uses(tab);
    if !in_use(page, running) {
        ui.label(egui::RichText::new(unused_note(running)).weak().italics());
        ui.add_space(0.5 * MENU_SECTION_GAP_PX);
    }
    let s = &mut resources.settings;
    match tab {
        SettingsTab::Controls => controls_tab(ui, menu, &mut s.keymap),
        SettingsTab::Video => match s.performance.as_mut() {
            Some(performance) => draw_group(ui, performance, &video_group(), page, running),
            None => {
                ui.label("Video settings are not available in this app.");
                return false;
            }
        },
        SettingsTab::Camera => draw_group(ui, &mut s.camera, &camera_group(), page, running),
        SettingsTab::Interface => {
            draw_group(ui, &mut s.crosshair, &crosshair_group(), page, running);
            draw_group(ui, &mut s.compass, &compass_group(), page, running);
            draw_group(ui, &mut s.arrival, &arrival_group(), page, running);
        }
        SettingsTab::Trails => draw_group(ui, &mut s.trails, &trails_group(), page, running),
        SettingsTab::Collisions => {
            draw_group(ui, &mut s.collision, &collision_group(), page, running);
            draw_group(ui, &mut s.solver, &solver_group(), page, running);
        }
        SettingsTab::Wormhole => draw_group(ui, &mut s.wormhole, &wormhole_group(), page, running),
        SettingsTab::Binary => draw_group(ui, &mut s.binary, &binary_group(), page, running),
        SettingsTab::HigherHole => {
            draw_group(ui, &mut s.higher_hole, &higher_hole_group(), page, running)
        }
        SettingsTab::Spacecraft => match s.mission.as_mut() {
            Some(mission) => spacecraft_tab(ui, mission),
            None => {
                ui.label("This app flies no spacecraft.");
                return false;
            }
        },
        SettingsTab::Stream => {
            for group in stream_groups() {
                draw_group(ui, &mut s.stream, &group, page, running);
            }
        }
        SettingsTab::Creek => {
            for group in creek_groups() {
                draw_group(ui, &mut s.creek, &group, page, running);
            }
        }
        SettingsTab::Gas => {
            for group in gas_groups() {
                draw_group(ui, &mut s.gas, &group, page, running);
            }
        }
        SettingsTab::Reactor => {
            for group in reactor_groups() {
                draw_group(ui, &mut s.reactor, &group, page, running);
            }
        }
    }
    true
}

/// Put `tab`'s settings back to the built-in defaults.
fn reset_tab(tab: SettingsTab, menu: &mut MenuState, s: &mut MenuSettings) {
    match tab {
        SettingsTab::Controls => {
            menu.cancel_rebinding();
            if *s.keymap != KeyMap::default() {
                s.keymap.reset();
            }
        }
        SettingsTab::Video => {
            if let Some(performance) = s.performance.as_mut() {
                // The benchmark is a run, not a setting, so a reset leaves it as it was.
                edit_copy(performance, |settings| {
                    *settings = PerformanceSettings {
                        bench: settings.bench,
                        ..PerformanceSettings::default()
                    };
                });
            }
        }
        SettingsTab::Camera => edit_copy(&mut s.camera, |c| *c = CameraSettings::default()),
        SettingsTab::Interface => {
            edit_copy(&mut s.crosshair, |c| *c = CrosshairConfig::default());
            edit_copy(&mut s.compass, |c| *c = CompassConfig::default());
            edit_copy(&mut s.arrival, |c| *c = ArrivalPopupConfig::default());
        }
        SettingsTab::Trails => edit_copy(&mut s.trails, |t| *t = TrailConfig::default()),
        SettingsTab::Collisions => {
            edit_copy(&mut s.collision, |c| *c = CollisionSettings::default());
            edit_copy(&mut s.solver, |solver| *solver = GpuSolver::DEFAULT);
        }
        SettingsTab::Wormhole => edit_copy(&mut s.wormhole, |w| *w = WormholeSettings::default()),
        SettingsTab::Binary => edit_copy(&mut s.binary, |b| *b = BinarySettings::default()),
        SettingsTab::HigherHole => {
            edit_copy(&mut s.higher_hole, |h| *h = HigherHoleSettings::default());
        }
        SettingsTab::Spacecraft => {
            if let Some(mission) = s.mission.as_mut() {
                if mission.fleet != Fleet::default() {
                    mission.fleet = Fleet::default();
                }
            }
        }
        SettingsTab::Stream => edit_copy(&mut s.stream, |c| *c = StreamSettings::default()),
        SettingsTab::Creek => edit_copy(&mut s.creek, |c| *c = CreekSettings::default()),
        SettingsTab::Gas => edit_copy(&mut s.gas, |c| *c = GasSettings::default()),
        SettingsTab::Reactor => edit_copy(&mut s.reactor, |c| *c = ReactorSettings::default()),
    }
}

/// A page's contents, in a scroll area so a long page fits a small window.
fn body<R>(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::ScrollArea::vertical()
        .max_height(MENU_SCROLL_HEIGHT_PX)
        .auto_shrink([false, true])
        .show(ui, contents)
        .inner
}

/// Reset and Save, for `tab`. Posts the save; returns whether Reset was clicked.
fn reset_and_save(ui: &mut egui::Ui, tab: SettingsTab, requests: &mut MenuRequests) -> bool {
    ui.add_space(MENU_SECTION_GAP_PX);
    ui.separator();
    ui.horizontal(|ui| {
        let reset = ui
            .button("Reset to defaults")
            .on_hover_text("Put this page back to the built-in values")
            .clicked();
        if ui
            .button("Save")
            .on_hover_text(format!(
                "Write this page to config/{}, so it survives a restart",
                tab_file(tab)
            ))
            .clicked()
        {
            requests.request_save(SaveTarget::of(tab));
        }
        reset
    })
    .inner
}

/// The outcome of the last save, under every page.
fn footer(ui: &mut egui::Ui, requests: &mut MenuRequests) {
    if let Some(status) = requests.status() {
        ui.label(egui::RichText::new(status).weak());
    }
}

/// One labelled number in a two-column grid.
fn number_row<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    speed: f64,
) {
    ui.label(label);
    ui.add(egui::DragValue::new(value).range(range).speed(speed));
    ui.end_row();
}

fn settings_grid(ui: &mut egui::Ui, id: &str, rows: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id)
        .num_columns(2)
        .min_col_width(MENU_KEY_COLUMN_PX)
        .show(ui, rows);
}

/// Settings > Controls: every binding, the rebindable ones as buttons.
fn controls_tab(ui: &mut egui::Ui, menu: &mut MenuState, keymap: &mut ResMut<KeyMap>) {
    ui.label(
        egui::RichText::new(
            "Click a key, then press the new one. Esc cancels. A key already in use swaps.",
        )
        .weak(),
    );
    let rows = binding_rows(keymap);
    for group in BindingGroup::ALL {
        ui.add_space(0.5 * MENU_SECTION_GAP_PX);
        ui.label(egui::RichText::new(group.title()).strong());
        egui::Grid::new(format!("menu_bindings_{}", group.title()))
            .num_columns(2)
            .min_col_width(MENU_KEY_COLUMN_PX)
            .show(ui, |ui| {
                for row in rows.iter().filter(|row| row.group == group) {
                    match row.rebind {
                        Some(action) => {
                            let waiting = menu.rebinding() == Some(action);
                            let text = if waiting {
                                "press a key...".to_string()
                            } else {
                                row.keys.clone()
                            };
                            let button = egui::Button::new(egui::RichText::new(text).monospace())
                                .selected(waiting);
                            if ui.add(button).clicked() {
                                if waiting {
                                    menu.cancel_rebinding();
                                } else {
                                    menu.start_rebinding(action);
                                }
                            }
                        }
                        None => {
                            ui.label(egui::RichText::new(&row.keys).monospace().weak());
                        }
                    }
                    ui.label(row.action);
                    ui.end_row();
                }
            });
    }
}

/// Settings > Spacecraft: `spacecraft.toml`.
fn spacecraft_tab(ui: &mut egui::Ui, mission: &mut ResMut<Mission>) {
    let g = STANDARD_GRAVITY_M_S2;
    let mut fleet = mission.fleet.clone();
    let selected = fleet.selected_index();
    let mut select = None;

    // What the next `R` launches: which craft, and what it does at the destination. Both used to
    // need a key (`G`) or did not exist; they are settings, so they live here.
    let mut trip = fleet.trip();
    settings_grid(ui, "menu_next_launch", |ui| {
        ui.label("Spacecraft");
        egui::ComboBox::from_id_source("menu_selected_craft")
            .selected_text(fleet.selected().name.clone())
            .show_ui(ui, |ui| {
                for (index, craft) in fleet.craft().iter().enumerate() {
                    if ui
                        .selectable_label(index == selected, &craft.name)
                        .clicked()
                    {
                        select = Some(index);
                    }
                }
            });
        ui.end_row();
        ui.label("Trip");
        egui::ComboBox::from_id_source("menu_trip")
            .selected_text(trip.label())
            .show_ui(ui, |ui| {
                for kind in Trip::ALL {
                    ui.selectable_value(&mut trip, kind, kind.label());
                }
            });
        ui.end_row();
    });
    fleet.set_trip(trip);
    ui.label(
        egui::RichText::new(
            "A trip that returns swings round the destination without landing and lands back \
             where it started. Only a craft that flies the least-energy transfer can. Applies to \
             the next spacecraft launched.",
        )
        .weak(),
    );
    ui.separator();
    for (index, craft) in fleet.craft_mut().iter_mut().enumerate() {
        egui::CollapsingHeader::new(&craft.name)
            .id_source(("menu_craft", index))
            .default_open(index == selected)
            .show(ui, |ui| {
                if ui
                    .radio(index == selected, "Selected for the next launch")
                    .clicked()
                {
                    select = Some(index);
                }
                settings_grid(ui, &format!("menu_craft_{index}"), |ui| {
                    ui.label("Name");
                    ui.text_edit_singleline(&mut craft.name);
                    ui.end_row();
                    number_row(ui, "Mass (kg)", &mut craft.mass_kg, 1.0..=1.0e9, 10.0);
                    number_row(ui, "Radius (m)", &mut craft.radius_m, 0.01..=1.0e4, 0.1);
                    number_row(
                        ui,
                        "Launch altitude (m)",
                        &mut craft.launch_altitude_m,
                        0.0..=1.0e9,
                        1_000.0,
                    );
                    ui.label("Colour");
                    let mut rgba = [craft.color.r, craft.color.g, craft.color.b, craft.color.a];
                    if ui.color_edit_button_rgba_unmultiplied(&mut rgba).changed() {
                        let [r, g, b, a] = rgba;
                        craft.color = crate::core::scene::Color { r, g, b, a };
                    }
                    ui.end_row();
                    match &mut craft.propulsion {
                        Propulsion::Coasting {
                            max_departure_speed_m_s,
                        } => {
                            ui.label("Flies");
                            ui.label("Coasting (no engine)");
                            ui.end_row();
                            number_row(
                                ui,
                                "Top launch speed (m/s)",
                                max_departure_speed_m_s,
                                1.0..=3.0e8,
                                10.0,
                            );
                        }
                        Propulsion::Direct {
                            engine,
                            max_acceleration_m_s2,
                        }
                        | Propulsion::Transfer {
                            engine,
                            max_acceleration_m_s2,
                        } => {
                            ui.label("Engine");
                            ui.text_edit_singleline(&mut engine.name);
                            ui.end_row();
                            number_row(ui, "Thrust (N)", &mut engine.thrust_n, 1.0..=1.0e12, 1.0e4);
                            let mut isp = engine.exhaust_speed_m_s / g;
                            number_row(ui, "Specific impulse (s)", &mut isp, 1.0..=1.0e7, 1.0);
                            engine.exhaust_speed_m_s = isp * g;
                            let mut limit_g = *max_acceleration_m_s2 / g;
                            number_row(
                                ui,
                                "Acceleration limit (g)",
                                &mut limit_g,
                                0.001..=1.0e6,
                                0.05,
                            );
                            *max_acceleration_m_s2 = limit_g * g;
                        }
                        Propulsion::Staged {
                            stages,
                            max_acceleration_m_s2,
                        } => {
                            ui.label("Flies");
                            ui.label("Staged rocket (mass above is the payload)");
                            ui.end_row();
                            let mut limit_g = *max_acceleration_m_s2 / g;
                            number_row(
                                ui,
                                "Acceleration limit (g)",
                                &mut limit_g,
                                0.001..=1.0e6,
                                0.05,
                            );
                            *max_acceleration_m_s2 = limit_g * g;
                            for (number, stage) in stages.iter_mut().enumerate() {
                                ui.label(format!("Stage {}", number + 1));
                                ui.text_edit_singleline(&mut stage.name);
                                ui.end_row();
                                number_row(
                                    ui,
                                    "  Dry mass (kg)",
                                    &mut stage.dry_mass_kg,
                                    1.0..=1.0e9,
                                    10.0,
                                );
                                number_row(
                                    ui,
                                    "  Propellant (kg)",
                                    &mut stage.propellant_kg,
                                    0.0..=1.0e10,
                                    100.0,
                                );
                                number_row(
                                    ui,
                                    "  Thrust (N)",
                                    &mut stage.engine.thrust_n,
                                    1.0..=1.0e12,
                                    1.0e4,
                                );
                                let mut isp = stage.engine.exhaust_speed_m_s / g;
                                number_row(
                                    ui,
                                    "  Specific impulse (s)",
                                    &mut isp,
                                    1.0..=1.0e7,
                                    1.0,
                                );
                                stage.engine.exhaust_speed_m_s = isp * g;
                            }
                        }
                    }
                    // What the rocket equation makes of the numbers above, updated as they change.
                    if let Some(rocket) = craft.rocket() {
                        ui.label("Launch mass");
                        ui.label(format!("{:.1} t", rocket.mass_kg() / 1_000.0));
                        ui.end_row();
                        ui.label("Total Δv");
                        ui.label(format!("{:.2} km/s", rocket.delta_v_left_m_s() / 1_000.0));
                        ui.end_row();
                    }
                });
            });
    }
    if let Some(index) = select {
        fleet.select(index);
    }
    // The ranges above keep every number valid; a name may be anything but empty.
    if fleet != mission.fleet
        && fleet
            .craft()
            .iter()
            .all(|craft| !craft.name.trim().is_empty())
    {
        mission.fleet = fleet;
    }
}

/// Draws the menu when `Esc` has opened it.
///
/// Inserts the settings it edits with their defaults when nothing has yet (`init_resource` keeps
/// a value already there, such as one loaded from `config/`), so it runs in any app. Adds
/// `EguiPlugin` if it is not already present.
///
/// # Examples
///
/// ```no_run
/// use bevy::prelude::*;
/// use physics_sandbox::{MenuInputPlugin, MenuPanelPlugin, ScenePlugin};
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .add_plugins(ScenePlugin::default())
///     .add_plugins(MenuInputPlugin)
///     .add_plugins(MenuPanelPlugin)
///     .run();
/// ```
pub struct MenuPanelPlugin;

impl Plugin for MenuPanelPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<EguiPlugin>() {
            app.add_plugins(EguiPlugin);
        }

        app.init_resource::<MenuState>()
            .init_resource::<MenuRequests>()
            .init_resource::<KeyMap>()
            .init_resource::<TrailConfig>()
            .init_resource::<CollisionSettings>()
            .init_resource::<WormholeSettings>()
            .init_resource::<BinarySettings>()
            .init_resource::<HigherHoleSettings>()
            .init_resource::<GpuSolver>()
            .init_resource::<CameraSettings>()
            .init_resource::<CrosshairConfig>()
            .init_resource::<CompassConfig>()
            .init_resource::<ArrivalPopupConfig>()
            .init_resource::<StreamSettings>()
            .init_resource::<CreekSettings>()
            .init_resource::<GasSettings>()
            .init_resource::<DebugPanel>()
            .add_event::<AppExit>()
            .add_systems(Update, menu_system);
    }
}

#[cfg(test)]
#[path = "../../tst/ui/menu_tests.rs"]
mod tests;
