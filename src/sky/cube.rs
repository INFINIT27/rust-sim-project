//! Cube maps of the sky: which face and texel a direction falls on, the cells the stars are sorted
//! into, the shared-exponent texel format, and building a cube map with every mip level.
//!
//! **Faces** follow the GPU's own cube sampling, so a texel written here is the one the shader's
//! `textureSample` on a `texture_cube` reads: the Vulkan specification's "Cube Map Face Selection"
//! table (WebGPU and wgpu use the same layout). The face is the direction's largest component;
//! faces `0`–`5` are `+x, −x, +y, −y, +z, −z`; on each, `(s_c, t_c, r_c)` are
//! `(−z, −y, x), (z, −y, x), (x, z, y), (x, −z, y), (x, −y, z), (−x, −y, z)`, and the texel
//! coordinates are `u = ½ (s_c/|r_c| + 1)`, `v = ½ (t_c/|r_c| + 1)`, rows top to bottom.
//! `tst/sky/cube_gpu_tests.rs` samples a cube map on the GPU to hold this to the hardware.
//!
//! **Cells** for the stars divide each face evenly in *angle*, not in `s_c/|r_c|`: the index along
//! an axis is `atan(s_c/|r_c|) / (π/4)`, so the cells are nearly the same size all over the sky
//! (within a factor `√2` from a face's centre to its corner).
//!
//! **Texels** are `RGB9_E5` (OpenGL `EXT_texture_shared_exponent`, rev. 1.0, 2008: `N = 9`,
//! `B = 15`, `Emax = 31`): three 9-bit mantissas and one 5-bit exponent, red in bits 0–8, green
//! 9–17, blue 18–26, the exponent 27–31. Four bytes a texel for linear light of any brightness,
//! which wgpu samples and filters as `Rgb9e5Ufloat`.

use bevy::math::DVec3;

/// The face, and the texel coordinates `(u, v)` in `[0, 1]` on it, that direction `d` (any length
/// but zero) falls on.
pub fn face_uv(d: DVec3) -> (usize, f64, f64) {
    let (face, sc, tc, rc) = face_axes(d);
    (face, 0.5 * (sc / rc + 1.0), 0.5 * (tc / rc + 1.0))
}

/// The face and `(s_c, t_c, |r_c|)` of direction `d`.
fn face_axes(d: DVec3) -> (usize, f64, f64, f64) {
    let a = d.abs();
    if a.x >= a.y && a.x >= a.z {
        if d.x >= 0.0 {
            (0, -d.z, -d.y, a.x)
        } else {
            (1, d.z, -d.y, a.x)
        }
    } else if a.y >= a.z {
        if d.y >= 0.0 {
            (2, d.x, d.z, a.y)
        } else {
            (3, d.x, -d.z, a.y)
        }
    } else if d.z >= 0.0 {
        (4, d.x, -d.y, a.z)
    } else {
        (5, -d.x, -d.y, a.z)
    }
}

/// The unit direction through texel coordinates `(u, v)` of `face`: the inverse of [`face_uv`].
pub fn direction(face: usize, u: f64, v: f64) -> DVec3 {
    let (s, t) = (2.0 * u - 1.0, 2.0 * v - 1.0);
    let d = match face {
        0 => DVec3::new(1.0, -t, -s),
        1 => DVec3::new(-1.0, -t, s),
        2 => DVec3::new(s, 1.0, t),
        3 => DVec3::new(s, -1.0, -t),
        4 => DVec3::new(s, -t, 1.0),
        _ => DVec3::new(-s, -t, -1.0),
    };
    d.normalize()
}

/// The solid angle of the texel of a face `size` texels across whose centre is at `(u, v)`,
/// steradians: `dΩ = ds dt / (1 + s² + t²)^{3/2}` with `s = 2u − 1`, `t = 2v − 1` (the area
/// element of the unit sphere seen through the plane `r_c = 1`), at the centre, times the texel's
/// `(2/size)²`.
pub fn texel_solid_angle(size: usize, u: f64, v: f64) -> f64 {
    let (s, t) = (2.0 * u - 1.0, 2.0 * v - 1.0);
    let step = 2.0 / size as f64;
    step * step / (1.0 + s * s + t * t).powf(1.5)
}

/// The cell, of `cells × cells` on each face, that direction `d` falls in: `face · cells² + row ·
/// cells + column`, the face divided evenly in angle.
pub fn cell_of(d: DVec3, cells: usize) -> usize {
    let (face, sc, tc, rc) = face_axes(d);
    let index = |x: f64| {
        let a = (x / rc).atan() / std::f64::consts::FRAC_PI_4; // −1 to 1
        (((a + 1.0) * 0.5 * cells as f64) as usize).min(cells - 1)
    };
    face * cells * cells + index(tc) * cells + index(sc)
}

/// The angular width of a cell at a face's centre, radians: `(π/2) / cells`.
pub fn cell_width_rad(cells: usize) -> f64 {
    std::f64::consts::FRAC_PI_2 / cells as f64
}

/// Mantissa bits of `RGB9_E5`: the format's, not tunable; another value is another format.
const RGB9E5_N: i32 = 9; // ALGORITHM CONSTANT: EXT_texture_shared_exponent RGB9_E5
/// Exponent bias of `RGB9_E5`: the format's, not tunable.
const RGB9E5_B: i32 = 15; // ALGORITHM CONSTANT: EXT_texture_shared_exponent RGB9_E5
/// Largest biased exponent of `RGB9_E5`: the format's, not tunable.
const RGB9E5_EMAX: i32 = 31; // ALGORITHM CONSTANT: EXT_texture_shared_exponent RGB9_E5

/// The largest value `RGB9_E5` holds: `(2^N − 1)/2^N · 2^(Emax − B)`.
pub fn rgb9e5_max() -> f32 {
    ((1 << RGB9E5_N) - 1) as f32 / (1 << RGB9E5_N) as f32 * 2f32.powi(RGB9E5_EMAX - RGB9E5_B)
}

/// `rgb` packed as `RGB9_E5`, by the extension's algorithm: clamp each channel to
/// `[0, sharedexp_max]` (NaN to 0); `exp_shared_p = max(−B − 1, ⌊log₂ max_c⌋) + 1 + B`; one more
/// if the largest mantissa `⌊max_c / 2^(exp − B − N) + ½⌋` came out as `2^N`; then each mantissa
/// rounded the same way.
pub fn encode_rgb9e5(rgb: [f32; 3]) -> u32 {
    let max_value = rgb9e5_max();
    let clamped = rgb.map(|c| {
        if c.is_nan() {
            0.0
        } else {
            c.clamp(0.0, max_value)
        }
    });
    let max_c = clamped[0].max(clamped[1]).max(clamped[2]);
    let log2 = if max_c > 0.0 {
        max_c.log2().floor() as i32
    } else {
        -RGB9E5_B - 1
    };
    let mut exp_shared = log2.max(-RGB9E5_B - 1) + 1 + RGB9E5_B;
    let scale = |exp: i32| 2f32.powi(exp - RGB9E5_B - RGB9E5_N);
    let max_s = (max_c / scale(exp_shared) + 0.5).floor() as i32;
    if max_s == 1 << RGB9E5_N {
        exp_shared += 1;
    }
    let s = scale(exp_shared);
    let [r, g, b] = clamped.map(|c| ((c / s + 0.5).floor() as u32).min((1 << RGB9E5_N) - 1));
    r | (g << 9) | (b << 18) | ((exp_shared as u32) << 27)
}

/// The linear `rgb` of an `RGB9_E5` texel: each mantissa times `2^(exp − B − N)`.
pub fn decode_rgb9e5(texel: u32) -> [f32; 3] {
    let exp = (texel >> 27) as i32;
    let scale = 2f32.powi(exp - RGB9E5_B - RGB9E5_N);
    [
        (texel & 0x1ff) as f32 * scale,
        ((texel >> 9) & 0x1ff) as f32 * scale,
        ((texel >> 18) & 0x1ff) as f32 * scale,
    ]
}

/// How many mip levels a face `size` texels across has, down to `1 × 1`.
pub fn mip_count(size: usize) -> usize {
    (usize::BITS - size.max(1).leading_zeros()) as usize
}

/// One face's next mip level: each texel the mean of the four it covers.
pub fn downsample(face: &[[f32; 3]], size: usize) -> Vec<[f32; 3]> {
    let half = (size / 2).max(1);
    let mut out = vec![[0.0f32; 3]; half * half];
    for y in 0..half {
        for x in 0..half {
            let mut sum = [0.0f32; 3];
            for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let (sy, sx) = ((2 * y + dy).min(size - 1), (2 * x + dx).min(size - 1));
                let texel = face[sy * size + sx];
                for c in 0..3 {
                    sum[c] += texel[c];
                }
            }
            out[y * half + x] = sum.map(|c| 0.25 * c);
        }
    }
    out
}

/// One face, `size × size`, as `RGB9_E5` texels with every mip level after it, largest first: the
/// order a layer has in wgpu's default (layer-major) upload, which Bevy uses.
pub fn face_with_mips(mut level: Vec<[f32; 3]>, size: usize) -> Vec<u32> {
    let mut out = Vec::with_capacity(size * size * 4 / 3 + 1);
    let mut current = size;
    loop {
        out.extend(level.iter().map(|&texel| encode_rgb9e5(texel)));
        if current == 1 {
            break;
        }
        level = downsample(&level, current);
        current /= 2;
    }
    out
}

/// One face of a cube map `size` texels across, each texel the mean of `supersample²` samples of
/// `sky` (linear RGB of a unit direction) spread evenly over it.
pub fn render_face(
    face: usize,
    size: usize,
    supersample: usize,
    sky: impl Fn(DVec3) -> [f32; 3] + Sync,
) -> Vec<[f32; 3]> {
    let n = supersample.max(1);
    let weight = 1.0 / (n * n) as f32;
    let row = |y: usize| {
        (0..size)
            .map(|x| {
                let mut sum = [0.0f32; 3];
                for j in 0..n {
                    for i in 0..n {
                        let u = (x as f64 + (i as f64 + 0.5) / n as f64) / size as f64;
                        let v = (y as f64 + (j as f64 + 0.5) / n as f64) / size as f64;
                        let colour = sky(direction(face, u, v));
                        for c in 0..3 {
                            sum[c] += colour[c];
                        }
                    }
                }
                sum.map(|c| c * weight)
            })
            .collect::<Vec<_>>()
    };
    // Rows in parallel: a 4096² face is 16 million texels, each several samples.
    std::thread::scope(|scope| {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let chunk = size.div_ceil(threads);
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                let row = &row;
                scope.spawn(move || {
                    let start = t * chunk;
                    let end = ((t + 1) * chunk).min(size);
                    (start..end).flat_map(row).collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("a face-rendering thread panicked"))
            .collect()
    })
}

#[cfg(test)]
#[path = "../../tst/sky/cube_tests.rs"]
mod tests;
