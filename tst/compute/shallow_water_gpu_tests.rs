//! Tests for [`crate::compute::shallow_water`] that open a GPU, `#[path]`-included into it: the GPU
//! held to its twin, [`crate::fluid::twin`], which is held to the `f64` solver and to SWASHES.
//!
//! # Machines without a GPU
//!
//! These fail without one, as the particle tests do: lavapipe will do. They are compiled only with
//! the `gpu-tests` feature (the default); see `tst/README.md`. The app itself falls back to the CPU.

use super::*;
use crate::fluid::jet::{fall_time, launch_speed, Brink, ParcelState};
use crate::fluid::shallow_water::{Boundaries, Boundary, Physics, ShallowWater};
use crate::fluid::twin::{ShallowWaterTwin, Tracer};
use crate::projects::fluids::stream::{build_stream, StreamSettings};

fn device() -> GpuDevice {
    GpuDevice::request().expect("no GPU found: these tests need one (lavapipe will do)")
}

fn on_gpu(water: &ShallowWater) -> GpuShallowWater {
    let twin = ShallowWaterTwin::of(water);
    GpuShallowWater::new(device(), twin.params, &twin.cells, twin.time, &[])
}

/// The largest difference between two sets of cells, in depth and in discharge.
fn difference(a: &[Cell4], b: &[Cell4]) -> (f32, f32) {
    let (mut depth, mut discharge): (f32, f32) = (0.0, 0.0);
    for (a, b) in a.iter().zip(b) {
        depth = depth.max((a[0] - b[0]).abs());
        discharge = discharge.max((a[1] - b[1]).abs()).max((a[2] - b[2]).abs());
    }
    (depth, discharge)
}

/// A closed basin with a mound of water over an uneven bed: waves crossing, reflecting off every
/// wall, and wetting and drying on the bed's crests.
fn basin() -> ShallowWater {
    let (nx, ny) = (70, 50);
    let mut water = ShallowWater::new(
        nx,
        ny,
        0.2,
        0.2,
        Physics {
            gravity: 9.81,
            manning: 0.03,
        },
        Boundaries::CLOSED,
    );
    for j in 0..ny {
        for i in 0..nx {
            let (x, y) = water.centre(i, j);
            water.set_bed(i, j, 0.12 * (0.9 * x).sin() * (0.7 * y).cos());
            let mound = 0.3 * (-((x - 5.0).powi(2) + (y - 4.0).powi(2)) / 2.0).exp();
            water.set_water(i, j, (0.1 + mound - water.bed(i, j)).max(0.0), (0.0, 0.0));
        }
    }
    water
}

/// The stream at `0.25 m` cells, every setting given here.
fn stream() -> ShallowWater {
    build_stream(&StreamSettings {
        cell_m: 0.25,
        discharge_m3_s: 2.5,
        manning: 0.033,
        time_scale: 1.0,
        tracers: 0,
        camera_speed_m_s: 6.0,
    })
}

#[test]
fn the_gpu_takes_the_twins_steps() {
    // Twenty steps of waves crossing a basin, wetting and drying: the GPU's rounding and the
    // twin's are the only difference, and it stays at a unit or two in the last place (measured on
    // an RTX 4070 SUPER: `3e-8 m` in depth, `7e-8 m²/s` in discharge).
    //
    // Not the stream. The HLL flux carries the tangential momentum from whichever side
    // `u_l + u_r > 0` points to (FullSWOF §4.4), and across the stream `v` starts at exactly `0`.
    // After a step it is round-off, `±1e-8`, whose sign the GPU and the CPU need not agree on, and
    // where they do not, a face beside a rock carries one side's `0.4 m/s` or the other's `0.8 m/s`.
    // Both are the scheme; the `f64` solver breaks the same ties its own way. The difference
    // (`3e-3 m²/s` at once) then dies away, and the stream is held to the `f64` solver where it
    // settles, below.
    let water = basin();
    let mut gpu = on_gpu(&water);
    let mut twin = ShallowWaterTwin::of(&water);
    let done = gpu.advance(1.0, 20);
    let expected = twin.advance(1.0, 20);
    assert_eq!(done.steps, expected.steps);
    assert!((done.elapsed / expected.elapsed - 1.0).abs() < 1e-5);
    assert!((done.last_dt / expected.last_dt - 1.0).abs() < 1e-5);
    let (depth, discharge) = difference(&gpu.read_cells(), &twin.cells);
    assert!(depth < 1e-6, "depth differs by {depth}");
    assert!(discharge < 1e-6, "discharge differs by {discharge}");
}

#[test]
fn the_gpu_stops_at_the_time_asked_for() {
    let mut gpu = on_gpu(&basin());
    let done = gpu.advance(0.05, 1000);
    assert_eq!(done.left, 0.0);
    assert!((done.elapsed - 0.05).abs() < 1e-6);
    assert!(done.steps < 1000, "the rest of the budget was left unused");
    assert!((gpu.time() - f64::from(done.elapsed)).abs() < 1e-12);
    // A second advance carries on from the first.
    let again = gpu.advance(0.05, 1000);
    assert!((gpu.time() - 0.1).abs() < 1e-6, "{again:?}");
}

#[test]
fn the_gpu_keeps_the_basins_water() {
    let water = basin();
    let mut gpu = on_gpu(&water);
    let volume = |cells: &[Cell4]| cells.iter().map(|c| f64::from(c[0])).sum::<f64>();
    let start = volume(&gpu.read_cells());
    let mut seconds = 0.0;
    while seconds < 20.0 {
        seconds += f64::from(gpu.advance(1.0, 2000).elapsed);
    }
    let cells = gpu.read_cells();
    assert!((volume(&cells) / start - 1.0).abs() < 1e-5);
    assert!(cells.iter().all(|c| c[0] >= 0.0 && c[1].is_finite()));
}

#[test]
fn the_stream_settles_on_the_gpu_as_on_the_cpu() {
    // Two minutes of the stream, which chaos does not touch: a steady flow is an attractor.
    // The GPU and the f64 solver must land on the same water.
    let mut water = stream();
    let mut gpu = on_gpu(&water);
    let mut seconds = 0.0;
    while seconds < 120.0 {
        seconds += f64::from(gpu.advance(1.0, 4000).elapsed);
    }
    water.advance(120.0);
    let cells = gpu.read_cells();
    let (nx, ny) = water.size();
    let mut worst: f64 = 0.0;
    for j in 0..ny {
        for i in 0..nx {
            let c = cells[j * nx + i];
            worst = worst.max((f64::from(c[0]) - water.depth(i, j)).abs());
        }
    }
    assert!(worst < 0.01, "the depths differ by up to {worst} m");
    // And the water goes out as it comes in.
    let out: f64 = (0..ny)
        .map(|j| f64::from(cells[j * nx + nx - 1][1]) * water.cell().1)
        .sum();
    assert!((out / 2.5 - 1.0).abs() < 0.01, "{out} m³/s out");
    // The `f64` water written back from the GPU.
    let mut back = stream();
    crate::fluid::twin::write_cells(&cells, nx, gpu.time(), &mut back);
    assert!((back.time() - seconds).abs() < 1e-9);
}

#[test]
fn an_inflow_on_the_gpu_is_the_twins() {
    // Every kind of side at once, wet throughout.
    let mut water = ShallowWater::new(
        40,
        30,
        0.25,
        0.25,
        Physics {
            gravity: 9.81,
            manning: 0.02,
        },
        Boundaries {
            west: Boundary::Inflow {
                discharge: 0.3,
                depth: None,
                span: None,
            },
            east: Boundary::Depth { depth: 0.4 },
            south: Boundary::Inflow {
                discharge: 0.1,
                depth: Some(0.3),
                span: None,
            },
            north: Boundary::Outflow,
        },
    );
    for j in 0..30 {
        for i in 0..40 {
            water.set_water(i, j, 0.4, (0.2, 0.05));
        }
    }
    let mut gpu = on_gpu(&water);
    let mut twin = ShallowWaterTwin::of(&water);
    gpu.advance(1.0, 30);
    twin.advance(1.0, 30);
    let (depth, discharge) = difference(&gpu.read_cells(), &twin.cells);
    assert!(depth < 1e-6 && discharge < 1e-6, "{depth} {discharge}");
}

#[test]
fn an_inflow_over_part_of_a_side_on_the_gpu_is_the_twins() {
    // Water comes in across the middle of the west side only; the rest of it is a wall.
    let mut water = ShallowWater::new(
        40,
        30,
        0.25,
        0.25,
        Physics {
            gravity: 9.81,
            manning: 0.02,
        },
        Boundaries {
            west: Boundary::Inflow {
                discharge: 0.6,
                depth: None,
                span: Some((2.5, 5.0)),
            },
            east: Boundary::Outflow,
            south: Boundary::Wall,
            north: Boundary::Wall,
        },
    );
    for j in 0..30 {
        for i in 0..40 {
            water.set_water(i, j, 0.3, (0.1, 0.0));
        }
    }
    let mut gpu = on_gpu(&water);
    let mut twin = ShallowWaterTwin::of(&water);
    gpu.advance(1.0, 30);
    twin.advance(1.0, 30);
    let (depth, discharge) = difference(&gpu.read_cells(), &twin.cells);
    assert!(depth < 1e-6 && discharge < 1e-6, "{depth} {discharge}");
}

#[test]
fn the_gpus_tracers_and_figures_are_the_twins() {
    // Tracers over the basin's waves, some starting on dry crests or off the grid, which end them.
    let water = basin();
    let mut twin = ShallowWaterTwin::of(&water);
    let tracers: Vec<Tracer> = (0..60)
        .map(|k| Tracer::new([0.25 * k as f32 - 0.5, 0.15 * k as f32], 0.5))
        .collect();
    twin.tracers = tracers.clone();
    let mut gpu = GpuShallowWater::new(device(), twin.params, &twin.cells, twin.time, &tracers);
    let done = gpu.advance(1.0, 20);
    let expected = twin.advance(1.0, 20);
    assert_eq!(done.steps, expected.steps);
    let moved = gpu.tracers();
    assert_eq!(moved.len(), tracers.len());
    let mut alive = 0;
    for (k, (gpu, twin)) in moved.iter().zip(&twin.tracers).enumerate() {
        assert_eq!(gpu.alive, twin.alive, "tracer {k}");
        if !twin.alive {
            continue;
        }
        alive += 1;
        for axis in 0..2 {
            assert!(
                (gpu.at[axis] - twin.at[axis]).abs() < 1e-5,
                "tracer {k}: {gpu:?} {twin:?}"
            );
        }
        assert!((gpu.age - twin.age).abs() < 1e-5);
        assert!((gpu.surface - twin.surface).abs() < 1e-5);
    }
    assert!(alive > 20, "only {alive} tracers stayed on the water");
    assert!(
        moved.iter().any(|t| !t.alive),
        "none ran aground or off the grid"
    );
    // The figures, reduced on the GPU, against the twin's sum over the same cells.
    let (gpu, twin) = (gpu.stats(), twin.stats());
    assert!(
        (gpu.depth_sum / twin.depth_sum - 1.0).abs() < 1e-5,
        "{gpu:?} {twin:?}"
    );
    assert!((gpu.max_speed - twin.max_speed).abs() < 1e-5);
    assert!((gpu.max_froude - twin.max_froude).abs() < 1e-4);
    // A closed basin: only round-off crosses its last column.
    assert!(
        (gpu.outflow - twin.outflow).abs() < 1e-6,
        "{gpu:?} {twin:?}"
    );
}

/// Gravity in the falling sheet's tests, `m/s²`.
const JET_G: f64 = 9.81;

/// A straight, frictionless flume `16 × 0.8 m` at `0.1 m`: a level shelf `1 m` up, running `q` per
/// unit width into the grid over its west side, to a brink at `8 m`; below it a level floor with
/// `pool` metres of water, its east side `east`.
fn flume(q: f64, pool: f64, east: Boundary) -> (ShallowWater, Brink) {
    let west = if q > 0.0 {
        Boundary::Inflow {
            discharge: q,
            depth: None,
            span: None,
        }
    } else {
        Boundary::Wall
    };
    let mut water = ShallowWater::new(
        160,
        8,
        0.1,
        0.1,
        Physics {
            gravity: JET_G,
            manning: 0.0,
        },
        Boundaries {
            west,
            east,
            ..Boundaries::CLOSED
        },
    );
    for j in 0..8 {
        for i in 0..160 {
            if i < 80 {
                water.set_bed(i, j, 1.0);
                water.set_water(i, j, 0.25, (q, 0.0));
            } else {
                water.set_water(i, j, pool, (0.0, 0.0));
            }
        }
    }
    let brink = Brink {
        x_m: 8.0,
        foot_m: 8.0,
        drop_m: 1.0,
    };
    (water, brink)
}

fn with_brink(water: &ShallowWater, brink: &Brink, tracers: &[Tracer]) -> GpuShallowWater {
    let twin = ShallowWaterTwin::of(water);
    let jet = JetParams::of(brink, &twin.params);
    GpuShallowWater::with_jet(device(), twin.params, &twin.cells, twin.time, tracers, jet)
}

/// Run `gpu` for `seconds`, in advances of `0.5 s`.
fn run(gpu: &mut GpuShallowWater, seconds: f64) {
    let until = gpu.time() + seconds;
    while gpu.time() < until - 1e-4 {
        gpu.advance((until - gpu.time()).min(0.5) as f32, 1000);
    }
}

/// The water on the grid and that in the air or gathering at the brink, `m³`.
fn volumes(gpu: &mut GpuShallowWater) -> (f64, f64) {
    let area = f64::from(gpu.params().dx) * f64::from(gpu.params().dy);
    let cells: f64 = gpu.read_cells().iter().map(|c| f64::from(c[0])).sum();
    let air: f64 = gpu
        .read_parcels()
        .iter()
        .filter(|p| p.state != ParcelState::Empty)
        .map(|p| f64::from(p.volume))
        .sum();
    (cells * area, air)
}

#[test]
fn the_falling_sheet_neither_makes_nor_loses_water() {
    // A closed flume: the shelf empties over the brink into the pool, which cannot fill to it.
    let (water, brink) = flume(0.0, 0.2, Boundary::Wall);
    let mut gpu = with_brink(&water, &brink, &[]);
    let start = water.volume();
    let mut most_in_the_air: f64 = 0.0;
    for _ in 0..40 {
        run(&mut gpu, 0.5);
        let (grid, air) = volumes(&mut gpu);
        most_in_the_air = most_in_the_air.max(air);
        assert!(
            ((grid + air) / start - 1.0).abs() < 1e-5,
            "{grid} + {air} of {start}"
        );
    }
    assert!(most_in_the_air > 0.01, "nothing fell: {most_in_the_air}");
    // Most of the shelf's water is in the pool by then.
    let cells = gpu.read_cells();
    let shelf: f32 = (0..80).map(|i| cells[i][0]).sum::<f32>() / 80.0;
    assert!(shelf < 0.1, "{shelf} m still on the shelf");
}

#[test]
fn the_sheet_leaves_at_three_halves_of_critical_speed_and_falls_a_parabola() {
    // Steady, subcritical flow to a free overfall turns critical at the brink, so the sheet's speed
    // is known, `launch_speed`, and so is everywhere it goes.
    let q = 0.3;
    let (water, brink) = flume(q, 0.2, Boundary::Depth { depth: 0.35 });
    let mut gpu = with_brink(&water, &brink, &[]);
    run(&mut gpu, 90.0);
    let expected = launch_speed(q, JET_G);
    let flying: Vec<Parcel> = gpu
        .read_parcels()
        .into_iter()
        .filter(|p| p.state == ParcelState::Flying)
        .collect();
    assert!(flying.len() > 100, "only {} parcels", flying.len());
    let thickness = q / expected;
    for p in &flying {
        let [u, v, w] = p.velocity.map(f64::from);
        let [x, _, z] = p.at.map(f64::from);
        assert!((u / expected - 1.0).abs() < 0.03, "{u} against {expected}");
        assert!(v.abs() < 1e-3);
        // Its time in the air, from the speed it has gained: along at `u`, down `g t²/2` from the
        // middle of the sheet over the brink.
        let t = -w / JET_G;
        assert!((x - (8.0 + u * t)).abs() < 2e-3, "{p:?}");
        let launched = z + 0.5 * JET_G * t * t - 1.0;
        assert!(
            (launched - 0.5 * thickness).abs() < 3e-3,
            "launched {launched} m over the brink: {p:?}"
        );
    }
    // What is in the air is the flow times the time it takes to fall, from the middle of the sheet
    // to the pool's surface; and as much goes over as comes in.
    let cells = gpu.read_cells();
    let landing = (8.0 + expected * fall_time(0.8, JET_G)) / 0.1;
    let pool = f64::from(cells[4 * 160 + landing as usize][0]);
    let air = volumes(&mut gpu).1;
    let fall = fall_time(1.0 + 0.5 * thickness - pool, JET_G);
    let in_the_air = q * 0.8 * fall;
    assert!((air / in_the_air - 1.0).abs() < 0.06, "{air} {in_the_air}");
    assert!((f64::from(gpu.stats().outflow) / (q * 0.8) - 1.0).abs() < 0.03);
}

#[test]
fn a_parcel_gives_the_water_it_lands_in_its_volume_and_momentum() {
    // One parcel put over a still pool, landing far from the walls: before the ripple reaches them,
    // the pool has gained its water and its horizontal momentum, and nothing else has moved it.
    let (mut water, brink) = flume(0.0, 0.5, Boundary::Wall);
    for j in 0..8 {
        for i in 0..80 {
            water.set_water(i, j, 0.0, (0.0, 0.0));
        }
    }
    let mut gpu = with_brink(&water, &brink, &[]);
    let before = volumes(&mut gpu).0;
    let mut parcels = gpu.read_parcels();
    parcels[JET_PARCEL] = Parcel {
        at: [11.0, 0.42, 0.7],
        volume: 0.002,
        velocity: [2.0, 0.5, 0.0],
        state: ParcelState::Flying,
    };
    gpu.write_parcels(&parcels);
    // It falls `0.2 m` in `0.202 s`, `0.4 m` downstream.
    run(&mut gpu, 0.25);
    assert!(gpu
        .read_parcels()
        .iter()
        .all(|p| p.state != ParcelState::Flying));
    let cells = gpu.read_cells();
    let gained = volumes(&mut gpu).0 - before;
    assert!((gained / 0.002 - 1.0).abs() < 1e-2, "{gained} m³");
    let along: f64 = cells.iter().map(|c| f64::from(c[1])).sum::<f64>() * 0.01;
    assert!((along / (0.002 * 2.0) - 1.0).abs() < 1e-2, "{along} m⁴/s");
    let moved = (80..160).max_by(|&a, &b| {
        let q = |i: usize| cells[4 * 160 + i][1].abs();
        q(a).total_cmp(&q(b))
    });
    assert!((112..=116).contains(&moved.unwrap()), "landed at {moved:?}");
}

/// A parcel in the fifth row, its turn at the brink half a round away.
const JET_PARCEL: usize = 4 * 128 + 64;

#[test]
fn a_fall_drowned_to_its_brink_is_the_grids_again() {
    // The pool over the brink: nothing falls through the air, and the GPU with a brink is the twin
    // without one.
    let (mut water, brink) = flume(0.0, 1.3, Boundary::Wall);
    for j in 0..8 {
        for i in 0..80 {
            water.set_water(i, j, 0.4, (0.05, 0.0));
        }
    }
    let mut gpu = with_brink(&water, &brink, &[]);
    let mut twin = ShallowWaterTwin::of(&water);
    gpu.advance(10.0, 30);
    twin.advance(10.0, 30);
    assert!(gpu.read_parcels().iter().all(|p| p.volume == 0.0));
    let (depth, discharge) = difference(&gpu.read_cells(), &twin.cells);
    assert!(depth < 2e-6 && discharge < 4e-6, "{depth} {discharge}");
}

#[test]
fn a_tracer_rides_the_sheet_down_to_the_pool() {
    let q = 0.3;
    let (water, brink) = flume(q, 0.35, Boundary::Depth { depth: 0.35 });
    let mut gpu = with_brink(&water, &brink, &[Tracer::new([7.5, 0.4], 0.0)]);
    let (mut fell, mut landed_at) = (0, None);
    for _ in 0..200 {
        gpu.advance(0.01, 100);
        let tracer = gpu.tracers()[0];
        assert!(tracer.alive, "{tracer:?}");
        if tracer.falling < 0.0 {
            fell += 1;
            assert!(tracer.at[0] >= 8.0 && tracer.surface > 0.3, "{tracer:?}");
        } else if fell > 0 && landed_at.is_none() {
            landed_at = Some(tracer.at[0]);
        }
    }
    // About `0.4 s` in the air, and down a good way beyond the brink.
    assert!((30..60).contains(&fell), "{fell} hundredths in the air");
    assert!(landed_at.unwrap() > 8.4, "{landed_at:?}");
}

/// What the panel and the picture show of the stream as shipped, on cells half as wide: the same but for
/// the two peaks, which are one cell's and rise. The water behind the boulders swirls and never quite
/// settles, so each is a mean over `20 s`. A minute on a GPU, hours on the processor that stands in for
/// one on GitHub.
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "a long GPU run; runs with the heavy-tests feature"
)]
fn cells_half_as_wide_show_the_same_stream() {
    /// Means over the time watched.
    struct Seen {
        depth: Vec<f64>,
        volume: f64,
        outflow: f64,
        speed: f64,
        froude: f64,
    }
    const LOOKS: usize = 20;
    let settle = |cell_m| {
        let settings = StreamSettings {
            cell_m,
            ..StreamSettings::default()
        };
        let mut gpu = on_gpu(&build_stream(&settings));
        run(&mut gpu, 140.0);
        let mut seen = Seen {
            depth: vec![0.0; gpu.params().count()],
            volume: 0.0,
            outflow: 0.0,
            speed: 0.0,
            froude: 0.0,
        };
        for _ in 0..LOOKS {
            run(&mut gpu, 1.0);
            let part = 1.0 / LOOKS as f64;
            for (mean, cell) in seen.depth.iter_mut().zip(gpu.read_cells()) {
                *mean += part * f64::from(cell[0]);
            }
            let says = gpu.stats();
            seen.outflow += part * f64::from(says.outflow);
            seen.speed += part * f64::from(says.max_speed);
            seen.froude += part * f64::from(says.max_froude);
        }
        let area = f64::from(gpu.params().dx) * f64::from(gpu.params().dy);
        seen.volume = seen.depth.iter().sum::<f64>() * area;
        seen
    };
    let shipped = StreamSettings::default().cell_m;
    let (coarse, fine) = (settle(shipped), settle(0.5 * shipped));
    // The depth, against the mean of the four cells in each.
    let nx = StreamSettings::default().cells().0;
    let mut off: Vec<f64> = (0..coarse.depth.len())
        .map(|k| {
            let (i, j) = (2 * (k % nx), 2 * (k / nx));
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)];
            let mean = four.map(|(a, b)| fine.depth[(j + b) * 2 * nx + i + a]);
            (coarse.depth[k] - mean.iter().sum::<f64>() / 4.0).abs()
        })
        .collect();
    off.sort_by(f64::total_cmp);
    let most = off[off.len() * 98 / 100];
    let [volume, outflow, speed, froude] = [
        (coarse.volume, fine.volume),
        (coarse.outflow, fine.outflow),
        (coarse.speed, fine.speed),
        (coarse.froude, fine.froude),
    ]
    .map(|(a, b)| a / b - 1.0);
    println!("volume {volume}, outflow {outflow}, speed {speed}, Froude {froude}, depth {most} m");
    assert!(volume.abs() < 0.01, "volume {volume}");
    assert!(outflow.abs() < 0.01, "outflow {outflow}");
    assert!(speed.abs() < 0.05, "speed {speed}");
    assert!(froude.abs() < 0.12, "Froude {froude}");
    // All but where a cell is wet on one grid and dry on the other, or the water leaps.
    assert!(most < 0.02, "{most} m");
}
