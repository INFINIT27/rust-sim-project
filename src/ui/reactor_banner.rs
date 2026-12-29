//! `experiment_14`'s banner, at the top of the window: what is critical, while anything is. It says what
//! [`criticals`] finds, the worst first and largest; the run goes on or ends as it would without it. When nothing is critical
//! it says, in calmer colours, what the protection did or does, or why the pulse ended ([`notice`]).

use bevy::prelude::{Local, Res};
use bevy_egui::{egui, EguiContexts};
use std::time::Instant;

use crate::projects::fluids::protection::Protection;
use crate::projects::fluids::pulse::{Ending, Pulse, Stage};
use crate::projects::fluids::reactor::Burn;
use crate::projects::fluids::reactor_parts::{criticals, Critical};
use crate::render::reactor::ReactorView;
use crate::ui::constants::{REACTOR_BANNER_PX, REACTOR_BANNER_STAYS_S};

/// What egui knows the banner by.
pub const REACTOR_BANNER: &str = "reactor_banner";

/// The banner's first line.
pub fn banner_title(cause: &str) -> String {
    format!("Critical State: {cause}")
}

/// Something to be told that is no danger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    /// What it is.
    pub title: String,
    /// More of it.
    pub detail: String,
    /// Whether the protection has a hand in it, or all went as it should.
    pub is_protection: bool,
}

/// What the protection did or does, or why the pulse ended, if there is either.
pub fn notice(pulse: Option<&Pulse>, guard: &Protection, burn: &Burn) -> Option<Notice> {
    let guarded = |title: String, detail: String| Notice {
        title,
        detail,
        is_protection: true,
    };
    if let Some(lost) = burn.disruption.filter(|d| d.is_mitigated) {
        return Some(guarded(
            format!("Protection: ended the plasma, as {}", lost.limit?.threatens()),
            format!(
                "Shot full of deuterium and neon, it shone most of its {:.0} MJ away over the whole wall, and its current died in {:.0} ms.",
                lost.heat_j() * 1.0e-6,
                lost.current_s * 1.0e3
            ),
        ));
    }
    // Lost to a limit: the red banner's to say.
    if burn.disruption.is_some_and(|d| d.limit.is_some()) {
        return None;
    }
    let is_over = pulse.is_some_and(|p| p.stage == Stage::Over);
    match pulse.and_then(|p| p.ending) {
        Some(Ending::Protected(limit)) => Some(guarded(
            format!("Protection: too near {}", limit.name()),
            if is_over {
                "The reactor was shut down before the limit was passed."
            } else {
                "The reactor is being shut down: its current is coming down."
            }
            .into(),
        )),
        Some(Ending::FluxUsed) => Some(Notice {
            title: if is_over {
                "Pulse complete"
            } else {
                "The pulse is ending"
            }
            .into(),
            detail: "The flux of the coil in the middle, which drove the plasma's current, is used up. Nothing has failed."
                .into(),
            is_protection: false,
        }),
        Some(Ending::Asked) => None,
        None => {
            if let Some(limit) = guard.holds_heat {
                Some(guarded(
                    "Protection: the heating is held off".into(),
                    format!("The plasma is near {}.", limit.name()),
                ))
            } else if let Some(limit) = guard.turns_down {
                Some(guarded(
                    "Protection: the plasma is turned down".into(),
                    format!(
                        "It is near {}: its fuel is let run down until it fuses less.",
                        limit.name()
                    ),
                ))
            } else {
                guard.holds_fuel.then(|| {
                    guarded(
                        "Protection: fuel is held back".into(),
                        "The density asked for is too near the most its current can hold.".into(),
                    )
                })
            }
        }
    }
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
    let now = criticals(&view.settings, &view.held, &view.burn, &view.loads);
    let told = notice(view.pulse.as_ref(), &view.protection, &view.burn);
    show_banner(contexts.ctx_mut(), &mut said, now, told);
}

/// The banner with what is critical `now`, or was a moment ago as `said` has it, and what is `told`; nothing, if there is neither.
pub(super) fn show_banner(
    context: &mut egui::Context,
    said: &mut Said,
    now: Vec<Critical>,
    told: Option<Notice>,
) {
    let mut lines: Vec<(String, String)> = said
        .follow(now)
        .iter()
        .map(|c| (c.cause.clone(), c.detail.clone()))
        .collect();
    let is_critical = !lines.is_empty();
    if let Some((cause, _)) = lines.first_mut() {
        *cause = banner_title(cause);
    }
    let calm = told.as_ref().is_some_and(|n| !n.is_protection);
    lines.extend(told.map(|n| (n.title, n.detail)));
    let Some(((title, detail), others)) = lines.split_first() else {
        return;
    };
    // Red for danger, amber for the protection, blue for a pulse that ended as it should.
    let (fill, edge) = match (is_critical, calm) {
        (true, _) => ((110, 10, 14), (255, 90, 80)),
        (false, false) => ((96, 62, 6), (255, 190, 70)),
        (false, true) => ((18, 48, 84), (120, 180, 240)),
    };
    let (wide, align) = banner_place(context.screen_rect().width());
    egui::Area::new(egui::Id::new(REACTOR_BANNER))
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
                .fill(egui::Color32::from_rgba_unmultiplied(
                    fill.0, fill.1, fill.2, 235,
                ))
                .stroke(egui::Stroke::new(
                    2.0_f32,
                    egui::Color32::from_rgb(edge.0, edge.1, edge.2),
                ))
                .rounding(6.0)
                .inner_margin(egui::Margin::symmetric(16.0, 10.0))
                .show(ui, |ui| {
                    ui.set_width(wide - 32.0);
                    ui.vertical_centered(|ui| {
                        let white = egui::Color32::WHITE;
                        let title = egui::RichText::new(title);
                        ui.label(title.size(20.0).strong().color(white));
                        ui.label(egui::RichText::new(detail).color(white));
                        for (cause, detail) in others {
                            let line = format!("Also: {cause}. {detail}");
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
