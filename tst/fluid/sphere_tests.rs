//! Tests of the spherical-harmonics transform.

use super::*;

/// `f(latitude's sine, longitude)` on the grid.
fn drawn(grid: &Sphere, f: impl Fn(f64, f64) -> f64) -> Vec<f64> {
    let width = grid.longitudes;
    grid.sines
        .iter()
        .flat_map(|&mu| (0..width).map(move |i| (mu, TAU * i as f64 / width as f64)))
        .map(|(mu, longitude)| f(mu, longitude))
        .collect()
}

fn furthest(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max)
}

#[test]
fn harmonics_written_out_by_hand_come_back_with_their_slopes() {
    let grid = Sphere::new(10, 32);
    // P(1,0) = √(3/2) μ; P(2,1) = √(15/4) μ √(1−μ²); P(3,3) = √(35/32) (1−μ²)^(3/2).
    type Case = (usize, usize, fn(f64) -> f64, fn(f64) -> f64);
    let cases: [Case; 3] = [
        (
            0,
            1,
            |mu| 1.5f64.sqrt() * mu,
            |mu| 1.5f64.sqrt() * (1.0 - mu * mu),
        ),
        (
            1,
            2,
            |mu| 3.75f64.sqrt() * mu * (1.0 - mu * mu).sqrt(),
            |mu| 3.75f64.sqrt() * (1.0 - 2.0 * mu * mu) * (1.0 - mu * mu).sqrt(),
        ),
        (
            3,
            3,
            |mu| (35.0f64 / 32.0).sqrt() * (1.0 - mu * mu).powf(1.5),
            |mu| -(35.0f64 / 32.0).sqrt() * 3.0 * mu * (1.0 - mu * mu).powf(1.5),
        ),
    ];
    for (m, n, value, slope) in cases {
        let mut c = vec![Complex::default(); grid.count()];
        c[grid.index(m, n)] = Complex::new(1.0, 0.0);
        let twice = if m == 0 { 1.0 } else { 2.0 };
        let order = m as f64;
        let expected =
            |of: fn(f64) -> f64| drawn(&grid, move |mu, l| twice * of(mu) * (order * l).cos());
        assert!(furthest(&grid.field(&c, Part::Value), &expected(value)) < 1e-12);
        assert!(furthest(&grid.field(&c, Part::North), &expected(slope)) < 1e-12);
        let east = drawn(&grid, |mu, l| {
            -twice * order * value(mu) * (order * l).sin()
        });
        assert!(furthest(&grid.field(&c, Part::East), &east) < 1e-12);
    }
}

#[test]
fn a_field_survives_the_way_there_and_back() {
    let grid = Sphere::new(42, 128);
    let c: Harmonics = grid
        .orders()
        .map(|(m, n)| {
            let k = (m * 57 + n * 131) as f64;
            Complex::new(k.sin(), if m == 0 { 0.0 } else { k.cos() })
        })
        .collect();
    let back = grid.harmonics(&grid.field(&c, Part::Value));
    let worst = c
        .iter()
        .zip(&back)
        .map(|(a, b)| a.plus(b.times(-1.0)).squared().sqrt())
        .fold(0.0, f64::max);
    assert!(worst < 1e-12, "{worst}");
    // Every weight adds up to the sphere's height, 2, and the mean of a constant is itself.
    assert!((grid.weights.iter().sum::<f64>() - 2.0).abs() < 1e-13);
    assert!((grid.mean(&vec![3.0; grid.places()]) - 3.0).abs() < 1e-13);
}

#[test]
fn a_place_between_the_grid_s_is_read_between_its_values() {
    let grid = Sphere::new(42, 128);
    let field = drawn(&grid, |mu, l| mu + 0.1 * l.sin());
    for (latitude, longitude) in [(0.3, 1.0), (-1.2, -2.0), (1.5, 6.2), (0.0, 0.0)] {
        let latitude: f64 = latitude;
        let read = grid.at(&field, latitude, longitude);
        let expected = latitude.sin() + 0.1 * f64::sin(longitude);
        assert!(
            (read - expected).abs() < 1.5e-3,
            "{latitude} {longitude}: {read} {expected}"
        );
    }
    // Right over a pole: a field that slopes across it is what it is half way over.
    let slope = drawn(&grid, |mu, l| (1.0 - mu * mu).sqrt() * l.cos());
    for (latitude, longitude) in [(1.57, 0.5), (-1.56, 3.0), (1.55, 5.0)] {
        let latitude: f64 = latitude;
        let expected = latitude.cos() * f64::cos(longitude);
        assert!((grid.at(&slope, latitude, longitude) - expected).abs() < 2e-4);
    }
}
