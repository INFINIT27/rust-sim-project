//! What the fluid view needs from any fluid experiment: [`FluidSetup`].
//!
//! Each experiment builds its own grid and bed ([`super::stream`], [`super::creek`]); the view in
//! `render::stream` steps and draws any of them the same way, from this.

use crate::fluid::jet::Brink;
use crate::fluid::shallow_water::ShallowWater;

/// A fluid experiment ready to run and draw.
#[derive(Clone, Debug)]
pub struct FluidSetup {
    /// The water and its bed.
    pub water: ShallowWater,
    /// The cliff its water falls from through the air, if it has one. The GPU flies the fall; on the
    /// CPU the water runs down the face.
    pub brink: Option<Brink>,
    /// The bed's colour at each cell, linear RGBA, row by row as the cells are.
    pub bed_colours: Vec<[f32; 4]>,
    /// Whether to draw banks beyond the south and north walls: a channel whose banks are its walls,
    /// as the stream's are. A valley whose banks are its terrain draws none.
    pub banks: bool,
    /// Where across the west side the water comes in, `(from, to)` in metres: where new tracers
    /// start.
    pub inlet: (f64, f64),
    /// Where the camera starts, in the solver's metres `(x, y, z)`.
    pub eye: [f64; 3],
    /// What it looks at, in the solver's metres.
    pub target: [f64; 3],
    /// How many tracers ride the water.
    pub tracers: usize,
    /// How much faster than real time the water runs at the start.
    pub time_scale: f64,
    /// The free-fly camera's speed, `m/s`.
    pub camera_speed_m_s: f32,
}

/// The cell side to run a grid of `length × width` metres at, asked for at `cell`, so that it has
/// at most `max_cells` cells: `cell`, or the smallest side that keeps under the limit.
pub fn cell_within(cell: f64, length: f64, width: f64, max_cells: usize) -> f64 {
    let cells = (length / cell).round() * (width / cell).round();
    if cells <= max_cells as f64 {
        return cell;
    }
    (length * width / max_cells as f64).sqrt() * 1.001
}

/// Interpolate linear colours `a` to `b` by `t` (clamped to `0..1`).
pub fn mix_colour(a: [f32; 4], b: [f32; 4], t: f64) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0) as f32;
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}
