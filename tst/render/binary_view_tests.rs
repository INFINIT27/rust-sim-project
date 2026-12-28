//! Tests for [`crate::render::binary_view`], `#[path]`-included into it.

use super::*;
use crate::core::binary::BinaryHoles;
use crate::performance::SkyMode;
use crate::physics_utils::relativity::binary::{BinaryOrbit, OrbitShape, PostNewtonian};
use crate::render::binary_ray::{march, BinaryRayEnd};
use crate::render::constants::{BINARY_RAY_PHOTON_SPHERE, KERR_RAY_STEP_FRACTION};
use bevy::math::DVec3;

/// A binary of `2e36` kg, `q = 0.8`, `separation` total masses apart, centred at `centre`.
fn binary(separation: f64, centre: DVec3) -> BinaryHoles {
    let nu = 0.8 / (1.8 * 1.8);
    BinaryHoles {
        heavy: crate::core::scene::BodyId(0),
        light: crate::core::scene::BodyId(0),
        total_mass_kg: 2.0e36,
        centre_units: centre,
        start: OrbitShape {
            semi_major: separation,
            eccentricity: 0.0,
        },
        orbit: BinaryOrbit::circular(nu, separation, PostNewtonian::ALL),
    }
}

fn settings() -> PerformanceSettings {
    PerformanceSettings {
        sky: SkyMode::Real,
        ..PerformanceSettings::default()
    }
}

#[test]
fn the_uniform_holds_the_holes_where_the_orbit_has_them() {
    let centre = DVec3::new(5.0, -2.0, 1.0);
    let pair = binary(12.0, centre);
    let uniform = BinaryUniform::new(&pair, BlackHoleView::Shaded, &settings(), 70.0);
    let units = pair.units_per_mass();
    assert!((f64::from(uniform.units_per_mass()) / units - 1.0).abs() < 1e-6);
    assert_eq!(uniform.centre.truncate(), centre.as_vec3());
    // Back from Kerr–Schild axes and total masses to the world, each hole is where the scene puts it.
    let [(heavy_world, _), (light_world, _)] = pair.states();
    for (hole, world) in [(uniform.heavy, heavy_world), (uniform.light, light_world)] {
        let ks = hole.truncate();
        let back = centre.as_vec3() + uniform.units_per_mass() * Vec3::new(ks.y, ks.z, ks.x);
        assert!(back.distance(world.as_vec3()) < 1e-3 * uniform.units_per_mass());
    }
    assert!((uniform.heavy.w + uniform.light.w - 1.0).abs() < 1e-6);
    assert!((uniform.light.w / uniform.heavy.w - 0.8).abs() < 1e-5);
    // The orbit is in the world's xz plane, so in the Kerr–Schild xy plane.
    assert!(uniform.heavy.z.abs() < 1e-6 && uniform.light.z.abs() < 1e-6);
    assert_eq!(uniform.march.y, 70.0);
    assert_eq!(uniform.limits.w, 1);
    assert_eq!(uniform.limits.y, 0);
}

#[test]
fn the_twin_rebuilt_from_the_uniform_sees_both_shadows() {
    let pair = binary(12.0, DVec3::ZERO);
    let uniform = BinaryUniform::new(&pair, BlackHoleView::Pattern, &settings(), 70.0);
    assert_eq!(uniform.limits.y, 1);
    let twin = uniform.ray_binary();
    assert_eq!(twin.holes, [uniform.heavy, uniform.light]);
    assert_eq!(twin.step_fraction, KERR_RAY_STEP_FRACTION);
    let camera = Vec3::new(0.0, 0.0, 40.0);
    for (index, hole) in twin.holes.into_iter().enumerate() {
        let (end, _) = march(&twin, camera, hole.truncate() - camera);
        assert_eq!(end, BinaryRayEnd::Shadow { hole: index });
    }
}

#[test]
fn the_sphere_holds_the_camera() {
    assert_eq!(sphere_radius_m(10.0, 1.0e5), BINARY_RAY_SKY_M);
    assert_eq!(sphere_radius_m(100.0, 1.0e5), 125.0);
    assert_eq!(sphere_radius_m(100.0, 100.0), 90.0);
    let pair = binary(12.0, DVec3::new(1.0, 2.0, 3.0));
    let uniform = BinaryUniform::new(&pair, BlackHoleView::Shaded, &settings(), 70.0);
    let transform = binary_sphere_transform(&uniform);
    assert_eq!(transform.translation, Vec3::new(1.0, 2.0, 3.0));
    assert!((transform.scale.x - 70.0 * uniform.units_per_mass()).abs() < 1e-3);
}

#[test]
fn a_scene_without_a_binary_wants_no_sphere() {
    let scene = Scene::empty(crate::core::scene::Aabb {
        min: Vec3::splat(-1.0),
        max: Vec3::splat(1.0),
    });
    assert!(wanted_uniform(&scene, BlackHoleView::Shaded, &settings(), None).is_none());
}

#[test]
fn the_shader_mirrors_its_twin() {
    // WGSL cannot be compiled here, so its text is checked for the twin's functions, in order, and
    // for the twin's equations and thresholds.
    let shader = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/",
        "shaders/binary_black_hole.wgsl"
    ))
    .expect("the shader exists");
    assert!(BINARY_SHADER_PATH.ends_with("binary_black_hole.wgsl"));
    let mut from = 0;
    for function in [
        "fn hole_pieces(",
        "fn rates(",
        "fn rk4(",
        "fn nearest(",
        "fn camera_lapse(",
        "fn start_momentum(",
        "fn step_length(",
        "fn falls_in(",
        "fn gas_coordinates(",
        "fn disc_profile(",
        "fn redshift(",
        "fn disc_colour(",
        "fn disc_pattern(",
        "fn sky_pattern(",
        "fn tone_map(",
        "fn finish(",
        "fn march(",
        "fn hash(",
        "fn unit(",
        "fn star_field(",
        "fn blackbody(",
    ] {
        let at = shader[from..]
            .find(function)
            .unwrap_or_else(|| panic!("{function} missing or out of order"));
        from += at;
    }
    for line in [
        "return HolePieces(2.0 * hole.w / r, offset / r, r);",
        "let d = 1.0 - s * s * f1 * f2;",
        "let q = f1 * l1 * l1 - 2.0 * s * f1 * f2 * l1 * l2 + f2 * l2 * l2;",
        "let dx = p - 0.5 * (q_l1 * n1 + q_l2 * n2) / d;",
        "let grad_s = (n2 - cos_12 * n1) / a.r + (n1 - cos_12 * n2) / b.r;",
        "let dp = 0.5 * (grad_q * d - q * grad_d) / (d * d);",
        "let escape = max(length(camera), SKY_M) * 1.05;",
        "return r <= 2.0 * hole.w * 1.001 || (r <= PHOTON_SPHERE * hole.w && dot(offset, dx) > 0.0);",
        "return -binary.march.x * nearest(x) / length(dx);",
        "let q = x * x * x * (1.0 - sqrt(x));",
        "let g = 1.0 / (lapse * u_t * (1.0 - dot(momentum, velocity)));",
        "return blackbody(g * sample.x) * max(sample.y, 0.0) * g2 * g2;",
        "let velocity = vec3<f32>(flow / covered, 0.0);",
        "const OPAQUE_TRANSMITTANCE: f32 = 0.02;",
    ] {
        assert!(shader.contains(line), "missing: {line}");
    }
    assert!(shader.contains(&format!("const SKY_M: f32 = {BINARY_RAY_SKY_M:.1};")));
    assert!(shader.contains(&format!(
        "const PHOTON_SPHERE: f32 = {BINARY_RAY_PHOTON_SPHERE:.1};"
    )));
}

#[test]
fn the_shader_carries_the_twins_peak_flux() {
    let shader = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/shaders/binary_black_hole.wgsl"
    ))
    .expect("the shader exists");
    let line = shader
        .lines()
        .find(|line| line.starts_with("const PEAK_FLUX: f32 = "))
        .expect("PEAK_FLUX");
    let value: f32 = line["const PEAK_FLUX: f32 = ".len()..line.len() - 1]
        .parse()
        .unwrap();
    assert_eq!(value, crate::render::binary_ray::PEAK_FLUX);
}

#[test]
fn the_uniform_carries_the_disc() {
    let pair = binary(14.0, DVec3::ZERO);
    let uniform = BinaryUniform::new(&pair, BlackHoleView::Shaded, &settings(), 120.0);
    let inner = crate::render::binary_disc::PlaneHoles::of(&pair).inner_edge() as f32;
    assert!((uniform.disc.x - inner).abs() < 1e-4);
    assert_eq!(
        uniform.disc.y,
        crate::render::constants::BINARY_DISC_OUTER_M as f32
    );
    assert!(uniform.disc.z > 1.0e3);
    assert_eq!(uniform.ray_binary().disc, uniform.disc);
    // A disc with no gas is clear, and the pixel then falls through to the sky.
    assert_eq!(empty_binary_gas()[..4], [0, 128, 128, 255]);
}
