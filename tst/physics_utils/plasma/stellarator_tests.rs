//! Tests for [`crate::physics_utils::plasma::stellarator`], `#[path]`-included into it: its coils make the published shape's field, leave room for a blanket, and push and hold no more than can be borne.

use super::*;
use crate::physics_utils::plasma::bent::{energy_j, least_steel_m3, most_t, pushes_n_m};
use crate::physics_utils::plasma::constants::{COIL_LEG_MAY_PA, VACUUM_PERMEABILITY};
use crate::physics_utils::plasma::traced::Traced;

/// As it would be built: a ring of `13 m`, `8.6 T`, `20 MA/m²`.
const MAJOR_M: f64 = 13.0;

fn built() -> Vec<BentCoil> {
    coils(MAJOR_M, 8.6, 20.0e6)
}

fn size(a: Place) -> f64 {
    a.iter().map(|x| x * x).sum::<f64>().sqrt()
}

fn apart(a: Place, b: Place) -> f64 {
    size([a[0] - b[0], a[1] - b[1], a[2] - b[2]])
}

/// The area within the plasma's edge at `phi`.
fn section_m2(phi: f64) -> f64 {
    let at = |k: usize| edge_m(MAJOR_M, TAU * k as f64 / 400.0, phi);
    let ring = (0..400).map(|k| (at(k), at(k + 1)));
    let sum: f64 = ring.map(|(a, b)| a.0 * b.1 - a.1 * b.0).sum();
    0.5 * sum.abs()
}

#[test]
fn its_field_round_the_ring_is_all_its_current() {
    // Ampère's law, for a circle all the coils go through.
    let all = built();
    let through: f64 = all.iter().map(|c| c.amps.abs()).sum();
    let by_law = VACUUM_PERMEABILITY * through / (TAU * MAJOR_M);
    assert!((by_law / 8.6 - 1.0).abs() < 1.0e-4, "{by_law}");
}

#[test]
fn hardly_any_of_the_field_goes_through_the_plasmas_edge() {
    let all = built();
    let (mut sum, mut area, mut most) = (0.0, 0.0, 0.0_f64);
    for i in 0..24 {
        for j in 0..40 {
            let (theta, phi) = (TAU * j as f64 / 40.0, 0.25 * TAU * (i as f64 + 0.5) / 24.0);
            let at = |t: f64, p: f64| {
                let (r, z) = edge_m(MAJOR_M, t, p);
                [r * p.cos(), r * p.sin(), z]
            };
            let e = 1.0e-5;
            let slope = |a: Place, b: Place| [0, 1, 2].map(|k| (a[k] - b[k]) / (2.0 * e));
            let one = slope(at(theta + e, phi), at(theta - e, phi));
            let two = slope(at(theta, phi + e), at(theta, phi - e));
            let out = [
                one[1] * two[2] - one[2] * two[1],
                one[2] * two[0] - one[0] * two[2],
                one[0] * two[1] - one[1] * two[0],
            ];
            let b = field_t(&all, at(theta, phi));
            let share = (0..3).map(|k| b[k] * out[k]).sum::<f64>() / (size(b) * size(out));
            sum += share * share * size(out);
            area += size(out);
            most = most.max(share.abs());
        }
    }
    let usual = (sum / area).sqrt();
    println!("{usual} of the field crosses it, {most} at most");
    assert!(usual < 4.5e-3 && most < 0.02);
}

#[test]
fn lines_keep_to_surfaces_past_its_edge_and_wind_as_published() {
    let all = built();
    let field = |at: Place| field_t(&all, at);
    let traced = Traced {
        field: &field,
        alike: ALIKE,
        steps: 60,
    };
    let middle = traced.middle((1.2 * MAJOR_M, 0.0)).unwrap();
    let of = |out: f64| {
        traced
            .line(middle, (middle.0 + out, middle.1), 150)
            .unwrap()
    };
    let inner = of(0.2);
    // Landreman and Paul (2021): `0.423` in the middle, `0.416` at the edge, where the section is as large as the plasma's.
    println!("middle: {} at {middle:?}", inner.twist);
    assert!((inner.twist.abs() - 0.423).abs() < 0.003);
    let plasma_m2 = section_m2(0.0);
    let (edge_r, _) = edge_m(MAJOR_M, 0.0, 0.0);
    let edge = of(edge_r - middle.0);
    println!("edge: {}, {} m² of {plasma_m2}", edge.twist, edge.area_m2);
    assert!((edge.twist.abs() - 0.416).abs() < 0.004);
    assert!((edge.area_m2 / plasma_m2 - 1.0).abs() < 0.04);
    assert!(edge.rough < 3.0e-3, "{}", edge.rough);
    // There is some to spare: a fifth more section still closes.
    let past = of(edge_r - middle.0 + 0.12);
    println!("past it: {} m², {}", past.area_m2, past.rough);
    assert!(past.area_m2 > 1.15 * plasma_m2 && past.rough < 5.0e-3);
}

#[test]
fn there_is_room_between_its_coils_and_before_them() {
    let all = built();
    let (mut plasma_m, mut next_m) = (f64::INFINITY, f64::INFINITY);
    for kind in 0..6 {
        let coil = &all[4 * kind];
        for at in &coil.middle {
            for i in 0..90 {
                for j in 0..30 {
                    let phi = TAU * i as f64 / 90.0;
                    let (r, z) = edge_m(MAJOR_M, TAU * j as f64 / 30.0, phi);
                    let edge = [r * phi.cos(), r * phi.sin(), z];
                    plasma_m = plasma_m.min(apart(*at, edge) - 0.5 * coil.pack_m.0);
                }
            }
            for (_, other) in all.iter().enumerate().filter(|(k, _)| *k != 4 * kind) {
                let near = other.middle.iter().map(|p| apart(*at, *p));
                let half = 0.5 * (coil.pack_m.0 + other.pack_m.0);
                next_m = next_m.min(near.fold(f64::INFINITY, f64::min) - half);
            }
        }
    }
    println!("{plasma_m} m to the plasma, {next_m} m to the next");
    // The blanket, wall and shield of ours take `1.1 m`; what is left is for the case and what holds it.
    assert!(plasma_m > 1.6 && next_m > 0.6);
}

#[test]
fn it_holds_little_over_half_the_energy_of_the_first_set_and_pushes_no_harder_than_a_tokamaks_leg()
{
    let all = built();
    let energy = energy_j(&all);
    let steel_t = 7.9 * least_steel_m3(energy, COIL_LEG_MAY_PA);
    println!("{} GJ, {steel_t} t at least", energy * 1.0e-9);
    assert!((2.7e11..3.0e11).contains(&energy), "{energy:e}");
    let mut most = 0.0_f64;
    for kind in 0..6 {
        let pushes = pushes_n_m(&all, 4 * kind, &|_| [0.0; 3]);
        most = pushes.iter().map(|p| size(*p)).fold(most, f64::max);
    }
    println!("{} MN/m at most", most * 1.0e-6);
    // Our tokamaks' inner legs bear some `160 MN/m`.
    assert!((1.0e8..1.6e8).contains(&most), "{most:e}");
    let peak = (0..6)
        .map(|kind| most_t(&all, 4 * kind))
        .fold(0.0, f64::max);
    println!("{peak} T at most in a winding");
    assert!((13.5..15.0).contains(&peak), "{peak}");
}

/// Its inside, as the app has it.
fn inside() -> Inside {
    let coils = built();
    Inside::new(MAJOR_M, &|at| field_t(&coils, at), [97, 97], 96, 0.3).unwrap()
}

#[test]
fn its_inner_surfaces_are_the_ones_lines_keep_to() {
    let now = std::time::Instant::now();
    let inside = inside();
    println!("{:?}; within each: {:.3?}", now.elapsed(), inside.shares);
    // The edge is where it should be, and a place found is where it was asked for.
    for (theta, phi) in [(0.3, 0.2), (2.0, 1.1), (4.4, 2.9), (5.9, 3.3)] {
        let level = inside.level(edge_m(MAJOR_M, theta, phi), phi);
        assert!((level - 1.0).abs() < 5.0e-3, "{level}");
        let spot = inside.spot(0.37, theta, phi);
        assert!((inside.level(spot, phi) - 0.37).abs() < 1.0e-9);
    }
    // Lines in the exact field, from places between the surfaces that were followed: how far each strays from the one it began on.
    let coils = built();
    let field = |at: Place| field_t(&coils, at);
    let traced = Traced {
        field: &field,
        alike: ALIKE,
        steps: LAYERS,
    };
    std::thread::scope(|s| {
        for out in [0.2_f64, 0.45, 0.7, 0.9] {
            let (inside, traced) = (&inside, &traced);
            s.spawn(move || {
                let mut at = inside.spot(out * out, 0.0, 0.0);
                let (mut low, mut high) = (f64::INFINITY, 0.0_f64);
                for _ in 0..40 {
                    let all = traced.through(at).unwrap();
                    for (k, p) in all.iter().enumerate().step_by(6) {
                        let level = inside.level(*p, round_at(k)).sqrt();
                        (low, high) = (low.min(level), high.max(level));
                    }
                    at = all[LAYERS];
                }
                println!("{out}: {low:.3} to {high:.3}");
                assert!(high - low < 0.03, "{out}: {low} {high}");
            });
        }
    });
}

#[test]
fn its_table_of_the_field_is_the_field() {
    let coils = built();
    let inside = inside();
    let (mut worst, mut sum, mut count) = (0.0_f64, 0.0, 0);
    for ([r, z, phi], _) in inside.births(500, |_| 1.0) {
        let (s, c) = phi.sin_cos();
        let [x, y, up] = field_t(&coils, [r * c, r * s, z]);
        let exact = [x * c + y * s, y * c - x * s, up];
        let [b, _] = inside.table.between([r, z], phi);
        let off = (0..3)
            .map(|i| (b[i] - exact[i]).powi(2))
            .sum::<f64>()
            .sqrt()
            / exact[1].abs();
        (worst, sum, count) = (worst.max(off), sum + off * off, count + 1);
    }
    println!(
        "off by {:.2e}, {worst:.2e} at most",
        (sum / f64::from(count)).sqrt()
    );
    assert!(count == 500 && worst < 5.0e-3, "{worst}");
}

#[test]
fn ions_are_born_where_the_plasma_is_dense() {
    let inside = inside();
    let mean = |density: &dyn Fn(f64) -> f64| {
        let all = inside.births(4000, density);
        assert_eq!(all.len(), 4000);
        all.iter().map(|b| b.1).sum::<f64>() / 4000.0
    };
    // Of the share of the volume further in, the mean is a half; weighed by `1 − x`, a third.
    let (even, peaked) = (mean(&|_| 1.0), mean(&|x| 1.0 - x));
    println!("{even} {peaked}");
    assert!((even - 0.5).abs() < 0.01 && (peaked - 1.0 / 3.0).abs() < 0.01);
}
