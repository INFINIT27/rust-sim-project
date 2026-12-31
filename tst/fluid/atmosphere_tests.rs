//! Tests of the two layers of air.

use super::*;
use crate::projects::interstellar::random::Rng;

const DAY_S: f64 = 86_400.0;

/// The Earth's, written out: the defaults may change.
fn setup() -> AirSetup {
    AirSetup {
        radius_m: 6.371e6,
        turn_rad_s: 7.292e-5,
        deformation_radius_m: 7.0e5,
        heating_s: 25.0 * DAY_S,
        heating_shear_m_s: 30.0,
        drag_s: 3.0 * DAY_S,
        filter_s: 0.25 * DAY_S,
    }
}

fn stirred(setup: AirSetup, truncation: usize, longitudes: usize, seed: u64) -> Atmosphere {
    let mut rng = Rng::new(seed);
    Atmosphere::new(setup, Sphere::new(truncation, longitudes), || {
        f64::from(rng.next_f32_in(0.0, 1.0))
    })
}

fn blow(air: &mut Atmosphere, days: f64, step_s: f64) {
    for _ in 0..(days * DAY_S / step_s).round() as usize {
        air.step(step_s);
    }
}

/// Each latitude's mean.
fn along(air: &Atmosphere, field: &[f64]) -> Vec<f64> {
    field
        .chunks(air.sphere.longitudes)
        .map(|row| row.iter().sum::<f64>() / row.len() as f64)
        .collect()
}

/// The root of the mean square over the sphere.
fn size(air: &Atmosphere, field: &[f64]) -> f64 {
    let squares: Vec<f64> = field.iter().map(|v| v * v).collect();
    air.sphere.mean(&squares).sqrt()
}

#[test]
fn a_lone_wave_drifts_west_at_the_exact_rate() {
    // One harmonic carries only itself: Rossby and Haurwitz's wave keeps its shape and turns at
    // −2Ω/(n(n+1)), and one whose layers oppose at −2Ω/(n(n+1) + 2a²/R²), however strong.
    let (m, n) = (4, 5);
    for (sign, stiff) in [(1.0, 0.0), (-1.0, 2.0 * (6.371e6f64 / 7.0e5).powi(2))] {
        let mut air = stirred(setup().free(), 21, 64, 1);
        let k = air.sphere.index(m, n);
        for (layer, streams) in air.streams.iter_mut().enumerate() {
            streams.fill(Complex::default());
            streams[k] = Complex::new([1.0, sign][layer] * 2.0e7, 0.0);
        }
        blow(&mut air, 5.0, 1_800.0);
        let drift = -2.0 * 7.292e-5 / ((n * (n + 1)) as f64 + stiff);
        let angle = -(m as f64) * drift * 5.0 * DAY_S;
        let expected = Complex::new(angle.cos(), angle.sin()).times(2.0e7);
        let miss = air.streams[0][k]
            .plus(expected.times(-1.0))
            .squared()
            .sqrt()
            / 2.0e7;
        assert!(miss < 1e-4, "{sign}: {miss}");
        let rest: f64 = (0..air.sphere.count())
            .filter(|i| *i != k)
            .map(|i| air.streams[0][i].squared())
            .sum();
        assert!(rest.sqrt() < 1e-6 * 2.0e7, "{sign}: {}", rest.sqrt());
    }
}

#[test]
fn free_air_keeps_its_energy_and_enstrophy() {
    let mut air = stirred(setup(), 42, 128, 2);
    blow(&mut air, 12.0, 1_800.0);
    // Stormy by now; nothing drives or slows it from here.
    let mut free = stirred(setup().free(), 42, 128, 2);
    free.streams = air.streams.clone();
    let (energy, enstrophy) = (free.energy(), free.enstrophy());
    blow(&mut free, 3.0, 1_800.0);
    let (e, z) = (
        free.energy() / energy - 1.0,
        free.enstrophy() / enstrophy - 1.0,
    );
    println!("energy {e:e}, enstrophy {z:e}");
    assert!(e.abs() < 1e-4, "energy {e:e}");
    assert!(z.abs() < 1e-3, "enstrophy {z:e}");
}

#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn storms_grow_on_a_slope_of_temperature_and_nowhere_else() {
    let north = |shear: f64| {
        let mut air = stirred(
            AirSetup {
                heating_shear_m_s: shear,
                ..setup()
            },
            42,
            128,
            3,
        );
        let before = size(&air, &air.wind(1).north);
        blow(&mut air, 25.0, 1_800.0);
        let after = size(&air, &air.wind(1).north);
        // Warm air is what rises in them: that is where they take their energy from.
        let rising = air.rising_pa_s();
        let warmth: Harmonics = air.streams[0]
            .iter()
            .zip(&air.streams[1])
            .map(|(a, b)| a.plus(b.times(-1.0)))
            .collect();
        let warmth = air.sphere.field(&warmth, Part::Value);
        let mean = along(&air, &warmth);
        let width = air.sphere.longitudes;
        let gives: Vec<f64> = (0..warmth.len())
            .map(|k| {
                let north = air.sphere.sines[k / width].signum();
                north * (warmth[k] - mean[k / width]) * rising[k]
            })
            .collect();
        (after / before, air.sphere.mean(&gives))
    };
    let (sloped, gives) = north(30.0);
    let (flat, _) = north(0.0);
    println!("grew {sloped:.2} times on a slope, {flat:.2} on none; {gives:e}");
    // The stir itself dies away first, by the drag and the wear.
    assert!(sloped > 1.3, "{sloped}");
    assert!(sloped > 5.0 * flat, "{sloped} {flat}");
    assert!(gives > 0.0);
}

#[test]
fn as_much_air_rises_as_sinks() {
    let mut air = stirred(setup(), 42, 128, 4);
    blow(&mut air, 15.0, 1_800.0);
    let rising = air.rising_pa_s();
    let (mean, size) = (air.sphere.mean(&rising), size(&air, &rising));
    println!("mean {mean:e} of {size}");
    assert!(mean.abs() < 0.05 * size, "{mean} of {size}");
}

#[test]
fn each_seed_has_its_own_weather_and_always_the_same() {
    let north = |seed| {
        let mut air = stirred(setup(), 21, 64, seed);
        blow(&mut air, 10.0, 1_800.0);
        air.wind(0).north
    };
    let (one, again, other) = (north(5), north(5), north(6));
    assert_eq!(one, again);
    let apart: f64 = one.iter().zip(&other).map(|(a, b)| (a - b).powi(2)).sum();
    let own: f64 = one.iter().map(|a| a * a).sum();
    assert!(apart > 0.5 * own, "{apart} of {own}");
}

/// The mean winds of days `from..to`, both halves of the globe put together, by latitude from 0 to 90
/// in steps of ten degrees, above and below; the root of the mean square of the rising air; and the
/// fastest wind.
fn climate(truncation: usize, longitudes: usize, step_s: f64, from: f64, to: f64) -> Climate {
    let mut air = stirred(setup(), truncation, longitudes, 7);
    let mut winds = [[0.0; 9]; 2];
    let mut weights = [0.0; 9];
    let (mut rising, mut fastest, mut days) = (0.0, 0.0f64, 0.0);
    for day in 0..to as usize {
        blow(&mut air, 1.0, step_s);
        let above = air.wind(0);
        for (e, n) in above.east.iter().zip(&above.north) {
            fastest = fastest.max(e.hypot(*n));
        }
        if (day as f64) < from {
            continue;
        }
        days += 1.0;
        rising += size(&air, &air.rising_pa_s());
        for (layer, winds) in winds.iter_mut().enumerate() {
            let mean = along(&air, &air.wind(layer).east);
            for (j, east) in mean.iter().enumerate() {
                let band = (air.sphere.sines[j].abs().asin().to_degrees() / 10.0) as usize;
                winds[band] += air.sphere.weights[j] * east;
                if layer == 0 {
                    weights[band] += air.sphere.weights[j];
                }
            }
        }
    }
    for layer in &mut winds {
        for (wind, weight) in layer.iter_mut().zip(weights) {
            *wind /= weight;
        }
    }
    let out = Climate {
        above: winds[0],
        below: winds[1],
        rising: rising / days,
        fastest,
    };
    println!("T{truncation}: {out:.2?}");
    out
}

#[derive(Debug)]
struct Climate {
    above: [f64; 9],
    below: [f64; 9],
    rising: f64,
    fastest: f64,
}

#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn the_winds_blow_where_the_earth_s_do() {
    let c = climate(42, 128, 1_800.0, 30.0, 90.0);
    // At the ground: easterlies from the tropics to 30°, westerlies between 30° and 60°.
    assert!(c.below[..3].iter().all(|u| (-8.0..-1.0).contains(u)));
    assert!(c.below[3..6].iter().all(|u| (1.0..12.0).contains(u)));
    // Above: a jet in the middle latitudes.
    let jet = c.above.iter().fold(0.0, |most: f64, u| most.max(*u));
    assert!((20.0..40.0).contains(&jet), "{jet}");
    assert!(c.above[3..6].contains(&jet));
    // The step is stable up to 2.8 a/(42 × 1,800 s) = 236 m/s.
    assert!(c.fastest < 150.0, "{}", c.fastest);
}

#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn a_grid_twice_as_fine_has_the_same_climate() {
    let coarse = climate(42, 128, 1_800.0, 30.0, 130.0);
    let fine = climate(85, 256, 900.0, 30.0, 130.0);
    for (a, b) in [(coarse.above, fine.above), (coarse.below, fine.below)] {
        for (a, b) in a.iter().zip(b) {
            assert!((a - b).abs() < 5.0, "{a} {b}");
        }
    }
    assert!((coarse.rising / fine.rising - 1.0).abs() < 0.3);
}
