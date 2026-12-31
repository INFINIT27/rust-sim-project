//! Tests for [`crate::projects::fluids::creek`], `#[path]`-included into it.
//!
//! The ground is the shipped one, which is all the creek has. Every setting is written out in
//! [`creek`], not taken from the defaults, with cells coarse enough for a test to run to steady.

use super::*;

const G: f64 = 9.80665;

/// The creek with every setting given: `0.5 m³/s` on `cell_m` cells.
fn creek(cell_m: f64) -> CreekSettings {
    CreekSettings {
        cell_m,
        discharge_m3_s: 0.5,
        manning: 0.033,
        start_dry: false,
        time_scale: 1.0,
        tracers: 10,
        camera_speed_m_s: 4.0,
    }
}

/// What flows past each column of cells, `m³/s`.
fn flow(water: &ShallowWater, i: usize) -> f64 {
    let (_, ny) = water.size();
    (0..ny).map(|j| water.discharge(i, j).0).sum::<f64>() * water.cell().1
}

#[test]
fn the_grid_is_the_ground_in_whole_cells() {
    assert_eq!(creek(0.05).cells(), (2000, 360));
    let water = build_creek(&creek(0.25));
    assert_eq!(water.size(), (400, 72));
    let ground = Ground::creek().over_cells(400, 72);
    for j in 0..72 {
        for i in 0..400 {
            assert_eq!(water.bed(i, j), ground[j * 400 + i]);
        }
    }
}

/// The water leaves the grid at a line straight across the valley: the ground must break off there, all
/// the way across, and be down by the foot.
#[test]
fn the_ground_breaks_off_where_the_water_is_to_fall() {
    let Brink {
        x_m,
        foot_m,
        drop_m,
    } = creek_brink();
    let (nx, ny) = (2000, 360);
    let bed = Ground::creek().over_cells(nx, ny);
    let column = |x: f64| (x / 0.05).round() as usize;
    let (brink, foot) = (column(x_m), column(foot_m));
    let mean = |i: usize| (0..ny).map(|j| bed[j * nx + i]).sum::<f64>() / ny as f64;
    // The last column of the bed above, and the first past the foot. The pool takes it lower.
    let fall = mean(brink - 1) - mean(foot);
    assert!((drop_m - 0.1..drop_m + 0.3).contains(&fall), "{fall} m");
    // Level up to the brink, and falling from it.
    assert!((mean(brink - 8) - mean(brink - 1)).abs() < 0.05);
    assert!(mean(brink) - mean(brink + 5) > 0.2);
    for j in 0..ny {
        let at = |i: usize| bed[j * nx + i];
        let fall = at(brink - 1) - at(foot);
        assert!(fall > 0.75 * drop_m, "{fall} m in row {j}");
    }
}

#[test]
fn the_creek_starts_carrying_what_pours_in_or_dry() {
    let water = build_creek(&creek(0.25));
    for i in 0..water.size().0 {
        assert!((flow(&water, i) - 0.5).abs() < 1e-9, "column {i}");
    }
    let (from, to) = inlet_of(&water);
    assert!(from > 4.0 && to < 14.0, "within the banks: {from} to {to}");
    let dry = build_creek(&CreekSettings {
        start_dry: true,
        ..creek(0.25)
    });
    assert_eq!(dry.volume(), 0.0);
}

/// Run until it is steady, the creek carries what pours in, keeps between its banks, leaves its bars
/// and stones dry, is quicker than its waves off its riffles, and leaves faster than waves can climb.
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn the_creek_settles_between_its_banks_and_shows_its_shallows() {
    let mut water = build_creek(&creek(0.25));
    water.advance(150.0);
    let before = water.volume();
    water.advance(20.0);
    let (nx, ny) = water.size();
    let out = flow(&water, nx - 1);
    assert!((out / 0.5 - 1.0).abs() < 0.02, "{out} m³/s out");
    let after = water.volume();
    assert!(
        (after / before - 1.0).abs() < 0.005,
        "{before} then {after}"
    );

    let (mut fast, mut slow) = (0, 0);
    for i in 0..nx {
        for j in [0, ny - 1] {
            assert_eq!(water.depth(i, j), 0.0, "over the banks in column {i}");
        }
        for j in 0..ny {
            let depth = water.depth(i, j);
            if depth > 0.03 {
                let (u, v) = water.velocity(i, j);
                if u.hypot(v) > (G * depth).sqrt() {
                    fast += 1;
                } else {
                    slow += 1;
                }
            }
        }
    }
    assert!(fast > 50 && slow > 5 * fast, "{fast} fast, {slow} slow");
    // Ground with water on both sides of it: bars and stones.
    let stands_out = |i: &usize| {
        let wet = |j: usize| water.depth(*i, j) > 0.01;
        let edges = (0..ny).find(|j| wet(*j)).zip((0..ny).rfind(|j| wet(*j)));
        edges.is_some_and(|(first, last)| (first..last).any(|j| !wet(j)))
    };
    let broken = (0..nx).filter(stands_out).count();
    assert!(broken > nx / 10, "{broken} of {nx} cuts");
    let (area, wet) = (0..ny)
        .map(|j| water.depth(nx - 1, j))
        .filter(|h| *h > 0.01)
        .fold((0.0, 0.0), |(a, n), h| (a + h * 0.25, n + 0.25));
    let froude = out / area / (G * area / wet).sqrt();
    assert!(froude > 1.0, "Fr {froude}: something is felt from beyond");
}

#[test]
fn the_camera_starts_over_the_ground_looking_at_the_waterfall() {
    let setup = creek_setup(&creek(0.25));
    assert_eq!(setup.brink, Some(creek_brink()));
    let ([x, y, z], [tx, ty, tz]) = (setup.eye, setup.target);
    let bed = |x: f64, y: f64| setup.water.bed((x / 0.25) as usize, (y / 0.25) as usize);
    assert!(z > bed(x, y) + 1.0);
    let brink = creek_brink();
    assert!((brink.x_m..brink.foot_m).contains(&tx));
    assert!((bed(brink.foot_m, ty)..bed(brink.x_m - 0.3, ty)).contains(&tz));
    assert!(setup.skin.colours.is_file() && setup.skin.slopes.is_file());
}
