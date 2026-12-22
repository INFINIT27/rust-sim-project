use super::*;
use crate::sky::catalogue::CatalogueStar;
use crate::sky::constants::FACES;
use crate::sky::cube::texel_solid_angle;
use crate::sky::frame::equatorial;

#[test]
fn the_map_puts_right_ascension_zero_in_the_middle_increasing_leftwards() {
    let map = equirect_of(360, 180, |_| [0.0; 3]);
    let (x, y) = map.pixel_of(equatorial(0.0, 0.0));
    assert!((x - 180.0).abs() < 1.0e-9 && (y - 90.0).abs() < 1.0e-9);
    // Right ascension 90° is a quarter of the way in from the left, 270° three quarters.
    let (x, _) = map.pixel_of(equatorial(90.0, 0.0));
    assert!((x - 90.0).abs() < 1.0e-9, "{x}");
    let (x, _) = map.pixel_of(equatorial(270.0, 0.0));
    assert!((x - 270.0).abs() < 1.0e-9, "{x}");
    // North is at the top.
    let (_, y) = map.pixel_of(equatorial(0.0, 60.0));
    assert!((y - 30.0).abs() < 1.0e-9, "{y}");
}

#[test]
fn sampling_reads_back_a_smooth_sky() {
    let sky = |d: DVec3| [(1.0 + d.x) as f32, (1.0 + d.z) as f32, 0.5];
    let map = equirect_of(720, 360, sky);
    for &(ra, dec) in &[(10.0, 20.0), (200.0, -45.0), (359.9, 0.0), (0.1, 0.0)] {
        let d = equatorial(ra, dec);
        let got = map.sample(d);
        let want = sky(d);
        for c in 0..2 {
            // Half floats and one pixel's curvature.
            assert!(
                (got[c] - want[c]).abs() < 3.0e-3,
                "{ra} {dec}: {got:?} {want:?}"
            );
        }
    }
}

#[test]
fn the_pixels_solid_angles_add_up_to_the_sphere() {
    let map = equirect_of(64, 32, |_| [0.0; 3]);
    let total: f64 = (0..map.height)
        .map(|y| map.pixel_solid_angle(y) * map.width as f64)
        .sum();
    assert!((total - 4.0 * std::f64::consts::PI).abs() < 0.01, "{total}");
}

/// A map with `stars` drawn into it as small Gaussians round in angle, each holding
/// `scale · 10^(−0.4 V)` of luminance times solid angle, white.
fn drawn(stars: &[CatalogueStar], scale: f64, width: usize) -> Equirect {
    let mut map = equirect_of(width, width / 2, |_| [0.0; 3]);
    let pixel = std::f64::consts::TAU / width as f64;
    let sigma = 0.8 * pixel;
    for star in stars {
        let (x, y) = map.pixel_of(star.direction);
        let flux = scale * 10f64.powf(-0.4 * star.v);
        for py in (y as i64 - 8)..=(y as i64 + 8) {
            if py < 0 || py >= map.height as i64 {
                continue;
            }
            for px in (x as i64 - 16)..=(x as i64 + 16) {
                let (px, py) = (px.rem_euclid(width as i64) as usize, py as usize);
                let ra = 180.0 - (px as f64 + 0.5) / width as f64 * 360.0;
                let dec = 90.0 - (py as f64 + 0.5) / map.height as f64 * 180.0;
                let angle = equatorial(ra, dec).angle_between(star.direction);
                let light = flux * (-0.5 * (angle / sigma).powi(2)).exp()
                    / (std::f64::consts::TAU * sigma * sigma);
                let pixel = &mut map.pixels[py * width + px];
                let total = f32::from(pixel[0]) + light as f32;
                *pixel = [exr::prelude::f16::from_f32(total); 3];
            }
        }
    }
    map
}

#[test]
fn calibration_recovers_the_scale_a_map_was_drawn_with() {
    // 60,000 stars spread over the sky, about ten a patch, drawn with a known scale.
    let stars: Vec<CatalogueStar> = (0..60_000)
        .map(|i| {
            let z = 1.0 - (i as f64 + 0.5) / 30_000.0;
            let r = (1.0 - z * z).sqrt();
            let phi = i as f64 * 2.399_963_229_728_653;
            let spread = ((i * 7919) % 60_000) as f64 / 60_000.0;
            CatalogueStar {
                direction: DVec3::new(r * phi.cos(), r * phi.sin(), z),
                // V 10–11.5 in the north, 8–10 in the south: each range lights its own patches.
                v: if z > 0.0 {
                    10.0 + 1.5 * spread
                } else {
                    8.0 + 2.0 * spread
                },
                b_minus_v: Some(0.5),
                hip: None,
            }
        })
        .collect();
    let scale = 0.5;
    let map = drawn(&stars, scale, 1024);
    let calibration = calibrate(&map, &stars).unwrap();
    assert!(calibration.patches > 3000, "{}", calibration.patches);
    assert!(
        (calibration.overall_scale / scale - 1.0).abs() < 0.03,
        "{} against {scale}",
        calibration.overall_scale
    );
    assert_eq!(calibration.flux_scale(), calibration.by_range[0]);
    // No star brighter than 8 here: only the two fainter ranges are fitted from anything.
    for got in &calibration.by_range[..2] {
        assert!((got / scale - 1.0).abs() < 0.03, "{got} against {scale}");
    }
}

#[test]
fn calibration_refuses_a_map_without_the_stars() {
    let stars: Vec<CatalogueStar> = (0..3000)
        .map(|i| CatalogueStar {
            direction: equatorial(i as f64 * 0.12, (i % 170) as f64 - 85.0),
            v: 10.0,
            b_minus_v: None,
            hip: None,
        })
        .collect();
    let empty = equirect_of(512, 256, |_| [0.0; 3]);
    assert!(calibrate(&empty, &stars).is_err());
}

#[test]
fn the_glow_holds_each_stars_light() {
    let stars = [
        CatalogueStar {
            direction: equatorial(33.0, 21.0),
            v: 0.0,
            b_minus_v: Some(0.65),
            hip: None,
        },
        CatalogueStar {
            direction: equatorial(250.0, -70.0),
            v: 2.5,
            b_minus_v: None,
            hip: None,
        },
    ];
    let face = 32;
    let glow = star_glow(&stars, 1.0, face);
    assert_eq!(glow.len(), FACES);
    // Radiance times each texel's solid angle, summed, in luminance: the stars' light.
    let mut total = 0.0;
    for faces in &glow {
        for y in 0..face {
            for x in 0..face {
                let t = faces[y * face + x];
                let luminance =
                    (LUMINANCE[0] * t[0] + LUMINANCE[1] * t[1] + LUMINANCE[2] * t[2]) as f64;
                let (u, v) = (
                    (x as f64 + 0.5) / face as f64,
                    (y as f64 + 0.5) / face as f64,
                );
                total += luminance * texel_solid_angle(face, u, v);
            }
        }
    }
    let want = 1.0 + 10f64.powf(-1.0);
    assert!(
        (total - want).abs() / want < 1.0e-4,
        "{total} against {want}"
    );
}

#[test]
fn a_detail_is_found_by_its_name() {
    assert_eq!(detail("8k").unwrap().face, 2048);
    assert!(detail("2k").is_none());
}
