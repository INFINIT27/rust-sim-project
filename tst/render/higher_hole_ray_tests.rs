//! Tests for [`crate::render::higher_hole_ray`], `#[path]`-included into it: the shader's twin against the exact paths of light.

use super::*;
use crate::physics_utils::dimensions::holes::{light_circle, shadow_radius, slice_radius};
use crate::render::constants::{HIGHER_HOLE_RAY_MAX_STEPS, HIGHER_HOLE_RAY_STEP_FRACTION};

fn hole(dimensions: u32) -> RayHigherHole {
    RayHigherHole {
        power: dimensions as i32 - 3,
        step_fraction: HIGHER_HOLE_RAY_STEP_FRACTION,
        max_steps: HIGHER_HOLE_RAY_MAX_STEPS,
        slide: 0.0,
    }
}

/// The angle light swings through between `from` horizons out (nought: for ever far) and its nearest point `near`, by the exact integral `∫ du / √(1/b² - u² (1 - u^p))` with `u = 1/r`,
/// taken over `u = sin(s) / near` so that its end is no trouble.
fn swing(near: f64, from: f64, p: i32) -> f64 {
    let top = 1.0 / near;
    let begin = if from == 0.0 {
        0.0
    } else {
        (near / from).asin()
    };
    let g = |u: f64| u * u * (1.0 - u.powi(p));
    let pieces = 4_000;
    let width = (std::f64::consts::FRAC_PI_2 - begin) / f64::from(pieces);
    let mut total = 0.0;
    for i in 0..pieces {
        let s = begin + (f64::from(i) + 0.5) * width;
        let u = top * s.sin();
        total += top * s.cos() / (g(top) - g(u)).sqrt() * width;
    }
    total
}

/// How far aside light aims whose nearest point is `near`.
fn aside(near: f64, p: i32) -> f64 {
    near / (1.0 - near.powi(-p)).sqrt()
}

/// The direction a camera at `r` on the z axis looks in for light aimed `b` aside: towards the hole, and off to `x`.
fn look(r: f64, b: f64, p: i32) -> Vec3 {
    let sine = b * (1.0 - r.powi(-p)).sqrt() / r;
    Vec3::new(sine as f32, 0.0, -(1.0 - sine * sine).sqrt() as f32)
}

/// N. Tsukamoto et al. (2014), eq. 3.14 and 3.16: a faint bend is `2`, `3 π / 4`, `8 / 3` and `15 π / 16` times `(1/b)^p`.
#[test]
fn the_exact_integral_bends_faint_light_as_is_published() {
    let pi = std::f64::consts::PI;
    for (p, published) in [
        (1, 2.0),
        (2, 0.75 * pi),
        (3, 8.0 / 3.0),
        (4, 15.0 * pi / 16.0),
    ] {
        let near = 200.0_f64.powf(1.0 / f64::from(p)) * 3.0;
        let bend = 2.0 * swing(near, 0.0, p) - pi;
        let ours = bend * aside(near, p).powi(p);
        assert!((ours / published - 1.0).abs() < 0.01, "{p}: {ours}");
    }
}

#[test]
fn light_ends_where_the_exact_integral_says() {
    for dimensions in 4..=10 {
        let p = dimensions as i32 - 3;
        let light = shadow_radius(dimensions).unwrap();
        for r in [6.0, 26.0] {
            for share in [1.02, 1.1, 1.5, 2.5] {
                // The nearest point of light aimed so far aside, by halving.
                let b = light * share;
                if b > 0.9 * r {
                    continue;
                }
                let (mut low, mut high) = (
                    crate::physics_utils::dimensions::holes::light_circle(dimensions).unwrap(),
                    b,
                );
                for _ in 0..80 {
                    let middle = 0.5 * (low + high);
                    if aside(middle, p) < b {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                let angle = swing(low, r, p) + swing(low, 0.0, p);
                let wanted = Vec3::new(angle.sin() as f32, 0.0, angle.cos() as f32);
                let (end, steps) = march(
                    &hole(dimensions),
                    &[],
                    &RayBand::round(&[]),
                    Vec3::Z * r as f32,
                    look(r, b, p),
                );
                let LightEnd::Sky(_, way) = end else {
                    panic!("{dimensions}, {share}: {end:?}")
                };
                let direction = way.truncate();
                assert_eq!(way.w, 0.0, "light in our space stays there");
                let off = direction.distance(wanted);
                // A pixel of the opening view is under a thousandth of a radian. By the shadow light swings round, and what is off grows with it.
                let within = if share < 1.05 { 1.0e-2 } else { 1.5e-3 };
                assert!(off < within, "{dimensions}, {r}, {share}: {off}");
                assert!(steps < HIGHER_HOLE_RAY_MAX_STEPS / 2, "{steps}");
            }
        }
    }
}

#[test]
fn the_shadow_is_as_wide_as_light_says() {
    for dimensions in 4..=10 {
        let r = 26.0;
        let (mut dark, mut lit) = (0.5, 6.0);
        for _ in 0..24 {
            let middle = 0.5 * (dark + lit);
            let (end, ..) = march(
                &hole(dimensions),
                &[],
                &RayBand::round(&[]),
                Vec3::Z * r as f32,
                look(r, middle, dimensions as i32 - 3),
            );
            if end == LightEnd::Dark {
                dark = middle;
            } else {
                lit = middle;
            }
        }
        let wanted = shadow_radius(dimensions).unwrap();
        assert!((lit / wanted - 1.0).abs() < 1.0e-3, "{dimensions}: {lit}");
    }
}

#[test]
fn steps_half_as_long_end_in_the_same_place() {
    for dimensions in 4..=10 {
        let coarse = hole(dimensions);
        let fine = RayHigherHole {
            step_fraction: 0.5 * coarse.step_fraction,
            max_steps: 2 * coarse.max_steps,
            ..coarse
        };
        let mut worst = 0.0f32;
        for i in 0..60 {
            let b = shadow_radius(dimensions).unwrap() * (1.05 + 0.05 * f64::from(i));
            let end = |ray: &RayHigherHole| {
                let camera = Vec3::Z * 26.0;
                let way = look(26.0, b, dimensions as i32 - 3);
                match march(ray, &[], &RayBand::round(&[]), camera, way).0 {
                    LightEnd::Sky(_, way) => way,
                    other => panic!("{other:?}"),
                }
            };
            let off = end(&coarse).distance(end(&fine));
            worst = worst.max(off);
            assert!(off < 1.0e-3, "{dimensions}, {b}: {off}");
        }
        let past = march(
            &coarse,
            &[],
            &RayBand::round(&[]),
            Vec3::Z * 26.0,
            look(26.0, 6.0, dimensions as i32 - 3),
        );
        println!("{dimensions}: worst {worst:.1e} rad, {} steps", past.1);
        assert!((60..=80).contains(&past.1), "{}", past.1);
    }
}

fn balls() -> Vec<RayBall> {
    [(2.0, 0.3), (4.0, 1.4), (6.0, 3.6), (8.0, 4.7), (8.0, 0.0)]
        .into_iter()
        .map(|(r, angle): (f32, f32)| RayBall {
            place: Vec4::new(r * angle.cos(), 0.0, r * angle.sin(), 0.0),
            radius: 0.16,
        })
        .collect()
}

/// Where it matters little, a ball is where it looks to be.
#[test]
fn a_ball_far_from_the_hole_is_seen_where_it_is() {
    let ball = RayBall {
        place: Vec4::new(8.0, 0.0, 20.0, 0.0),
        radius: 0.16,
    };
    let camera = Vec3::new(8.0, 3.0, 26.0);
    let way = (ball.place.truncate() - camera).normalize();
    let band = RayBand::round(&[ball]);
    let (end, ..) = march(&hole(10), &[ball], &band, camera, way);
    let LightEnd::Body(0, facing) = end else {
        panic!("{end:?}")
    };
    assert!(facing > 0.99, "{facing}");
    let beside = (ball.place.truncate() + Vec3::X * 0.2 - camera).normalize();
    assert!(matches!(
        march(&hole(10), &[ball], &band, camera, beside).0,
        LightEnd::Sky(..)
    ));
}

/// One right behind the hole is seen all round it.
#[test]
fn a_ball_behind_the_hole_is_seen_over_and_under_it() {
    for dimensions in [4, 5, 7] {
        let ball = RayBall {
            place: Vec4::Z * -8.0,
            radius: 0.16,
        };
        let band = RayBand::round(&[ball]);
        for side in [1.0, -1.0] {
            let seen = (0..2_000).any(|i| {
                let up = side * i as f32 * 1.0e-4;
                let way = Vec3::new(0.0, up, -1.0).normalize();
                let camera = Vec3::Z * 26.0;
                matches!(
                    march(&hole(dimensions), &[ball], &band, camera, way).0,
                    LightEnd::Body(..)
                )
            });
            assert!(seen, "{dimensions}, {side}");
        }
    }
}

/// Looking for bodies only where they are finds as many as looking everywhere.
#[test]
fn nothing_is_missed_for_the_band() {
    let bodies = balls();
    let everywhere = RayBand {
        out: (-1.0, f32::MAX),
        up: (f32::MIN, f32::MAX),
    };
    let camera = Vec3::new(0.0, 12.0, 23.0);
    let mut met = 0;
    for i in 0..160 {
        for j in 0..120 {
            let aim = Vec3::new(i as f32 * 0.125 - 10.0, 0.0, j as f32 * 0.17 - 10.0);
            let way = (aim - camera).normalize();
            let ray = |band: &RayBand| march(&hole(5), &bodies, band, camera, way);
            let found = ray(&RayBand::round(&bodies));
            assert_eq!(found, ray(&everywhere));
            met += usize::from(matches!(found.0, LightEnd::Body(..)));
        }
    }
    assert!(met > 10, "{met}");
}

#[test]
fn a_camera_inside_sees_nothing() {
    let (end, _) = march(&hole(5), &[], &RayBand::round(&[]), Vec3::X * 0.9, Vec3::X);
    assert_eq!(end, LightEnd::Dark);
}

/// `hole` with our space `slide` beside its middle.
fn beside(dimensions: u32, slide: f32) -> RayHigherHole {
    RayHigherHole {
        slide,
        ..hole(dimensions)
    }
}

/// The length, by the hole's own measure, of a step `v` in our space at `camera`: outward lengths are longer by one over the lapse.
fn measured(hole: &RayHigherHole, camera: Vec3, v: Vec3) -> f32 {
    let place = camera.extend(hole.slide);
    let outward = place.normalize().dot(v.extend(0.0));
    let lapse = 1.0 - depth(hole, place.length());
    (v.dot(v) + outward * outward * (1.0 / lapse - 1.0)).sqrt()
}

/// The eye's directions are the same length and as far apart by the hole's measure of our space, so that what it sees is not squeezed.
#[test]
fn an_eye_beside_the_hole_measures_as_space_does() {
    for slide in [0.0, 0.7, 2.0] {
        let hole = beside(5, slide);
        let camera = Vec3::new(0.5, 1.5, 1.2);
        let n = camera.normalize();
        let side = n.any_orthonormal_vector();
        let one = measured(&hole, camera, sent(&hole, camera, n));
        for turn in 0..8 {
            let (sine, cosine) = (turn as f32 * 0.4).sin_cos();
            let sent = |d: Vec3| sent(&hole, camera, d);
            let (a, b) = (
                sent(n * cosine + side * sine),
                sent(side * cosine - n * sine),
            );
            for v in [a, b] {
                assert!((measured(&hole, camera, v) / one - 1.0).abs() < 1.0e-5);
            }
            // At right angles: the sum's length is √2.
            let both = measured(&hole, camera, a + b) / one;
            assert!((both - std::f32::consts::SQRT_2).abs() < 1.0e-5, "{both}");
        }
    }
}

/// Seen from our space beside the hole, light comes from where the exact integral says, out of our space: turned into the plane it goes in, and back.
#[test]
fn light_from_out_of_our_space_ends_where_the_exact_integral_says() {
    let mut followed = 0;
    for dimensions in [5, 6, 10] {
        let p = dimensions as i32 - 3;
        for slide in [0.5_f32, 1.5, 2.5] {
            let hole = beside(dimensions, slide);
            let camera = Vec3::new(0.0, 12.0, 23.0);
            let place = camera.extend(slide).as_dvec4();
            let (r, e1) = (place.length(), place.normalize());
            for i in 0..12 {
                let aim = Vec3::new(i as f32 * 0.5 - 2.0, 0.3, 0.1) - camera;
                let aim = aim.normalize();
                let v = sent(&hole, camera, aim).extend(0.0).as_dvec4();
                // How far aside it is aimed: its spin over its energy.
                let outward = v.dot(e1);
                let across = v - outward * e1;
                let lapse = 1.0 - r.powi(-p);
                let energy = (outward * outward + lapse * across.length_squared()).sqrt();
                let b = across.length() * r / energy;
                if b < 1.1 * shadow_radius(dimensions).unwrap() {
                    continue;
                }
                let (mut low, mut high) = (light_circle(dimensions).unwrap(), b);
                for _ in 0..80 {
                    let middle = 0.5 * (low + high);
                    if aside(middle, p) < b {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                let angle = swing(low, r, p) + swing(low, 0.0, p);
                let wanted = e1 * angle.cos() + across.normalize() * angle.sin();
                // Along the hidden direction too: it says which stars are seen.
                let wanted = wanted.as_vec4();
                let (end, ..) = march(&hole, &[], &RayBand::round(&[]), camera, aim);
                let LightEnd::Sky(_, direction) = end else {
                    panic!("{dimensions}, {slide}, {i}: {end:?}")
                };
                let off = direction.distance(wanted);
                assert!(off < 1.5e-3, "{dimensions}, {slide}, {i}: {off}");
                followed += 1;
            }
        }
    }
    assert!(followed > 50, "{followed}");
}

/// From afar the shadow is what our space cuts of the whole one, and past that there is none.
#[test]
fn the_shadow_shrinks_and_is_gone_as_our_space_moves_away() {
    let far = 100.0;
    for dimensions in 5..=10 {
        let whole = shadow_radius(dimensions).unwrap();
        let dark = |slide: f64, aside: f32| {
            let way = Vec3::new(aside, 0.0, -far).normalize();
            let hole = beside(dimensions, slide as f32);
            march(&hole, &[], &RayBand::round(&[]), Vec3::Z * far, way).0 == LightEnd::Dark
        };
        for share in [0.0, 0.4, 0.8, 0.97] {
            let slide = share * whole;
            let wanted = slice_radius(whole, slide).unwrap() as f32;
            assert!(dark(slide, 0.99 * wanted), "{dimensions}, {share}");
            assert!(!dark(slide, 1.01 * wanted), "{dimensions}, {share}");
        }
        for i in 0..200 {
            assert!(!dark(1.005 * whole, i as f32 * 0.01));
        }
    }
}

/// A ball out of our space by less than its size is seen smaller, and by more not at all.
#[test]
fn a_body_leaving_our_space_shrinks_and_is_gone() {
    // Far from the hole, where light goes straight.
    let camera = Vec3::new(40.0, 0.0, 10.0);
    let seen = |aside: f32| {
        let ball = RayBall {
            place: Vec4::new(40.0, 0.0, 0.0, 1.0 + aside),
            radius: 0.5,
        };
        let band = RayBand::round(&[ball]);
        let hits = (0..1_000).filter(|i| {
            let way = Vec3::new(*i as f32 * 1.0e-3, 0.0, -10.0).normalize();
            let end = march(&beside(10, 1.0), &[ball], &band, camera, way).0;
            matches!(end, LightEnd::Body(..))
        });
        hits.count() as f32 * 1.0e-3
    };
    for aside in [0.0_f32, 0.3, 0.4] {
        let wanted = (0.25 - aside * aside).sqrt();
        assert!((seen(aside) - wanted).abs() < 0.01, "{}", seen(aside));
    }
    assert_eq!(seen(0.51), 0.0);
}
