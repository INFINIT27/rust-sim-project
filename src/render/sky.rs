//! The real sky behind the black hole, the binary and the wormhole: NASA's Milky Way map and the
//! Hipparcos and Tycho-2 stars ([`crate::sky`]), seen through each one's lens.
//!
//! This file is the twin of `assets/shaders/sky.wgsl`, which the three ray-marching shaders import,
//! written function for function the same. Change the twin first and let its tests say whether the
//! change is right, then make the same change in the shader. It also loads the sky's files into
//! the textures the shader reads ([`SkyPlugin`]), and makes the uniform ([`SkyUniform`]).
//!
//! **What a pixel sees of the sky.** The march gives the direction the light came from, `d`, and
//! the fragment shader how `d` changes from this pixel to the next across and down (`dpdx`,
//! `dpdy`): the pixel's **footprint** on the sky, a 2 × 2 matrix `J` of sky radians per pixel in a
//! tangent basis at `d` ([`jacobian`]). Following DNGR (James, von Tunzelmann, Franklin & Thorne
//! 2015, CQG 32 065001, App. A.3.1), which treats stars "as point sources of light with
//! infinitesimal angular size" and collects each into a beam round the pixel:
//!
//! - **A star** at `s` with light `F` lights the pixel with `F · G(J⁻¹ Δ) / |det J|`
//!   ([`point_star_light`]): `Δ` the star's offset from `d` on the sky, `J⁻¹ Δ` the same in pixels,
//!   `G` a unit Gaussian [`SKY_STAR_SIGMA_PX`] wide. Summed over the pixels round it, a star's image
//!   holds `F` times its magnification (`|det J|` against the pixel's own solid angle), "the
//!   intensity (brightness) change" DNGR takes from the beam's change of solid angle, and it stays
//!   a pixel or two across however the lens stretches it: "The images of our unresolved stars
//!   remain small". `|det J|` is floored at the camera's own pixel over
//!   [`SKY_MAX_MAGNIFICATION`].
//! - **The Milky Way map** is sampled over the same footprint (`textureSampleGrad`, anisotropic),
//!   as DNGR filters "extended structures" over the beam's ellipse.
//! - **Where the footprint outgrows the star cells** (the lens shrinking the sky towards the
//!   shadow), the points hand over ([`glow_weight`]) to the stars' glow, a cube map of the same
//!   stars sampled over the footprint: the same light, without stars flickering in and out.
//!
//! **Orientation.** The sky is turned so the galactic plane lies level (world `y` is galactic
//! north) and the turn and tilt settings move it from there ([`sky_from_world`]). It is the sky as
//! seen from Earth: from Sgr A* itself the nearby stars of the nuclear cluster would fill it.

use std::path::{Path, PathBuf};

use bevy::math::{DMat3, DVec3, Mat2, Mat3, UVec4, Vec2, Vec3, Vec4};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{
    Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages,
    TextureViewDescriptor, TextureViewDimension,
};
use bevy::render::texture::{
    ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor,
};

use crate::performance::{PerformanceSettings, SkyDetail, SkyMode};
use crate::render::constants::{
    SKY_ANISOTROPY, SKY_BRIGHTNESS, SKY_FAR_TILT_DEG, SKY_FAR_TURN_DEG, SKY_HANDOVER,
    SKY_MAX_MAGNIFICATION, SKY_SHADER_PATH, SKY_STAR_REACH_SIGMAS, SKY_STAR_SIGMA_PX,
    SKY_STAR_TEXTURE_WIDTH, SKY_TILT_DEG, SKY_TURN_DEG,
};
use crate::sky::catalogue::star_colour;
use crate::sky::constants::{FACES, SKY_DIR_NAME, STARGLOW_FILE, STARS_ELSEWHERE_FILE, STARS_FILE};
use crate::sky::cube::cell_of;
use crate::sky::files::{read, CubeFile, GpuStar, StarFile};
use crate::sky::frame::{from_rows, galactic_from_icrs};
use crate::sky::milkyway_file;

pub use uniform::SkyUniform;

// ---------------------------------------------------------------------------------------------
// The twin
// ---------------------------------------------------------------------------------------------

/// Two unit vectors at right angles to `d` and each other, `(e₁, e₂)`, with `e₂ = d × e₁`.
pub fn tangent_basis(d: Vec3) -> (Vec3, Vec3) {
    let helper = if d.x.abs() < 0.9 { Vec3::X } else { Vec3::Y };
    let e1 = d.cross(helper).normalize();
    (e1, d.cross(e1))
}

/// The pixel's footprint on the sky at `d`: `J`, whose columns are how far the sky direction moves
/// in the tangent basis ([`tangent_basis`]) one pixel across (`dx`) and one pixel down (`dy`),
/// radians.
pub fn jacobian(d: Vec3, dx: Vec3, dy: Vec3) -> Mat2 {
    let (e1, e2) = tangent_basis(d);
    Mat2::from_cols(
        Vec2::new(e1.dot(dx), e2.dot(dx)),
        Vec2::new(e1.dot(dy), e2.dot(dy)),
    )
}

/// The largest stretch of `j`: its largest singular value, radians per pixel.
pub fn largest_stretch(j: Mat2) -> f32 {
    let frobenius = j.x_axis.length_squared() + j.y_axis.length_squared();
    let det = j.determinant();
    let root = (frobenius * frobenius - 4.0 * det * det).max(0.0).sqrt();
    (0.5 * (frobenius + root)).sqrt()
}

/// How far on the sky, radians, a pixel of footprint `j` gathers stars from:
/// [`SKY_STAR_REACH_SIGMAS`] Gaussians of [`SKY_STAR_SIGMA_PX`], at the footprint's largest
/// stretch.
pub fn footprint_reach(j: Mat2) -> f32 {
    SKY_STAR_REACH_SIGMAS * SKY_STAR_SIGMA_PX * largest_stretch(j)
}

/// The width of the narrowest star cell, radians: a cell is `(π/2) / cells` across at a face's
/// centre in each direction, and down to `1/√2` of that across a face's corner.
pub fn narrowest_cell_rad(cells: u32) -> f32 {
    std::f32::consts::FRAC_PI_2 / cells as f32 * std::f32::consts::FRAC_1_SQRT_2
}

/// How much of the stars' light comes from their glow rather than the points, `0` to `1`: a
/// smooth step as `reach` grows from [`SKY_HANDOVER`]`.0` to `.1` of the narrowest cell.
pub fn glow_weight(reach: f32, cells: u32) -> f32 {
    let cell = narrowest_cell_rad(cells);
    smoothstep(SKY_HANDOVER.0 * cell, SKY_HANDOVER.1 * cell, reach)
}

/// WGSL's `smoothstep`.
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The light a star at `star` (unit) of magnitude `v` and temperature `temperature_k` puts into a
/// pixel looking at `d` with footprint `j`, as radiance in the Milky Way map's units: `F · G(J⁻¹ Δ)
/// / max(|det J|, camera_area / SKY_MAX_MAGNIFICATION)`, `F = flux_scale · 10^(−0.4 v)` in the
/// colour [`star_colour`] of the temperature blueshifted by `1/lapse`.
///
/// `camera_area` is the pixel's own solid angle, unlensed (steradians); `G` a Gaussian
/// [`SKY_STAR_SIGMA_PX`] wide, cut off at [`SKY_STAR_REACH_SIGMAS`] and scaled to hold `1` within
/// the cut: `exp(−r²/2σ²) / (2πσ² (1 − exp(−R²/2)))`, `R` the cut in σ (the cut alone would lose
/// `exp(−R²/2)`, 1.1 % at 3σ).
#[allow(clippy::too_many_arguments)]
pub fn point_star_light(
    star: Vec3,
    v: f32,
    temperature_k: f32,
    d: Vec3,
    j: Mat2,
    camera_area: f32,
    flux_scale: f32,
    lapse: f32,
) -> Vec3 {
    let (e1, e2) = tangent_basis(d);
    let offset = star - d;
    let delta = Vec2::new(e1.dot(offset), e2.dot(offset));
    let det = j.determinant();
    if det.abs() < 1.0e-30 {
        return Vec3::ZERO;
    }
    let pixels = j.inverse() * delta;
    let sigma = SKY_STAR_SIGMA_PX;
    let r2 = pixels.length_squared() / (sigma * sigma);
    if r2 > SKY_STAR_REACH_SIGMAS * SKY_STAR_REACH_SIGMAS || star.dot(d) <= 0.0 {
        return Vec3::ZERO;
    }
    let reach2 = SKY_STAR_REACH_SIGMAS * SKY_STAR_REACH_SIGMAS;
    let g =
        (-0.5 * r2).exp() / (std::f32::consts::TAU * sigma * sigma * (1.0 - (-0.5 * reach2).exp()));
    let area = det.abs().max(camera_area / SKY_MAX_MAGNIFICATION);
    let blueshift = if lapse > 0.0 { 1.0 / lapse } else { 1.0 };
    let flux = flux_scale * 10f32.powf(-0.4 * v);
    Vec3::from_array(star_colour(temperature_k * blueshift)) * (flux * g / area)
}

/// The cells a pixel at `d` gathers stars from: those of the nine points `d + reach (i e₁ + j e₂)`,
/// `i, j ∈ {−1, 0, 1}`, each once, in the order first met.
pub fn cells_round(d: Vec3, reach: f32, cells: u32) -> Vec<usize> {
    let (e1, e2) = tangent_basis(d);
    let mut out = Vec::with_capacity(4);
    for i in -1..=1 {
        for k in -1..=1 {
            let probe = (d + reach * (i as f32 * e1 + k as f32 * e2)).normalize();
            let cell = cell_of(probe.as_dvec3(), cells as usize);
            if !out.contains(&cell) {
                out.push(cell);
            }
        }
    }
    out
}

/// The light of all `stars` (one star file) in a pixel at `d` with footprint `j`: each star of
/// the cells round it ([`cells_round`]) through [`point_star_light`].
pub fn point_stars(stars: &StarFile, d: Vec3, j: Mat2, camera_area: f32, lapse: f32) -> Vec3 {
    let reach = footprint_reach(j);
    let mut total = Vec3::ZERO;
    for cell in cells_round(d, reach, stars.cells) {
        for star in stars.cell(cell) {
            total += point_star_light(
                Vec3::from_array(star.direction),
                star.v(),
                star.temperature_k(),
                d,
                j,
                camera_area,
                stars.flux_scale,
                lapse,
            );
        }
    }
    total
}

/// The rotation from world axes to ICRS (equatorial) ones for a sky turned by `turn_deg` about
/// world `y` and tilted by `tilt_deg` about world `x`: untilted and unturned, world `y` is the
/// north galactic pole and world `x` the galactic centre (world `−z` is then galactic longitude
/// 90°, so the frame stays right-handed).
pub fn sky_from_world(turn_deg: f32, tilt_deg: f32) -> Mat3 {
    let galactic_from_world = from_rows(DVec3::X, DVec3::NEG_Z, DVec3::Y);
    let undo_tilt = DMat3::from_rotation_x(-(tilt_deg as f64).to_radians());
    let undo_turn = DMat3::from_rotation_y(-(turn_deg as f64).to_radians());
    let icrs_from_galactic = galactic_from_icrs().transpose();
    (icrs_from_galactic * galactic_from_world * undo_tilt * undo_turn).as_mat3()
}

/// Wrapper module for [`SkyUniform`], for the same `dead_code` reason as the other uniforms:
/// `#[derive(ShaderType)]` emits layout checks nothing calls.
mod uniform {
    #![allow(dead_code)]

    use bevy::math::{Mat3, UVec4, Vec4};
    use bevy::render::render_resource::ShaderType;

    /// The sky as the shader reads it (`physics_sandbox::sky`'s `Sky`).
    #[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
    pub struct SkyUniform {
        /// World axes to the near sky's ICRS ones ([`super::sky_from_world`]).
        pub near: Mat3,
        /// World axes (the far side's own) to the far sky's.
        pub far: Mat3,
        /// `x`: the stars' flux scale (map units × sr for V = 0). `y`: the sky's brightness, a
        /// multiplier on everything in it.
        pub light: Vec4,
        /// `x`: the mode ([`crate::performance::SkyMode::code`]), `2` only when the files are
        /// loaded. `y`: star
        /// cells along a face's edge. `z`: where the far side's cell offsets start in the cells
        /// texture.
        pub setup: UVec4,
    }
}

impl SkyUniform {
    /// The uniform for `assets` (what is loaded) with `mode`: the real sky only when it is
    /// loaded, the generated stars in its place otherwise.
    pub fn new(assets: Option<&SkyAssets>, mode: SkyMode) -> Self {
        let loaded = assets.and_then(|a| a.loaded);
        let mode = match (mode, loaded) {
            (SkyMode::Real, None) => SkyMode::Generated,
            (mode, _) => mode,
        };
        SkyUniform {
            near: sky_from_world(SKY_TURN_DEG, SKY_TILT_DEG),
            far: sky_from_world(
                SKY_TURN_DEG + SKY_FAR_TURN_DEG,
                SKY_TILT_DEG + SKY_FAR_TILT_DEG,
            ),
            light: Vec4::new(
                loaded.map_or(0.0, |l| l.flux_scale),
                SKY_BRIGHTNESS,
                0.0,
                0.0,
            ),
            setup: UVec4::new(
                mode.code(),
                loaded.map_or(1, |l| l.cells),
                loaded.map_or(0, |l| l.far_cells_start),
                0,
            ),
        }
    }

    /// Whether any sky is drawn.
    pub fn shows_sky(&self) -> bool {
        self.setup.x != 0
    }
}

/// The sky as a ray-marching material binds it (`@group(2)`, bindings `10` to `15`): the uniform
/// and the four textures. Each material holds one and copies it into its own bound fields
/// ([`SkyBinding::uniform`] at `10`, then the textures in the order here).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkyBinding {
    /// The uniform, at `10`.
    pub uniform: SkyUniform,
    /// The Milky Way at `11`, read with its sampler at `12`.
    pub milkyway: Handle<Image>,
    /// The stars' glow, at `13`.
    pub starglow: Handle<Image>,
    /// The stars, at `14`.
    pub stars: Handle<Image>,
    /// The cells' offsets, at `15`.
    pub cells: Handle<Image>,
}

impl SkyBinding {
    /// The binding for `assets` with `mode` ([`SkyUniform::new`]). Without assets (only in tests:
    /// [`SkyPlugin`] makes them before anything is drawn) the handles are the defaults.
    pub fn new(assets: Option<&SkyAssets>, mode: SkyMode) -> Self {
        let uniform = SkyUniform::new(assets, mode);
        match assets {
            Some(a) => SkyBinding {
                uniform,
                milkyway: a.milkyway.clone(),
                starglow: a.starglow.clone(),
                stars: a.stars.clone(),
                cells: a.cells.clone(),
            },
            None => SkyBinding {
                uniform,
                ..default()
            },
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Loading
// ---------------------------------------------------------------------------------------------

/// What was loaded of the real sky.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoadedSky {
    /// The Milky Way's detail level.
    pub detail: SkyDetail,
    /// Star cells along a face's edge.
    pub cells: u32,
    /// Where the far side's cell offsets start in the cells texture.
    pub far_cells_start: u32,
    /// The stars' flux scale.
    pub flux_scale: f32,
}

/// The sky's textures, as every ray-marching material binds them, and what they hold.
#[derive(Resource, Clone, Debug)]
pub struct SkyAssets {
    /// `physics_sandbox::sky`, kept loaded so the shaders' imports resolve.
    pub shader: Handle<Shader>,
    /// The Milky Way: a cube map with mips, `Rgb9e5Ufloat`.
    pub milkyway: Handle<Image>,
    /// The stars' glow: two cube maps (near, far) as a cube array, `Rgb9e5Ufloat`.
    pub starglow: Handle<Image>,
    /// The stars, near then far: `Rgba32Uint`, `(x, y, z, packed)` (the direction's bits).
    pub stars: Handle<Image>,
    /// The cells' offsets, near then far (the far ones already counting from the far stars):
    /// `R32Uint`.
    pub cells: Handle<Image>,
    /// What was loaded; `None` when the files are missing, and the textures are 1 × 1 stand-ins.
    pub loaded: Option<LoadedSky>,
    /// The detail level the real sky was asked for at when these were made (the one loaded may be
    /// smaller); `None` when it was not asked for, and only stand-ins were made.
    pub asked: Option<SkyDetail>,
}

/// The directory the sky's files are in: `assets/sky/` under Bevy's asset root
/// (`BEVY_ASSET_ROOT`, as `main.rs` sets it), or under the crate.
pub fn sky_dir() -> PathBuf {
    let root = std::env::var_os("BEVY_ASSET_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    root.join("assets").join(SKY_DIR_NAME)
}

/// The sampler the cube maps are read with: linear, through the mips, anisotropic.
fn cube_sampler() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        address_mode_w: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: SKY_ANISOTROPY,
        ..default()
    })
}

/// An image of `cube`'s texels: a cube map (6 layers) or a cube array (12), with its mips.
pub fn cube_image(cube: &CubeFile) -> Image {
    let view = if cube.layers > FACES as u32 {
        TextureViewDimension::CubeArray
    } else {
        TextureViewDimension::Cube
    };
    Image {
        data: cube.texel_bytes(),
        texture_descriptor: TextureDescriptor {
            label: Some("sky cube"),
            size: Extent3d {
                width: cube.face_size,
                height: cube.face_size,
                depth_or_array_layers: cube.layers,
            },
            mip_level_count: cube.mips,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgb9e5Ufloat,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        },
        sampler: cube_sampler(),
        texture_view_descriptor: Some(TextureViewDescriptor {
            dimension: Some(view),
            ..default()
        }),
        asset_usage: RenderAssetUsages::RENDER_WORLD,
    }
}

/// An unfiltered 2D image `SKY_STAR_TEXTURE_WIDTH` wide of 32-bit unsigned texels, `channels` to
/// a texel (1 or 4), padded with zeros to whole rows.
pub fn table_image(words: &[u32], channels: usize, label: &'static str) -> Image {
    let width = SKY_STAR_TEXTURE_WIDTH as usize;
    let texels = (words.len() / channels).max(1);
    let rows = texels.div_ceil(width);
    let mut data: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    data.resize(rows * width * channels * 4, 0);
    Image {
        data,
        texture_descriptor: TextureDescriptor {
            label: Some(label),
            size: Extent3d {
                width: width as u32,
                height: rows as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: if channels == 4 {
                TextureFormat::Rgba32Uint
            } else {
                TextureFormat::R32Uint
            },
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        },
        sampler: ImageSampler::nearest(),
        texture_view_descriptor: None,
        asset_usage: RenderAssetUsages::RENDER_WORLD,
    }
}

/// The two star files as the stars and cells textures' words: the near stars then the far ones,
/// `(x, y, z, packed)` each; the near cells' offsets, then the far ones' moved on by the near stars'
/// count. Returns the words and where the far offsets start.
pub fn star_tables(near: &StarFile, far: &StarFile) -> (Vec<u32>, Vec<u32>, u32) {
    let words = |star: &GpuStar| {
        [
            star.direction[0].to_bits(),
            star.direction[1].to_bits(),
            star.direction[2].to_bits(),
            star.packed,
        ]
    };
    let stars: Vec<u32> = near
        .stars
        .iter()
        .chain(&far.stars)
        .flat_map(words)
        .collect();
    let shift = near.stars.len() as u32;
    let far_start = near.offsets.len() as u32;
    let cells: Vec<u32> = near
        .offsets
        .iter()
        .copied()
        .chain(far.offsets.iter().map(|o| o + shift))
        .collect();
    (stars, cells, far_start)
}

/// Everything the real sky needs from `dir`, at detail `detail`, or what is missing.
pub struct SkyFiles {
    /// The Milky Way.
    pub milkyway: CubeFile,
    /// The glow.
    pub starglow: CubeFile,
    /// The near stars.
    pub near: StarFile,
    /// The far stars.
    pub far: StarFile,
}

impl SkyFiles {
    /// Read them, or say which is missing or wrong.
    pub fn read(dir: &Path, detail: SkyDetail) -> Result<Self, String> {
        Ok(SkyFiles {
            milkyway: read(
                &dir.join(milkyway_file(detail.name())),
                CubeFile::from_bytes,
            )?,
            starglow: read(&dir.join(STARGLOW_FILE), CubeFile::from_bytes)?,
            near: read(&dir.join(STARS_FILE), StarFile::from_bytes)?,
            far: read(&dir.join(STARS_ELSEWHERE_FILE), StarFile::from_bytes)?,
        })
    }
}

/// The 1 × 1 stand-ins bound when there is no real sky: Milky Way, glow, stars, cells.
fn stand_ins(images: &mut Assets<Image>) -> [Handle<Image>; 4] {
    let cube = |layers: u32| CubeFile {
        face_size: 1,
        mips: 1,
        layers,
        texels: vec![0; layers as usize],
    };
    [
        images.add(cube_image(&cube(6))),
        images.add(cube_image(&cube(12))),
        images.add(table_image(&[0; 4], 4, "no stars")),
        images.add(table_image(&[0], 1, "no star cells")),
    ]
}

/// Load the real sky from `dir` at detail `asked` (falling back to smaller levels that are there)
/// into `images` when `mode` is [`SkyMode::Real`], or stand-ins if it is not or there is none,
/// with a line on the console when it was wanted.
pub fn load_sky(
    dir: &Path,
    asked: SkyDetail,
    mode: SkyMode,
    shader: Handle<Shader>,
    images: &mut Assets<Image>,
) -> SkyAssets {
    let real = mode == SkyMode::Real;
    let wanted = SkyDetail::ALL
        .into_iter()
        .rev()
        .filter(|d| real && *d <= asked);
    let mut problem = None;
    for detail in wanted {
        match SkyFiles::read(dir, detail) {
            Ok(files) => {
                let (stars, cells, far_cells_start) = star_tables(&files.near, &files.far);
                info!(
                    "The real sky: the {} Milky Way and {} stars, from {}",
                    detail.name(),
                    files.near.stars.len(),
                    dir.display()
                );
                return SkyAssets {
                    shader,
                    milkyway: images.add(cube_image(&files.milkyway)),
                    starglow: images.add(cube_image(&files.starglow)),
                    stars: images.add(table_image(&stars, 4, "sky stars")),
                    cells: images.add(table_image(&cells, 1, "sky star cells")),
                    loaded: Some(LoadedSky {
                        detail,
                        cells: files.near.cells,
                        far_cells_start,
                        flux_scale: files.near.flux_scale,
                    }),
                    asked: Some(asked),
                };
            }
            Err(error) => problem = problem.or(Some(error)),
        }
    }
    if real {
        info!(
            "The real sky is not there ({}): drawing the generated stars. Run `cargo run \
             --release --bin fetch-sky` to make it.",
            problem.unwrap_or_default()
        );
    }
    let [milkyway, starglow, stars, cells] = stand_ins(images);
    SkyAssets {
        shader,
        milkyway,
        starglow,
        stars,
        cells,
        loaded: None,
        asked: real.then_some(asked),
    }
}

/// Bevy system: load the sky at start, and again when the real sky is wanted at another detail
/// level.
pub fn load_sky_system(
    mut commands: Commands,
    settings: Option<Res<PerformanceSettings>>,
    assets: Option<Res<SkyAssets>>,
    asset_server: Option<Res<AssetServer>>,
    mut images: ResMut<Assets<Image>>,
) {
    let settings = settings.map_or_else(PerformanceSettings::default, |s| *s);
    // Made once at start; again when the real sky is wanted at a detail level it was not asked
    // for (which also retries files that were missing). Turning the sky off keeps what is loaded.
    let reload = assets
        .as_ref()
        .is_none_or(|a| settings.sky == SkyMode::Real && a.asked != Some(settings.sky_detail));
    if !reload {
        return;
    }
    let shader = match (&assets, asset_server) {
        (Some(assets), _) => assets.shader.clone(),
        (None, Some(server)) => server.load(SKY_SHADER_PATH),
        (None, None) => Handle::default(),
    };
    if let Some(old) = &assets {
        for handle in [&old.milkyway, &old.starglow, &old.stars, &old.cells] {
            images.remove(handle);
        }
    }
    commands.insert_resource(load_sky(
        &sky_dir(),
        settings.sky_detail,
        settings.sky,
        shader,
        &mut images,
    ));
}

/// The real sky's loading: [`SkyAssets`] made at start ([`load_sky_system`]) and remade when the
/// detail level changes.
pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreUpdate, load_sky_system);
    }
}

#[cfg(test)]
#[path = "../../tst/render/sky_tests.rs"]
mod tests;
