//! The panel of `experiment_15`: how many dimensions there are, where our space is beside the hole, and what of the hole is left in it.
//!
//! Under the figures is a picture **from the side** ([`side_view`]): the hidden direction goes up, and our space, with all its three directions, is the line across, from edge to edge. Behind it is each slice's colour, which the haze has there. What the line cuts of the hole is the hole our space has, and what it cuts of the ring round it is its shadow. What is placed with `B` is drawn where it is, in our space or out of it.
//!
//! Under that is a slider ([`pass_slider`]) that puts our space at any point of its way past the hole, from before they meet to after. It is dragged while the mouse is free ([`crate::ui::panel_focus`]).
//!
//! [`higher_hole_rows`] is pure; [`higher_hole_hud_system`] draws it. Part of the HUD.

use bevy::app::{App, Plugin, Update};
use bevy::ecs::schedule::IntoSystemConfigs;
use bevy::ecs::system::{Res, ResMut};
use bevy_egui::{egui, EguiContexts, EguiPlugin};

use crate::bindings::{key_label, keymap_or_default, Action, KeyMap};
use crate::core::scene::Scene;
use crate::physics_utils::dimensions::holes::{shadow_radius, slice_radius};
use crate::projects::interstellar::constants::HIGHER_HOLE_SLIDE_RANGE;
use crate::projects::interstellar::higher_black_hole::HigherHoleSettings;
use crate::render::higher_hole_sky::slice_colour;
use crate::ui::constants::{
    HIGHER_HOLE_AFTER_PX, HIGHER_HOLE_SIDE_REACH, HIGHER_HOLE_SIDE_SIZE_PX, WORMHOLE_MAP_MARGIN_PX,
};
use crate::ui::menu::SettingsRow;
use crate::ui::panel_focus::PanelFocusPlugin;

/// What the panel says of the hole `scene` is round, and of our space beside it; nothing for any other scene.
pub fn higher_hole_rows(scene: &Scene) -> Vec<SettingsRow> {
    let Some(hole) = &scene.higher_hole else {
        return Vec::new();
    };
    let d = hole.dimensions;
    let aside = hole.slide();
    let row = |label: &'static str, value: String| SettingsRow { label, value };
    let left = |size: Option<f64>| {
        size.and_then(|size| slice_radius(size, aside))
            .map_or_else(|| "none".to_string(), |r| format!("{r:.2} horizons"))
    };
    vec![
        row(
            "Dimensions",
            format!("{d} ({} of space, and time)", d.saturating_sub(1)),
        ),
        row(
            "Hidden directions of space",
            match d.saturating_sub(4) {
                0 => "none".to_string(),
                hidden => hidden.to_string(),
            },
        ),
        row(
            "Our space passes its middle at",
            format!("{:.2} horizons", aside.abs()),
        ),
        row("The hole's radius in our space", left(Some(1.0))),
        row("The black disc's, seen from afar", left(shadow_radius(d))),
    ]
}

/// What the panel says the whole picture is.
pub const HIGHER_HOLE_MEANING: &str = "All of our space, from end to end, is one slice of a larger one. As it moves, the whole sky becomes another. Its colour says which slice we are in. The stars and the haze are made up.";

/// What the panel says our space and the hole are doing.
pub fn higher_hole_says(scene: &Scene) -> &'static str {
    let Some(hole) = &scene.higher_hole else {
        return "";
    };
    let (d, aside) = (hole.dimensions, hole.slide());
    if d <= 4 {
        "With 4 dimensions there is no hidden direction to move along."
    } else if slice_radius(1.0, aside).is_some() {
        "Our space cuts through the hole."
    } else if shadow_radius(d)
        .and_then(|size| slice_radius(size, aside))
        .is_some()
    {
        "The hole is just outside our space, but it still swallows light."
    } else {
        "The hole is too far outside our space to be seen. It still pulls."
    }
}

/// Every body from the side: how far it is from the hole's middle in our three directions of space, to the left or the right as it is, and how far along the hidden one; in horizons.
pub fn side_view(scene: &Scene) -> Vec<(f64, f64)> {
    let Some(hole) = &scene.higher_hole else {
        return Vec::new();
    };
    hole.shown(scene)
        .into_iter()
        .map(|shown| {
            let place = shown.place;
            (place.truncate().length().copysign(place.x), place.w)
        })
        .collect()
}

/// A slider that puts our space at a point of its way past the hole, and keeps it there; nothing with four dimensions, which have no such way. `settings` are written only when it is dragged.
pub fn pass_slider(ui: &mut egui::Ui, settings: &mut ResMut<HigherHoleSettings>, slide: f64) {
    if !settings.can_slide() {
        return;
    }
    let (low, high) = HIGHER_HOLE_SLIDE_RANGE;
    let mut at = slide;
    let moved = ui
        .horizontal(|ui| {
            ui.label("before");
            ui.spacing_mut().slider_width = ui.available_width() - HIGHER_HOLE_AFTER_PX;
            let slider = egui::Slider::new(&mut at, low..=high).show_value(false);
            let moved = ui.add(slider);
            ui.label("after");
            moved
        })
        .inner;
    if moved.changed() {
        let put = settings.moved_to(at);
        **settings = put;
    }
    // So that the keys go on working once it is let go of.
    if moved.drag_stopped() || moved.clicked() {
        moved.surrender_focus();
    }
}

/// Bevy system that draws the panel, bottom right, while the scene is round a hole of this kind.
pub fn higher_hole_hud_system(
    mut contexts: EguiContexts,
    scene: Option<Res<Scene>>,
    keymap: Option<Res<KeyMap>>,
    mut settings: Option<ResMut<HigherHoleSettings>>,
) {
    let Some(scene) = scene else {
        return;
    };
    let Some(hole) = &scene.higher_hole else {
        return;
    };
    let keys = |action| key_label(keymap_or_default(&keymap).key(action));
    let hint = format!(
        "{} / {} or the slider: move our space. {}: let it go by itself, or stop it. {}: one dimension more. Right click frees the mouse.",
        keys(Action::LayerDown),
        keys(Action::LayerUp),
        keys(Action::SlideSpace),
        keys(Action::NextDimensions),
    );
    let margin = WORMHOLE_MAP_MARGIN_PX;
    egui::Window::new("A black hole with more dimensions")
        .anchor(egui::Align2::RIGHT_BOTTOM, [-margin, -margin])
        .resizable(false)
        .collapsible(false)
        .show(contexts.ctx_mut(), |ui| {
            egui::Grid::new("higher_hole_readout")
                .num_columns(2)
                .show(ui, |ui| {
                    for row in higher_hole_rows(&scene) {
                        ui.label(row.label);
                        ui.label(egui::RichText::new(row.value).strong());
                        ui.end_row();
                    }
                });
            ui.separator();
            draw_side(ui, hole.dimensions, hole.slide(), &side_view(&scene));
            if let Some(settings) = &mut settings {
                pass_slider(ui, settings, hole.slide());
            }
            ui.label(higher_hole_says(&scene));
            ui.label(HIGHER_HOLE_MEANING);
            ui.label(egui::RichText::new(hint).weak());
        });
}

/// The colour of the slice `aside` from the hole's middle along the hidden direction, as egui has it.
fn slice_shade(aside: f64) -> egui::Color32 {
    let c = slice_colour(aside as f32).min(bevy::math::Vec3::ONE);
    egui::Color32::from(egui::Rgba::from_rgb(c.x, c.y, c.z))
}

/// Draw the hole with `dimensions` and the ring light has to miss, our space `slide` beside its middle, and `bodies` as [`side_view`] has them.
fn draw_side(ui: &mut egui::Ui, dimensions: u32, slide: f64, bodies: &[(f64, f64)]) {
    let (width, tall) = HIGHER_HOLE_SIDE_SIZE_PX;
    let (area, _) = ui.allocate_exact_size(egui::vec2(width, tall), egui::Sense::hover());
    let painter = ui.painter().with_clip_rect(area);
    let scale = 0.5 * tall / HIGHER_HOLE_SIDE_REACH as f32;
    let to_screen = |(across, up): (f64, f64)| {
        area.center() + egui::vec2(across as f32 * scale, -up as f32 * scale)
    };
    let small = egui::FontId::proportional(11.0);
    let faint = egui::Stroke::new(1.0_f32, egui::Color32::GRAY);
    // Each slice, all the way across: where our space goes to and fro.
    if dimensions > 4 {
        let (low, high) = HIGHER_HOLE_SLIDE_RANGE;
        let pieces = 48;
        let at = |i: usize| low + (high - low) * i as f64 / pieces as f64;
        for i in 0..pieces {
            let (bottom, top) = (to_screen((0.0, at(i))).y, to_screen((0.0, at(i + 1))).y);
            painter.rect_filled(
                egui::Rect::from_x_y_ranges(area.x_range(), top..=bottom),
                0.0,
                slice_shade(0.5 * (at(i) + at(i + 1))).gamma_multiply(0.3),
            );
        }
        painter.text(
            egui::pos2(area.left() + 4.0, area.top()),
            egui::Align2::LEFT_TOP,
            "hidden direction: up and down",
            small.clone(),
            egui::Color32::GRAY,
        );
    }
    if let Some(shadow) = shadow_radius(dimensions) {
        painter.circle(
            to_screen((0.0, 0.0)),
            shadow as f32 * scale,
            egui::Color32::from_gray(45),
            egui::Stroke::new(1.0_f32, egui::Color32::DARK_GRAY),
        );
    }
    painter.circle(to_screen((0.0, 0.0)), scale, egui::Color32::BLACK, faint);
    let level = to_screen((0.0, slide)).y;
    painter.hline(
        area.x_range(),
        level,
        egui::Stroke::new(3.0_f32, slice_shade(slide)),
    );
    // On the side away from the hole.
    let (off, align) = if slide < 0.0 {
        (5.0, egui::Align2::RIGHT_TOP)
    } else {
        (-5.0, egui::Align2::RIGHT_BOTTOM)
    };
    painter.text(
        egui::pos2(area.right() - 4.0, level + off),
        align,
        "all of our space",
        small,
        egui::Color32::WHITE,
    );
    for body in bodies {
        painter.circle_filled(to_screen(*body), 4.0, egui::Color32::LIGHT_GREEN);
    }
}

/// Draws the panel of `experiment_15`.
pub struct HigherHoleHudPlugin;

impl Plugin for HigherHoleHudPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<EguiPlugin>() {
            app.add_plugins(EguiPlugin);
        }
        PanelFocusPlugin::ensure(app);
        app.add_systems(
            Update,
            higher_hole_hud_system.run_if(crate::ui::hud::hud_shown),
        );
    }
}

#[cfg(test)]
#[path = "../../tst/ui/higher_hole_hud_tests.rs"]
mod tests;
