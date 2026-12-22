//! The experiment picker the program opens on when the command line names no experiment.
//!
//! Every experiment of every project, under its project's heading, with its description: the
//! same list as the menu's Experiments page ([`experiment_list`]). Clicking a fluid experiment
//! builds it in this window ([`crate::render::showing`]); an interstellar one starts the program
//! again with it, as the menu does. Settings opens the menu's Settings page, with every page
//! there; Exit quits.
//!
//! The picker shows while the in-place app's state is [`Showing::Picker`] and the menu is shut.

use bevy::app::AppExit;
use bevy::prelude::{App, EventWriter, Plugin, Res, ResMut, Update};
use bevy::state::state::{NextState, State};
use bevy_egui::{egui, EguiContexts, EguiPlugin};

use crate::input::menu::{MenuPage, MenuState, SettingsTab};
use crate::render::showing::Showing;
use crate::ui::constants::{MENU_SCROLL_HEIGHT_PX, MENU_SECTION_GAP_PX, MENU_WIDTH_PX};
use crate::ui::menu::{experiment_list, start, MenuRequests};

/// Draws the picker while the in-place app shows it.
pub struct PickerPlugin;

impl Plugin for PickerPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<EguiPlugin>() {
            app.add_plugins(EguiPlugin);
        }
        app.init_resource::<MenuState>()
            .init_resource::<MenuRequests>()
            .add_event::<AppExit>()
            .add_systems(Update, picker_system);
    }
}

/// The picker, centred, while the state is [`Showing::Picker`] and the menu is shut.
pub fn picker_system(
    mut contexts: EguiContexts,
    showing: Option<Res<State<Showing>>>,
    mut next: Option<ResMut<NextState<Showing>>>,
    mut menu: ResMut<MenuState>,
    mut requests: ResMut<MenuRequests>,
    mut exit: EventWriter<AppExit>,
) {
    if showing.as_deref().map(State::get) != Some(&Showing::Picker) || menu.is_open() {
        return;
    }
    let in_place = next.is_some();
    egui::Window::new("Choose an experiment")
        .id(egui::Id::new("physics_sandbox_picker"))
        .default_width(MENU_WIDTH_PX)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(contexts.ctx_mut(), |ui| {
            let chosen = egui::ScrollArea::vertical()
                .max_height(MENU_SCROLL_HEIGHT_PX)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    experiment_list(ui, None, |entry| {
                        in_place && Showing::of(entry.launch()).is_some()
                    })
                })
                .inner;
            if let Some(entry) = chosen {
                start(entry.launch(), &mut requests, next.as_deref_mut());
            }
            ui.add_space(MENU_SECTION_GAP_PX);
            if let Some(status) = requests.status() {
                ui.label(egui::RichText::new(status).weak());
            }
            ui.horizontal(|ui| {
                if ui
                    .button("Settings")
                    .on_hover_text("Every setting of every experiment")
                    .clicked()
                {
                    menu.open();
                    menu.show(MenuPage::Settings(SettingsTab::default()));
                }
                if ui.button("Exit").clicked() {
                    exit.send(AppExit::Success);
                }
            });
            ui.label(egui::RichText::new("Esc opens the menu.").weak());
        });
}
