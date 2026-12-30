//! What a demo draws over the app: its caption, its pointer, and the keys it presses.

use bevy::app::{App, Plugin, Update};
use bevy::ecs::prelude::*;
use bevy_egui::{egui, EguiContexts, EguiPlugin};

use crate::bindings::key_name;
use crate::demo::Demo;
use crate::ui::constants::{DEMO_CAPTION_PX, DEMO_KEY_SHOWN_S};

/// Bevy system: draw the caption, the pointer and the last key pressed, over everything.
pub fn demo_overlay_system(demo: Option<Res<Demo>>, mut contexts: EguiContexts) {
    let Some(demo) = demo else {
        return;
    };
    let ctx = contexts.ctx_mut();
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Debug,
        egui::Id::new("physics_sandbox_demo"),
    ));
    let label = |at: egui::Pos2, text: &str, size: f32| {
        let words = painter.layout_no_wrap(
            text.to_string(),
            egui::FontId::proportional(size),
            egui::Color32::WHITE,
        );
        let place = egui::Align2::CENTER_CENTER.anchor_size(at, words.size());
        painter.rect_filled(
            place.expand2(egui::vec2(16.0, 9.0)),
            10.0,
            egui::Color32::from_black_alpha(190),
        );
        painter.galley(place.min, words, egui::Color32::WHITE);
    };
    let foot = screen.max.y - 1.7 * DEMO_CAPTION_PX;
    if !demo.caption.is_empty() {
        label(
            egui::pos2(screen.center().x, foot),
            &demo.caption,
            DEMO_CAPTION_PX,
        );
    }
    let now = demo.now_s();
    if let Some((key, at)) = demo.key {
        if (0.0..DEMO_KEY_SHOWN_S).contains(&(now - at)) {
            let name = format!("[ {} ]", key_name(key));
            label(
                egui::pos2(screen.center().x, foot - 2.6 * DEMO_CAPTION_PX),
                &name,
                DEMO_CAPTION_PX,
            );
        }
    }
    if demo.pointer_seen {
        let tip = egui::pos2(demo.pointer().x, demo.pointer().y);
        if let Some(at) = demo.clicked_s {
            let age = now - at;
            if (0.0..0.4).contains(&age) {
                let fade = (255.0 * (1.0 - age / 0.4)) as u8;
                painter.circle_stroke(
                    tip,
                    8.0 + 50.0 * age,
                    egui::Stroke::new(3.0_f32, egui::Color32::from_white_alpha(fade)),
                );
            }
        }
        // The usual arrow, as two pieces that do not bend inwards.
        let corner = |x: f32, y: f32| tip + egui::vec2(x, y);
        let edge = egui::Stroke::new(1.5_f32, egui::Color32::BLACK);
        for piece in [
            vec![corner(0.0, 0.0), corner(0.0, 22.0), corner(6.5, 15.5)],
            vec![corner(0.0, 0.0), corner(6.5, 15.5), corner(16.0, 15.5)],
        ] {
            painter.add(egui::Shape::convex_polygon(
                piece,
                egui::Color32::WHITE,
                edge,
            ));
        }
    }
}

/// Draws a demo's caption, pointer and keys, when one is played.
pub struct DemoOverlayPlugin;

impl Plugin for DemoOverlayPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<EguiPlugin>() {
            app.add_plugins(EguiPlugin);
        }
        app.add_systems(Update, demo_overlay_system.run_if(resource_exists::<Demo>));
    }
}
