//! What `fetch-sky` does: download the sources, measure how bright a star is in the map's units,
//! and write the files `assets/sky/` holds.
//!
//! 1. **Download** ([`SOURCES`]) with the system's `curl`, each file to `name.part` and renamed
//!    once whole, so a file that is there is complete and is not fetched again. Into
//!    `assets/sky/download/`, kept for the next run.
//! 2. **Read the catalogues** and merge them ([`crate::sky::catalogue`]); shuffle a copy for the
//!    wormhole's far side.
//! 3. **Calibrate** ([`calibrate`]): NASA's bright-star layer (`hiptyc_2020_4k.exr`) holds the same
//!    Hipparcos and Tycho-2 stars, drawn into the map's units. Comparing the map's light with
//!    `Σ 10^(−0.4 V)` patch by patch, fitted per range of magnitudes, gives the scale between a
//!    magnitude and the map; the points are drawn at the faintest range's, where they meet the
//!    Gaia field the Milky Way map is made of ([`Calibration::flux_scale`]).
//! 4. **The Milky Way cube maps** ([`DETAILS`]): the plate carrée resampled onto a cube map a
//!    quarter of its width across, four samples a texel, with every mip level.
//! 5. **The star glow** ([`star_glow`]): the same stars splatted onto a small cube map (and a second
//!    for the shuffled ones), which the shader reads where a pixel's footprint grows too big for
//!    points (deep in the lens, by the shadow).
//! 6. **The star files** ([`crate::sky::files::StarFile`]).

use std::f64::consts::FRAC_PI_4;
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use bevy::math::DVec3;

use crate::sky::catalogue::{
    merge, read_hipparcos, read_tycho2, shuffled, star_colour, CatalogueStar,
};
use crate::sky::constants::{
    BRIGHT_STARS_FILE, CALIBRATION_BRIGHT_STAR_CLEARANCE_DEG, CALIBRATION_BRIGHT_V,
    CALIBRATION_MIN_PATCHES, CALIBRATION_PATCHES_PER_FACE_EDGE, DETAILS, ELSEWHERE_SEED, FACES,
    HEASARC_TABLES_URL, HIPPARCOS_FILE, LUMINANCE, MILKYWAY_SUPERSAMPLE, NASA_STAR_MAPS_URL,
    SKY_DIR_NAME, STARGLOW_FACE_TEXELS, STARGLOW_FILE, STARS_ELSEWHERE_FILE, STARS_FILE,
    STAR_CELLS_PER_FACE_EDGE, TYCHO2_FILE,
};
use crate::sky::cube::{
    cell_of, direction, face_uv, face_with_mips, mip_count, render_face, texel_solid_angle,
};
use crate::sky::files::{CubeFile, StarFile};
use crate::sky::frame::{equatorial, ra_dec};
use crate::sky::milkyway_file;

/// A Milky Way detail level: its name, NASA's file, and the cube map's face size (a quarter of the
/// map's width, so a texel at a face's centre is as wide as one of the map's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detail {
    /// `4k`, `8k` or `16k`.
    pub name: &'static str,
    /// NASA's file.
    pub source: &'static str,
    /// Its size as NASA's page gives it, MB, for the messages.
    pub source_mb: f64,
    /// The cube map's face size, texels.
    pub face: u32,
}

/// The detail level called `name`.
pub fn detail(name: &str) -> Option<Detail> {
    DETAILS.iter().copied().find(|d| d.name == name)
}

/// What to fetch and make.
#[derive(Clone, Debug)]
pub struct FetchOptions {
    /// The project's root (`assets/sky/` is under it).
    pub root: PathBuf,
    /// The Milky Way detail levels to make.
    pub details: Vec<Detail>,
}

/// `assets/sky/` under `root`.
pub fn sky_dir(root: &Path) -> PathBuf {
    root.join("assets").join(SKY_DIR_NAME)
}

/// Download `url` to `dir/name` unless it is already there, through `curl`: to `name.part`, then
/// renamed, so a file that is there is whole.
pub fn download(url: &str, dir: &Path, name: &str) -> Result<PathBuf, String> {
    let target = dir.join(name);
    if target.is_file() {
        println!("  have {name}");
        return Ok(target);
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("making {}: {e}", dir.display()))?;
    let part = dir.join(format!("{name}.part"));
    println!("  downloading {url}");
    let status = Command::new("curl")
        .args(["--location", "--fail", "--progress-bar", "--output"])
        .arg(&part)
        .arg(url)
        .status()
        .map_err(|e| format!("running curl (is it installed?): {e}"))?;
    if !status.success() {
        return Err(format!("curl could not download {url} ({status})"));
    }
    std::fs::rename(&part, &target).map_err(|e| format!("renaming {}: {e}", part.display()))?;
    Ok(target)
}

/// A plate carrée map of the sky as NASA draws it: "centered at 0h right ascension, and r.a.
/// increases to the left", north at the top, linear RGB.
pub struct Equirect {
    /// Pixels across.
    pub width: usize,
    /// Pixels down.
    pub height: usize,
    /// Linear RGB, rows from the top, as half floats.
    pub pixels: Vec<[exr::prelude::f16; 3]>,
}

impl Equirect {
    /// Read the first RGB layer of an OpenEXR file.
    pub fn read(path: &Path) -> Result<Self, String> {
        use exr::prelude::*;
        let image = read_first_rgba_layer_from_file(
            path,
            |resolution, _| Equirect {
                width: resolution.width(),
                height: resolution.height(),
                pixels: vec![[f16::ZERO; 3]; resolution.width() * resolution.height()],
            },
            |map: &mut Equirect, position: Vec2<usize>, (r, g, b, _a): (f16, f16, f16, f16)| {
                map.pixels[position.y() * map.width + position.x()] = [r, g, b];
            },
        )
        .map_err(|e| format!("reading {}: {e}", path.display()))?;
        Ok(image.layer_data.channel_data.pixels)
    }

    /// The pixel coordinates, continuous, of direction `d` (ICRS): column `0` at the left edge.
    pub fn pixel_of(&self, d: DVec3) -> (f64, f64) {
        let (ra, dec) = ra_dec(d);
        let x = (180.0 - ra).rem_euclid(360.0) / 360.0 * self.width as f64;
        let y = (90.0 - dec) / 180.0 * self.height as f64;
        (x, y)
    }

    /// The pixel at column `x` (wrapping round) and row `y` (clamped), as `f32`.
    pub fn at(&self, x: i64, y: i64) -> [f32; 3] {
        let x = x.rem_euclid(self.width as i64) as usize;
        let y = y.clamp(0, self.height as i64 - 1) as usize;
        self.pixels[y * self.width + x].map(f32::from)
    }

    /// The map in direction `d`, bilinear between the four nearest pixels.
    pub fn sample(&self, d: DVec3) -> [f32; 3] {
        let (x, y) = self.pixel_of(d);
        let (fx, fy) = (x - 0.5, y - 0.5);
        let (x0, y0) = (fx.floor() as i64, fy.floor() as i64);
        let (tx, ty) = ((fx - x0 as f64) as f32, (fy - y0 as f64) as f32);
        let mut out = [0.0f32; 3];
        for (dx, dy, w) in [
            (0, 0, (1.0 - tx) * (1.0 - ty)),
            (1, 0, tx * (1.0 - ty)),
            (0, 1, (1.0 - tx) * ty),
            (1, 1, tx * ty),
        ] {
            let p = self.at(x0 + dx, y0 + dy);
            for c in 0..3 {
                out[c] += w * p[c];
            }
        }
        out
    }

    /// The solid angle of a pixel in row `y`, steradians: `(2π/W)(π/H) cos δ`.
    pub fn pixel_solid_angle(&self, y: usize) -> f64 {
        let dec = (90.0 - (y as f64 + 0.5) / self.height as f64 * 180.0).to_radians();
        std::f64::consts::TAU / self.width as f64 * std::f64::consts::PI / self.height as f64
            * dec.cos()
    }
}

/// The calibration: how bright a star is in the map's units.
#[derive(Clone, Copy, Debug)]
pub struct Calibration {
    /// The light of a star of V = 0, map luminance times steradians: the median over the patches
    /// of the map's light over `Σ 10^(−0.4 V)` of the stars in them. Dominated by each patch's
    /// brightest stars.
    pub overall_scale: f64,
    /// The scale of each range of magnitudes on its own, fitted together over every patch by
    /// least squares (each patch weighted by its starlight): stars of V 10–11.5, where the points
    /// meet the Gaia field; V 8–10; and brighter. If the map follows Pogson's scale, the three
    /// agree with each other and with [`Calibration::overall_scale`].
    ///
    /// NASA's map does not: measured 2026-12-21, `3.93e-5`, `1.09e-4` and `1.87e-4` (overall
    /// `1.16e-4`): the map draws brighter stars relatively brighter than Pogson's scale, a choice
    /// for a picture. See [`Calibration::flux_scale`].
    pub by_range: [f64; 3],
    /// How many patches were used.
    pub patches: usize,
}

impl Calibration {
    /// The scale the points are drawn with: the faintest range's ([`Calibration::by_range`]`[0]`),
    /// where the points hand over to the Gaia stars of the Milky Way map, so the two meet without
    /// a step; brighter stars then keep Pogson's contrast with them (`10^(−0.4 ΔV)`), the real
    /// sky's, rather than the map's. The overall median if the faint range could not be fitted.
    pub fn flux_scale(&self) -> f64 {
        if self.by_range[0] > 0.0 && self.by_range[0].is_finite() {
            self.by_range[0]
        } else {
            self.overall_scale
        }
    }
}

/// The median of `values` (sorted in place), `None` if there are fewer than
/// [`CALIBRATION_MIN_PATCHES`].
fn median(values: &mut [f64]) -> Option<f64> {
    if values.len() < CALIBRATION_MIN_PATCHES {
        return None;
    }
    values.sort_by(f64::total_cmp);
    Some(values[values.len() / 2])
}

/// The `x` that best fits `rows · x = targets` in least squares, each row and target divided by
/// its weight: the 3 × 3 normal equations, solved by Cramer's rule. A component no row uses is 0.
fn least_squares(rows: &[[f64; 3]], targets: &[f64], weights: &[f64]) -> [f64; 3] {
    let mut a = [[0.0f64; 3]; 3];
    let mut b = [0.0f64; 3];
    for ((row, &target), &weight) in rows.iter().zip(targets).zip(weights) {
        let w = 1.0 / (weight * weight);
        for i in 0..3 {
            b[i] += w * row[i] * target;
            for j in 0..3 {
                a[i][j] += w * row[i] * row[j];
            }
        }
    }
    // A range with no stars anywhere has nothing to fit: its row and column are zero, so give it
    // a 1 on the diagonal, and it comes out 0.
    for (i, row) in a.iter_mut().enumerate() {
        if row[i] == 0.0 {
            row[i] = 1.0;
        }
    }
    let det = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let whole = det(a);
    std::array::from_fn(|k| {
        let mut m = a;
        for i in 0..3 {
            m[i][k] = b[i];
        }
        det(m) / whole
    })
}

/// Measure the map's scale on `stars` drawn into `map` (NASA's bright-star layer).
///
/// The sky is cut into patches, the cells of [`CALIBRATION_PATCHES_PER_FACE_EDGE`] a cube face's
/// edge. In each, the map's light is the luminance ([`LUMINANCE`]) of every pixel whose centre is
/// in it times the pixel's solid angle, and the stars' is `Σ 10^(−0.4 V)` of the catalogue stars in
/// it. Their ratio is the scale, if the map draws stars on Pogson's scale; the median over the
/// patches ignores the few where a star's light spills over a patch's edge. Patches within
/// [`CALIBRATION_BRIGHT_STAR_CLEARANCE_DEG`] of a star brighter than [`CALIBRATION_BRIGHT_V`] are
/// left out, since a renderer may compress the brightest stars and give them halos.
///
/// Stars cannot be measured one at a time: at the 4k map's 5.3′ pixels, a few pixels round any
/// star of V 9–11 hold several others.
pub fn calibrate(map: &Equirect, stars: &[CatalogueStar]) -> Result<Calibration, String> {
    let cells = CALIBRATION_PATCHES_PER_FACE_EDGE;
    let count = FACES * cells * cells;
    let mut light = vec![0.0f64; count];
    for y in 0..map.height {
        let solid_angle = map.pixel_solid_angle(y);
        let dec = 90.0 - (y as f64 + 0.5) / map.height as f64 * 180.0;
        for x in 0..map.width {
            let ra = 180.0 - (x as f64 + 0.5) / map.width as f64 * 360.0;
            let p = map.at(x as i64, y as i64);
            let luminance =
                (LUMINANCE[0] * p[0] + LUMINANCE[1] * p[1] + LUMINANCE[2] * p[2]) as f64;
            light[cell_of(equatorial(ra, dec), cells)] += luminance * solid_angle;
        }
    }
    // Each patch's starlight, by range: V 10–11.5, 8–10, brighter.
    let mut ranges = vec![[0.0f64; 3]; count];
    for star in stars {
        let cell = cell_of(star.direction, cells);
        let range = if star.v >= 10.0 {
            0
        } else if star.v >= 8.0 {
            1
        } else {
            2
        };
        ranges[cell][range] += 10f64.powf(-0.4 * star.v);
    }
    let bright: Vec<DVec3> = stars
        .iter()
        .filter(|star| star.v < CALIBRATION_BRIGHT_V)
        .map(|star| star.direction)
        .collect();
    let clearance = CALIBRATION_BRIGHT_STAR_CLEARANCE_DEG.to_radians();
    let (mut ratios, mut rows, mut targets, mut weights) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for face in 0..FACES {
        for row in 0..cells {
            for column in 0..cells {
                let cell = face * cells * cells + row * cells + column;
                let starlight: f64 = ranges[cell].iter().sum();
                if starlight <= 0.0 {
                    continue;
                }
                // The patch's centre, from its place on the face (evenly in angle).
                let angle = |i: usize| ((i as f64 + 0.5) / cells as f64 * 2.0 - 1.0) * FRAC_PI_4;
                let centre = direction(
                    face,
                    0.5 * (angle(column).tan() + 1.0),
                    0.5 * (angle(row).tan() + 1.0),
                );
                if bright.iter().any(|b| b.angle_between(centre) < clearance) {
                    continue;
                }
                ratios.push(light[cell] / starlight);
                rows.push(ranges[cell]);
                targets.push(light[cell]);
                weights.push(starlight);
            }
        }
    }
    let patches = ratios.len();
    let overall_scale = median(&mut ratios).ok_or_else(|| {
        format!("only {patches} patches of sky could be measured in the bright-star map")
    })?;
    if overall_scale <= 0.0 {
        return Err(
            "the bright-star map holds no light where the stars are: is it the right file, the \
             right way round?"
                .to_owned(),
        );
    }
    Ok(Calibration {
        overall_scale,
        by_range: least_squares(&rows, &targets, &weights),
        patches,
    })
}

/// The stars as a glow on cube maps `face` texels across: each star's light `flux_scale ·
/// 10^(−0.4 V)` in its colour ([`star_colour`]), shared between the four texels nearest it on its
/// face and divided by each texel's solid angle, so the map holds radiance and averaging it over
/// any patch of sky gives back the light of the stars in that patch.
pub fn star_glow(stars: &[CatalogueStar], flux_scale: f64, face: usize) -> Vec<Vec<[f32; 3]>> {
    let mut faces = vec![vec![[0.0f32; 3]; face * face]; FACES];
    for star in stars {
        let (f, u, v) = face_uv(star.direction);
        let (x, y) = (u * face as f64 - 0.5, v * face as f64 - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (tx, ty) = (x - x0, y - y0);
        let light = flux_scale * 10f64.powf(-0.4 * star.v);
        let colour = star_colour(star.temperature_k() as f32);
        for (dx, dy, w) in [
            (0.0, 0.0, (1.0 - tx) * (1.0 - ty)),
            (1.0, 0.0, tx * (1.0 - ty)),
            (0.0, 1.0, (1.0 - tx) * ty),
            (1.0, 1.0, tx * ty),
        ] {
            let px = ((x0 + dx).max(0.0) as usize).min(face - 1);
            let py = ((y0 + dy).max(0.0) as usize).min(face - 1);
            let u = (px as f64 + 0.5) / face as f64;
            let v = (py as f64 + 0.5) / face as f64;
            let radiance = (light * w / texel_solid_angle(face, u, v)) as f32;
            let texel = &mut faces[f][py * face + px];
            for c in 0..3 {
                texel[c] += radiance * colour[c];
            }
        }
    }
    faces
}

/// Write a cube file face by face (`faces` makes each face's largest level), so a 16k map is never
/// whole in memory.
pub fn write_cube(
    path: &Path,
    face_size: u32,
    layers: u32,
    mut faces: impl FnMut(usize) -> Vec<[f32; 3]>,
) -> Result<(), String> {
    let mips = mip_count(face_size as usize) as u32;
    let part = path.with_extension("part");
    let file =
        std::fs::File::create(&part).map_err(|e| format!("making {}: {e}", part.display()))?;
    let mut out = std::io::BufWriter::new(file);
    let mut write = |bytes: &[u8]| {
        out.write_all(bytes)
            .map_err(|e| format!("writing {}: {e}", part.display()))
    };
    write(&CubeFile::header_bytes(face_size, mips, layers))?;
    for layer in 0..layers as usize {
        let texels = face_with_mips(faces(layer), face_size as usize);
        debug_assert_eq!(texels.len(), CubeFile::layer_texels(face_size, mips));
        let bytes: Vec<u8> = texels.iter().flat_map(|t| t.to_le_bytes()).collect();
        write(&bytes)?;
    }
    drop(write);
    out.flush()
        .map_err(|e| format!("writing {}: {e}", part.display()))?;
    drop(out);
    std::fs::rename(&part, path).map_err(|e| format!("renaming {}: {e}", part.display()))
}

/// Write `bytes` to `path` through a `.part` file.
fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let part = path.with_extension("part");
    std::fs::write(&part, bytes).map_err(|e| format!("writing {}: {e}", part.display()))?;
    std::fs::rename(&part, path).map_err(|e| format!("renaming {}: {e}", part.display()))
}

/// Read a gzipped table with `read`.
fn read_gzipped<T>(
    path: &Path,
    read: impl FnOnce(BufReader<flate2::read::GzDecoder<std::fs::File>>) -> Result<T, String>,
) -> Result<T, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("opening {}: {e}", path.display()))?;
    read(BufReader::with_capacity(
        1 << 20,
        flate2::read::GzDecoder::new(file),
    ))
    .map_err(|e| format!("{}: {e}", path.display()))
}

/// Everything, as [`fetch`]'s module documentation lists it.
pub fn fetch(options: &FetchOptions) -> Result<(), String> {
    let sky = sky_dir(&options.root);
    let downloads = sky.join("download");
    println!("Downloading into {}", downloads.display());
    let hipparcos = download(
        &format!("{HEASARC_TABLES_URL}/{HIPPARCOS_FILE}"),
        &downloads,
        HIPPARCOS_FILE,
    )?;
    let tycho2 = download(
        &format!("{HEASARC_TABLES_URL}/{TYCHO2_FILE}"),
        &downloads,
        TYCHO2_FILE,
    )?;
    let bright = download(
        &format!("{NASA_STAR_MAPS_URL}/{BRIGHT_STARS_FILE}"),
        &downloads,
        BRIGHT_STARS_FILE,
    )?;
    let mut maps = Vec::new();
    for detail in &options.details {
        println!("  ({}: about {} MB)", detail.source, detail.source_mb);
        maps.push((
            *detail,
            download(
                &format!("{NASA_STAR_MAPS_URL}/{}", detail.source),
                &downloads,
                detail.source,
            )?,
        ));
    }

    println!("Reading the catalogues");
    let hip = read_gzipped(&hipparcos, read_hipparcos)?;
    println!("  Hipparcos: {} stars", hip.len());
    let tyc = read_gzipped(&tycho2, read_tycho2)?;
    println!("  Tycho-2: {} stars to V = 11.5", tyc.len());
    let stars = merge(&hip, &tyc);
    drop((hip, tyc));
    println!("  merged: {} stars", stars.len());
    let elsewhere = shuffled(&stars, ELSEWHERE_SEED);

    println!("Calibrating against {BRIGHT_STARS_FILE}");
    let calibration = calibrate(&Equirect::read(&bright)?, &stars)?;
    let [faint, middle, bright] = calibration.by_range;
    println!(
        "  {} patches: a V = 0 star is {:.4e} map luminance × sr overall; fitted by range: \
         V 10–11.5 {faint:.4e}, V 8–10 {middle:.4e}, V < 8 {bright:.4e}; drawn with {:.4e}",
        calibration.patches,
        calibration.overall_scale,
        calibration.flux_scale(),
    );

    println!("Writing the stars");
    for (name, set) in [(STARS_FILE, &stars), (STARS_ELSEWHERE_FILE, &elsewhere)] {
        let file = StarFile::build(
            set,
            STAR_CELLS_PER_FACE_EDGE,
            calibration.flux_scale() as f32,
        );
        write_file(&sky.join(name), &file.to_bytes())?;
        println!("  {name}: {} stars", file.stars.len());
    }
    let mut glow = star_glow(
        &stars,
        calibration.flux_scale(),
        STARGLOW_FACE_TEXELS as usize,
    );
    glow.extend(star_glow(
        &elsewhere,
        calibration.flux_scale(),
        STARGLOW_FACE_TEXELS as usize,
    ));
    write_cube(
        &sky.join(STARGLOW_FILE),
        STARGLOW_FACE_TEXELS,
        12,
        |layer| std::mem::take(&mut glow[layer]),
    )?;
    println!("  {STARGLOW_FILE}");

    for (detail, path) in maps {
        println!("Making the {} Milky Way", detail.name);
        let map = Equirect::read(&path)?;
        let face = detail.face as usize;
        write_cube(
            &sky.join(milkyway_file(detail.name)),
            detail.face,
            6,
            |layer| {
                println!("  face {} of 6", layer + 1);
                render_face(layer, face, MILKYWAY_SUPERSAMPLE, |d| map.sample(d))
            },
        )?;
    }
    println!("Done: {}", sky.display());
    Ok(())
}

/// An equirect map of `width × height` filled by `sky`: used by the calibration's tests.
pub fn equirect_of(width: usize, height: usize, sky: impl Fn(DVec3) -> [f32; 3]) -> Equirect {
    let mut pixels = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let ra = 180.0 - (x as f64 + 0.5) / width as f64 * 360.0;
            let dec = 90.0 - (y as f64 + 0.5) / height as f64 * 180.0;
            pixels.push(sky(equatorial(ra, dec)).map(exr::prelude::f16::from_f32));
        }
    }
    Equirect {
        width,
        height,
        pixels,
    }
}

#[cfg(test)]
#[path = "../../tst/sky/fetch_tests.rs"]
mod tests;
