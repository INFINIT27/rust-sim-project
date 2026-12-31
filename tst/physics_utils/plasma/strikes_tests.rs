use super::*;
use crate::physics_utils::plasma::bent::field_t;
use crate::physics_utils::plasma::stellarator::coils;
use std::sync::OnceLock;

const MAJOR_M: f64 = 13.0;

fn inside() -> &'static Inside {
    static INSIDE: OnceLock<Inside> = OnceLock::new();
    INSIDE.get_or_init(|| {
        let all = coils(MAJOR_M, 8.0, 20.0e6);
        Inside::new(MAJOR_M, &|at| field_t(&all, at), [97, 97], 96, 0.3).unwrap()
    })
}

fn landed(wall_m: f64, wanders: f64) -> Landed {
    let hits = strikes(inside(), wall_m, wanders, 6000);
    // A few are still on their way.
    println!("{} of 6000 landed", hits.len());
    assert!(hits.len() > 5000);
    Landed::of(inside().outside(wall_m), &hits)
}

/// How alike two are: `1` if they land on the same places, `0` if on none of the same.
fn alike(a: &Landed, b: &Landed) -> f64 {
    let each = a.share_m2.iter().zip(&b.share_m2).zip(&a.area_m2);
    each.map(|((x, y), m2)| x.min(*y) * m2).sum()
}

#[test]
fn its_wall_is_as_far_off_all_round_as_asked() {
    let wall = inside().outside(0.2);
    for (way, phi) in [(0.3, 0.2), (2.0, 1.1), (4.4, 2.9), (5.9, 3.3)] {
        let (r, z) = wall.spot(way, phi);
        let near = (0..4000)
            .map(|k| inside().spot(1.0, TAU * f64::from(k) / 4000.0, phi))
            .map(|p| (p.0 - r).hypot(p.1 - z))
            .fold(f64::INFINITY, f64::min);
        assert!((near - 0.2).abs() < 2.0e-3, "{near}");
        let m = wall.middle(phi);
        let on = |by: f64| (m.0 + by * (r - m.0), m.1 + by * (z - m.1));
        assert!(wall.is_past(on(1.001), phi) && !wall.is_past(on(0.999), phi));
    }
}

#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn what_leaks_out_lands_on_stripes_that_do_not_mind_where_the_wall_is() {
    // Bader et al. (2017), §III B: "the position of the helical strike lines do not differ significantly".
    let (near, far) = (landed(0.1, 1.1e-5), landed(0.2, 1.1e-5));
    let whole: f64 = far.area_m2.iter().sum();
    let all: f64 = far
        .share_m2
        .iter()
        .zip(&far.area_m2)
        .map(|(s, a)| s * a)
        .sum();
    assert!((all - 1.0).abs() < 0.02, "{all}");
    let ((_, near_m2), (_, far_m2)) = (near.catching(0.8), far.catching(0.8));
    println!(
        "{near_m2:.0} and {far_m2:.0} m² catch four fifths, of {whole:.0}; alike by {:.2}",
        alike(&near, &far)
    );
    assert!(far_m2 < 0.2 * whole && far_m2 < near_m2 && near_m2 < 0.3 * whole);
    assert!(alike(&near, &far) > 0.6);
    // As likely as not to be the same if there were no stripes: spread evenly they would share far less with them.
    let even = Landed {
        share_m2: vec![1.0 / whole; far.share_m2.len()],
        ..far.clone()
    };
    assert!(alike(&even, &far) < 0.5);
}

#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn wandering_twice_as_far_it_lands_wider_in_the_same_places() {
    // As the root of the rate, in one stripe; here the stripes are not alone.
    let (slow, fast) = (landed(0.2, 1.1e-5), landed(0.2, 4.4e-5));
    let (narrow, wide) = (slow.catching(0.5).1, fast.catching(0.5).1);
    println!("{narrow:.0} and {wide:.0} m² catch half");
    assert!((1.4..2.6).contains(&(wide / narrow)));
    assert!(fast.most_m2() < slow.most_m2());
}

#[test]
fn the_cells_cover_the_wall_and_each_place_is_in_its_own() {
    let wall = inside().outside(0.15);
    let one = Landed::of(wall.clone(), &[]);
    // The wall's area, cut five times as fine.
    let place = |i: usize, j: usize| {
        let phi = PI_ROUND * i as f64 / 240.0;
        let (r, z) = wall.spot(TAU * j as f64 / 450.0, phi);
        [r * phi.cos(), r * phi.sin(), z]
    };
    let mut fine = 0.0;
    for i in 0..240 {
        for j in 0..450 {
            let (o, a, b) = (place(i, j), place(i + 1, j), place(i, j + 1));
            let (x, y) = (
                [0, 1, 2].map(|k| a[k] - o[k]),
                [0, 1, 2].map(|k| b[k] - o[k]),
            );
            fine += 2.0
                * ((x[1] * y[2] - x[2] * y[1]).powi(2)
                    + (x[2] * y[0] - x[0] * y[2]).powi(2)
                    + (x[0] * y[1] - x[1] * y[0]).powi(2))
                .sqrt();
        }
    }
    let area: f64 = one.area_m2.iter().sum();
    println!("{area:.0} m² of {fine:.0}");
    assert!((area / fine - 1.0).abs() < 0.01);
    for (i, j) in [(0, 0), (7, 30), (47, 89)] {
        let phi = PI_ROUND * (i as f64 + 0.5) / CELLS[0] as f64;
        let way = TAU * (j as f64 + 0.5) / CELLS[1] as f64;
        assert_eq!(
            Landed::cell(&wall, wall.spot(way, phi), phi),
            i * CELLS[1] + j
        );
    }
}

const PI_ROUND: f64 = std::f64::consts::PI;

#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn steps_half_as_long_find_the_same_stripes() {
    let wall = inside().outside(0.15);
    let by = |step_m: f64, count: usize| {
        let now = std::time::Instant::now();
        let landed = Landed::of(
            wall.clone(),
            &stepped(inside(), 0.15, 1.1e-5, count, step_m),
        );
        println!(
            "steps of {step_m} m: half on {:.0} m², four fifths on {:.0}, most {:.4} /m², {:.1?}",
            landed.catching(0.5).1,
            landed.catching(0.8).1,
            landed.most_m2(),
            now.elapsed()
        );
        landed
    };
    let whole = by(STEP_M, 12_000);
    let half = by(0.5 * STEP_M, 12_000);
    // As alike as two that differ only by the lines they were made of.
    println!("alike by {:.3}", alike(&whole, &half));
    assert!(alike(&whole, &half) > 0.85);
    assert!((half.catching(0.8).1 / whole.catching(0.8).1 - 1.0).abs() < 0.08);
}
