//! The ground the stream and the creek run over: heights modelled in Blender, and read here.
//!
//! `tools/blender/stream.py` models `experiment_11`'s bed, banks, ledge, boulders and stones, and
//! `tools/blender/creek.py` `experiment_12`'s valley, and each looks at them from straight above. What
//! it sees is `assets/stream/ground.bin` or `assets/creek/ground.bin`: one height for each `2 cm` or
//! `2.5 cm` square, so nothing here overhangs. The water runs over the means of those heights over its
//! cells ([`Ground::over_cells`]), and the same means are drawn.
//!
//! The files are built into the program, so the water never lacks its bed. The pictures that colour it,
//! made from the same scene, are read when it is drawn ([`Skin`](super::setup::Skin)).
//!
//! # The file
//!
//! Little-endian: `GRND`, the squares along the water and across it (`u32` each), a square's side and
//! a height's step in metres (`f32` each), then a `u16` of steps for each square, along the stream from
//! the inlet, a row at a time from the right bank. The lowest place is `0`.

use std::sync::OnceLock;

/// How many bytes come before the heights.
const HEAD: usize = 20; // ALGORITHM CONSTANT: the file's layout

/// Heights over a rectangle, in even squares.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    nx: usize,
    ny: usize,
    side: f64,
    heights: Vec<f32>,
}

impl Ground {
    /// The stream's.
    pub fn stream() -> &'static Ground {
        static GROUND: OnceLock<Ground> = OnceLock::new();
        GROUND.get_or_init(|| {
            Ground::read(include_bytes!("../../../assets/stream/ground.bin"))
                .expect("the shipped ground reads, as a test holds")
        })
    }

    /// The creek's.
    pub fn creek() -> &'static Ground {
        static GROUND: OnceLock<Ground> = OnceLock::new();
        GROUND.get_or_init(|| {
            Ground::read(include_bytes!("../../../assets/creek/ground.bin"))
                .expect("the shipped ground reads, as a test holds")
        })
    }

    /// A ground from a file's `bytes`, or what is wrong with them.
    pub fn read(bytes: &[u8]) -> Result<Ground, String> {
        if bytes.len() < HEAD || &bytes[..4] != b"GRND" {
            return Err("not a ground file".to_string());
        }
        let four = |at: usize| [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]];
        let (nx, ny) = (u32::from_le_bytes(four(4)), u32::from_le_bytes(four(8)));
        let (side, step) = (f32::from_le_bytes(four(12)), f32::from_le_bytes(four(16)));
        let (nx, ny) = (nx as usize, ny as usize);
        let squares = nx.checked_mul(ny).filter(|&n| n > 0);
        if squares.and_then(|n| n.checked_mul(2)) != Some(bytes.len() - HEAD) {
            return Err(format!("{nx} by {ny} heights do not fill the file"));
        }
        if !(side.is_finite() && side > 0.0 && step.is_finite() && step > 0.0) {
            return Err(format!("squares of {side} m and steps of {step} m"));
        }
        let heights = bytes[HEAD..]
            .chunks_exact(2)
            .map(|b| f32::from(u16::from_le_bytes([b[0], b[1]])) * step)
            .collect();
        // To the micrometre: `0.02` in the file is not quite that as an `f32`.
        let side = (f64::from(side) * 1e6).round() / 1e6;
        Ok(Ground {
            nx,
            ny,
            side,
            heights,
        })
    }

    /// Its length along the water and its width across it, in metres.
    pub fn extent(&self) -> (f64, f64) {
        (self.nx as f64 * self.side, self.ny as f64 * self.side)
    }

    /// The mean height over each of `nx × ny` cells that share it out evenly, in metres, a row at a
    /// time from the right bank. A square that two cells share counts in each by its part there, so
    /// the ground's volume is the same on any grid.
    pub fn over_cells(&self, nx: usize, ny: usize) -> Vec<f64> {
        let (along, across) = (shares(self.nx, nx), shares(self.ny, ny));
        // First along each row of squares, then across those rows.
        let mut rows = Vec::with_capacity(nx * self.ny);
        for row in self.heights.chunks_exact(self.nx) {
            for (first, parts) in &along {
                let mean = parts.iter().zip(&row[*first..]);
                rows.push(mean.map(|(part, z)| part * f64::from(*z)).sum::<f64>());
            }
        }
        let mut cells = Vec::with_capacity(nx * ny);
        for (first, parts) in &across {
            for i in 0..nx {
                let mean = parts.iter().enumerate();
                cells.push(
                    mean.map(|(k, part)| part * rows[(first + k) * nx + i])
                        .sum(),
                );
            }
        }
        cells
    }
}

/// For each of `cells` even parts of a line of `squares`: the first square it touches, and what share
/// of the part lies in that square and in each after it.
fn shares(squares: usize, cells: usize) -> Vec<(usize, Vec<f64>)> {
    let each = squares as f64 / cells as f64;
    (0..cells)
        .map(|k| {
            let (from, to) = (k as f64 * each, (k + 1) as f64 * each);
            let first = (from as usize).min(squares - 1);
            let last = (to.ceil() as usize).clamp(first + 1, squares);
            let parts: Vec<f64> = (first..last)
                .map(|s| (to.min((s + 1) as f64) - from.max(s as f64)).max(0.0))
                .collect();
            let whole: f64 = parts.iter().sum();
            (first, parts.iter().map(|part| part / whole).collect())
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/ground_tests.rs"]
mod tests;
