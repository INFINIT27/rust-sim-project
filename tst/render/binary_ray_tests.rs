//! Tests for [`crate::render::binary_ray`], `#[path]`-included into it.
//!
//! The twin is held to the `f64` reference ([`crate::physics_utils::relativity::superposed`]): its
//! analytic rates to the reference's central differences, and whole rays to the reference's own;
//! and to a lone hole's exact shadow.

use super::*;
use crate::physics_utils::relativity::superposed::{self, Hole};
use bevy::math::DVec3;

/// Two holes of `q = 0.8`, `M = 1`, `separation` apart on the `x` axis about the centre of mass.
fn pair(separation: f32) -> RayBinary {
    let (heavy, light) = (1.0 / 1.8, 0.8 / 1.8);
    RayBinary::new(
        [
            Vec3::X * (light * separation),
            -Vec3::X * (heavy * separation),
        ],
        [heavy, light],
    )
}

/// The same holes in `f64`.
fn reference(binary: &RayBinary) -> [Hole; 2] {
    binary.holes.map(|hole| Hole {
        mass: f64::from(hole.w),
        centre: hole.truncate().as_dvec3(),
    })
}

fn points() -> Vec<Vec3> {
    (0..40)
        .map(|i| {
            let x = i as f32;
            Vec3::new(
                14.0 * (0.71 * x).sin(),
                6.0 * (1.3 * x).cos() + 0.5,
                5.0 * (0.37 * x).sin(),
            )
        })
        .filter(|&x| nearest(&pair(10.0), x) > 2.0)
        .collect()
}

#[test]
fn the_rates_are_the_references() {
    let binary = pair(10.0);
    let holes = reference(&binary);
    for x in points() {
        let p = start_momentum(&binary, x, Vec3::new(0.48, -0.6, 0.64)).unwrap();
        let (dx, dp) = rates(&binary, x, p);
        let (want_dx, want_dp) = superposed::ray_rates(&holes, x.as_dvec3(), p.as_dvec3());
        let scale = 1.0 + want_dp.length();
        assert!(
            (dx.as_dvec3() - want_dx).length() < 1e-5 * (1.0 + want_dx.length()),
            "{x}"
        );
        assert!(
            (dp.as_dvec3() - want_dp).length() < 1e-4 * scale,
            "{x}: {dp} {want_dp}"
        );
        let h = f64::from(hamiltonian(&binary, x, p));
        assert!((h - superposed::hamiltonian(&holes, x.as_dvec3(), p.as_dvec3())).abs() < 1e-5);
    }
}

#[test]
fn light_arriving_at_the_camera_is_light_and_comes_from_where_it_looks() {
    let binary = pair(10.0);
    for x in points() {
        let direction = Vec3::new(-0.3, 0.9, 0.2).normalize();
        let p = start_momentum(&binary, x, direction).unwrap();
        assert!(hamiltonian(&binary, x, p).abs() < 1e-5, "{x}");
        // Travelling towards the camera: along −direction.
        let (dx, _) = rates(&binary, x, p);
        assert!(dx.normalize().dot(-direction) > 1.0 - 1e-5, "{x}: {dx}");
    }
}

#[test]
fn light_stays_light_along_the_march() {
    let binary = pair(10.0);
    let camera = Vec3::new(0.0, -8.0, 27.0);
    for i in 0..20 {
        let direction = (Vec3::new(0.05 * (i as f32 - 10.0), 0.2, -1.0)).normalize();
        let mut p = start_momentum(&binary, camera, direction).unwrap();
        let mut x = camera;
        let mut worst: f32 = 0.0;
        for _ in 0..binary.max_steps {
            // Where `march` would stop: inside either photon sphere, or out on the sky.
            let inside = binary
                .holes
                .iter()
                .any(|hole| (x - hole.truncate()).length() <= BINARY_RAY_PHOTON_SPHERE * hole.w);
            if inside || x.length() > 63.0 {
                break;
            }
            let (dx, _) = rates(&binary, x, p);
            (x, p) = rk4(&binary, x, p, step_length(&binary, x, dx));
            worst = worst.max(hamiltonian(&binary, x, p).abs());
        }
        // As for the single hole (`kerr_ray_tests`). Where the light ends up on the sky is held to
        // the reference by `the_sky_is_where_the_reference_says`.
        assert!(worst < 1e-4, "{i}: {worst}");
    }
}

#[test]
fn a_lone_hole_casts_schwarzschilds_shadow() {
    // One hole of mass 1; the other has no mass. The shadow's edge is at impact b = 3√3, measured by
    // the conserved angular momentum |x × p| (p_t = −1).
    let binary = RayBinary::new([Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0e4)], [1.0, 0.0]);
    let edge = 27.0_f32.sqrt();
    for b in [0.0, 2.0, 4.0, 0.97 * edge, 1.03 * edge, 7.0, 12.0] {
        let camera = Vec3::new(-50.0, b, 0.0);
        let p = start_momentum(&binary, camera, Vec3::X).unwrap();
        let impact = camera.cross(p).length();
        let (end, _) = march(&binary, camera, Vec3::X);
        if impact < 0.99 * edge {
            assert_eq!(end, BinaryRayEnd::Shadow { hole: 0 }, "{b} {impact}");
        } else if impact > 1.01 * edge {
            assert!(
                matches!(end, BinaryRayEnd::Sky { .. }),
                "{b} {impact}: {end:?}"
            );
        }
    }
}

#[test]
fn both_holes_cast_their_own_shadow() {
    let binary = pair(12.0);
    let camera = Vec3::new(0.0, 0.0, 40.0);
    for (index, hole) in binary.holes.into_iter().enumerate() {
        let direction = hole.truncate() - camera;
        let (end, _) = march(&binary, camera, direction);
        assert_eq!(end, BinaryRayEnd::Shadow { hole: index });
    }
    // Far to the side of both, the sky.
    let (end, _) = march(&binary, camera, Vec3::new(30.0, 0.0, -40.0));
    assert!(matches!(end, BinaryRayEnd::Sky { .. }), "{end:?}");
}

#[test]
fn the_sky_is_where_the_reference_says() {
    // Whole rays, f32 twin against the f64 reference: where on the sky each comes from.
    let binary = pair(12.0);
    let holes = reference(&binary);
    let camera = Vec3::new(3.0, -10.0, 25.0);
    let mut compared = 0;
    for i in 0..24 {
        let t = i as f32 / 23.0;
        let direction = Vec3::new(-0.5 + t, 0.35, -1.0).normalize();
        let (BinaryRayEnd::Sky { direction: seen }, _) = march(&binary, camera, direction) else {
            continue;
        };
        let p32 = start_momentum(&binary, camera, direction).unwrap();
        let mut x = camera.as_dvec3();
        let mut p = superposed::null_momentum(&holes, x, p32.as_dvec3().normalize()).unwrap();
        let escape = f64::from(BINARY_RAY_SKY_M) * 1.05;
        let mut velocity = DVec3::ZERO;
        for _ in 0..200_000 {
            let (dx, _) = superposed::ray_rates(&holes, x, p);
            velocity = dx;
            if x.length() > escape && x.dot(dx) < 0.0 {
                break;
            }
            let closest = holes
                .iter()
                .map(|hole| (x - hole.centre).length())
                .fold(f64::INFINITY, f64::min);
            (x, p) = superposed::ray_step(&holes, x, p, -0.002 * closest / dx.length());
        }
        let want = -velocity.normalize();
        let error = seen.as_dvec3().angle_between(want);
        assert!(error < 2e-3, "{i}: {error}");
        compared += 1;
    }
    assert!(compared > 12, "{compared}");
}

#[test]
fn the_pattern_marks_the_two_hemispheres() {
    assert!(sky_pattern(Vec3::new(0.3, 0.2, 0.9).normalize()).x > 0.2);
    let below = sky_pattern(Vec3::new(0.3, 0.2, -0.9).normalize());
    assert!(below.z > below.x);
}

#[test]
fn a_shadow_is_black_and_the_sky_clear_without_stars() {
    let binary = pair(12.0);
    let camera = Vec3::new(0.0, 0.0, 40.0);
    let lapse = camera_lapse(&binary, camera);
    assert!(lapse > 0.9 && lapse < 1.0);
    let hole = binary.holes[0].truncate();
    assert_eq!(
        composite(&binary, camera, hole - camera, lapse, false, true, no_gas),
        Vec4::new(0.0, 0.0, 0.0, 1.0)
    );
    let away = Vec3::new(0.0, 0.0, 1.0);
    assert_eq!(
        composite(&binary, camera, away, lapse, false, false, no_gas),
        Vec4::ZERO
    );
    assert_eq!(
        composite(&binary, camera, away, lapse, true, false, no_gas).w,
        1.0
    );
}

/// A gas texture with no gas.
fn no_gas(_: Vec2) -> Vec4 {
    Vec4::new(0.0, 0.5, 0.5, 1.0)
}

/// The pair with a disc from `34 M` to `70 M` at `T_s = 10⁵ K`.
fn with_disc() -> RayBinary {
    RayBinary {
        disc: Vec4::new(34.0, 70.0, 1.0e5, 0.5),
        ..pair(14.0)
    }
}

#[test]
fn the_disc_profile_is_the_thin_discs() {
    let binary = with_disc();
    let peak = disc_profile(&binary, 49.0 / 36.0 * 34.0);
    assert!((peak.y - 1.0).abs() < 1e-4, "{peak}");
    assert!((peak.x / (1.0e5 * PEAK_FLUX.powf(0.25)) - 1.0).abs() < 1e-4);
    assert!(disc_profile(&binary, 34.0).y.abs() < 1e-6);
    assert!(disc_profile(&binary, 60.0).y < disc_profile(&binary, 45.0).y);
    // The streams: the peak temperature and their own flux.
    let stream = disc_profile(&binary, 10.0);
    assert_eq!(stream, Vec2::new(peak.x, 0.5));
}

#[test]
fn light_crosses_the_disc_where_it_lies() {
    // From straight above, looking down at a point of the disc: the crossing is (nearly) there.
    let binary = with_disc();
    let camera = Vec3::new(0.0, 0.0, 90.0);
    let target = Vec3::new(45.0, 20.0, 0.0);
    let mut seen = None;
    let (end, _) = march_with(&binary, camera, target - camera, |crossing| {
        seen = Some(*crossing);
        true
    });
    assert_eq!(end, BinaryRayEnd::Disc);
    let crossing = seen.unwrap();
    // Bent towards the pair on its way in: about 2M/b of the 90 M it falls, a few M, inward.
    let shift = crossing.position - target;
    assert!(
        shift.length() > 0.5 && shift.length() < 5.0,
        "{}",
        crossing.position
    );
    assert!(shift.dot(target) < 0.0, "{}", crossing.position);
    assert!(hamiltonian(&binary, crossing.position, crossing.momentum).abs() < 1e-4);
}

#[test]
fn gas_coming_towards_the_camera_is_blueshifted() {
    let binary = with_disc();
    let camera = Vec3::new(0.0, -90.0, 10.0);
    let lapse = camera_lapse(&binary, camera);
    let position = Vec3::new(50.0, 0.0, 0.0);
    let momentum = start_momentum(&binary, position, position - camera).unwrap();
    let speed = 50.0_f32.powf(-0.5);
    // Moving along −y, towards the camera, and away from it.
    let towards = redshift(
        &binary,
        position,
        momentum,
        Vec3::new(0.0, -speed, 0.0),
        lapse,
    )
    .unwrap();
    let away = redshift(
        &binary,
        position,
        momentum,
        Vec3::new(0.0, speed, 0.0),
        lapse,
    )
    .unwrap();
    assert!(towards > 1.0 && away < 1.0, "{towards} {away}");
    // Special relativity's Doppler factor, near enough (the light here is close to along y).
    let doppler = ((1.0 + speed) / (1.0 - speed)).sqrt();
    assert!((towards / away / (doppler * doppler) - 1.0).abs() < 0.05);
}

#[test]
fn covered_gas_is_drawn_and_hides_what_is_behind() {
    let binary = with_disc();
    let camera = Vec3::new(0.0, -60.0, 60.0);
    let lapse = camera_lapse(&binary, camera);
    let target = Vec3::new(10.0, 45.0, 0.0);
    // Fully covered, moving round the centre of mass at Kepler's speed.
    let gas = |uv: Vec2| {
        let phi = uv.x * std::f32::consts::TAU;
        let r = uv.y * uv.y * 70.0;
        let v = r.max(1.0).powf(-0.5) * Vec2::new(-phi.sin(), phi.cos());
        Vec4::new(1.0, 0.5 + 0.5 * v.x, 0.5 + 0.5 * v.y, 1.0)
    };
    let seen = composite(&binary, camera, target - camera, lapse, false, false, gas);
    assert_eq!(seen.w, 1.0);
    assert!(seen.truncate().max_element() > 0.0);
    // The same pixel without gas, and without stars, is clear.
    let clear = composite(
        &binary,
        camera,
        target - camera,
        lapse,
        false,
        false,
        no_gas,
    );
    assert_eq!(clear, Vec4::ZERO);
    // The test pattern paints the disc, but not the cavity.
    let painted = composite(&binary, camera, target - camera, lapse, true, false, no_gas);
    assert_eq!(painted.w, 1.0);
    let hole = binary.holes[0].truncate();
    let shadow = composite(&binary, camera, hole - camera, lapse, true, false, no_gas);
    assert_eq!(shadow, Vec4::new(0.0, 0.0, 0.0, 1.0));
}
