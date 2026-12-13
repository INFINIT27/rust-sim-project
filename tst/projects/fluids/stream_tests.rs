//! Tests for [`crate::projects::fluids::stream`], `#[path]`-included into it.
//!
//! Every stream here is written out in [`stream`], not taken from the shipped defaults. Its values
//! are the shipped ones but for a coarser cell, so the flow can be run to steady in a test.

use super::*;

/// A stream with every setting given: the shipped shape and flow, on `cell_m` cells.
fn stream(cell_m: f64) -> StreamSettings {
    StreamSettings {
        length_m: 60.0,
        width_m: 8.0,
        cell_m,
        slope: 0.002,
        discharge_m3_s: 4.0,
        manning: 0.033,
        sill_x_m: 40.0,
        sill_height_m: 0.6,
        sill_length_m: 3.0,
        rocks: vec![
            Rock {
                x_m: 14.0,
                y_m: 2.5,
                radius_m: 0.8,
                height_m: 1.2,
            },
            Rock {
                x_m: 20.0,
                y_m: 5.5,
                radius_m: 1.0,
                height_m: 1.4,
            },
        ],
        time_scale: 1.0,
        tracers: 10,
        camera_speed_m_s: 6.0,
    }
}

const G: f64 = 9.80665;

#[test]
fn a_rock_is_a_dome_of_its_height_and_radius() {
    let rock = Rock {
        x_m: 3.0,
        y_m: 2.0,
        radius_m: 1.0,
        height_m: 1.5,
    };
    assert_eq!(rock.rise_at(3.0, 2.0), 1.5);
    assert_eq!(rock.rise_at(4.0, 2.0), 0.0);
    assert_eq!(rock.rise_at(3.0, 3.5), 0.0);
    assert!(
        (rock.rise_at(3.5, 2.0) - 0.75).abs() < 1e-12,
        "cos²(π/4) = 1/2"
    );
    // No step at its edge.
    assert!(rock.rise_at(3.999, 2.0) < 1e-5);
}

#[test]
fn the_bed_is_the_sloping_channel_with_the_sill_and_rocks_on_it() {
    let settings = stream(0.2);
    assert!(
        (settings.channel_bed(60.0)).abs() < 1e-12,
        "the outlet's bed is at 0"
    );
    assert!((settings.channel_bed(0.0) - 0.12).abs() < 1e-12);
    // The sill: its full height at the crest, nothing beyond half its length.
    assert!((settings.bed(40.0, 4.0) - (settings.channel_bed(40.0) + 0.6)).abs() < 1e-12);
    assert!((settings.bed(41.5, 4.0) - settings.channel_bed(41.5)).abs() < 1e-12);
    // A rock's top, and the plain bed between them.
    assert!((settings.bed(20.0, 5.5) - (settings.channel_bed(20.0) + 1.4)).abs() < 1e-12);
    assert_eq!(settings.bed(30.0, 1.0), settings.channel_bed(30.0));
}

#[test]
fn the_grid_has_the_channel_in_whole_cells() {
    assert_eq!(stream(0.2).cells(), (300, 40));
    assert_eq!(stream(0.4).cells(), (150, 20));
    let water = build_stream(&stream(0.4));
    assert_eq!(water.size(), (150, 20));
    assert_eq!(water.cell(), (0.4, 0.4));
}

#[test]
fn the_shipped_flow_is_subcritical_and_the_sill_chokes_it() {
    // The working of `projects::fluids::constants`' module docs.
    let settings = stream(0.2);
    let q = settings.unit_discharge();
    assert_eq!(q, 0.5);
    let normal = settings.normal_depth();
    assert!((normal - 0.55).abs() < 0.005, "{normal}");
    // Friction balances the slope there: n²q²/h^{10/3} = S₀ (FullSWOF eq. 3).
    let friction = 0.033f64.powi(2) * q * q / normal.powf(10.0 / 3.0);
    assert!((friction / 0.002 - 1.0).abs() < 1e-12);
    let froude = q / normal / (G * normal).sqrt();
    assert!(froude < 0.5, "{froude}");
    // The sill is higher than the normal flow's spare energy, so it holds the water up.
    let critical = (q * q / G).cbrt();
    let spare = normal + q * q / (2.0 * G * normal * normal) - 1.5 * critical;
    assert!((spare - 0.15).abs() < 0.01, "{spare}");
    assert!(settings.pool_level().is_some());
    // A sill lower than that does not.
    let low = StreamSettings {
        sill_height_m: 0.05,
        ..stream(0.2)
    };
    assert_eq!(low.pool_level(), None);
    let none = StreamSettings {
        sill_height_m: 0.0,
        ..stream(0.2)
    };
    assert_eq!(none.pool_level(), None);
}

#[test]
fn the_stream_settles_to_carry_what_pours_in() {
    let settings = stream(0.4);
    let mut water = build_stream(&settings);
    let (nx, ny) = water.size();
    let (_, dy) = water.cell();
    // The start is near steady, but the pool and the outlet slosh against each other for a minute
    // or so (a seiche), damped by friction: the volume swings by 1 m³ at first, 0.02 m³ by 100 s.
    water.advance(100.0);
    let before = water.volume();
    water.advance(20.0);
    let outflow: f64 = (0..ny).map(|j| water.discharge(nx - 1, j).0 * dy).sum();
    assert!((outflow / 4.0 - 1.0).abs() < 0.005, "outflow {outflow}");
    assert!(
        (water.volume() / before - 1.0).abs() < 1e-4,
        "still filling or draining: {before} then {}",
        water.volume()
    );
}

#[test]
fn the_water_pools_behind_the_sill_runs_fast_down_it_and_jumps_back() {
    let settings = stream(0.4);
    let mut water = build_stream(&settings);
    water.advance(80.0);
    let (nx, _) = water.size();
    // Along a line clear of the rocks, 0.6 m from the right bank.
    let j = 1;
    let froude = |i: usize| {
        let h = water.depth(i, j);
        water.velocity(i, j).0 / (G * h).sqrt()
    };
    let x = |i: usize| water.centre(i, j).0;

    // Upstream: the pool, at the level the sill holds it to, within the velocity head and
    // friction the estimate leaves out.
    let pool = settings.pool_level().unwrap();
    let upstream = (0..nx).find(|&i| x(i) > 35.0).unwrap();
    let level = water.surface(upstream, j);
    assert!((level - pool).abs() < 0.03, "{level} against {pool}");
    assert!(froude(upstream) < 0.3);

    // Down the sill's far face: supercritical.
    let face: Vec<usize> = (0..nx).filter(|&i| (40.0..41.5).contains(&x(i))).collect();
    let fastest = face.iter().map(|&i| froude(i)).fold(0.0, f64::max);
    assert!(fastest > 1.5, "the face peaks at Fr {fastest}");

    // Below the jump: subcritical at the normal depth again, all the way to the outlet.
    let normal = settings.normal_depth();
    for i in (0..nx).filter(|&i| x(i) > 44.0) {
        assert!(froude(i) < 1.0);
        let h = water.depth(i, j);
        assert!((h / normal - 1.0).abs() < 0.01, "x {}: {h}", x(i));
    }
}

#[test]
fn the_water_parts_round_rocks_that_stand_out_of_the_pool() {
    // The pool behind the sill is about 1 m deep over the rocks, not the 0.55 m normal depth: a
    // first set of shipped rocks was sized for the normal depth, and two of three drowned.
    let settings = stream(0.2);
    let mut water = build_stream(&settings);
    water.advance(30.0);
    let (dx, dy) = water.cell();
    for rock in &settings.rocks {
        let top = ((rock.x_m / dx) as usize, (rock.y_m / dy) as usize);
        let pool = water.surface(top.0, 1);
        assert!(
            water.bed(top.0, top.1) > pool,
            "{rock:?} is under the {pool} m pool"
        );
        assert_eq!(water.depth(top.0, top.1), 0.0, "{rock:?}'s top stays dry");
    }
    // Beside the second, the water flows on.
    let beside = ((20.0 / dx) as usize, (3.0 / dy) as usize);
    assert!(water.depth(beside.0, beside.1) > 0.3);
    assert!(water.velocity(beside.0, beside.1).0 > 0.3);
}
