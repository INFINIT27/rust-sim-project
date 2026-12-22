//! The preprocessed sky on disk, in `assets/sky/`: the stars as the shader reads them, and cube
//! maps as the GPU takes them. Written by `fetch-sky`, read at start-up. Little-endian throughout.
//!
//! **A star file** (`stars.bin`, `stars_elsewhere.bin`): a 32-byte header (`b"RGASTARS"`,
//! [`SKY_FILE_VERSION`], the cells along a face's edge, the number of stars, the flux scale, two
//! reserved words), then `6 · cells² + 1` offsets (the stars of cell `c` are
//! `offsets[c] .. offsets[c + 1]`, cells numbered by [`cube::cell_of`]), then the stars in cell
//! order, 16 bytes each ([`GpuStar`]).
//!
//! **A cube file** (`milkyway_8k.cube` and so on, `starglow.cube`): a 32-byte header (`b"RGASKYCB"`,
//! the version, the face's size, the mip levels, the layers (6 a cube), the format (`1`,
//! `RGB9_E5`), one reserved word), then the texels: each layer with its mip levels, largest first,
//! layer after layer (wgpu's default "layer-major" order, which Bevy uploads in).

use std::path::Path;

use bevy::math::DVec3;

use crate::sky::catalogue::CatalogueStar;
use crate::sky::constants::{
    FACES, SKY_FILE_VERSION, STAR_TEMPERATURE_STEP_K, STAR_V_OFFSET, STAR_V_STEPS,
};
use crate::sky::cube::cell_of;

/// A star file's first eight bytes: the format's mark, not tunable.
const STAR_MAGIC: &[u8; 8] = b"RGASTARS"; // ALGORITHM CONSTANT: sky star file format
/// A cube file's first eight bytes: the format's mark, not tunable.
const CUBE_MAGIC: &[u8; 8] = b"RGASKYCB"; // ALGORITHM CONSTANT: sky cube file format
/// A cube file's texel format code for `RGB9_E5`: the format's, not tunable.
const CUBE_FORMAT_RGB9E5: u32 = 1; // ALGORITHM CONSTANT: sky cube file format

/// One star as the shader reads it: 16 bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GpuStar {
    /// Unit direction, ICRS axes.
    pub direction: [f32; 3],
    /// V in the low 16 bits, as `(V + STAR_V_OFFSET) · STAR_V_STEPS`; the colour temperature in the
    /// high 16, in steps of [`STAR_TEMPERATURE_STEP_K`].
    pub packed: u32,
}

impl GpuStar {
    /// `star` packed.
    pub fn of(star: &CatalogueStar) -> Self {
        let v = ((star.v as f32 + STAR_V_OFFSET) * STAR_V_STEPS)
            .round()
            .clamp(0.0, 65535.0) as u32;
        let t = (star.temperature_k() as f32 / STAR_TEMPERATURE_STEP_K)
            .round()
            .clamp(0.0, 65535.0) as u32;
        let d = star.direction.as_vec3();
        Self {
            direction: d.to_array(),
            packed: v | (t << 16),
        }
    }

    /// The star's V magnitude.
    pub fn v(&self) -> f32 {
        (self.packed & 0xffff) as f32 / STAR_V_STEPS - STAR_V_OFFSET
    }

    /// The star's colour temperature, kelvin.
    pub fn temperature_k(&self) -> f32 {
        (self.packed >> 16) as f32 * STAR_TEMPERATURE_STEP_K
    }
}

/// The stars sorted into cells, as written to a star file.
#[derive(Clone, Debug, PartialEq)]
pub struct StarFile {
    /// Cells along a face's edge.
    pub cells: u32,
    /// The light of a star of V = 0 in the Milky Way map's units times steradians: a star of
    /// magnitude V gives `flux_scale · 10^(−0.4 V)`. Measured by `fetch-sky` (`sky::fetch`).
    pub flux_scale: f32,
    /// `6 · cells² + 1` offsets into `stars`.
    pub offsets: Vec<u32>,
    /// The stars, cell by cell.
    pub stars: Vec<GpuStar>,
}

impl StarFile {
    /// `stars` sorted into `cells × cells` cells a face.
    pub fn build(stars: &[CatalogueStar], cells: u32, flux_scale: f32) -> Self {
        let count = FACES * (cells as usize).pow(2);
        let mut keyed: Vec<(usize, GpuStar)> = stars
            .iter()
            .map(|star| (cell_of(star.direction, cells as usize), GpuStar::of(star)))
            .collect();
        keyed.sort_by_key(|&(cell, _)| cell);
        let mut offsets = vec![0u32; count + 1];
        for &(cell, _) in &keyed {
            offsets[cell + 1] += 1;
        }
        for c in 0..count {
            offsets[c + 1] += offsets[c];
        }
        Self {
            cells,
            flux_scale,
            offsets,
            stars: keyed.into_iter().map(|(_, star)| star).collect(),
        }
    }

    /// The stars of cell `cell`.
    pub fn cell(&self, cell: usize) -> &[GpuStar] {
        &self.stars[self.offsets[cell] as usize..self.offsets[cell + 1] as usize]
    }

    /// The direction of star `star`, as a double.
    pub fn direction(star: &GpuStar) -> DVec3 {
        DVec3::new(
            star.direction[0] as f64,
            star.direction[1] as f64,
            star.direction[2] as f64,
        )
    }

    /// The file's bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(32 + 4 * self.offsets.len() + 16 * self.stars.len());
        out.extend_from_slice(STAR_MAGIC);
        for word in [
            SKY_FILE_VERSION,
            self.cells,
            self.stars.len() as u32,
            self.flux_scale.to_bits(),
            0,
            0,
        ] {
            out.extend_from_slice(&word.to_le_bytes());
        }
        for offset in &self.offsets {
            out.extend_from_slice(&offset.to_le_bytes());
        }
        for star in &self.stars {
            for c in star.direction {
                out.extend_from_slice(&c.to_le_bytes());
            }
            out.extend_from_slice(&star.packed.to_le_bytes());
        }
        out
    }

    /// A star file from its bytes, or what is wrong with them.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let words = header(bytes, STAR_MAGIC, "star")?;
        let (cells, count, flux_scale) = (words[1], words[2] as usize, f32::from_bits(words[3]));
        let offsets_len = FACES * (cells as usize).pow(2) + 1;
        let expected = 32 + 4 * offsets_len + 16 * count;
        if bytes.len() != expected {
            return Err(format!(
                "the star file is {} bytes, not the {expected} its header says",
                bytes.len()
            ));
        }
        let all = le_words(&bytes[32..]);
        let offsets = all[..offsets_len].to_vec();
        let stars = all[offsets_len..]
            .chunks_exact(4)
            .map(|w| GpuStar {
                direction: [
                    f32::from_bits(w[0]),
                    f32::from_bits(w[1]),
                    f32::from_bits(w[2]),
                ],
                packed: w[3],
            })
            .collect();
        if offsets.last().copied() != Some(count as u32) {
            return Err("the star file's offsets do not end at its star count".to_owned());
        }
        Ok(Self {
            cells,
            flux_scale,
            offsets,
            stars,
        })
    }
}

/// A cube map (or several: `layers` is a multiple of 6) with its mip levels, as `RGB9_E5` texels.
#[derive(Clone, Debug, PartialEq)]
pub struct CubeFile {
    /// Texels along a face's edge, at the largest level.
    pub face_size: u32,
    /// Mip levels a face has.
    pub mips: u32,
    /// Faces: 6 for one cube map, 12 for two.
    pub layers: u32,
    /// The texels, layer-major.
    pub texels: Vec<u32>,
}

impl CubeFile {
    /// Texels in one layer with all its mip levels.
    pub fn layer_texels(face_size: u32, mips: u32) -> usize {
        (0..mips)
            .map(|m| ((face_size >> m).max(1) as usize).pow(2))
            .sum()
    }

    /// The file's bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Self::header_bytes(self.face_size, self.mips, self.layers);
        out.reserve(4 * self.texels.len());
        for texel in &self.texels {
            out.extend_from_slice(&texel.to_le_bytes());
        }
        out
    }

    /// A cube file from its bytes, or what is wrong with them.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let words = header(bytes, CUBE_MAGIC, "cube")?;
        let (face_size, mips, layers, format) = (words[1], words[2], words[3], words[4]);
        if format != CUBE_FORMAT_RGB9E5 {
            return Err(format!(
                "the cube file's texel format {format} is not RGB9_E5"
            ));
        }
        let expected = 32 + 4 * layers as usize * Self::layer_texels(face_size, mips);
        if bytes.len() != expected {
            return Err(format!(
                "the cube file is {} bytes, not the {expected} its header says",
                bytes.len()
            ));
        }
        Ok(Self {
            face_size,
            mips,
            layers,
            texels: le_words(&bytes[32..]),
        })
    }

    /// The 32-byte header of a cube file of `layers` faces `face_size` across with `mips` levels.
    pub fn header_bytes(face_size: u32, mips: u32, layers: u32) -> Vec<u8> {
        let mut out = CUBE_MAGIC.to_vec();
        for word in [
            SKY_FILE_VERSION,
            face_size,
            mips,
            layers,
            CUBE_FORMAT_RGB9E5,
            0,
        ] {
            out.extend_from_slice(&word.to_le_bytes());
        }
        out
    }

    /// The texels as the bytes the GPU takes.
    pub fn texel_bytes(&self) -> Vec<u8> {
        self.texels.iter().flat_map(|t| t.to_le_bytes()).collect()
    }
}

/// The six words after a sky file's magic, checked: the magic and the version.
fn header(bytes: &[u8], magic: &[u8; 8], what: &str) -> Result<[u32; 6], String> {
    if bytes.len() < 32 || &bytes[..8] != magic {
        return Err(format!("not a sky {what} file"));
    }
    let words = le_words(&bytes[8..32]);
    if words[0] != SKY_FILE_VERSION {
        return Err(format!(
            "the sky {what} file is version {}, not {SKY_FILE_VERSION}: run `cargo run --release --bin fetch-sky` again",
            words[0]
        ));
    }
    Ok([words[0], words[1], words[2], words[3], words[4], words[5]])
}

/// Little-endian 32-bit words.
fn le_words(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

/// Read a sky file of either kind with `parse`, naming the file in an error.
pub fn read<T>(path: &Path, parse: impl Fn(&[u8]) -> Result<T, String>) -> Result<T, String> {
    let bytes =
        std::fs::read(path).map_err(|error| format!("reading {}: {error}", path.display()))?;
    parse(&bytes).map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(test)]
#[path = "../../tst/sky/files_tests.rs"]
mod tests;
