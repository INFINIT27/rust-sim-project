//! Settings described as data, and the one renderer that draws a page of them.
//!
//! Every page of the menu's Settings is one file in `config/`, and every setting on it is a
//! [`Field`]: what it is called, what it does, the control that edits it (a number, a slider, a
//! toggle, a choice, a colour) with its range, when a change takes effect ([`Applies`]), and which
//! experiments use it ([`Uses`]). [`draw_group`] draws any [`Group`] of fields over its resource.
//! A new setting is a row in a table here, not new drawing code.
//!
//! # Every setting, always
//!
//! Every page and every setting is always shown and editable, whichever experiment runs. One the
//! running experiment does not use is drawn faint ([`MENU_UNUSED_OPACITY`]) in its usual place,
//! and its hover text says so. It still edits, saves and resets: it is kept for the experiments
//! that use it. A setting that does not apply *because of another setting* on the same page (the
//! Barnes–Hut opening angle under direct gravity) is disabled instead, as it always was.
//!
//! The two pages whose contents are lists rather than fixed fields, the key bindings and the
//! spacecraft fleet, are drawn by `ui::menu` itself, and marked the same way as a whole.
//!
//! # A change is checked before it applies
//!
//! A group may carry a [`Group::check`], the same check `config` reads its file through (the
//! stream's and the creek's cross-field rules: cells within the budget, the bends inside the
//! valley). An edit that fails it is not applied, and the reason is shown under the group.

use std::ops::RangeInclusive;

use bevy::ecs::system::{ResMut, Resource};
use bevy_egui::egui;

use crate::compute::constants::{MAX_GRAVITY_INTERVAL, MAX_OPENING_ANGLE, MIN_OPENING_ANGLE};
use crate::compute::particles::{GpuSolver, GravitySolver, NeighbourSearch};
use crate::core::constants::{
    MAX_DEBRIS_FRAGMENTS, MAX_PARTICLES_PER_BODY, MIN_PARTICLES_PER_BODY,
};
use crate::core::scene::{CollisionSettings, PlanetModel};
use crate::input::camera::CameraSettings;
use crate::input::menu::SettingsTab;
use crate::performance::{AntiAliasing, BlackHoleQuality, PerformanceSettings, SkyDetail, SkyMode};
use crate::projects::catalog::{CatalogEntry, Project};
use crate::projects::fluids::catalog::FluidExperimentId;
use crate::projects::fluids::creek::CreekSettings;
use crate::projects::fluids::gas::{GasSettings, GasShapeKind, SliceQuantity};
use crate::projects::fluids::reactor::{
    BurstChoice, CutPage, EdgeChoice, ReactorMachine, ReactorSettings, Scenario, SectionQuantity,
};
use crate::projects::fluids::stream::StreamSettings;
use crate::projects::interstellar::binary_black_hole::BinarySettings;
use crate::projects::interstellar::catalog::ExperimentId;
use crate::projects::interstellar::constants::BINARY_ECCENTRICITY_RANGE;
use crate::projects::interstellar::constants::{
    WORMHOLE_HALF_LENGTH_RANGE, WORMHOLE_LENSING_WIDTH_RANGE, WORMHOLE_THROAT_RANGE_UNITS,
};
use crate::projects::interstellar::wormhole::{WormholeForm, WormholeSettings};
use crate::render::trail::TrailConfig;
use crate::ui::arrival::ArrivalPopupConfig;
use crate::ui::compass::CompassConfig;
use crate::ui::constants::{MENU_KEY_COLUMN_PX, MENU_SECTION_GAP_PX, MENU_UNUSED_OPACITY};
use crate::ui::crosshair::CrosshairConfig;

// ---------------------------------------------------------------------------------------------
// Which experiments use a setting
// ---------------------------------------------------------------------------------------------

/// Which experiments use a setting or a page: `true` for those that do.
pub type Uses = fn(CatalogEntry) -> bool;

/// Every experiment.
pub fn everywhere(_: CatalogEntry) -> bool {
    true
}

/// The interstellar experiments.
pub fn interstellar(entry: CatalogEntry) -> bool {
    entry.project() == Project::Interstellar
}

/// The experiments whose planets are built from particles: the impacts.
pub fn particle_planets(entry: CatalogEntry) -> bool {
    entry.has_particle_planets()
}

/// The experiments that ray-march a black hole or a wormhole.
pub fn ray_marched(entry: CatalogEntry) -> bool {
    entry.has_ray_marched_view()
}

/// The experiments where `R` launches a spacecraft.
pub fn spacecraft(entry: CatalogEntry) -> bool {
    entry.flies_spacecraft()
}

/// The wormhole, `experiment_9`.
pub fn wormhole(entry: CatalogEntry) -> bool {
    entry == CatalogEntry::Interstellar(ExperimentId::Wormhole)
}

/// The two black holes, `experiment_10`.
pub fn binary(entry: CatalogEntry) -> bool {
    entry == CatalogEntry::Interstellar(ExperimentId::BinaryBlackHole)
}

/// The stream, `experiment_11`.
pub fn stream(entry: CatalogEntry) -> bool {
    entry == CatalogEntry::Fluids(FluidExperimentId::Stream)
}

/// The creek, `experiment_12`.
pub fn creek(entry: CatalogEntry) -> bool {
    entry == CatalogEntry::Fluids(FluidExperimentId::Creek)
}

/// The gas, `experiment_13`.
pub fn gas(entry: CatalogEntry) -> bool {
    entry == CatalogEntry::Fluids(FluidExperimentId::Gas)
}

/// The fusion reactor, `experiment_14`.
pub fn reactor(entry: CatalogEntry) -> bool {
    entry == CatalogEntry::Fluids(FluidExperimentId::Reactor)
}

/// Whether a setting that `uses` marks is in use while `running` runs. With nothing running (the
/// picker) every setting is drawn as in use: there is nothing to compare against.
pub fn in_use(uses: Uses, running: Option<CatalogEntry>) -> bool {
    running.is_none_or(uses)
}

/// What the hover text of a setting not in use says.
pub fn unused_note(running: Option<CatalogEntry>) -> String {
    match running {
        Some(entry) => format!(
            "Not used by {}: kept, and still editable, for the experiments that use it.",
            entry.name()
        ),
        None => String::new(),
    }
}

// ---------------------------------------------------------------------------------------------
// The pages
// ---------------------------------------------------------------------------------------------

/// The project a page belongs to, for the Settings page's rows of tabs; `None` for the pages
/// every project shares.
pub fn tab_project(tab: SettingsTab) -> Option<Project> {
    match tab {
        SettingsTab::Controls | SettingsTab::Video | SettingsTab::Camera => None,
        SettingsTab::Interface
        | SettingsTab::Trails
        | SettingsTab::Collisions
        | SettingsTab::Wormhole
        | SettingsTab::Binary
        | SettingsTab::Spacecraft => Some(Project::Interstellar),
        SettingsTab::Stream | SettingsTab::Creek | SettingsTab::Gas | SettingsTab::Reactor => {
            Some(Project::Fluids)
        }
    }
}

/// A page's tab label.
pub fn tab_title(tab: SettingsTab) -> &'static str {
    match tab {
        SettingsTab::Controls => "Controls",
        SettingsTab::Video => "Video",
        SettingsTab::Camera => "Camera",
        SettingsTab::Interface => "Interface",
        SettingsTab::Trails => "Trails",
        SettingsTab::Collisions => "Collisions",
        SettingsTab::Wormhole => "Wormhole",
        SettingsTab::Binary => "Two holes",
        SettingsTab::Spacecraft => "Spacecraft",
        SettingsTab::Stream => "Stream",
        SettingsTab::Creek => "Creek",
        SettingsTab::Gas => "Gas",
        SettingsTab::Reactor => "Reactor",
    }
}

/// The file in `config/` a page is saved to.
pub fn tab_file(tab: SettingsTab) -> &'static str {
    match tab {
        SettingsTab::Controls => "controls.toml",
        SettingsTab::Video => "performance.toml",
        SettingsTab::Camera => "camera.toml",
        SettingsTab::Interface => "ui.toml",
        SettingsTab::Trails => "trails.toml",
        SettingsTab::Collisions => "collision.toml",
        SettingsTab::Wormhole => "wormhole.toml",
        SettingsTab::Binary => "binary.toml",
        SettingsTab::Spacecraft => "spacecraft.toml",
        SettingsTab::Stream => "stream.toml",
        SettingsTab::Creek => "creek.toml",
        SettingsTab::Gas => "gas.toml",
        SettingsTab::Reactor => "reactor.toml",
    }
}

/// Which experiments use a page: those that use any setting on it.
pub fn tab_uses(tab: SettingsTab) -> Uses {
    match tab {
        SettingsTab::Controls | SettingsTab::Video | SettingsTab::Camera => everywhere,
        SettingsTab::Interface | SettingsTab::Trails | SettingsTab::Collisions => interstellar,
        SettingsTab::Wormhole => wormhole,
        SettingsTab::Binary => binary,
        SettingsTab::Spacecraft => spacecraft,
        SettingsTab::Stream => stream,
        SettingsTab::Creek => creek,
        SettingsTab::Gas => gas,
        SettingsTab::Reactor => reactor,
    }
}

// ---------------------------------------------------------------------------------------------
// Fields
// ---------------------------------------------------------------------------------------------

/// Reads the index of a choice's value.
pub type ChoiceGet<T> = Box<dyn Fn(&T) -> usize + Send + Sync>;

/// Writes the value at a choice's index.
pub type ChoiceSet<T> = Box<dyn Fn(&mut T, usize) + Send + Sync>;

/// The check an edit to a group must pass: `Err` names the setting at fault.
pub type Check<T> = fn(&T) -> Result<(), String>;

/// A caution about a group's settings that does not stop them applying: `Some` while it holds.
pub type Warning<T> = fn(&T) -> Option<String>;

/// When a change to a setting takes effect.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Applies {
    /// As it is made.
    Now,
    /// At the next impact.
    NextImpact,
    /// At the next spacecraft launched.
    NextLaunch,
    /// When the experiment next starts: Restart, or switching to it.
    OnRestart,
}

impl Applies {
    /// The sentence the hover text ends with.
    pub fn note(&self) -> &'static str {
        match self {
            Self::Now => "Applies at once.",
            Self::NextImpact => "Applies to the next impact.",
            Self::NextLaunch => "Applies to the next spacecraft launched.",
            Self::OnRestart => "Applies when the experiment next starts (Esc > Restart).",
        }
    }
}

/// The control that edits a setting, and how it reads and writes the setting's resource.
pub enum Kind<T> {
    /// A number dragged within `range`, by `speed` a pixel, shown to `decimals` places if set.
    Number {
        /// Reads the value.
        get: fn(&T) -> f64,
        /// Writes it.
        set: fn(&mut T, f64),
        /// Its bounds.
        range: RangeInclusive<f64>,
        /// How much a pixel of drag changes it.
        speed: f64,
        /// Decimal places shown; `Some(0)` for a count.
        decimals: Option<usize>,
    },
    /// A number on a slider over `range`, logarithmic if asked.
    Slider {
        /// Reads the value.
        get: fn(&T) -> f64,
        /// Writes it.
        set: fn(&mut T, f64),
        /// Its bounds.
        range: RangeInclusive<f64>,
        /// Whether the slider is logarithmic.
        logarithmic: bool,
    },
    /// A checkbox, with `text` beside it.
    Toggle {
        /// Reads the value.
        get: fn(&T) -> bool,
        /// Writes it.
        set: fn(&mut T, bool),
        /// What the box says.
        text: &'static str,
    },
    /// One of `options`, by index.
    Choice {
        /// Reads the index of the value.
        get: ChoiceGet<T>,
        /// Writes the value at an index.
        set: ChoiceSet<T>,
        /// Every option's label.
        options: Vec<String>,
    },
    /// An sRGB colour with alpha.
    Colour {
        /// Reads the value.
        get: fn(&T) -> [u8; 4],
        /// Writes it.
        set: fn(&mut T, [u8; 4]),
    },
}

/// One setting: see the module docs.
pub struct Field<T> {
    /// What it is called, with its unit.
    pub label: &'static str,
    /// What it does, for the hover text; may be empty.
    pub hint: &'static str,
    /// The control.
    pub kind: Kind<T>,
    /// When a change takes effect.
    pub applies: Applies,
    /// Which experiments use it; `None` for those that use its page.
    pub uses: Option<Uses>,
    /// A slider beside a [`Kind::Number`], over what is usual given the other settings. The number itself may
    /// be typed or dragged past the slider's ends, within its own range.
    pub slide: Option<fn(&T) -> RangeInclusive<f64>>,
    /// When it is enabled, given the other settings of its resource; `None` for always.
    pub enabled: Option<fn(&T) -> bool>,
}

impl<T: 'static> Field<T> {
    fn of(label: &'static str, kind: Kind<T>) -> Self {
        Self {
            label,
            hint: "",
            kind,
            applies: Applies::Now,
            uses: None,
            slide: None,
            enabled: None,
        }
    }

    /// A dragged number.
    pub fn number(
        label: &'static str,
        get: fn(&T) -> f64,
        set: fn(&mut T, f64),
        range: RangeInclusive<f64>,
        speed: f64,
    ) -> Self {
        Self::of(
            label,
            Kind::Number {
                get,
                set,
                range,
                speed,
                decimals: None,
            },
        )
    }

    /// A dragged whole number: a count.
    pub fn count(
        label: &'static str,
        get: fn(&T) -> f64,
        set: fn(&mut T, f64),
        range: RangeInclusive<f64>,
    ) -> Self {
        Self::of(
            label,
            Kind::Number {
                get,
                set,
                range,
                speed: 1.0,
                decimals: Some(0),
            },
        )
    }

    /// A slider.
    pub fn slider(
        label: &'static str,
        get: fn(&T) -> f64,
        set: fn(&mut T, f64),
        range: RangeInclusive<f64>,
        logarithmic: bool,
    ) -> Self {
        Self::of(
            label,
            Kind::Slider {
                get,
                set,
                range,
                logarithmic,
            },
        )
    }

    /// A checkbox.
    pub fn toggle(
        label: &'static str,
        text: &'static str,
        get: fn(&T) -> bool,
        set: fn(&mut T, bool),
    ) -> Self {
        Self::of(label, Kind::Toggle { get, set, text })
    }

    /// A colour.
    pub fn colour(label: &'static str, get: fn(&T) -> [u8; 4], set: fn(&mut T, [u8; 4])) -> Self {
        Self::of(label, Kind::Colour { get, set })
    }

    /// One of `all`, each named by `name`.
    pub fn choice<E>(
        label: &'static str,
        all: &'static [E],
        name: impl Fn(E) -> String,
        get: fn(&T) -> E,
        set: fn(&mut T, E),
    ) -> Self
    where
        E: Copy + PartialEq + Send + Sync + 'static,
    {
        Self::of(
            label,
            Kind::Choice {
                get: Box::new(move |value| all.iter().position(|e| *e == get(value)).unwrap_or(0)),
                set: Box::new(move |value, index| set(value, all[index])),
                options: all.iter().map(|e| name(*e)).collect(),
            },
        )
    }

    /// With this hover text.
    pub fn hint(mut self, hint: &'static str) -> Self {
        self.hint = hint;
        self
    }

    /// Taking effect then.
    pub fn applies(mut self, applies: Applies) -> Self {
        self.applies = applies;
        self
    }

    /// Used by these experiments, rather than all its page's.
    pub fn used_by(mut self, uses: Uses) -> Self {
        self.uses = Some(uses);
        self
    }

    /// With a slider over `usual` beside the number.
    pub fn slide(mut self, usual: fn(&T) -> RangeInclusive<f64>) -> Self {
        self.slide = Some(usual);
        self
    }

    /// Enabled only when `enabled` says so.
    pub fn enabled_when(mut self, enabled: fn(&T) -> bool) -> Self {
        self.enabled = Some(enabled);
        self
    }

    /// The hover text: the hint, when it applies, and whether it is in use.
    pub fn hover(&self, used: bool, running: Option<CatalogEntry>) -> String {
        let mut text = String::new();
        if !self.hint.is_empty() {
            text.push_str(self.hint);
            text.push(' ');
        }
        text.push_str(self.applies.note());
        if !used {
            text.push(' ');
            text.push_str(&unused_note(running));
        }
        text
    }
}

/// Some settings of one resource, drawn as one grid, under a title if it has one.
pub struct Group<T> {
    /// Its heading; empty for none.
    pub title: &'static str,
    /// Its settings, in order.
    pub fields: Vec<Field<T>>,
    /// Lines of explanation under it.
    pub notes: Vec<&'static str>,
    /// The check an edit must pass to apply; `None` when the fields' ranges are enough.
    pub check: Option<Check<T>>,
    /// A caution drawn under it while it holds; `None` for none.
    pub warning: Option<Warning<T>>,
}

impl<T> Group<T> {
    /// A group of `fields` under `title`.
    pub fn new(title: &'static str, fields: Vec<Field<T>>) -> Self {
        Self {
            title,
            fields,
            notes: Vec::new(),
            check: None,
            warning: None,
        }
    }

    /// With these notes under it.
    pub fn notes(mut self, notes: &[&'static str]) -> Self {
        self.notes = notes.to_vec();
        self
    }

    /// Checked by `check` before an edit applies.
    pub fn checked(mut self, check: Check<T>) -> Self {
        self.check = Some(check);
        self
    }

    /// Cautioned by `warning`, drawn under it while it holds.
    pub fn warned(mut self, warning: Warning<T>) -> Self {
        self.warning = Some(warning);
        self
    }
}

// ---------------------------------------------------------------------------------------------
// The renderer
// ---------------------------------------------------------------------------------------------

/// Draw `contents` faint if `used` is `false`.
pub fn marked(ui: &mut egui::Ui, used: bool, contents: impl FnOnce(&mut egui::Ui)) {
    ui.scope(|ui| {
        if !used {
            ui.multiply_opacity(MENU_UNUSED_OPACITY);
        }
        contents(ui);
    });
}

/// Draw one field's row: its label and its control, editing `value`.
fn draw_field<T: 'static>(
    ui: &mut egui::Ui,
    id: egui::Id,
    value: &mut T,
    field: &Field<T>,
    used: bool,
    running: Option<CatalogEntry>,
) {
    let hover = field.hover(used, running);
    let enabled = field.enabled.is_none_or(|enabled| enabled(value));
    marked(ui, used, |ui| {
        ui.label(field.label).on_hover_text(&hover);
    });
    marked(ui, used, |ui| {
        ui.add_enabled_ui(enabled, |ui| match &field.kind {
            Kind::Number {
                get,
                set,
                range,
                speed,
                decimals,
            } => {
                let mut number = get(value);
                let mut drag = egui::DragValue::new(&mut number)
                    .range(range.clone())
                    .speed(*speed);
                if let Some(places) = decimals {
                    drag = drag.fixed_decimals(*places);
                }
                let Some(usual) = field.slide else {
                    if ui.add(drag).on_hover_text(&hover).changed() {
                        set(value, number);
                    }
                    return;
                };
                // Past an end the slider stays at it, and leaves the number be until it is moved.
                let usual = usual(value);
                let mut place = get(value).clamp(*usual.start(), *usual.end());
                let row = ui.horizontal(|ui| {
                    let slider = egui::Slider::new(&mut place, usual).show_value(false);
                    let slid = ui.add(slider).on_hover_text(&hover).changed();
                    (slid, ui.add(drag).on_hover_text(&hover).changed())
                });
                match row.inner {
                    (true, _) => set(value, place),
                    (false, true) => set(value, number),
                    (false, false) => {}
                }
            }
            Kind::Slider {
                get,
                set,
                range,
                logarithmic,
            } => {
                let mut number = get(value);
                let slider =
                    egui::Slider::new(&mut number, range.clone()).logarithmic(*logarithmic);
                if ui.add(slider).on_hover_text(&hover).changed() {
                    set(value, number);
                }
            }
            Kind::Toggle { get, set, text } => {
                let mut on = get(value);
                if ui.checkbox(&mut on, *text).on_hover_text(&hover).changed() {
                    set(value, on);
                }
            }
            Kind::Choice { get, set, options } => {
                let current = get(value);
                let mut chosen = current;
                egui::ComboBox::from_id_source(id)
                    .selected_text(options.get(current).map_or("", String::as_str))
                    .show_ui(ui, |ui| {
                        for (index, option) in options.iter().enumerate() {
                            ui.selectable_value(&mut chosen, index, option);
                        }
                    })
                    .response
                    .on_hover_text(&hover);
                if chosen != current {
                    set(value, chosen);
                }
            }
            Kind::Colour { get, set } => {
                let mut colour = get(value);
                if ui
                    .color_edit_button_srgba_unmultiplied(&mut colour)
                    .on_hover_text(&hover)
                    .changed()
                {
                    set(value, colour);
                }
            }
        });
    });
    ui.end_row();
}

/// Draw `group` over `value`, marking each field the `running` experiment does not use (by the
/// field's own [`Uses`], or else `page`). Edits a copy and writes it back only if it changed and
/// passes the group's check, so a page that is merely open does not mark the resource changed.
pub fn draw_group<T: Resource + Clone + PartialEq>(
    ui: &mut egui::Ui,
    value: &mut ResMut<T>,
    group: &Group<T>,
    page: Uses,
    running: Option<CatalogEntry>,
) {
    if !group.title.is_empty() {
        ui.add_space(0.5 * MENU_SECTION_GAP_PX);
        ui.label(egui::RichText::new(group.title).strong());
    }
    let mut copy = (**value).clone();
    let grid = egui::Id::new(("settings_group", std::any::type_name::<T>(), group.title));
    egui::Grid::new(grid)
        .num_columns(2)
        .min_col_width(MENU_KEY_COLUMN_PX)
        .show(ui, |ui| {
            for (index, field) in group.fields.iter().enumerate() {
                let used = in_use(field.uses.unwrap_or(page), running);
                draw_field(ui, grid.with(index), &mut copy, field, used, running);
            }
        });
    if copy != **value {
        match group.check.map_or(Ok(()), |check| check(&copy)) {
            Ok(()) => **value = copy,
            Err(error) => {
                ui.colored_label(ui.visuals().warn_fg_color, format!("Not applied: {error}"));
            }
        }
    }
    if let Some(caution) = group.warning.and_then(|warning| warning(&**value)) {
        ui.colored_label(ui.visuals().warn_fg_color, caution);
    }
    for note in &group.notes {
        ui.label(egui::RichText::new(*note).weak());
    }
}

/// Draw `group` for an experiment's own panel, over `value`: numbers and choices a row each, checkboxes two a
/// row, and no title. An edit applies as [`draw_group`]'s does.
pub fn draw_controls<T: Resource + Clone + PartialEq>(
    ui: &mut egui::Ui,
    value: &mut ResMut<T>,
    group: &Group<T>,
) {
    let mut copy = (**value).clone();
    let id = egui::Id::new(("controls", std::any::type_name::<T>(), group.title));
    egui::Grid::new(id).num_columns(2).show(ui, |ui| {
        let mut toggles = 0;
        for (index, field) in group.fields.iter().enumerate() {
            if let Kind::Toggle { get, set, text } = &field.kind {
                let mut on = get(&copy);
                let enabled = field.enabled.is_none_or(|enabled| enabled(&copy));
                if ui
                    .add_enabled(enabled, egui::Checkbox::new(&mut on, field.label))
                    .on_hover_text(*text)
                    .changed()
                {
                    set(&mut copy, on);
                }
                toggles += 1;
                if toggles % 2 == 0 {
                    ui.end_row();
                }
            } else {
                if toggles % 2 == 1 {
                    ui.end_row();
                    toggles = 0;
                }
                draw_field(ui, id.with(index), &mut copy, field, true, None);
            }
        }
    });
    if copy != **value {
        match group.check.map_or(Ok(()), |check| check(&copy)) {
            Ok(()) => **value = copy,
            Err(error) => {
                ui.colored_label(ui.visuals().warn_fg_color, format!("Not applied: {error}"));
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The tables
// ---------------------------------------------------------------------------------------------

/// How an anti-aliasing mode is named on the video page.
pub fn anti_aliasing_label(mode: AntiAliasing) -> &'static str {
    match mode {
        AntiAliasing::Msaa4 => "MSAA 4x (sharpest, default)",
        AntiAliasing::Msaa2 => "MSAA 2x",
        AntiAliasing::Smaa => "SMAA (post-process)",
        AntiAliasing::Fxaa => "FXAA (fastest post-process)",
        AntiAliasing::Off => "Off",
    }
}

/// Every anti-aliasing mode, in the order the video page lists them.
pub const ANTI_ALIASING_MODES: [AntiAliasing; 5] = [
    AntiAliasing::Msaa4,
    AntiAliasing::Msaa2,
    AntiAliasing::Smaa,
    AntiAliasing::Fxaa,
    AntiAliasing::Off,
];

/// How a black hole quality is named in the menu.
pub fn black_hole_quality_label(quality: BlackHoleQuality) -> &'static str {
    match quality {
        BlackHoleQuality::Low => "Low (fastest)",
        BlackHoleQuality::Medium => "Medium",
        BlackHoleQuality::High => "High (screenshots)",
    }
}

/// How a gravity interval is named on the collisions page.
pub fn gravity_interval_label(ticks: u32) -> String {
    match ticks {
        1 => "tick (exact)".to_string(),
        8 => "8 ticks (big runs)".to_string(),
        n => format!("{n} ticks"),
    }
}

/// Every gravity interval the menu offers: the powers of two up to [`MAX_GRAVITY_INTERVAL`].
pub fn gravity_intervals() -> &'static [u32] {
    const ALL: [u32; 5] = [1, 2, 4, 8, 16]; // ALGORITHM CONSTANT: what a sampler can do
    let count = ALL
        .iter()
        .take_while(|&&ticks| ticks <= MAX_GRAVITY_INTERVAL)
        .count();
    &ALL[..count]
}

/// Settings > Video: `performance.toml`.
pub fn video_group() -> Group<PerformanceSettings> {
    Group::<PerformanceSettings>::new(
        "",
        vec![
            Field::<PerformanceSettings>::choice(
                "Anti-aliasing",
                &ANTI_ALIASING_MODES,
                |mode| anti_aliasing_label(mode).to_string(),
                |s: &PerformanceSettings| s.anti_aliasing,
                |s, mode| s.anti_aliasing = mode,
            ),
            Field::<PerformanceSettings>::toggle(
                "Vsync",
                "Wait for the display's refresh",
                |s| s.vsync,
                |s, on| s.vsync = on,
            ),
            Field::<PerformanceSettings>::toggle(
                "Floor shadows",
                "Eclipse shadows on the floor",
                |s| s.floor_eclipse,
                |s, on| s.floor_eclipse = on,
            )
            .used_by(interstellar),
            Field::<PerformanceSettings>::toggle(
                "Black hole, wormhole",
                "Ray-marched on the GPU (off: a plain ball)",
                |s| s.black_hole,
                |s, on| s.black_hole = on,
            )
            .used_by(ray_marched),
            Field::<PerformanceSettings>::choice(
                "Their quality",
                &BlackHoleQuality::ALL,
                |quality| black_hole_quality_label(quality).to_string(),
                |s: &PerformanceSettings| s.black_hole_quality,
                |s, quality| s.black_hole_quality = quality,
            )
            .used_by(ray_marched),
            Field::<PerformanceSettings>::choice(
                "Sky",
                &SkyMode::ALL,
                |mode| mode.label().to_string(),
                |s: &PerformanceSettings| s.sky,
                |s, mode| s.sky = mode,
            )
            .used_by(ray_marched),
            Field::<PerformanceSettings>::choice(
                "Milky Way detail",
                &SkyDetail::ALL,
                |detail| detail.name().to_string(),
                |s: &PerformanceSettings| s.sky_detail,
                |s, detail| s.sky_detail = detail,
            )
            .used_by(ray_marched),
        ],
    )
}

/// Settings > Camera: `camera.toml`.
pub fn camera_group() -> Group<CameraSettings> {
    Group::<CameraSettings>::new(
        "",
        vec![
            Field::<CameraSettings>::number(
                "Speed (units/s)",
                |c: &CameraSettings| f64::from(c.move_speed),
                |c, v| c.move_speed = v as f32,
                0.001..=1.0e6,
                0.5,
            )
            .hint(
                "The space experiments' camera speed. A fluid experiment flies at its own, set on \
                 its page.",
            )
            .used_by(interstellar),
            Field::<CameraSettings>::number(
                "Fast multiplier",
                |c| f64::from(c.boost_mult),
                |c, v| c.boost_mult = v as f32,
                0.001..=1.0e4,
                0.1,
            ),
            Field::<CameraSettings>::number(
                "Slow multiplier",
                |c| f64::from(c.precision_mult),
                |c, v| c.precision_mult = v as f32,
                0.0001..=1.0,
                0.001,
            ),
            Field::<CameraSettings>::number(
                "Look (rad / px)",
                |c| f64::from(c.look_sensitivity),
                |c, v| c.look_sensitivity = v as f32,
                0.00001..=0.1,
                0.0001,
            ),
        ],
    )
}

/// Settings > Interface, the crosshair: `ui.toml`.
pub fn crosshair_group() -> Group<CrosshairConfig> {
    Group::<CrosshairConfig>::new(
        "Crosshair",
        vec![
            Field::<CrosshairConfig>::number(
                "Arm length (px)",
                |c: &CrosshairConfig| f64::from(c.arm_length_px),
                |c, v| c.arm_length_px = v as f32,
                0.0..=200.0,
                0.2,
            ),
            Field::<CrosshairConfig>::number(
                "Centre gap (px)",
                |c| f64::from(c.gap_px),
                |c, v| c.gap_px = v as f32,
                0.0..=200.0,
                0.2,
            ),
            Field::<CrosshairConfig>::number(
                "Thickness (px)",
                |c| f64::from(c.thickness_px),
                |c, v| c.thickness_px = v as f32,
                0.1..=20.0,
                0.1,
            ),
            Field::<CrosshairConfig>::colour("Colour", |c| c.color, |c, colour| c.color = colour),
        ],
    )
}

/// Settings > Interface, the compass: `ui.toml`.
pub fn compass_group() -> Group<CompassConfig> {
    Group::<CompassConfig>::new(
        "Compass",
        vec![
            Field::<CompassConfig>::number(
                "Axis length (px)",
                |c: &CompassConfig| f64::from(c.radius_px),
                |c, v| c.radius_px = v as f32,
                1.0..=400.0,
                0.5,
            ),
            Field::<CompassConfig>::number(
                "Corner margin (px)",
                |c| f64::from(c.margin_px),
                |c, v| c.margin_px = v as f32,
                0.0..=400.0,
                0.5,
            ),
            Field::<CompassConfig>::number(
                "Thickness (px)",
                |c| f64::from(c.thickness_px),
                |c, v| c.thickness_px = v as f32,
                0.1..=20.0,
                0.1,
            ),
            Field::<CompassConfig>::number(
                "Label size (px)",
                |c| f64::from(c.label_size_px),
                |c, v| c.label_size_px = v as f32,
                1.0..=72.0,
                0.2,
            ),
        ],
    )
}

/// Settings > Interface, the pop-up a landing spacecraft shows: `ui.toml`.
pub fn arrival_group() -> Group<ArrivalPopupConfig> {
    Group::<ArrivalPopupConfig>::new(
        "Arrival pop-up",
        vec![
            Field::<ArrivalPopupConfig>::number(
                "Width (px)",
                |c: &ArrivalPopupConfig| f64::from(c.width_px),
                |c, v| c.width_px = v as f32,
                100.0..=2000.0,
                1.0,
            )
            .used_by(spacecraft),
            Field::<ArrivalPopupConfig>::number(
                "Label column (px)",
                |c| f64::from(c.label_column_px),
                |c, v| c.label_column_px = v as f32,
                20.0..=1000.0,
                1.0,
            )
            .used_by(spacecraft),
        ],
    )
}

/// Settings > Trails: `trails.toml`.
pub fn trails_group() -> Group<TrailConfig> {
    Group::<TrailConfig>::new(
        "",
        vec![
            Field::<TrailConfig>::toggle(
                "Shown",
                "Draw motion trails",
                |t: &TrailConfig| t.visible,
                |t, on| t.visible = on,
            ),
            Field::<TrailConfig>::number(
                "Length (units)",
                |t| f64::from(t.length_units),
                |t, v| t.length_units = v as f32,
                0.001..=1.0e5,
                0.1,
            ),
            Field::<TrailConfig>::number(
                "Point spacing (units)",
                |t| f64::from(t.min_spacing_units),
                |t, v| t.min_spacing_units = v as f32,
                0.0001..=1.0e3,
                0.001,
            ),
            Field::<TrailConfig>::count(
                "Most points",
                |t| t.max_samples as f64,
                |t, v| t.max_samples = v as usize,
                2.0..=100_000.0,
            ),
            Field::<TrailConfig>::slider(
                "Opacity at the body",
                |t| f64::from(t.head_alpha),
                |t, v| t.head_alpha = v as f32,
                0.0..=1.0,
                false,
            ),
            Field::<TrailConfig>::slider(
                "Opacity at the end",
                |t| f64::from(t.tail_alpha),
                |t, v| t.tail_alpha = v as f32,
                0.0..=1.0,
                false,
            ),
        ],
    )
    .notes(&["An experiment that sets its own trail length overrides it at launch."])
}

/// Settings > Collisions, the planets: `collision.toml`.
pub fn collision_group() -> Group<CollisionSettings> {
    Group::<CollisionSettings>::new(
        "",
        vec![
            Field::<CollisionSettings>::count(
                "Particles per planet",
                |c: &CollisionSettings| f64::from(c.particles_per_body),
                |c, v| c.particles_per_body = v as u32,
                f64::from(MIN_PARTICLES_PER_BODY)..=f64::from(MAX_PARTICLES_PER_BODY),
            )
            .hint(
                "How many particles the larger planet of an impact is made of: how finely the \
                 deformation, the merge and the debris are followed. It costs as the square of \
                 the count on the CPU, which manages about 200; with a GPU (see Physics on the \
                 first page) the algorithms below set the cost.",
            )
            .applies(Applies::OnRestart)
            .used_by(particle_planets),
            Field::<CollisionSettings>::count(
                "Debris fragments per instant merge",
                |c| f64::from(c.debris_fragments),
                |c, v| c.debris_fragments = v as u32,
                0.0..=f64::from(MAX_DEBRIS_FRAGMENTS),
            )
            .hint(
                "For planets that are single spheres, which merge in one instant: how many bodies \
                 the debris the scaling law gives is split into. 0 merges with no debris.",
            )
            .applies(Applies::NextImpact),
            Field::<CollisionSettings>::choice(
                "Planet material",
                &PlanetModel::ALL,
                |model| model.label().to_string(),
                |c: &CollisionSettings| c.planet_model,
                |c, model| c.planet_model = model,
            )
            .hint(
                "Fluid planets have an iron core under a basalt mantle and flow as a planet does, \
                 by smoothed-particle hydrodynamics: they resist compression with their pressure \
                 but not a change of shape, so a tide stretches them. Rubble planets are uniform \
                 piles of basalt held by springs and friction, stiff against tides, kept to \
                 compare against.",
            )
            .applies(Applies::OnRestart)
            .used_by(particle_planets),
        ],
    )
}

/// Settings > Collisions, the GPU's algorithms: `collision.toml`.
pub fn solver_group() -> Group<GpuSolver> {
    let barnes_hut = |s: &GpuSolver| s.gravity == GravitySolver::BarnesHut;
    Group::<GpuSolver>::new(
        "GPU algorithms",
        vec![
            Field::<GpuSolver>::choice(
                "Gravity",
                &GravitySolver::ALL,
                |solver| solver.label().to_string(),
                |s: &GpuSolver| s.gravity,
                |s, solver| s.gravity = solver,
            )
            .used_by(particle_planets),
            Field::<GpuSolver>::choice(
                "Neighbours",
                &NeighbourSearch::ALL,
                |search| search.label().to_string(),
                |s: &GpuSolver| s.neighbours,
                |s, search| s.neighbours = search,
            )
            .used_by(particle_planets),
            Field::<GpuSolver>::slider(
                "Opening angle θ",
                |s| f64::from(s.opening_angle),
                |s, v| s.opening_angle = v as f32,
                f64::from(MIN_OPENING_ANGLE)..=f64::from(MAX_OPENING_ANGLE),
                false,
            )
            .hint("With Barnes–Hut: smaller is more exact and slower.")
            .used_by(particle_planets)
            .enabled_when(barnes_hut),
            Field::<GpuSolver>::choice(
                "Gravity every",
                gravity_intervals(),
                gravity_interval_label,
                |s: &GpuSolver| s.gravity_interval,
                |s, ticks| s.gravity_interval = ticks,
            )
            .hint(
                "With Barnes–Hut: how often gravity is evaluated. Between evaluations each \
                 particle's gravity is predicted from how it was changing. 8 ticks makes a big run \
                 about 1.7 times faster with no measurable loss of energy or angular momentum.",
            )
            .used_by(particle_planets)
            .enabled_when(barnes_hut),
        ],
    )
    .notes(&[
        "For large runs: Barnes–Hut at θ 0.9, gravity every 8 ticks, and the Tree neighbours. The \
         cell list slows about sevenfold once the planets collide, because the debris sets its \
         cells' size, and at 200,000 particles a planet it has lost the GPU.",
        "Direct and All pairs are exact and fastest up to tens of thousands of particles; the \
         trees cost N log N rather than N² and win beyond (measured on an RTX 4070 SUPER: 4x \
         faster at 114,000). The CPU sums gravity over every pair.",
    ])
}

/// Settings > Wormhole: `wormhole.toml`.
pub fn wormhole_group() -> Group<WormholeSettings> {
    // The two lengths are the Dneg shape's; the Ellis shape has the throat alone.
    let dneg = |w: &WormholeSettings| w.form == WormholeForm::Dneg;
    let range = |(low, high): (f32, f32)| f64::from(low)..=f64::from(high);
    Group::<WormholeSettings>::new(
        "",
        vec![
            Field::<WormholeSettings>::choice(
                "Shape",
                &WormholeForm::ALL,
                |form| form.label().to_string(),
                |w: &WormholeSettings| w.form,
                |w, form| w.form = form,
            ),
            Field::<WormholeSettings>::slider(
                "Throat radius (units)",
                |w| f64::from(w.throat_units),
                |w, v| w.throat_units = v as f32,
                range(WORMHOLE_THROAT_RANGE_UNITS),
                true,
            ),
            Field::<WormholeSettings>::slider(
                "Half length (throat radii)",
                |w| f64::from(w.half_length),
                |w, v| w.half_length = v as f32,
                range(WORMHOLE_HALF_LENGTH_RANGE),
                true,
            )
            .enabled_when(dneg),
            Field::<WormholeSettings>::slider(
                "Lensing width (throat radii)",
                |w| f64::from(w.lensing_width),
                |w, v| w.lensing_width = v as f32,
                range(WORMHOLE_LENSING_WIDTH_RANGE),
                true,
            )
            .enabled_when(dneg),
        ],
    )
    .notes(&[
        "The wormhole of experiment 9. The length is the tunnel between the mouths; the lensing \
         width is how gradually each mouth flares, and so how much of the sky round it is bent. \
         The Ellis shape has no tunnel, and its mouths flare over a throat radius.",
    ])
}

/// Settings > Two holes: `binary.toml`.
pub fn binary_group() -> Group<BinarySettings> {
    let (low, high) = BINARY_ECCENTRICITY_RANGE;
    Group::<BinarySettings>::new(
        "",
        vec![Field::<BinarySettings>::slider(
            "Eccentricity of their orbit",
            |b: &BinarySettings| b.eccentricity,
            |b, v| b.eccentricity = v,
            low..=high,
            false,
        )],
    )
    .notes(&[
        "The two black holes of experiment 10. At 0 they circle each other; the higher it is, the nearer they pass and the farther \
         they swing out, and the sooner they merge. Changing it starts them again; once they have merged, it waits for the \
         experiment's next start.",
    ])
}

/// Settings > Stream: `stream.toml`, the stream of `experiment_11`, in groups. Its boulders are
/// edited in the file.
pub fn stream_groups() -> Vec<Group<StreamSettings>> {
    let restart = Applies::OnRestart;
    vec![
        Group::<StreamSettings>::new(
            "Channel",
            vec![
                Field::<StreamSettings>::number(
                    "Length (m)",
                    |s: &StreamSettings| s.length_m,
                    |s, v| s.length_m = v,
                    3.0..=2000.0,
                    0.5,
                )
                .applies(restart),
                Field::<StreamSettings>::number(
                    "Width (m)",
                    |s| s.width_m,
                    |s, v| s.width_m = v,
                    0.5..=500.0,
                    0.1,
                )
                .applies(restart),
                Field::<StreamSettings>::number(
                    "Cell (m)",
                    |s| s.cell_m,
                    |s, v| s.cell_m = v,
                    0.01..=5.0,
                    0.005,
                )
                .hint("A grid cell's side: finer is more detailed and slower.")
                .applies(restart),
                Field::<StreamSettings>::number(
                    "Slope (m/m)",
                    |s| s.slope,
                    |s, v| s.slope = v,
                    0.0001..=0.1,
                    0.0005,
                )
                .hint("The bed's drop per metre along the channel.")
                .applies(restart),
                Field::<StreamSettings>::number(
                    "Manning n (s/m^⅓)",
                    |s| s.manning,
                    |s, v| s.manning = v,
                    0.0..=0.2,
                    0.001,
                )
                .hint("The bed's roughness: 0.03 is a clean natural channel.")
                .applies(restart),
            ],
        )
        .checked(StreamSettings::check),
        Group::<StreamSettings>::new(
            "Flow and sill",
            vec![
                Field::<StreamSettings>::number(
                    "Discharge (m³/s)",
                    |s: &StreamSettings| s.discharge_m3_s,
                    |s, v| s.discharge_m3_s = v,
                    0.01..=200.0,
                    0.05,
                )
                .hint("The water poured in at the inlet.")
                .applies(restart),
                Field::<StreamSettings>::number(
                    "Sill at (m)",
                    |s| s.sill_x_m,
                    |s, v| s.sill_x_m = v,
                    0.0..=2000.0,
                    0.5,
                )
                .hint("Where the sill's crest stands, from the inlet.")
                .applies(restart),
                Field::<StreamSettings>::number(
                    "Sill height (m)",
                    |s| s.sill_height_m,
                    |s, v| s.sill_height_m = v,
                    0.0..=10.0,
                    0.01,
                )
                .hint("0 for none.")
                .applies(restart),
                Field::<StreamSettings>::number(
                    "Sill length (m)",
                    |s| s.sill_length_m,
                    |s, v| s.sill_length_m = v,
                    0.01..=100.0,
                    0.05,
                )
                .applies(restart),
            ],
        )
        .checked(StreamSettings::check),
        Group::<StreamSettings>::new(
            "Run",
            vec![
                Field::<StreamSettings>::number(
                    "Time scale",
                    |s: &StreamSettings| s.time_scale,
                    |s, v| s.time_scale = v,
                    0.01..=16.0,
                    0.01,
                )
                .hint("Simulated seconds per real second.")
                .applies(restart),
                Field::<StreamSettings>::count(
                    "Tracers",
                    |s| s.tracers as f64,
                    |s, v| s.tracers = v as usize,
                    0.0..=10_000.0,
                )
                .hint("How many floats ride the water.")
                .applies(restart),
                Field::<StreamSettings>::number(
                    "Camera speed (m/s)",
                    |s| f64::from(s.camera_speed_m_s),
                    |s, v| s.camera_speed_m_s = v as f32,
                    0.1..=500.0,
                    0.1,
                )
                .applies(restart),
            ],
        )
        .checked(StreamSettings::check)
        .notes(&["The boulders are listed in stream.toml, as [[rocks]]."]),
    ]
}

/// Settings > Creek: `creek.toml`, the creek of `experiment_12`, in groups. Its steps are edited
/// in the file.
pub fn creek_groups() -> Vec<Group<CreekSettings>> {
    let restart = Applies::OnRestart;
    vec![
        Group::<CreekSettings>::new(
            "Valley and channel",
            vec![
                Field::<CreekSettings>::number(
                    "Length (m)",
                    |c: &CreekSettings| c.length_m,
                    |c, v| c.length_m = v,
                    5.0..=2000.0,
                    0.5,
                )
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Valley width (m)",
                    |c| c.width_m,
                    |c, v| c.width_m = v,
                    1.0..=500.0,
                    0.1,
                )
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Cell (m)",
                    |c| c.cell_m,
                    |c, v| c.cell_m = v,
                    0.01..=5.0,
                    0.005,
                )
                .hint("A grid cell's side: finer is more detailed and slower.")
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Slope (m/m)",
                    |c| c.slope,
                    |c, v| c.slope = v,
                    0.0001..=0.1,
                    0.0005,
                )
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Manning n (s/m^⅓)",
                    |c| c.manning,
                    |c, v| c.manning = v,
                    0.001..=0.2,
                    0.001,
                )
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Channel width (m)",
                    |c| c.channel_width_m,
                    |c, v| c.channel_width_m = v,
                    0.1..=200.0,
                    0.05,
                )
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Bank height (m)",
                    |c| c.bank_height_m,
                    |c, v| c.bank_height_m = v,
                    0.01..=10.0,
                    0.01,
                )
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Meander amplitude (m)",
                    |c| c.meander_amplitude_m,
                    |c, v| c.meander_amplitude_m = v,
                    0.0..=250.0,
                    0.1,
                )
                .hint("How far the bends swing either way of the valley's middle.")
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Meander wavelength (m)",
                    |c| c.meander_wavelength_m,
                    |c, v| c.meander_wavelength_m = v,
                    0.5..=4000.0,
                    0.5,
                )
                .applies(restart),
            ],
        )
        .checked(CreekSettings::check),
        Group::<CreekSettings>::new(
            "Bed",
            vec![
                Field::<CreekSettings>::number(
                    "Riffle height (m)",
                    |c: &CreekSettings| c.riffle_height_m,
                    |c, v| c.riffle_height_m = v,
                    0.0..=10.0,
                    0.005,
                )
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Bar height (m)",
                    |c| c.bar_height_m,
                    |c, v| c.bar_height_m = v,
                    0.0..=10.0,
                    0.005,
                )
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Pebble relief (m)",
                    |c| c.pebble_relief_m,
                    |c, v| c.pebble_relief_m = v,
                    0.0..=10.0,
                    0.002,
                )
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Pebble size (m)",
                    |c| c.pebble_size_m,
                    |c, v| c.pebble_size_m = v,
                    0.01..=20.0,
                    0.01,
                )
                .applies(restart),
                Field::<CreekSettings>::count(
                    "Boulders",
                    |c| c.boulders as f64,
                    |c, v| c.boulders = v as usize,
                    0.0..=1000.0,
                )
                .applies(restart),
                Field::<CreekSettings>::count(
                    "Boulder seed",
                    |c| c.boulder_seed as f64,
                    |c, v| c.boulder_seed = v as u64,
                    0.0..=1.0e9,
                )
                .hint("The seed that places the boulders and the pebbles.")
                .applies(restart),
            ],
        )
        .checked(CreekSettings::check),
        Group::<CreekSettings>::new(
            "Narrows and waterfall",
            vec![
                Field::<CreekSettings>::number(
                    "Narrows from (m)",
                    |c: &CreekSettings| c.narrows_from_m,
                    |c, v| c.narrows_from_m = v,
                    0.0..=2000.0,
                    0.5,
                )
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Narrows to (m)",
                    |c| c.narrows_to_m,
                    |c, v| c.narrows_to_m = v,
                    0.0..=2000.0,
                    0.5,
                )
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Narrows width (m)",
                    |c| c.narrows_width_m,
                    |c, v| c.narrows_width_m = v,
                    0.1..=200.0,
                    0.05,
                )
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Narrows wall height (m)",
                    |c| c.narrows_bank_height_m,
                    |c, v| c.narrows_bank_height_m = v,
                    0.01..=20.0,
                    0.01,
                )
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Waterfall at (m)",
                    |c| c.waterfall_x_m,
                    |c, v| c.waterfall_x_m = v,
                    0.0..=2000.0,
                    0.5,
                )
                .hint("Where the waterfall's brink stands, down the valley.")
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Waterfall drop (m)",
                    |c| c.waterfall_drop_m,
                    |c, v| c.waterfall_drop_m = v,
                    0.0..=10.0,
                    0.05,
                )
                .hint("0 for none.")
                .applies(restart),
            ],
        )
        .checked(CreekSettings::check),
        Group::<CreekSettings>::new(
            "Run",
            vec![
                Field::<CreekSettings>::number(
                    "Discharge (m³/s)",
                    |c: &CreekSettings| c.discharge_m3_s,
                    |c, v| c.discharge_m3_s = v,
                    0.01..=200.0,
                    0.05,
                )
                .hint("The water poured in at the top.")
                .applies(restart),
                Field::<CreekSettings>::toggle(
                    "Start dry",
                    "Open on an empty channel and the creek's first flood",
                    |c| c.start_dry,
                    |c, on| c.start_dry = on,
                )
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Time scale",
                    |c| c.time_scale,
                    |c, v| c.time_scale = v,
                    0.01..=16.0,
                    0.01,
                )
                .hint("Simulated seconds per real second.")
                .applies(restart),
                Field::<CreekSettings>::count(
                    "Tracers",
                    |c| c.tracers as f64,
                    |c, v| c.tracers = v as usize,
                    0.0..=10_000.0,
                )
                .applies(restart),
                Field::<CreekSettings>::number(
                    "Camera speed (m/s)",
                    |c| f64::from(c.camera_speed_m_s),
                    |c, v| c.camera_speed_m_s = v as f32,
                    0.1..=500.0,
                    0.1,
                )
                .applies(restart),
            ],
        )
        .checked(CreekSettings::check)
        .notes(&["The steps in the bed are listed in creek.toml, as [[steps]]."]),
    ]
}

/// The NACA sections the menu offers; `gas.toml` takes any four digits.
pub const NACA_CHOICES: [&str; 10] = [
    "0006", "0009", "0012", "0015", "0018", "2412", "2415", "4412", "4415", "6412",
];

/// Settings > Gas: `gas.toml`, the wind past a shape of `experiment_13`, in groups. The views
/// apply at once; the rest when the experiment next starts.
pub fn gas_groups() -> Vec<Group<GasSettings>> {
    let restart = Applies::OnRestart;
    let check: Check<GasSettings> = GasSettings::check;
    vec![
        Group::<GasSettings>::new(
            "Air and wind",
            vec![
                Field::<GasSettings>::number(
                    "Temperature (°C)",
                    |g: &GasSettings| g.temperature_c,
                    |g, v| g.temperature_c = v,
                    -100.0..=300.0,
                    0.5,
                )
                .applies(restart),
                Field::<GasSettings>::number(
                    "Pressure (Pa)",
                    |g| g.pressure_pa,
                    |g, v| g.pressure_pa = v,
                    1e3..=1e7,
                    100.0,
                )
                .hint("101 325 Pa is sea level.")
                .applies(restart),
                Field::<GasSettings>::number(
                    "Wind (m/s)",
                    |g| g.wind_m_s,
                    |g, v| g.wind_m_s = v,
                    1e-4..=300.0,
                    0.01,
                )
                .hint("With the shape's size and the air's viscosity, the Reynolds number.")
                .applies(restart),
            ],
        )
        .checked(check)
        .warned(GasSettings::mach_warning),
        Group::<GasSettings>::new(
            "Shape",
            vec![
                Field::<GasSettings>::choice(
                    "Shape",
                    &GasShapeKind::ALL,
                    |kind| kind.label().to_string(),
                    |g| g.shape,
                    |g, kind| {
                        g.shape = kind;
                        let fit = kind.fit();
                        g.box_sizes = fit.box_sizes;
                        g.upstream_sizes = fit.upstream_sizes;
                        g.cells_across = fit.cells_across;
                    },
                )
                .hint("Choosing one sets a box, a distance from the inlet and nodes across that fit it.")
                .applies(restart),
                Field::<GasSettings>::number(
                    "Size (m)",
                    |g| g.size_m,
                    |g, v| g.size_m = v,
                    1e-4..=100.0,
                    0.001,
                )
                .hint(
                    "A diameter, a side, a chord, a length, the airliner's span, the building's height, \
                     the turbine's rotor or the deck's depth.",
                )
                .applies(restart),
                Field::<GasSettings>::choice(
                    "Wing section (NACA)",
                    &NACA_CHOICES,
                    |code| code.to_string(),
                    |g| {
                        NACA_CHOICES
                            .iter()
                            .copied()
                            .find(|code| *code == g.wing_naca)
                            .unwrap_or(NACA_CHOICES[2])
                    },
                    |g, code| g.wing_naca = code.to_string(),
                )
                .hint("gas.toml takes any four digits.")
                .enabled_when(|g| g.shape == GasShapeKind::Wing)
                .applies(restart),
                Field::<GasSettings>::number(
                    "Wing angle (°)",
                    |g| g.wing_angle_deg,
                    |g, v| g.wing_angle_deg = v,
                    -30.0..=30.0,
                    0.5,
                )
                .enabled_when(|g| g.shape == GasShapeKind::Wing)
                .applies(restart),
                Field::<GasSettings>::number(
                    "Wing span (chords)",
                    |g| g.wing_span_sizes,
                    |g, v| g.wing_span_sizes = v,
                    0.1..=1000.0,
                    0.1,
                )
                .hint("As wide as the box, with open sides, it is endless.")
                .enabled_when(|g| g.shape == GasShapeKind::Wing)
                .applies(restart),
                Field::<GasSettings>::number(
                    "Car slant (°)",
                    |g| g.car_slant_deg,
                    |g, v| g.car_slant_deg = v,
                    0.0..=40.0,
                    0.5,
                )
                .enabled_when(|g| g.shape == GasShapeKind::Car)
                .applies(restart),
                Field::<GasSettings>::number(
                    "Pitch (°)",
                    |g| g.pitch_deg,
                    |g, v| g.pitch_deg = v,
                    -30.0..=30.0,
                    0.5,
                )
                .hint("The rocket's or the airliner's angle of attack, nose up.")
                .enabled_when(|g| g.shape.pitches())
                .applies(restart),
                Field::<GasSettings>::number(
                    "Exhaust (winds)",
                    |g| g.exhaust_winds,
                    |g, v| g.exhaust_winds = v,
                    0.0..=30.0,
                    0.5,
                )
                .hint(
                    "How fast the rocket's engines blow; 0 for off. Past 0.15 over the lattice speed \
                     the solver cannot follow.",
                )
                .enabled_when(|g| g.shape == GasShapeKind::Rocket)
                .applies(restart),
                Field::<GasSettings>::toggle(
                    "Model on the floor",
                    "Stands on the floor",
                    |g| g.model_on_ground,
                    |g, v| g.model_on_ground = v,
                )
                .hint("gas.toml names the file (model_file) and its axes (model_nose, model_up).")
                .enabled_when(|g| g.shape == GasShapeKind::Model)
                .applies(restart),
            ],
        )
        .checked(check),
        Group::<GasSettings>::new(
            "Box and lattice",
            vec![
                Field::<GasSettings>::number(
                    "Nodes across the shape",
                    |g| g.cells_across,
                    |g, v| g.cells_across = v,
                    4.0..=128.0,
                    1.0,
                )
                .hint("Finer is more faithful; the nodes grow as its cube.")
                .applies(restart),
                Field::<GasSettings>::number(
                    "Box length (sizes)",
                    |g| g.box_sizes[0],
                    |g, v| g.box_sizes[0] = v,
                    4.0..=200.0,
                    0.5,
                )
                .applies(restart),
                Field::<GasSettings>::number(
                    "Box width (sizes)",
                    |g| g.box_sizes[1],
                    |g, v| g.box_sizes[1] = v,
                    0.5..=200.0,
                    0.5,
                )
                .applies(restart),
                Field::<GasSettings>::number(
                    "Box height (sizes)",
                    |g| g.box_sizes[2],
                    |g, v| g.box_sizes[2] = v,
                    0.0..=200.0,
                    0.5,
                )
                .applies(restart),
                Field::<GasSettings>::number(
                    "Shape from inlet (sizes)",
                    |g| g.upstream_sizes,
                    |g, v| g.upstream_sizes = v,
                    1.0..=199.0,
                    0.5,
                )
                .applies(restart),
                Field::<GasSettings>::toggle(
                    "Tunnel walls",
                    "Walls round the box",
                    |g| g.tunnel_walls,
                    |g, v| g.tunnel_walls = v,
                )
                .hint("Otherwise the sides are periodic, as open air.")
                .applies(restart),
                Field::<GasSettings>::number(
                    "Lattice speed",
                    |g| g.lattice_speed,
                    |g, v| g.lattice_speed = v,
                    0.005..=0.15,
                    0.005,
                )
                .hint("The wind in nodes a step: faster runs more time a step, less accurately.")
                .applies(restart),
                Field::<GasSettings>::number(
                    "Smagorinsky C",
                    |g| g.smagorinsky,
                    |g, v| g.smagorinsky = v,
                    0.0..=0.2,
                    0.005,
                )
                .hint("The eddy viscosity of what the grid cannot resolve; 0 for none.")
                .applies(restart),
                Field::<GasSettings>::number(
                    "Outlet layer (sizes)",
                    |g| g.sponge_sizes,
                    |g, v| g.sponge_sizes = v,
                    0.0..=100.0,
                    0.5,
                )
                .applies(restart),
                Field::<GasSettings>::count(
                    "Steps a frame",
                    |g| f64::from(g.steps_per_frame),
                    |g, v| g.steps_per_frame = v as u32,
                    1.0..=256.0,
                )
                .applies(restart),
            ],
        )
        .checked(check),
        Group::<GasSettings>::new(
            "Views",
            vec![
                Field::<GasSettings>::toggle(
                    "Smoke",
                    "Draw the smoke",
                    |g| g.show_smoke,
                    |g, v| g.show_smoke = v,
                ),
                Field::<GasSettings>::count(
                    "Smoke particles",
                    |g| f64::from(g.smoke),
                    |g, v| g.smoke = v as u32,
                    0.0..=1_000_000.0,
                )
                .applies(restart),
                Field::<GasSettings>::toggle(
                    "Flow lines",
                    "Draw the flow lines",
                    |g| g.show_flow_lines,
                    |g, v| g.show_flow_lines = v,
                ),
                Field::<GasSettings>::toggle(
                    "Averaged lines",
                    "Trace the flow lines through the average flow",
                    |g| g.average_flow_lines,
                    |g, v| g.average_flow_lines = v,
                )
                .hint(
                    "On, the lines are steady: the flow averaged over time. Off, they follow the gas at \
                     this instant, which in a turbulent wake changes every frame.",
                ),
                Field::<GasSettings>::count(
                    "Flow lines",
                    |g| f64::from(g.flow_lines),
                    |g, v| g.flow_lines = v as u32,
                    0.0..=4096.0,
                )
                .applies(restart),
                Field::<GasSettings>::toggle(
                    "Slice",
                    "Draw the coloured slice",
                    |g| g.show_slice,
                    |g, v| g.show_slice = v,
                ),
                Field::<GasSettings>::choice(
                    "Slice shows",
                    &SliceQuantity::ALL,
                    |q| q.label().to_string(),
                    |g| g.slice,
                    |g, q| g.slice = q,
                ),
                Field::<GasSettings>::slider(
                    "Layer height",
                    |g| g.slice_height,
                    |g, v| g.slice_height = v,
                    0.0..=1.0,
                    false,
                )
                .hint(
                    "Where the slice, the smoke and the flow lines are: 0 the floor, 1 the top. Page Up \
                     and Page Down (Controls) move it too.",
                ),
                Field::<GasSettings>::number(
                    "Camera speed (m/s)",
                    |g| f64::from(g.camera_speed_m_s),
                    |g, v| g.camera_speed_m_s = v as f32,
                    1e-4..=1e3,
                    0.01,
                )
                .applies(restart),
            ],
        )
        .checked(check),
    ]
}

/// Whether the machine has a current to drive, and what comes with it: what a stellarator has no use for is greyed.
fn is_tokamak(settings: &ReactorSettings) -> bool {
    !settings.machine.is_stellarator()
}

/// Settings > Reactor: `reactor.toml`, the tokamak of `experiment_14`, in groups. The controls and the
/// views apply at once.
pub fn reactor_groups() -> Vec<Group<ReactorSettings>> {
    let restart = Applies::OnRestart;
    let check: Check<ReactorSettings> = ReactorSettings::check;
    vec![
        Group::<ReactorSettings>::new(
            "Controls",
            vec![
                Field::<ReactorSettings>::number(
                    "Heating (MW)",
                    |g: &ReactorSettings| g.heating_mw,
                    |g, v| g.heating_mw = v,
                    0.0..=200.0,
                    0.5,
                )
.slide(|g| 0.0..=g.machine.installed_mw(g.scenario).max(100.0))
                .hint("From outside. Off, only the plasma's own fusion keeps it hot."),
                Field::<ReactorSettings>::number(
                    "Density (10²⁰/m³)",
                    |g| g.density_e20,
                    |g, v| g.density_e20 = v,
                    0.05..=10.0,
                    0.01,
                )
.slide(|g| 0.05..=2.5 * g.machine.operation().density_e20)
                  .hint("What the pellets keep up. Denser fuses more, up to Greenwald's limit in a tokamak and Sudo's in a stellarator."),
                Field::<ReactorSettings>::number(
                    "Pellets (at most a second)",
                    |g| g.pellets_per_s,
                    |g, v| g.pellets_per_s = v,
                    0.0..=50.0,
                    0.1,
                )
.slide(|g| 0.0..=2.0 * g.machine.operation().pellets_per_s)
                .hint(
                    "Fuel is shot in as ice, one whenever the plasma is half of one short. At 0 there are \
                     none, and it empties.",
                ),
                Field::<ReactorSettings>::number(
                    "Pellet size (mm³)",
                    |g| g.pellet_mm3,
                    |g, v| g.pellet_mm3 = v,
                    0.1..=1000.0,
                    1.0,
                )
.slide(|g| 0.1..=3.0 * g.machine.operation().pellet_mm3)
                .hint("Larger ones get further in, come more seldom, and shake the plasma more."),
                Field::<ReactorSettings>::number(
                    "Tritium in the pellets",
                    |g| g.tritium_share,
                    |g, v| g.tritium_share = v,
                    0.0..=1.0,
                    0.01,
                )
.slide(|_| 0.0..=1.0)
                .hint("The rest is deuterium. Half fuses most."),
                Field::<ReactorSettings>::number(
                    "Gas (Pa m³/s)",
                    |g| g.gas_pa_m3_s,
                    |g, v| g.gas_pa_m3_s = v,
                    0.0..=1000.0,
                    1.0,
                )
.slide(|g| 0.0..=3.0 * g.machine.operation().gas_pa_m3_s)
                .hint(
                    "Deuterium let in at the top. Next to none gets into the plasma: it keeps up the \
                     divertor's pressure.",
                ),
                Field::<ReactorSettings>::number(
                    "Pumping",
                    |g| g.pumping,
                    |g, v| g.pumping = v,
                    0.0..=10.0,
                    0.05,
                )
.slide(|_| 0.0..=2.0)
                .hint(
                    "How hard the divertor's pumps pull, over what it was designed for. Less, and helium \
                     comes back and crowds out the fuel. 0 is off.",
                ),
                Field::<ReactorSettings>::number(
                    "Field (T)",
                    |g| g.field_t,
                    |g, v| g.field_t = v,
                    1.0..=20.0,
                    0.05,
                )
.slide(|g| 0.5 * g.machine.operation().field_t..=1.5 * g.machine.operation().field_t)
                .hint("The coils' field at the middle of the plasma."),
                Field::<ReactorSettings>::number(
                    "Plasma current (MA)",
                    |g| g.current_ma,
                    |g, v| g.current_ma = v,
                    0.0..=30.0,
                    0.1,
                )
                .slide(|g| match g.machine.operation().current_ma {
                    // A stellarator has none, and this is greyed.
                    0.0 => 0.0..=1.0,
                    usual => 0.3 * usual..=1.5 * usual,
                })
                .enabled_when(is_tokamak)
                .hint("It twists the field, which is what holds a tokamak's plasma. A stellarator's coils twist it by themselves."),
                Field::<ReactorSettings>::number(
                    "Confinement (H)",
                    |g| g.confinement,
                    |g, v| g.confinement = v,
                    0.1..=3.0,
                    0.01,
                )
.slide(|_| 0.3..=2.0)
                .hint("How well the plasma holds its heat; 1 is the usual, by experiments."),
                Field::<ReactorSettings>::toggle(
                    "Drive the current",
                    "Aim the beams and waves that heat the plasma so that they push its current too, which spares the coils' flux. SPARC as \
                     built has none that can",
                    |g| g.drives_current,
                    |g, v| g.drives_current = v,
                )
                .enabled_when(is_tokamak),
                Field::<ReactorSettings>::number(
                    "How well it drives it",
                    |g| g.wave_drive,
                    |g, v| g.wave_drive = v,
                    0.0..=2.0,
                    0.05,
                )
                .slide(|_| 0.0..=1.5)
                .enabled_when(is_tokamak)
                .hint(
                    "Over what is reckoned; at 0 it only heats. What the plasma and the waves do not drive uses the solenoid's flux, and \
                     that runs out.",
                ),
                Field::<ReactorSettings>::number(
                    "Cooling towers (× as built)",
                    |g| g.cooling,
                    |g, v| g.cooling = v,
                    0.1..=10.0,
                    0.1,
                )
                .slide(|g| 0.5..=(2.0 * g.machine.operation().cooling).clamp(4.0, 10.0))
                .hint(
                    "ITER's carry away the heat of some 170 MW of fusion for ever, and of more until a basin of water is warm: half an \
                     hour at 440 MW. SPARC's are not known, and it takes no notice of this.",
                ),
                Field::<ReactorSettings>::choice(
                    "Confinement mode",
                    &EdgeChoice::ALL,
                    |e| e.label().to_string(),
                    |g| g.edge,
                    |g, e| g.edge = e,
                )
                .enabled_when(is_tokamak)
                .hint(
                    "With enough heating a plasma goes over from L-mode to H-mode, which holds its heat about twice \
                     as long.",
                ),
                Field::<ReactorSettings>::choice(
                    "Bursts of its edge",
                    &BurstChoice::ALL,
                    |b| b.label().to_string(),
                    |g| g.bursts,
                    |g, b| g.bursts = b,
                )
                .enabled_when(is_tokamak)
                .hint(
                    "In H-mode the edge lets heat go in bursts (ELMs). Set off early they are small enough for the \
                     divertor, as ITER plans; left to themselves they melt it.",
                ),
                Field::<ReactorSettings>::toggle(
                    "Sawteeth",
                    "Have the middle of the plasma mix every so often: it cools at once, and warms again",
                    |g| g.sawteeth,
                    |g, v| g.sawteeth = v,
                )
                .enabled_when(is_tokamak),
                Field::<ReactorSettings>::toggle(
                    "Disruptions",
                    "Lose the plasma if it is held past a limit, or a coil or a wall fails, for a second, as a real one would be",
                    |g| g.disruptions,
                    |g, v| g.disruptions = v,
                ),
                Field::<ReactorSettings>::toggle(
                    "Protection",
                    "Guard the machine: near a limit hold back fuel and heating, nearer still shut it down early, and past it end \
                     the plasma gently. It has nothing to guard against without disruptions",
                    |g| g.protection,
                    |g, v| g.protection = v,
                ),
                Field::<ReactorSettings>::number(
                    "Discharge pace",
                    |g| g.discharge_pace,
                    |g, v| g.discharge_pace = v,
                    0.0..=200.0,
                    0.1,
                )
.slide(|_| 0.0..=200.0)
                .hint(
                    "Seconds of warming and cooling a real second: at 200, an hour in 18 s. The ions have their own clock.",
                ),
            ],
        )
        .checked(check),
        Group::<ReactorSettings>::new(
            "Machine",
            vec![
                Field::<ReactorSettings>::choice(
                    "Machine",
                    &ReactorMachine::ALL,
                    |m| m.label().to_string(),
                    |g| g.machine,
                    |g, m| *g = g.clone().with_machine(m),
                )
                .hint(
                    "The Perenna series is designed here to burn without end; each is named by its size in metres. In the tokamaks all the current is driven by waves and by the plasma itself: \
                     7 is the first, and the larger would feed the grid too. 13-T is a slim one. 13-S, a stellarator, needs no current: its bent coils do that by \
                     themselves. Choosing one sets its field, current, density, heating, pellets and gas too.",
                )
                .applies(restart),
                Field::<ReactorSettings>::choice(
                    "Run for",
                    &Scenario::ALL,
                    |s| s.label().to_string(),
                    |g| g.scenario,
                    |g, s| *g = g.clone().with_scenario(s),
                )
                .enabled_when(is_tokamak)
                .hint(
                    "Full power burns until the coils' flux is used up, some minutes in ITER. The longer pulses have less current, and \
                     beams and waves drive some of it; they count on a plasma that holds its heat better. Sets the current, \
                     density, heating and confinement. The Perenna reactors have one way only.",
                )
                .applies(restart),
                Field::<ReactorSettings>::toggle(
                    "Run as a pulse",
                    "Bring the current up, burn until the coils' flux is used up, and bring it down, as a real one does; \
                     otherwise it is at full current for as long as you like",
                    |g| g.pulse,
                    |g, v| g.pulse = v,
                )
                .enabled_when(is_tokamak)
                .applies(restart),
                Field::<ReactorSettings>::number(
                    "Starting temperature (keV)",
                    |g| g.start_kev,
                    |g, v| g.start_kev = v,
                    0.1..=20.0,
                    0.1,
                )
                .hint("The plasma's average. 1 keV is 11.6 million degrees.")
                .applies(restart),
                Field::<ReactorSettings>::number(
                    "Filled at the start",
                    |g| g.start_fill,
                    |g, v| g.start_fill = v,
                    0.02..=1.0,
                    0.01,
                )
                .hint("The share of the density there before any more fuel is put in. A pulse starts with what its current is to have.")
                .applies(restart),
                Field::<ReactorSettings>::count(
                    "Fuel ions",
                    |g| f64::from(g.fuel_ions),
                    |g, v| g.fuel_ions = v as u32,
                    2.0..=1_000_000.0,
                )
                .applies(restart),
                Field::<ReactorSettings>::count(
                    "Reactions",
                    |g| f64::from(g.reactions),
                    |g, v| g.reactions = v as u32,
                    1.0..=10_000.0,
                )
                .hint("Followed at once at 1 GW of fusion; fewer at less.")
                .applies(restart),
                Field::<ReactorSettings>::count(
                    "Steps a frame",
                    |g| f64::from(g.steps_per_frame),
                    |g, v| g.steps_per_frame = v as u32,
                    1.0..=512.0,
                )
                .hint("More run the ions faster.")
                .applies(restart),
                Field::<ReactorSettings>::number(
                    "Camera speed (m/s)",
                    |g| f64::from(g.camera_speed_m_s),
                    |g, v| g.camera_speed_m_s = v as f32,
                    0.01..=1e3,
                    0.1,
                )
                .applies(restart),
            ],
        )
        .checked(check),
        Group::<ReactorSettings>::new(
            "Views",
            vec![
                Field::<ReactorSettings>::toggle(
                    "Fuel",
                    "Draw the deuterium and tritium",
                    |g| g.show_fuel,
                    |g, v| g.show_fuel = v,
                ),
                Field::<ReactorSettings>::toggle(
                    "Helium",
                    "Draw the helium nuclei fusion makes",
                    |g| g.show_alphas,
                    |g, v| g.show_alphas = v,
                ),
                Field::<ReactorSettings>::toggle(
                    "Neutrons",
                    "Draw the neutrons fusion makes",
                    |g| g.show_neutrons,
                    |g, v| g.show_neutrons = v,
                ),
                Field::<ReactorSettings>::toggle(
                    "Fuelling and exhaust",
                    "Draw the pellets, the gas, and what leaves for the divertor and the pumps",
                    |g| g.show_exhaust,
                    |g, v| g.show_exhaust = v,
                ),
                Field::<ReactorSettings>::toggle(
                    "Field lines",
                    "Draw the magnetic field's lines round the plasma",
                    |g| g.show_field_lines,
                    |g, v| g.show_field_lines = v,
                ),
                Field::<ReactorSettings>::toggle(
                    "Magnetic field",
                    "Draw the magnetic field the coils make, through and round the whole machine, coloured by its strength. Of SPARC only that of the large coils: what its others carry is not known",
                    |g| g.show_magnetic_field,
                    |g, v| g.show_magnetic_field = v,
                ),
                Field::<ReactorSettings>::toggle(
                    "Glow",
                    "Draw the plasma's glow",
                    |g| g.show_glow,
                    |g, v| g.show_glow = v,
                ),
                Field::<ReactorSettings>::toggle(
                    "Vessel and coils",
                    "Draw the machine",
                    |g| g.show_machine,
                    |g, v| g.show_machine = v,
                ),
                Field::<ReactorSettings>::toggle(
                    "Cut open",
                    "Cut a piece out of the machine to see in. Off, it is whole: fly inside to see the plasma",
                    |g| g.cut_open,
                    |g, v| g.cut_open = v,
                ),
                Field::<ReactorSettings>::toggle(
                    "Cut-through panel",
                    "Show the machine cut through, at the lower right: by temperature, pressure, stress or magnetic field",
                    |g| g.show_cutaway,
                    |g, v| g.show_cutaway = v,
                ),
                Field::<ReactorSettings>::choice(
                    "Panel shows",
                    &CutPage::ALL,
                    |page| page.label().to_string(),
                    |g| g.cut_page,
                    |g, page| g.cut_page = page,
                )
                .hint("The icons at the top of the panel turn its pages too."),
                Field::<ReactorSettings>::toggle(
                    "Cooling water",
                    "Draw the water that cools the machine, the molten salt in our own ones' blanket, and their pipes. SPARC's is not known, and of the stellarator's only the salt is designed",
                    |g| g.show_water,
                    |g, v| g.show_water = v,
                ),
                Field::<ReactorSettings>::toggle(
                    "Section",
                    "Draw the coloured cut through the plasma, where the machine is cut open",
                    |g| g.show_section,
                    |g, v| g.show_section = v,
                ),
                Field::<ReactorSettings>::choice(
                    "Section shows",
                    &SectionQuantity::ALL,
                    |q| q.label().to_string(),
                    |g| g.section,
                    |g, q| g.section = q,
                )
                .hint("Black is none, white the most, which is in the middle."),
            ],
        )
        .checked(check),
    ]
}

#[cfg(test)]
#[path = "../../tst/ui/settings_tests.rs"]
mod tests;
