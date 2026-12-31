//! Tests for [`crate::projects::fluids::stream`], `#[path]`-included into it.
//!
//! The ground is the shipped one, which is all the stream has. Every setting is written out in
//! [`stream`], not taken from the defaults, with cells coarse enough for a test to run to steady.

use super::*;
use crate::fluid::shallow_water::Boundary;

/// The stream with every setting given: `1.2 m³/s` on `cell_m` cells.
fn stream(cell_m: f64) -> StreamSettings {
    StreamSettings {
        cell_m,
        discharge_m3_s: 1.2,
        manning: 0.033,
        time_scale: 1.0,
        tracers: 10,
        camera_speed_m_s: 6.0,
    }
}

const G: f64 = 9.80665;

/// What flows past each column of cells, `m³/s`.
fn flow(water: &ShallowWater, i: usize) -> f64 {
    let (_, ny) = water.size();
    (0..ny).map(|j| water.discharge(i, j).0).sum::<f64>() * water.cell().1
}

/// The mean speed over the speed of waves on water of the mean depth, over a column of cells.
fn froude(water: &ShallowWater, i: usize) -> f64 {
    let (_, ny) = water.size();
    let depths = (0..ny).map(|j| water.depth(i, j)).filter(|h| *h > 0.02);
    let (wet, sum) = depths.fold((0.0, 0.0), |(n, all), h| (n + 1.0, all + h));
    let (area, depth) = (sum * water.cell().1, sum / wet);
    flow(water, i) / area / (G * depth).sqrt()
}

#[test]
fn the_grid_is_the_ground_in_whole_cells() {
    assert_eq!(stream(0.05).cells(), (1200, 280));
    let water = build_stream(&stream(0.25));
    assert_eq!(water.size(), (240, 56));
    assert_eq!(water.cell(), (0.25, 0.25));
    let ground = Ground::stream().over_cells(240, 56);
    for j in 0..56 {
        for i in 0..240 {
            assert_eq!(water.bed(i, j), ground[j * 240 + i]);
        }
    }
}

#[test]
fn the_stream_starts_carrying_what_pours_in_at_every_cut() {
    let water = build_stream(&stream(0.25));
    let (nx, _) = water.size();
    for i in 0..nx {
        assert!((flow(&water, i) - 1.2).abs() < 1e-9, "column {i}");
    }
    let Boundary::Inflow {
        discharge,
        span: Some((from, to)),
        ..
    } = water.boundaries().west
    else {
        panic!("the inlet is over part of the side");
    };
    assert!((discharge * (to - from) - 1.2).abs() < 1e-12);
    assert!(from > 1.0 && to < 13.0, "within the banks: {from} to {to}");
}

/// Run until it is steady, the stream carries what pours in, keeps between its banks, is held back by the
/// ledge, shoots over it and leaves faster than waves can climb.
#[test]
fn the_stream_settles_between_its_banks_and_shoots_over_the_ledge() {
    let mut water = build_stream(&stream(0.25));
    let started = water.volume();
    water.advance(150.0);
    let before = water.volume();
    water.advance(20.0);
    let (nx, ny) = water.size();
    let out = flow(&water, nx - 1);
    assert!((out / 1.2 - 1.0).abs() < 0.02, "{out} m³/s out");
    let after = water.volume();
    assert!(
        (after / before - 1.0).abs() < 0.005,
        "{before} then {after}"
    );
    assert!(
        (started / after - 1.0).abs() < 0.25,
        "{started} at the start"
    );

    for i in 0..nx {
        for j in [0, ny - 1] {
            assert_eq!(water.depth(i, j), 0.0, "over the banks in column {i}");
        }
    }
    let column = |x: f64| (x / 0.25) as usize;
    // The pool above the ledge, the ledge's far face, the pool under it, and the way out.
    assert!(froude(&water, column(34.0)) < 0.5);
    let face = (column(37.5)..column(40.0)).map(|i| froude(&water, i));
    let fastest = face.fold(0.0, f64::max);
    assert!(fastest > 1.2, "Fr {fastest} over the ledge");
    assert!(froude(&water, column(43.0)) < 0.5);
    assert!(froude(&water, nx - 1) > 1.0, "nothing is felt from beyond");
}

/// Boulders stand out of the water all the way down: dry places with water all round.
#[test]
fn boulders_stand_out_of_the_water() {
    let mut water = build_stream(&stream(0.125));
    water.advance(20.0);
    let (nx, ny) = water.size();
    let mut dry: Vec<bool> = (0..nx * ny)
        .map(|k| water.depth(k % nx, k / nx) < 0.005)
        .collect();
    let mut islands = Vec::new();
    for start in 0..nx * ny {
        if !dry[start] {
            continue;
        }
        let (mut size, mut ashore, mut middle) = (0, false, 0.0);
        let mut next = vec![start];
        dry[start] = false;
        while let Some(k) = next.pop() {
            let (i, j) = (k % nx, k / nx);
            size += 1;
            middle += water.centre(i, j).0;
            ashore |= j == 0 || j == ny - 1;
            for (a, b) in [
                (i.wrapping_sub(1), j),
                (i + 1, j),
                (i, j.wrapping_sub(1)),
                (i, j + 1),
            ] {
                if a < nx && b < ny && dry[b * nx + a] {
                    dry[b * nx + a] = false;
                    next.push(b * nx + a);
                }
            }
        }
        if !ashore && size as f64 * 0.125 * 0.125 > 0.15 {
            islands.push(middle / size as f64);
        }
    }
    assert!(islands.len() >= 8, "{islands:?}");
    assert!(islands.iter().any(|x| *x < 20.0) && islands.iter().any(|x| *x > 42.0));
}

#[test]
fn the_camera_starts_over_the_ground_looking_at_the_ledge() {
    let setup = stream_setup(&stream(0.25));
    let ([x, y, z], [tx, ty, tz]) = (setup.eye, setup.target);
    let cell = |x: f64, y: f64| ((x / 0.25) as usize, (y / 0.25) as usize);
    let (i, j) = cell(x, y);
    assert!(z > setup.water.bed(i, j) + 1.0);
    let (i, j) = cell(tx, ty);
    assert!((36.0..40.0).contains(&tx) && (tz - setup.water.bed(i, j)).abs() < 1.0);
    let skin = setup.skin;
    assert!(skin.colours.is_file() && skin.slopes.is_file());
}
