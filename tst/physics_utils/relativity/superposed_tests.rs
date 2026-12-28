//! Tests for [`crate::physics_utils::relativity::superposed`], `#[path]`-included into it.
//!
//! The closed-form inverse is held to a numerical one; light to staying light, to Einstein's bend
//! round one hole, and, far from both, to the bend round their total mass.

use super::*;

/// Two holes of `q = 0.8`, `M = 1`, `separation` apart on the `x` axis about the origin.
fn pair(separation: f64) -> [Hole; 2] {
    let (heavy, light) = (1.0 / 1.8, 0.8 / 1.8);
    [
        Hole {
            mass: heavy,
            centre: DVec3::X * (light * separation),
        },
        Hole {
            mass: light,
            centre: -DVec3::X * (heavy * separation),
        },
    ]
}

fn points() -> Vec<DVec3> {
    (0..30)
        .map(|i| {
            let x = f64::from(i);
            DVec3::new(
                9.0 * (0.71 * x).sin(),
                4.0 * (1.3 * x).cos() + 0.5,
                3.0 * (0.37 * x).sin(),
            )
        })
        .collect()
}

#[test]
fn the_closed_form_inverse_is_the_inverse() {
    let holes = pair(10.0);
    for x in points() {
        let g = metric(&holes, x);
        let inverse = invert(g).unwrap();
        for (i, p) in points().into_iter().enumerate() {
            let p_t = -1.0 + 0.1 * i as f64;
            let p4 = [p_t, p.x, p.y, p.z];
            let mut numerical = 0.0;
            for mu in 0..4 {
                for nu in 0..4 {
                    numerical += inverse[mu][nu] * p4[mu] * p4[nu];
                }
            }
            let closed = inverse_quadratic(&holes, x, p_t, p);
            assert!(
                (closed - numerical).abs() < 1e-9 * (1.0 + numerical.abs()),
                "{x} {p}: {closed} {numerical}"
            );
        }
    }
}

#[test]
fn the_holes_can_be_swapped() {
    let holes = pair(10.0);
    let swapped = [holes[1], holes[0]];
    for x in points() {
        let p = DVec3::new(0.3, -0.8, 0.5);
        assert!((hamiltonian(&holes, x, p) - hamiltonian(&swapped, x, p)).abs() < 1e-14);
    }
}

#[test]
fn a_null_momentum_is_null() {
    let holes = pair(10.0);
    for x in points() {
        let d = DVec3::new(0.6, -0.48, 0.64);
        let p = null_momentum(&holes, x, d).unwrap();
        assert!(hamiltonian(&holes, x, p).abs() < 1e-12, "{x}");
        assert!(p.dot(d) > 0.0);
    }
}

/// Light coming in along `+x` at height `b`, from `x = −reach` to `x = reach`: how much it is bent,
/// and the largest `|H|` on the way.
fn bend(holes: &[Hole; 2], b: f64, reach: f64) -> (f64, f64) {
    let mut x = DVec3::new(-reach, b, 0.0);
    let mut p = null_momentum(holes, x, DVec3::X).unwrap();
    let mut worst: f64 = 0.0;
    while x.x < reach {
        let nearest = holes
            .iter()
            .map(|hole| (x - hole.centre).length())
            .fold(f64::INFINITY, f64::min);
        (x, p) = ray_step(holes, x, p, 0.02 * nearest);
        worst = worst.max(hamiltonian(holes, x, p).abs());
    }
    let (velocity, _) = ray_rates(holes, x, p);
    (velocity.angle_between(DVec3::X), worst)
}

#[test]
fn light_round_one_hole_bends_as_einstein_said() {
    // The other hole is all but massless and far off: one hole of mass 1. Einstein's 4M/b; the next
    // order, (15π/4)(M/b)², is 0.003% of it at b = 1e5, and the light starts and ends 1e4 b away.
    let holes = [
        Hole {
            mass: 1.0,
            centre: DVec3::ZERO,
        },
        Hole {
            mass: 1.0e-12,
            centre: DVec3::new(0.0, -1.0e12, 0.0),
        },
    ];
    let b = 1.0e5;
    let (angle, worst) = bend(&holes, b, 1.0e9);
    assert!((angle / (4.0 / b) - 1.0).abs() < 1e-4, "{angle}");
    assert!(worst < 1e-9, "{worst}");
}

#[test]
fn far_from_both_light_bends_round_their_total_mass() {
    let holes = pair(10.0);
    let b = 2000.0;
    let (angle, _) = bend(&holes, b, 1.0e6);
    // The pair's quadrupole, (10/2000)², and the next order, are well under 1%.
    assert!((angle / (4.0 / b) - 1.0).abs() < 1e-2, "{angle}");
}

#[test]
fn light_passing_between_the_holes_stays_light() {
    // The pair along `z`, and the light through the gap between them, well clear of either horizon.
    let holes = pair(10.0).map(|hole| Hole {
        centre: DVec3::new(0.0, 0.0, hole.centre.x),
        ..hole
    });
    let (_, worst) = bend(&holes, 0.5, 400.0);
    assert!(worst < 1e-8, "{worst}");
}

/// Einstein's bend of light with impact parameter `b` round one hole of mass `1`, however strong: `2∫du/√(1/b² − u² + 2u³) − π` from
/// `0` to the nearest it comes, by the substitution that takes the root out of the end.
fn bend_by_quadrature(b: f64) -> f64 {
    // The nearest it comes: the largest root of r³ − b² r + 2b² = 0.
    let nearest = 2.0 * b / 3.0_f64.sqrt() * ((-(27.0_f64.sqrt()) / b).acos() / 3.0).cos();
    let u0 = 1.0 / nearest;
    // u = u0 (1 − s²): the integrand is then smooth.
    let steps = 20_000;
    let h = 1.0 / f64::from(steps);
    let sum: f64 = (0..steps)
        .map(|k| {
            let s = (f64::from(k) + 0.5) * h;
            let u = u0 * (1.0 - s * s);
            // 1/b² − u² + 2u³ with its root at u0 divided out.
            let rest = u0 + u - 2.0 * (u0 * u0 + u0 * u + u * u);
            2.0 * u0.sqrt() / rest.sqrt() * h
        })
        .sum();
    2.0 * sum - std::f64::consts::PI
}

#[test]
fn light_that_all_but_falls_in_swings_round_as_far_as_it_should() {
    let holes = [
        Hole {
            mass: 1.0,
            centre: DVec3::ZERO,
        },
        Hole {
            mass: 1.0e-12,
            centre: DVec3::new(0.0, -1.0e12, 0.0),
        },
    ];
    let reach = 1.0e5;
    for b in [6.0, 5.5, 5.357, 5.2027] {
        let mut x = DVec3::new(-reach, b, 0.0);
        let mut p = null_momentum(&holes, x, DVec3::X).unwrap();
        let (from, _) = ray_rates(&holes, x, p);
        // How far its direction has turned, whole turns and all.
        let mut turned = 0.0;
        let mut heading = from;
        while x.length() <= reach * 1.001 {
            (x, p) = ray_step(&holes, x, p, 0.01 * x.length());
            let (now, _) = ray_rates(&holes, x, p);
            turned += heading.angle_between(now);
            heading = now;
        }
        let expected = bend_by_quadrature(b);
        println!("b {b}: {turned} for {expected}");
        assert!(
            (turned / expected - 1.0).abs() < 2e-3,
            "{b}: {turned} {expected}"
        );
    }
}
