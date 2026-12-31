//! Unit tests for `sky.rs`: the point stars' light (DNGR's point sources, App. A.3.1 of James et al.
//! 2015), the handover to the glow, the sky's orientation, the tables the shader reads, the
//! uniform, and the shader's text against its twin.

use super::*;
use crate::render::constants::{SKY_BRIGHTNESS, SKY_TILT_DEG, SKY_TURN_DEG};
use crate::sky::catalogue::CatalogueStar;
use crate::sky::constants::DETAILS;
use crate::sky::frame::equatorial;

/// BT.709 luminance, as [`star_colour`] normalises to.
fn luminance(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

/// The direction of pixel `(i, k)` of a pinhole camera looking along `+z`, `step` radians a pixel
/// near the middle.
fn pixel(i: i32, k: i32, step: f32) -> Vec3 {
    Vec3::new(i as f32 * step, k as f32 * step, 1.0).normalize()
}

/// The light of a star at `star` summed over a `(2n+1)²` grid of pixels whose footprint on the sky
/// is `sky_step` radians while the camera's own pixel is `camera_step` (a lens magnifying by
/// `(camera_step / sky_step)²`), times the camera's pixel solid angle: the star's flux as the
/// camera sees it.
fn seen_flux(star: Vec3, v: f32, sky_step: f32, camera_step: f32, n: i32) -> f32 {
    let camera_area = camera_step * camera_step;
    let mut total = Vec3::ZERO;
    for i in -n..=n {
        for k in -n..=n {
            let d = pixel(i, k, sky_step);
            let j = jacobian(
                d,
                pixel(i + 1, k, sky_step) - d,
                pixel(i, k + 1, sky_step) - d,
            );
            total += point_star_light(star, v, 5800.0, d, j, camera_area, 1.0, 1.0);
        }
    }
    luminance(total) * camera_area
}

#[test]
fn an_unlensed_star_holds_its_flux() {
    // The truncated Gaussian holds 1 over the pixel plane, so summed over the pixels round it a
    // star gives F = flux_scale · 10^(−0.4 V), wherever it falls between pixel centres.
    let step = 1.0e-3;
    for (x, y) in [(0.0, 0.0), (0.3, 0.0), (0.5, 0.5), (-0.27, 0.41)] {
        let star = pixel(0, 0, step) + Vec3::new(x * step, y * step, 0.0);
        let flux = seen_flux(star.normalize(), 2.5, step, step, 6);
        let expected = 10f32.powf(-0.4 * 2.5);
        assert!(
            (flux / expected - 1.0).abs() < 0.005,
            "at ({x}, {y}): {flux} against {expected}"
        );
    }
}

#[test]
fn a_magnified_star_is_brighter_by_its_magnification() {
    // Each pixel seeing half as far on the sky across and down is a magnification of 4.
    let camera = 1.0e-3;
    let flux = seen_flux(Vec3::Z, 0.0, 0.5 * camera, camera, 8);
    assert!((flux / 4.0 - 1.0).abs() < 0.005, "{flux}");
}

#[test]
fn magnification_is_capped() {
    // A footprint a millionth of the camera's pixel would magnify by 10¹²; the light is floored at
    // SKY_MAX_MAGNIFICATION.
    let camera_area = 1.0e-6;
    let j = Mat2::from_diagonal(Vec2::splat(1.0e-9));
    let light = luminance(point_star_light(
        Vec3::Z,
        0.0,
        5800.0,
        Vec3::Z,
        j,
        camera_area,
        1.0,
        1.0,
    ));
    let cut = 1.0 - (-0.5 * SKY_STAR_REACH_SIGMAS * SKY_STAR_REACH_SIGMAS).exp();
    let peak = 1.0 / (std::f32::consts::TAU * SKY_STAR_SIGMA_PX * SKY_STAR_SIGMA_PX * cut);
    let expected = peak * SKY_MAX_MAGNIFICATION / camera_area;
    assert!(
        (light / expected - 1.0).abs() < 1.0e-3,
        "{light} against {expected}"
    );
}

#[test]
fn a_star_past_its_reach_or_behind_gives_nothing() {
    let j = Mat2::from_diagonal(Vec2::splat(1.0e-3));
    let reach = footprint_reach(j);
    let far = Vec3::new(1.01 * reach, 0.0, 1.0).normalize();
    assert_eq!(
        point_star_light(far, 0.0, 5800.0, Vec3::Z, j, 1.0e-6, 1.0, 1.0),
        Vec3::ZERO
    );
    let behind = -Vec3::Z;
    let huge = Mat2::from_diagonal(Vec2::splat(10.0));
    assert_eq!(
        point_star_light(behind, 0.0, 5800.0, Vec3::Z, huge, 1.0e-6, 1.0, 1.0),
        Vec3::ZERO
    );
}

#[test]
fn a_blueshift_makes_a_star_bluer() {
    let j = Mat2::from_diagonal(Vec2::splat(1.0e-3));
    let still = point_star_light(Vec3::Z, 0.0, 5800.0, Vec3::Z, j, 1.0e-6, 1.0, 1.0);
    let deep = point_star_light(Vec3::Z, 0.0, 5800.0, Vec3::Z, j, 1.0e-6, 1.0, 0.5);
    assert!(deep.z / deep.x > still.z / still.x);
}

#[test]
fn the_footprint_and_its_stretch() {
    // Across is e₁ and down e₂ at d = +z: e₁ = z × x = y, e₂ = z × y = −x.
    let (e1, e2) = tangent_basis(Vec3::Z);
    assert!((e1 - Vec3::Y).length() < 1.0e-6 && (e2 + Vec3::X).length() < 1.0e-6);
    let j = jacobian(Vec3::Z, 3.0 * Vec3::Y, -2.0 * Vec3::X);
    assert!((j - Mat2::from_diagonal(Vec2::new(3.0, 2.0))).abs_diff_eq(Mat2::ZERO, 1.0e-6));
    assert!((largest_stretch(j) - 3.0).abs() < 1.0e-5);
    let turned = Mat2::from_angle(0.7) * j * Mat2::from_angle(-1.9);
    assert!((largest_stretch(turned) - 3.0).abs() < 1.0e-4);
    assert!((footprint_reach(j) - SKY_STAR_REACH_SIGMAS * SKY_STAR_SIGMA_PX * 3.0).abs() < 1.0e-4);
    for d in [Vec3::X, Vec3::Y, Vec3::new(0.9, 0.1, -0.3).normalize()] {
        let (e1, e2) = tangent_basis(d);
        assert!(e1.dot(d).abs() < 1.0e-6 && e2.dot(d).abs() < 1.0e-6 && e1.dot(e2).abs() < 1.0e-6);
        assert!((e1.length() - 1.0).abs() < 1.0e-6 && (e2.length() - 1.0).abs() < 1.0e-6);
    }
}

#[test]
fn the_glow_takes_over_as_the_footprint_outgrows_the_cells() {
    let cells = 256;
    let cell = narrowest_cell_rad(cells);
    assert_eq!(glow_weight(0.0, cells), 0.0);
    assert_eq!(glow_weight(SKY_HANDOVER.0 * cell, cells), 0.0);
    assert_eq!(glow_weight(SKY_HANDOVER.1 * cell, cells), 1.0);
    assert_eq!(glow_weight(10.0 * cell, cells), 1.0);
    let mut last = 0.0;
    for n in 0..=100 {
        let reach = (SKY_HANDOVER.0 + (SKY_HANDOVER.1 - SKY_HANDOVER.0) * n as f32 / 100.0) * cell;
        let w = glow_weight(reach, cells);
        assert!(w >= last);
        last = w;
    }
    // The narrowest cell: a face corner's, against the cube module's widest-cell width.
    let widest = crate::sky::cube::cell_width_rad(cells as usize) as f32;
    assert!((cell / widest - std::f32::consts::FRAC_1_SQRT_2).abs() < 1.0e-6);
}

fn star(direction: DVec3, v: f64) -> CatalogueStar {
    CatalogueStar {
        direction,
        v,
        b_minus_v: Some(0.65),
        hip: None,
    }
}

#[test]
fn a_star_on_a_cell_edge_is_counted_once() {
    // At a face's centre the cells of an even count meet at x = 0: a pixel there gathers from both
    // cells, and the star must come once.
    let cells = 256;
    let on_edge = DVec3::new(1.0e-6, 0.0, 1.0).normalize();
    let file = StarFile::build(&[star(on_edge, 3.0)], cells, 1.0);
    let d = Vec3::Z;
    let j = Mat2::from_diagonal(Vec2::splat(1.0e-4));
    let probes = cells_round(d, footprint_reach(j), cells);
    assert!(
        probes.len() >= 2,
        "the pixel should straddle the edge: {probes:?}"
    );
    let gpu = file.stars[0];
    let one = point_star_light(
        Vec3::from_array(gpu.direction),
        gpu.v(),
        gpu.temperature_k(),
        d,
        j,
        1.0e-8,
        1.0,
        1.0,
    );
    assert!(one.x > 0.0);
    let all = point_stars(&file, d, j, 1.0e-8, 1.0);
    assert!(
        (all - one).abs().max_element() <= 1.0e-6 * one.max_element(),
        "{all} against {one}"
    );
}

#[test]
fn the_sky_lies_level_with_its_centre_along_x() {
    let m = sky_from_world(0.0, 0.0);
    assert!((m * m.transpose()).abs_diff_eq(Mat3::IDENTITY, 1.0e-6));
    assert!((m.determinant() - 1.0).abs() < 1.0e-6);
    // World up is the north galactic pole (Gaia DR3 docs §4.1.7).
    let pole = equatorial(192.859_48, 27.128_25).as_vec3();
    assert!((m * Vec3::Y - pole).length() < 1.0e-6);
    // World +x is the galactic centre, l = b = 0.
    let centre = (galactic_from_icrs().transpose() * DVec3::X).as_vec3();
    assert!((m * Vec3::X - centre).length() < 1.0e-6);
    // Turning the sky by an angle carries the centre round with it.
    let turned = sky_from_world(90.0, 0.0);
    let carried = Mat3::from_rotation_y(90f32.to_radians()) * Vec3::X;
    assert!((turned * carried - centre).length() < 1.0e-5);
    // Tilting it carries the pole.
    let tilted = sky_from_world(0.0, 30.0);
    let carried = Mat3::from_rotation_x(30f32.to_radians()) * Vec3::Y;
    assert!((tilted * carried - pole).length() < 1.0e-5);
}

#[test]
fn the_tables_put_the_far_stars_after_the_near_ones() {
    let cells = 2;
    let near = StarFile::build(
        &[
            star(DVec3::Z, 1.0),
            star(DVec3::X, 2.0),
            star(-DVec3::Y, 3.0),
        ],
        cells,
        1.0,
    );
    let far = StarFile::build(&[star(DVec3::Y, 4.0), star(-DVec3::Z, 5.0)], cells, 1.0);
    let (stars, offsets, far_start) = star_tables(&near, &far);
    assert_eq!(stars.len(), 4 * 5);
    assert_eq!(far_start as usize, near.offsets.len());
    assert_eq!(offsets.len(), near.offsets.len() + far.offsets.len());
    assert_eq!(&offsets[..near.offsets.len()], near.offsets.as_slice());
    for (shifted, own) in offsets[near.offsets.len()..].iter().zip(&far.offsets) {
        assert_eq!(*shifted, own + 3);
    }
    // The far stars' words follow the near ones', a star's direction as its float bits.
    let fourth = &stars[12..16];
    assert_eq!(f32::from_bits(fourth[0]), far.stars[0].direction[0]);
    assert_eq!(fourth[3], far.stars[0].packed);
    // A table texture is SKY_STAR_TEXTURE_WIDTH wide and padded to whole rows.
    let image = table_image(&stars, 4, "test");
    assert_eq!(image.texture_descriptor.size.width, SKY_STAR_TEXTURE_WIDTH);
    assert_eq!(image.texture_descriptor.size.height, 1);
    assert_eq!(image.data.len(), SKY_STAR_TEXTURE_WIDTH as usize * 16);
}

#[test]
fn a_cube_image_is_a_cube_or_a_cube_array() {
    let cube = |layers: u32| CubeFile {
        face_size: 2,
        mips: 2,
        layers,
        texels: vec![0; CubeFile::layer_texels(2, 2) * layers as usize],
    };
    let one = cube_image(&cube(6));
    let two = cube_image(&cube(12));
    let dimension = |i: &Image| i.texture_view_descriptor.as_ref().and_then(|v| v.dimension);
    assert_eq!(dimension(&one), Some(TextureViewDimension::Cube));
    assert_eq!(dimension(&two), Some(TextureViewDimension::CubeArray));
    assert_eq!(two.texture_descriptor.size.depth_or_array_layers, 12);
    assert_eq!(two.texture_descriptor.mip_level_count, 2);
    assert_eq!(two.data.len(), 4 * 12 * CubeFile::layer_texels(2, 2));
}

#[test]
fn the_uniform_falls_back_to_the_generated_stars() {
    let real = SkyUniform::new(None, SkyMode::Real);
    assert_eq!(real.setup.x, SkyMode::Generated.code());
    assert!(real.shows_sky());
    assert_eq!(real.light, Vec4::new(0.0, SKY_BRIGHTNESS, 0.0, 0.0));
    let off = SkyUniform::new(None, SkyMode::Off);
    assert!(!off.shows_sky());
    assert_eq!(off.near, sky_from_world(SKY_TURN_DEG, SKY_TILT_DEG));
    assert_eq!(
        off.far,
        sky_from_world(
            SKY_TURN_DEG + SKY_FAR_TURN_DEG,
            SKY_TILT_DEG + SKY_FAR_TILT_DEG
        )
    );
    let binding = SkyBinding::new(None, SkyMode::Generated);
    assert_eq!(binding.uniform.setup.x, 1);
}

#[test]
fn the_uniform_uses_what_was_loaded() {
    let assets = SkyAssets {
        shader: Handle::default(),
        milkyway: Handle::default(),
        starglow: Handle::default(),
        stars: Handle::default(),
        cells: Handle::default(),
        loaded: Some(LoadedSky {
            detail: SkyDetail::K4,
            cells: 256,
            far_cells_start: 393_217,
            flux_scale: 3.9e-5,
        }),
        asked: Some(SkyDetail::K8),
    };
    let u = SkyUniform::new(Some(&assets), SkyMode::Real);
    assert_eq!(u.setup, UVec4::new(2, 256, 393_217, 0));
    assert_eq!(u.light.x, 3.9e-5);
    // The generated stars stay the generated stars with the real sky loaded.
    assert_eq!(
        SkyUniform::new(Some(&assets), SkyMode::Generated).setup.x,
        1
    );
}

#[test]
fn without_the_files_the_real_sky_is_stand_ins() {
    // An empty directory: nothing to load, at any level.
    let dir = std::env::temp_dir().join("rga_sky_tests_empty");
    std::fs::create_dir_all(&dir).unwrap();
    let mut images = Assets::<Image>::default();
    let sky = load_sky(
        &dir,
        SkyDetail::K16,
        SkyMode::Real,
        Handle::default(),
        &mut images,
    );
    assert_eq!(sky.loaded, None);
    assert_eq!(sky.asked, Some(SkyDetail::K16));
    assert!(images.get(&sky.milkyway).is_some());
    let off = load_sky(
        &dir,
        SkyDetail::K16,
        SkyMode::Off,
        Handle::default(),
        &mut images,
    );
    assert_eq!(off.asked, None);
}

#[test]
fn detail_names_are_the_fetch_tools() {
    for (detail, own) in SkyDetail::ALL.iter().zip(DETAILS.iter()) {
        assert_eq!(detail.name(), own.name);
    }
    assert_eq!(SkyMode::ALL.map(SkyMode::code), [0, 1, 2]);
}

#[test]
fn the_shader_mirrors_its_twin() {
    // WGSL cannot be compiled here, so its text is checked for the twin's functions, in order, and
    // for the lines that carry the twin's arithmetic.
    let shader = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/",
        "shaders/sky.wgsl"
    ))
    .expect("the shader exists");
    assert!(SKY_SHADER_PATH.ends_with("sky.wgsl"));
    // Imported by its path, which Bevy waits for. By a name it does not: once in some twenty starts
    // the sky came too late and the hole stayed dark.
    assert!(!shader.contains("#define_import_path"));
    for name in ["black_hole", "binary_black_hole", "wormhole"] {
        let path = format!("{}/assets/shaders/{name}.wgsl", env!("CARGO_MANIFEST_DIR"));
        let importer = std::fs::read_to_string(path).unwrap();
        assert!(
            importer.contains(&format!("#import \"{SKY_SHADER_PATH}\"::{{")),
            "{name}"
        );
    }
    let mut from = 0;
    for function in [
        "fn tangent_basis(",
        "fn jacobian(",
        "fn largest_stretch(",
        "fn footprint_reach(",
        "fn narrowest_cell_rad(",
        "fn glow_weight(",
        "fn point_star_light(",
        "fn cell_of(",
        "fn point_stars(",
        "fn real_sky(",
    ] {
        let at = shader[from..]
            .find(function)
            .unwrap_or_else(|| panic!("{function} missing or out of order"));
        from += at;
    }
    for line in [
        "select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(d.x) < 0.9)",
        "let root = sqrt(max(frobenius * frobenius - 4.0 * det * det, 0.0));",
        "let area = max(abs(det), camera_area / MAX_MAGNIFICATION);",
        "let flux = flux_scale * pow(10.0, -0.4 * v);",
        "let g = exp(-0.5 * r2) / (TAU * SIGMA_PX * SIGMA_PX * (1.0 - exp(-0.5 * reach2)));",
    ] {
        assert!(shader.contains(line), "missing: {line}");
    }
    for (name, value) in [
        ("SIGMA_PX", SKY_STAR_SIGMA_PX),
        ("REACH_SIGMAS", SKY_STAR_REACH_SIGMAS),
        ("MAX_MAGNIFICATION", SKY_MAX_MAGNIFICATION),
        ("HANDOVER_START", SKY_HANDOVER.0),
        ("HANDOVER_END", SKY_HANDOVER.1),
    ] {
        let wanted = format!("const {name}: f32 = {value:?};");
        assert!(shader.contains(&wanted), "missing: {wanted}");
    }
    let width = format!("const TABLE_WIDTH: u32 = {}u;", SKY_STAR_TEXTURE_WIDTH);
    assert!(shader.contains(&width), "missing: {width}");
}
