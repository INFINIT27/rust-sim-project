//! What the fluid view needs from any fluid experiment: [`FluidSetup`].
//!
//! Each experiment builds its own grid and bed ([`super::stream`], [`super::creek`]); the view in
//! `render::stream` steps and draws any of them the same way, from this.

use std::path::PathBuf;

use crate::fluid::jet::Brink;
use crate::fluid::shallow_water::ShallowWater;

/// Pictures of a bed from straight above, each over the whole of it: along the stream from left to
/// right, the right bank at the bottom. Only for the eye: the water runs over the cells' heights.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skin {
    /// The file of its colours.
    pub colours: PathBuf,
    /// The file of its grain finer than the cells, as a normal map (`x` down the stream, `y` across
    /// it, `z` out of the bed).
    pub slopes: PathBuf,
}

impl Skin {
    /// The pictures of the ground in `assets/<name>`, by Bevy's rule for its root (`BEVY_ASSET_ROOT`,
    /// else the crate's own folder).
    pub fn of(name: &str) -> Skin {
        let root = std::env::var_os("BEVY_ASSET_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
        let folder = root.join("assets").join(name);
        Skin {
            colours: folder.join("ground.jpg"),
            slopes: folder.join("ground_slopes.jpg"),
        }
    }
}

/// A fluid experiment ready to run and draw.
#[derive(Clone, Debug)]
pub struct FluidSetup {
    /// The water and its bed.
    pub water: ShallowWater,
    /// The cliff its water falls from through the air, if it has one. The GPU flies the fall; on the
    /// CPU the water runs down the face.
    pub brink: Option<Brink>,
    /// The pictures laid over the bed: they show what is finer than its cells.
    pub skin: Skin,
    /// How deep the water is where it hides all but `1/e` of what it could of its bed, in metres; `0` to
    /// draw it as hiding as much at any depth.
    pub clear_m: f64,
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
