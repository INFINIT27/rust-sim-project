//! The window's icon: the project's logo, `assets/logo.svg`, drawn in pixels for the taskbar and
//! the window's title bar.
//!
//! [`logo_rgba`] draws the logo from the SVG's own shapes, so there is no image file to keep in
//! step with it and nothing to decode: a black disc; on it, in white, a tilted orbit round a body
//! and a moon on the orbit (each ringed in black where it crosses the orbit), and a wave below.
//! Each pixel averages `4 × 4` samples, so the edges are smooth. `tst/icon_tests.rs` holds the
//! drawing to the SVG's numbers.
//!
//! [`WindowIconPlugin`] gives every window the icon once winit has made it: the title bar's and, on
//! Windows, the big icon the taskbar and Alt-Tab show. The `.exe` file's own icon, in Explorer or
//! pinned to the taskbar, is a resource built into the file, which this does not touch.

use bevy::prelude::{App, Local, NonSend, Plugin, Update};
use bevy::winit::WinitWindows;

use crate::constants::WINDOW_ICON_PX;

/// The SVG's `viewBox` side: its shapes are in these units.
const VIEW: f32 = 128.0; // ALGORITHM CONSTANT: the SVG's units
/// Samples a pixel's side is split into.
const SUPERSAMPLE: u32 = 4; // ALGORITHM CONSTANT: edge smoothing

/// The disc: centre and radius.
const DISC: (f32, f32, f32) = (64.0, 64.0, 62.0); // ALGORITHM CONSTANT: the SVG's disc
/// The orbit: centre, radii, tilt (degrees, clockwise on screen as SVG's `rotate(-20)` is), and
/// stroke width.
// ALGORITHM CONSTANT: the SVG's orbit
const ORBIT: (f32, f32, f32, f32, f32, f32) = (64.0, 56.0, 44.0, 15.0, -20.0, 4.0);
/// The body and the moon: centre, radius, and the width of the black ring round each.
const BODY: (f32, f32, f32, f32) = (64.0, 56.0, 13.0, 5.0); // ALGORITHM CONSTANT: the SVG's body
const MOON: (f32, f32, f32, f32) = (104.7, 47.1, 6.0, 3.0); // ALGORITHM CONSTANT: the SVG's moon
/// The wave: `M 6 98 Q 22 88 38 98 T 70 98 T 102 98 T 134 98`, quadratic arcs `32` wide whose
/// control points swing `10` above and below the line `y = 98`; and its stroke width.
// ALGORITHM CONSTANT: the SVG's wave
const WAVE: (f32, f32, f32, f32, f32) = (6.0, 98.0, 32.0, 10.0, 4.0);

/// The colour of the logo at `(x, y)` in the SVG's units: `None` off the disc, else `true` for
/// white and `false` for black. Painted in the SVG's order, each shape over the ones before.
pub fn logo_white_at(x: f32, y: f32) -> Option<bool> {
    let (cx, cy, r) = DISC;
    if (x - cx).hypot(y - cy) > r {
        return None;
    }
    let mut white = false;
    // The orbit: the distance to the ellipse, in its own frame, to first order.
    let (ox, oy, rx, ry, tilt, stroke) = ORBIT;
    let (sin, cos) = (-tilt).to_radians().sin_cos();
    let (dx, dy) = (x - ox, y - oy);
    let (ex, ey) = (dx * cos - dy * sin, dx * sin + dy * cos);
    let k = ((ex / rx).powi(2) + (ey / ry).powi(2)).sqrt();
    let gradient = ((ex / (rx * rx)).powi(2) + (ey / (ry * ry)).powi(2)).sqrt() / k.max(1e-6);
    if ((k - 1.0) / gradient.max(1e-6)).abs() <= 0.5 * stroke {
        white = true;
    }
    // The body and the moon: white, ringed in black.
    for (bx, by, radius, ring) in [BODY, MOON] {
        let d = (x - bx).hypot(y - by);
        if d <= radius + 0.5 * ring {
            white = d <= radius - 0.5 * ring;
        }
    }
    // The wave: each arc is `y = y₀ ∓ 2·swing·t(1 − t)`, and `x` runs linearly with `t`, so the
    // distance is the height off the curve over its slope's secant.
    let (x0, y0, span, swing, width) = WAVE;
    let along = (x - x0) / span;
    if along >= 0.0 {
        let arc = along.floor();
        let t = along - arc;
        let sign = if arc as i64 % 2 == 0 { -1.0 } else { 1.0 };
        let curve = y0 + sign * swing * 2.0 * t * (1.0 - t);
        let slope = sign * swing * 2.0 * (1.0 - 2.0 * t) / span;
        if (y - curve).abs() / (1.0 + slope * slope).sqrt() <= 0.5 * width {
            white = true;
        }
    }
    Some(white)
}

/// The logo as `size × size` RGBA pixels, row by row from the top: white and black on the disc,
/// transparent off it, each pixel the average of `4 × 4` samples.
pub fn logo_rgba(size: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    let samples = (SUPERSAMPLE * SUPERSAMPLE) as f32;
    for row in 0..size {
        for column in 0..size {
            let (mut covered, mut lit) = (0.0_f32, 0.0_f32);
            for sy in 0..SUPERSAMPLE {
                for sx in 0..SUPERSAMPLE {
                    let x = (column as f32 + (sx as f32 + 0.5) / SUPERSAMPLE as f32) * VIEW
                        / size as f32;
                    let y =
                        (row as f32 + (sy as f32 + 0.5) / SUPERSAMPLE as f32) * VIEW / size as f32;
                    if let Some(white) = logo_white_at(x, y) {
                        covered += 1.0;
                        if white {
                            lit += 1.0;
                        }
                    }
                }
            }
            // The grey of the samples on the disc, and how much of the pixel the disc covers.
            let grey = if covered > 0.0 { lit / covered } else { 0.0 };
            let level = (grey * 255.0).round() as u8;
            pixels.extend_from_slice(&[
                level,
                level,
                level,
                (covered / samples * 255.0).round() as u8,
            ]);
        }
    }
    pixels
}

/// Gives every window the logo as its icon, once winit has made them: the windows are made after
/// `Startup`, so it tries each frame until there is one, then stops.
pub struct WindowIconPlugin;

impl Plugin for WindowIconPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, set_window_icon_system);
    }
}

/// Sets the icon on every window there is, the first frame there is one. Without winit (a
/// headless app) it does nothing.
pub fn set_window_icon_system(windows: Option<NonSend<WinitWindows>>, mut done: Local<bool>) {
    if *done {
        return;
    }
    let Some(windows) = windows else {
        return;
    };
    if windows.windows.is_empty() {
        return;
    }
    let icon = match winit::window::Icon::from_rgba(
        logo_rgba(WINDOW_ICON_PX),
        WINDOW_ICON_PX,
        WINDOW_ICON_PX,
    ) {
        Ok(icon) => icon,
        Err(error) => {
            bevy::log::warn!("window icon: {error}");
            *done = true;
            return;
        }
    };
    for window in windows.windows.values() {
        // The title bar's (Windows' small icon); on Windows, the taskbar and Alt-Tab draw the big
        // one, which winit sets apart.
        window.set_window_icon(Some(icon.clone()));
        #[cfg(target_os = "windows")]
        {
            use winit::platform::windows::WindowExtWindows;
            window.set_taskbar_icon(Some(icon.clone()));
        }
    }
    *done = true;
}

#[cfg(test)]
#[path = "../tst/icon_tests.rs"]
mod tests;
