//! Tests of the clouds.

use super::*;
use crate::fluid::atmosphere::AirSetup;
use crate::fluid::sphere::Complex;

/// Air that turns about an axis as a solid, once in `period_s`: about the poles' or, `over` them,
/// about one through the equator. Nothing changes it, as nothing here steps it.
fn turning(period_s: f64, over: bool) -> Atmosphere {
    let setup = AirSetup {
        radius_m: 6.371e6,
        turn_rad_s: 7.292e-5,
        deformation_radius_m: 7.0e5,
        heating_s: f64::INFINITY,
        heating_shear_m_s: 0.0,
        drag_s: f64::INFINITY,
        filter_s: f64::INFINITY,
    };
    let mut air = Atmosphere::new(setup, Sphere::new(42, 128), || 0.5);
    // ψ = −(turn) a² times the sine of the latitude about the axis: P(1,0) = √(3/2) μ, and
    // 2 P(1,1) cos λ = √3 √(1 − μ²) cos λ, whose axis is at longitude 0.
    let size = -TAU / period_s * 6.371e6f64.powi(2);
    let (m, share) = [(0, 1.5f64.sqrt()), (1, 3.0f64.sqrt())][usize::from(over)];
    let k = air.sphere.index(m, 1);
    for stream in &mut air.streams {
        stream[k] = Complex::new(size / share, 0.0);
    }
    air
}

/// A picture that is nowhere the same: cloud between `0` and `1`, smooth.
fn waves(width: usize) -> Picture {
    let cloud = (0..width * width / 2)
        .map(|k| {
            let (row, column) = (k / width, k % width);
            let latitude = PI * (0.5 - (row as f64 + 0.5) / (width / 2) as f64);
            let longitude = TAU * ((column as f64 + 0.5) / width as f64 - 0.5);
            let [x, y, z] = direction(latitude, longitude);
            0.4 + 0.3 * x * y + 0.2 * z
        })
        .collect();
    Picture::new(width, cloud)
}

#[test]
fn the_first_clouds_are_the_picture() {
    let picture = waves(256);
    let frame = Clouds::new(&picture).frame();
    for k in (0..frame.layings[0].len()).step_by(97) {
        let [x, y, z, cloudiness] = frame.layings[0][k];
        let there = picture.at([x, y, z]);
        let seen = cover(cloudiness, [there, (0.9, 0.1)], frame.first_share);
        assert!((seen - there.0).abs() < 1e-3, "{k}: {seen} {}", there.0);
    }
}

#[test]
fn clouds_are_carried_round_with_the_air_and_over_the_poles() {
    // A quarter of a turn in 18 hours. Each place's air must have come from a quarter of a turn
    // back, which over the poles only works if they are crossed rightly.
    for over in [false, true] {
        let air = turning(72.0 * 3_600.0, over);
        let mut clouds = Clouds::new(&waves(256));
        for _ in 0..18 {
            clouds.step(&air, 3_600.0, || 0.0);
        }
        let mut worst = 0.0f32;
        for (now, start) in clouds.sources[0].iter().zip(laid(0.0)) {
            let [x, y, z] = start;
            let from = if over { [x, z, -y] } else { [y, -x, z] };
            let apart: f32 = now.iter().zip(from).map(|(a, b)| (a - b).powi(2)).sum();
            worst = worst.max(apart.sqrt());
        }
        println!("over {over}: worst {worst}");
        // One place of the grid is 0.012 wide. Round the poles, the straight lines between the winds'
        // own places make them a little slow; over them, all is as near as a quarter of a place.
        assert!(worst < if over { 0.003 } else { 0.012 }, "{worst}");
    }
}

#[test]
fn clouds_gather_where_air_rises_and_clear_where_it_sinks() {
    assert_eq!(gathered(0.4, 0.0), 0.4);
    assert!((gathered(0.4, CLOUD_RISING_PA_S) - 0.7).abs() < 1e-12);
    assert!((gathered(0.4, -CLOUD_RISING_PA_S) - 0.2).abs() < 1e-12);
    for rising in [-50.0, -0.1, 0.1, 50.0] {
        assert!((0.0..=1.0).contains(&gathered(0.0, rising)));
        assert!((0.0..=1.0).contains(&gathered(1.0, rising)));
    }
}

#[test]
fn the_grain_is_laid_afresh_only_while_it_is_not_seen() {
    let air = turning(240.0 * 3_600.0, false);
    let mut clouds = Clouds::new(&waves(256));
    assert_eq!(clouds.first_share(), 1.0);
    let mut before = clouds.clone();
    let mut laid_afresh = [0, 0];
    for _ in 0..96 {
        clouds.step(&air, 3_600.0, || 0.3);
        assert!((clouds.first_share() - before.first_share()).abs() < 0.05);
        let shares = [clouds.first_share(), 1.0 - clouds.first_share()];
        for laying in 0..2 {
            if clouds.ages_s[laying] < before.ages_s[laying] {
                laid_afresh[laying] += 1;
                assert!(shares[laying] < 0.05, "{laying}: {}", shares[laying]);
            }
        }
        before = clouds.clone();
    }
    assert_eq!(laid_afresh, [2, 2]);
}

#[test]
fn between_the_last_row_and_the_pole_it_is_read_across_the_pole() {
    // Each place holds its own direction, so reading at a direction must give it back.
    let own = laid(0.0);
    for north in [1.0, -1.0] {
        for (x, y) in [(0.0, 0.0), (0.003, 0.001), (-0.002, 0.004), (0.0, -0.005)] {
            let read = blended(&own, round_about([x, y, north]));
            assert!((read[0] - x).abs() < 1e-3, "{x} {y}: {read:?}");
            assert!((read[1] - y).abs() < 1e-3, "{x} {y}: {read:?}");
        }
    }
}
