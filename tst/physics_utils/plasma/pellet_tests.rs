//! Tests for [`crate::physics_utils::plasma::pellet`].
//!
//! Compiled into `src/physics_utils/plasma/pellet.rs` via `#[path]`.

use super::*;
use std::f64::consts::PI;

#[test]
fn the_law_is_the_published_one_at_the_point_it_is_written_for() {
    // 39 grams a second of deuterium at 2 keV, 2 mm and 10¹⁴/cm³; and its three powers.
    let per_s = |r, n, t| ablation_per_s(r, n, t);
    let at = per_s(0.002, 1.0e20, 2.0);
    assert!((at * DEUTERON.mass_kg * 1.0e3 / 39.0 - 1.0).abs() < 1.0e-12);
    assert!((per_s(0.002, 1.0e20, 4.0) / at / 2.0_f64.powf(5.0 / 3.0) - 1.0).abs() < 1.0e-12);
    assert!((per_s(0.004, 1.0e20, 2.0) / at / 2.0_f64.powf(4.0 / 3.0) - 1.0).abs() < 1.0e-12);
    assert!((per_s(0.002, 8.0e20, 2.0) / at / 2.0 - 1.0).abs() < 1.0e-12);
}

#[test]
fn a_pellets_atoms_fill_its_volume() {
    let pellet = Pellet {
        volume_m3: 92.0e-9,
        tritium_share: 0.5,
    };
    // 92 mm³, the largest of US ITER's: a little over five thousand billion billion.
    assert!((pellet.atoms() / 5.6e21 - 1.0).abs() < 0.02);
    let ball = 4.0 / 3.0 * PI * radius_m(pellet.atoms()).powi(3);
    assert!((ball / pellet.volume_m3 - 1.0).abs() < 1.0e-12);
}

#[test]
fn in_an_even_plasma_it_goes_as_far_as_the_law_integrates_to() {
    // N ∝ r³ and dN/dt ∝ −r^(4/3) give r^(5/3) falling evenly: gone after (9/5)·N/(dN/dt at the start).
    let atoms = 5.0e21;
    let (speed, kev, density) = (300.0, 1.5, 7.0e19);
    let first = ablation_per_s(radius_m(atoms), density, kev);
    let far = 9.0 / 5.0 * atoms / first * speed;
    let points = track(
        atoms,
        (4.0, 0.5),
        (0.8, -0.6),
        speed,
        1.0e-3,
        5.0,
        |_, _| Some((density, kev)),
    );
    let ((r, z), left) = *points.last().unwrap();
    assert_eq!(left, 0.0);
    let went = (r - 4.0).hypot(z - 0.5);
    assert!((went / far - 1.0).abs() < 0.005, "{went} {far}");
    assert!(
        ((r - 4.0) / (z - 0.5) + 0.8 / 0.6).abs() < 1.0e-9,
        "straight"
    );
    assert!(points.windows(2).all(|w| w[1].1 <= w[0].1));
}

#[test]
fn it_loses_nothing_outside_and_stops_where_it_leaves() {
    let slab = |r: f64, _: f64| (4.5..4.6).contains(&r).then_some((1.0e19, 0.05));
    let points = track(5.0e21, (4.0, 0.0), (1.0, 0.0), 300.0, 1.0e-3, 5.0, slab);
    let before = points.iter().find(|p| p.0 .0 > 4.49).unwrap();
    assert_eq!(before.1, 1.0);
    let ((r, _), left) = *points.last().unwrap();
    assert!((r - 4.6).abs() < 2.0e-3 && left > 0.9 && left < 1.0);
    // Into nothing at all it goes its reach.
    let none = track(5.0e21, (4.0, 0.0), (1.0, 0.0), 300.0, 0.01, 1.0, |_, _| {
        None
    });
    assert_eq!(none.len(), 101);
}
