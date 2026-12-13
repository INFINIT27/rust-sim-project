//! Tests for [`crate::fluid::shallow_water`], `#[path]`-included into it.
//!
//! Each case is one of SWASHES's (Delestre et al. 2013, arXiv:1110.0288 v7), with its numbers, and
//! `g = 9.81` as SWASHES takes it. One-dimensional cases run on a single row, walls at its sides.

use super::*;
use crate::fluid::analytic::{
    bernoulli_depth, critical_depth, hydraulic_jump_residual, ritter, stoker, Branch,
};

const G: f64 = 9.81;

fn physics(manning: f64) -> Physics {
    Physics {
        gravity: G,
        manning,
    }
}

/// A single row of `n` cells over `length` metres, with `west` and `east`.
fn channel(n: usize, length: f64, west: Boundary, east: Boundary, manning: f64) -> ShallowWater {
    ShallowWater::new(
        n,
        1,
        length / n as f64,
        1.0,
        physics(manning),
        Boundaries {
            west,
            east,
            south: Boundary::Wall,
            north: Boundary::Wall,
        },
    )
}

/// SWASHES §3.1: `z = 0.2 − 0.05(x − 10)²` for `8 < x < 12`, else `0`, on `[0, 25]`.
fn bump(x: f64) -> f64 {
    if x > 8.0 && x < 12.0 {
        0.2 - 0.05 * (x - 10.0).powi(2)
    } else {
        0.0
    }
}

fn bumpy_channel(n: usize, west: Boundary, east: Boundary) -> ShallowWater {
    let mut water = channel(n, 25.0, west, east, 0.0);
    for i in 0..n {
        let x = water.centre(i, 0).0;
        water.set_bed(i, 0, bump(x));
    }
    water
}

#[test]
fn a_lake_at_rest_over_an_immersed_bump_stays_at_rest() {
    // SWASHES §3.1.1: h + z = 0.5 m, q = 0.
    let mut water = bumpy_channel(250, Boundary::Wall, Boundary::Wall);
    for i in 0..250 {
        let z = water.bed(i, 0);
        water.set_water(i, 0, 0.5 - z, (0.0, 0.0));
    }
    water.advance(20.0);
    for i in 0..250 {
        assert!(
            (water.surface(i, 0) - 0.5).abs() < 1e-13,
            "{i}: {}",
            water.surface(i, 0)
        );
        assert!(water.discharge(i, 0).0.abs() < 1e-13);
    }
}

#[test]
fn a_lake_at_rest_with_an_emerged_bump_stays_at_rest_and_dry_where_it_was() {
    // SWASHES §3.1.2: h + z = max(0.1, z), q = 0. The bump's top stands out of the water.
    let mut water = bumpy_channel(250, Boundary::Wall, Boundary::Wall);
    for i in 0..250 {
        let z = water.bed(i, 0);
        water.set_water(i, 0, (0.1 - z).max(0.0), (0.0, 0.0));
    }
    let dry: Vec<usize> = (0..250).filter(|&i| water.depth(i, 0) == 0.0).collect();
    assert!(!dry.is_empty());
    water.advance(20.0);
    for i in 0..250 {
        if dry.contains(&i) {
            assert_eq!(water.depth(i, 0), 0.0);
        } else {
            assert!((water.surface(i, 0) - 0.1).abs() < 1e-13);
        }
        assert!(water.discharge(i, 0).0.abs() < 1e-13);
    }
}

#[test]
fn walls_keep_every_drop_and_the_depth_never_goes_negative() {
    // A mound of water on an uneven bed in a closed basin, sloshing.
    let mut water = ShallowWater::new(40, 30, 0.5, 0.5, physics(0.03), Boundaries::CLOSED);
    for j in 0..30 {
        for i in 0..40 {
            let (x, y) = water.centre(i, j);
            water.set_bed(i, j, 0.1 * (0.3 * x).sin() * (0.2 * y).cos() + 0.002 * x);
            let mound = 0.4 * (-((x - 8.0).powi(2) + (y - 7.0).powi(2)) / 4.0).exp();
            water.set_water(i, j, 0.05 + mound, (0.0, 0.0));
        }
    }
    let start = water.volume();
    water.advance(10.0);
    assert!((water.volume() / start - 1.0).abs() < 1e-12);
    for j in 0..30 {
        for i in 0..40 {
            assert!(water.depth(i, j) >= 0.0);
        }
    }
}

/// The mean absolute difference of the depth from `exact` over the row, over the mean exact depth.
fn relative_l1(water: &ShallowWater, exact: impl Fn(f64) -> f64) -> f64 {
    let n = water.size().0;
    let (mut error, mut total) = (0.0, 0.0);
    for i in 0..n {
        let h = exact(water.centre(i, 0).0);
        error += (water.depth(i, 0) - h).abs();
        total += h;
    }
    error / total
}

fn dam_break(n: usize, hl: f64, hr: f64) -> ShallowWater {
    // SWASHES §4.1: x0 = 5 m, L = 10 m.
    let mut water = channel(n, 10.0, Boundary::Wall, Boundary::Outflow, 0.0);
    for i in 0..n {
        let h = if water.centre(i, 0).0 <= 5.0 { hl } else { hr };
        water.set_water(i, 0, h, (0.0, 0.0));
    }
    water
}

#[test]
fn ritters_dam_break_on_a_dry_bed() {
    // SWASHES §4.1.2: h_l = 0.005 m on a dry bed, T = 6 s. The error falls as the grid is refined,
    // as a first-order scheme's does, and the front never runs ahead of the exact one.
    let (hl, t) = (0.005, 6.0);
    let mut errors = Vec::new();
    for n in [200, 400, 800] {
        let mut water = dam_break(n, hl, 0.0);
        water.advance(t);
        errors.push(relative_l1(&water, |x| ritter(hl, 5.0, G, t, x).0));
        let front = 5.0 + 2.0 * t * (G * hl).sqrt();
        let (dx, _) = water.cell();
        for i in 0..n {
            if water.centre(i, 0).0 > front + 3.0 * dx {
                assert!(
                    water.depth(i, 0) < 1e-6 * hl,
                    "water ahead of the front at {i}"
                );
            }
        }
    }
    assert!(errors[2] < 0.02, "{errors:?}");
    assert!(errors[1] < errors[0] && errors[2] < errors[1], "{errors:?}");
}

#[test]
fn stokers_dam_break_on_a_wet_bed() {
    // SWASHES §4.1.1: h_l = 0.005 m, h_r = 0.001 m, T = 6 s: the shock stands where Stoker's does.
    let (hl, hr, t) = (0.005, 0.001, 6.0);
    let mut errors = Vec::new();
    for n in [200, 400, 800] {
        let mut water = dam_break(n, hl, hr);
        water.advance(t);
        errors.push(relative_l1(&water, |x| stoker(hl, hr, 5.0, G, t, x).0));
    }
    assert!(errors[2] < 0.01, "{errors:?}");
    assert!(errors[1] < errors[0] && errors[2] < errors[1], "{errors:?}");
}

/// Runs a bump case to its steady state: `n` cells, inflow `q` from the west, depth `h_out` held
/// at the east, starting from still water at `h + z = h_out`.
fn steady_over_bump(n: usize, q: f64, h_out: f64, seconds: f64) -> ShallowWater {
    let mut water = bumpy_channel(
        n,
        Boundary::Inflow {
            discharge: q,
            depth: None,
            span: None,
        },
        Boundary::Depth { depth: h_out },
    );
    for i in 0..n {
        let z = water.bed(i, 0);
        water.set_water(i, 0, (h_out - z).max(0.0), (0.0, 0.0));
    }
    water.advance(seconds);
    water
}

#[test]
fn subcritical_flow_over_a_bump() {
    // SWASHES §3.1.3: q = 4.42 m²/s in, h = 2 m out. Bernoulli's head from the outlet, everywhere,
    // and the same discharge all along. A first-order scheme's error is one cell's worth of the
    // bump's rise, so it halves with the cells: 0.98%, 0.50%, 0.25% when this was written.
    let (q, h_out) = (4.42, 2.0);
    let head = h_out + q * q / (2.0 * G * h_out * h_out);
    let mut errors = Vec::new();
    for n in [125, 250, 500] {
        let water = steady_over_bump(n, q, h_out, 200.0);
        let (mut depth, mut discharge): (f64, f64) = (0.0, 0.0);
        for i in 0..n {
            let x = water.centre(i, 0).0;
            let exact = bernoulli_depth(bump(x), q, head, G, Branch::Subcritical);
            depth = depth.max((water.depth(i, 0) - exact).abs() / exact);
            discharge = discharge.max((water.discharge(i, 0).0 / q - 1.0).abs());
        }
        errors.push((depth, discharge));
    }
    assert!(errors[1].0 < 0.01 && errors[1].1 < 0.01, "{errors:?}");
    for k in 1..3 {
        for (now, before) in [
            (errors[k].0, errors[k - 1].0),
            (errors[k].1, errors[k - 1].1),
        ] {
            let rate = before / now;
            assert!((1.7..2.3).contains(&rate), "{errors:?}");
        }
    }
}

#[test]
fn transcritical_flow_over_a_bump_jumps_where_rankine_hugoniot_says() {
    // SWASHES §3.1.5: q = 0.18 m²/s in, h = 0.33 m out. Subcritical up to the crest, critical on it,
    // supercritical down the far side, then a hydraulic jump back to the outlet's subcritical flow.
    let (q, h_out) = (0.18, 0.33);
    let n = 500;
    let water = steady_over_bump(n, q, h_out, 400.0);
    let hc = critical_depth(q, G);
    let crest_head = hc + 0.2 + q * q / (2.0 * G * hc * hc);
    let outlet_head = h_out + q * q / (2.0 * G * h_out * h_out);
    // Where the jump stands: the first point past the crest whose supercritical depth and the
    // outlet's subcritical depth satisfy Rankine–Hugoniot. Only where the outlet's head can carry
    // the flow over the bed at all: nearer the crest it cannot, and there is no depth to jump to.
    let depths = |x: f64| {
        (
            bernoulli_depth(bump(x), q, crest_head, G, Branch::Supercritical),
            bernoulli_depth(bump(x), q, outlet_head, G, Branch::Subcritical),
        )
    };
    let carried =
        |x: f64, h: f64| (h + bump(x) + q * q / (2.0 * G * h * h) - outlet_head).abs() < 1e-9;
    let mut shock = 10.0;
    while shock < 12.0 {
        let (h1, h2) = depths(shock);
        if carried(shock, h2) && hydraulic_jump_residual(q, h1, h2, G) <= 0.0 {
            break;
        }
        shock += 1e-4;
    }
    assert!(shock > 10.5 && shock < 12.0, "no jump found: {shock}");
    let exact = |x: f64| {
        if x < 10.0 {
            bernoulli_depth(bump(x), q, crest_head, G, Branch::Subcritical)
        } else if x < shock {
            depths(x).0
        } else {
            depths(x).1
        }
    };
    let (dx, _) = water.cell();
    let mut worst: f64 = 0.0;
    for i in 0..n {
        let x = water.centre(i, 0).0;
        // Away from the crest and the jump, where a first-order scheme smears over a few cells.
        if (x - 10.0).abs() < 4.0 * dx || (x - shock).abs() < 4.0 * dx {
            continue;
        }
        worst = worst.max((water.depth(i, 0) - exact(x)).abs() / exact(x));
    }
    assert!(worst < 0.05, "worst {worst}, shock at {shock}");
    // The jump in the numerical flow: its steepest rise in depth past the crest.
    let steepest = (1..n)
        .filter(|&i| water.centre(i, 0).0 > 10.0)
        .max_by(|&a, &b| {
            let rise = |i: usize| water.depth(i, 0) - water.depth(i - 1, 0);
            rise(a).total_cmp(&rise(b))
        })
        .unwrap();
    let at = water.centre(steepest, 0).0 - 0.5 * dx;
    assert!(
        (at - shock).abs() < 3.0 * dx,
        "jump at {at}, Rankine–Hugoniot at {shock}"
    );
}

#[test]
fn uniform_flow_down_a_slope_settles_at_mannings_normal_depth() {
    // Steady and uniform, the flow neither speeds up nor slows: friction balances the slope,
    // S_f = S_0. With Manning's law (FullSWOF eq. 3) S_f = n²q²/h^{10/3}, so the depth is
    // h_n = (n q / √S_0)^{3/5}. A slope of 1%, n = 0.03 (near SWASHES's 0.033 for its channels,
    // §3.2.1), q = 0.5 m²/s. As over the bump, the error is first order, one cell's drop of the
    // bed: 0.66%, 0.34%, 0.17% in depth at 2, 1 and 0.5 m cells when this was written.
    let (slope, n_manning, q): (f64, f64, f64) = (0.01, 0.03, 0.5);
    let length = 300.0;
    let normal = (n_manning * q / slope.sqrt()).powf(0.6);
    let mut errors = Vec::new();
    for n in [150, 300, 600] {
        let mut water = channel(
            n,
            length,
            Boundary::Inflow {
                discharge: q,
                depth: None,
                span: None,
            },
            Boundary::Outflow,
            n_manning,
        );
        for i in 0..n {
            let x = water.centre(i, 0).0;
            water.set_bed(i, 0, slope * (length - x));
            water.set_water(i, 0, 0.1, (0.0, 0.0));
        }
        water.advance(1500.0);
        // The middle third, away from where the inflow and outflow settle.
        let (mut depth, mut discharge): (f64, f64) = (0.0, 0.0);
        for i in n / 3..2 * n / 3 {
            depth = depth.max((water.depth(i, 0) / normal - 1.0).abs());
            discharge = discharge.max((water.discharge(i, 0).0 / q - 1.0).abs());
        }
        errors.push((depth, discharge));
    }
    assert!(errors[1].0 < 0.01 && errors[1].1 < 0.01, "{errors:?}");
    for k in 1..3 {
        let rate = errors[k - 1].0 / errors[k].0;
        assert!((1.7..2.3).contains(&rate), "{errors:?}");
    }
}

/// A dry flat basin `10 × 8` cells of `1 m`, frictionless, water coming in across `(2, 5)` of the
/// west side at `0.5 m²/s` and walls elsewhere.
fn part_inflow() -> ShallowWater {
    ShallowWater::new(
        10,
        8,
        1.0,
        1.0,
        Physics {
            gravity: G,
            manning: 0.0,
        },
        Boundaries {
            west: Boundary::Inflow {
                discharge: 0.5,
                depth: None,
                span: Some((2.0, 5.0)),
            },
            east: Boundary::Wall,
            south: Boundary::Wall,
            north: Boundary::Wall,
        },
    )
}

#[test]
fn an_inflow_with_a_span_is_a_wall_beyond_it() {
    let inflow = Boundary::Inflow {
        discharge: 0.5,
        depth: None,
        span: Some((2.0, 5.0)),
    };
    assert_eq!(inflow.at(3.5), inflow);
    assert_eq!(inflow.at(2.0), inflow, "its ends are in it");
    assert_eq!(inflow.at(1.5), Boundary::Wall);
    assert_eq!(inflow.at(5.5), Boundary::Wall);
    let whole = Boundary::Inflow {
        discharge: 0.5,
        depth: None,
        span: None,
    };
    assert_eq!(whole.at(1e6), whole, "no span: the whole side");
    assert_eq!(Boundary::Outflow.at(3.0), Boundary::Outflow);
}

#[test]
fn water_comes_in_only_across_the_span() {
    // One step from dry: only the west cells whose centres are in the span (rows 2, 3 and 4, at
    // 2.5, 3.5 and 4.5 m) take water, each the discharge for the step.
    let mut water = part_inflow();
    let dt = 0.1;
    water.step(dt);
    for j in 0..8 {
        let depth = water.depth(0, j);
        if (2..=4).contains(&j) {
            assert!(depth > 0.0, "row {j} is in the span");
        } else {
            assert_eq!(depth, 0.0, "row {j} is behind a wall");
        }
    }
    // And all of it is the inflow's: `q × span × time`, as long as it lasts, kept in a closed basin.
    let mut water = part_inflow();
    water.advance(4.0);
    assert!(
        (water.volume() - 0.5 * 3.0 * 4.0).abs() < 1e-6,
        "{} m³",
        water.volume()
    );
}
