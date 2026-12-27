//! `experiment_14`'s banner, at the top of the window: what is critical, while anything is. It says what
//! [`criticals`] finds, the worst first and largest; the run goes on or ends as it would without it.

use bevy::prelude::{Local, Res};
use bevy_egui::{egui, EguiContexts};
use std::time::Instant;

use crate::projects::fluids::reactor_parts::{criticals, loads, Critical};
use crate::render::reactor::ReactorView;
use crate::ui::constants::{REACTOR_BANNER_PX, REACTOR_BANNER_STAYS_S};

/// The banner's first line.
pub fn banner_title(worst: &Critical) -> String {
    format!("Critical State: {}", worst.cause)
}

/// How wide the banner is in a window `across` wide, and which corner or edge it hangs from: the middle, unless the
/// panel at the left would be under it.
pub fn banner_place(across: f32) -> (f32, egui::Align2) {
    let (most, least, beside) = REACTOR_BANNER_PX;
    let clear = across - 2.0 * beside;
    if clear >= least {
        (clear.min(most), egui::Align2::CENTER_TOP)
    } else {
        let left = (across - beside - 24.0).clamp(least, most);
        (left, egui::Align2::RIGHT_TOP)
    }
}

/// What the banner last said, and when that was last so.
#[derive(Default)]
pub struct Said {
    all: Vec<Critical>,
    at: Option<Instant>,
}

impl Said {
    /// What to say, when `now` is critical: that, or for a little while after, what was.
    fn follow(&mut self, now: Vec<Critical>) -> &[Critical] {
        if !now.is_empty() {
            self.all = now;
            self.at = Some(Instant::now());
        } else if self
            .at
            .is_none_or(|at| at.elapsed().as_secs_f64() > REACTOR_BANNER_STAYS_S)
        {
            self.all.clear();
        }
        &self.all
    }
}

/// The banner, while the reactor runs and something is critical.
pub fn reactor_banner_system(
    mut contexts: EguiContexts,
    view: Option<Res<ReactorView>>,
    mut said: Local<Said>,
) {
    let Some(view) = view else {
        *said = Said::default();
        return;
    };
    let life = view.settings.lifecycle(view.burn.discharge.volume_m3);
    let loads = loads(&view.settings, &view.held, &life, &view.burn);
    let now = criticals(&view.settings, &view.held, &view.burn, &loads);
    let Some((worst, others)) = said.follow(now).split_first() else {
        return;
    };
    let context = contexts.ctx_mut();
    let (wide, align) = banner_place(context.screen_rect().width());
    egui::Area::new(egui::Id::new("reactor_banner"))
        .anchor(
            align,
            [
                if align.x() == egui::Align::Max {
                    -12.0
                } else {
                    0.0
                },
                12.0,
            ],
        )
        .order(egui::Order::Foreground)
        // It is only to be read: clicks go to what is behind it.
        .interactable(false)
        .show(context, |ui| {
            egui::Frame::none()
                .fill(egui::Color32::from_rgba_unmultiplied(110, 10, 14, 235))
                .stroke(egui::Stroke::new(
                    2.0_f32,
                    egui::Color32::from_rgb(255, 90, 80),
                ))
                .rounding(6.0)
                .inner_margin(egui::Margin::symmetric(16.0, 10.0))
                .show(ui, |ui| {
                    ui.set_width(wide - 32.0);
                    ui.vertical_centered(|ui| {
                        let white = egui::Color32::WHITE;
                        let title = egui::RichText::new(banner_title(worst));
                        ui.label(title.size(20.0).strong().color(white));
                        ui.label(egui::RichText::new(&worst.detail).color(white));
                        for other in others {
                            let line = format!("Also: {}. {}", other.cause, other.detail);
                            let pale = egui::Color32::from_rgb(255, 205, 190);
                            ui.label(egui::RichText::new(line).small().color(pale));
                        }
                    });
                });
        });
}

#[cfg(test)]
#[path = "../../tst/ui/reactor_banner_tests.rs"]
mod tests;
