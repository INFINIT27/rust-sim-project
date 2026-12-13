//! Tests for [`crate::compute::shallow_water`] that open a GPU, `#[path]`-included into it: the GPU
//! held to its twin, [`crate::fluid::twin`], which is held to the `f64` solver and to SWASHES.
//!
//! # Machines without a GPU
//!
//! These fail without one, as the particle tests do: lavapipe will do. They are compiled only with
//! the `gpu-tests` feature (the default); see `tst/README.md`. The app itself falls back to the CPU.

use super::*;
use crate::fluid::shallow_water::{Boundaries, Boundary, Physics, ShallowWater};
use crate::fluid::twin::{ShallowWaterTwin, Tracer};
use crate::projects::fluids::constants::STREAM_ROCKS;
use crate::projects::fluids::stream::{build_stream, Rock, StreamSettings};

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

/// The shipped stream's shape, at `0.25 m` cells, every value given here.
fn stream() -> ShallowWater {
    build_stream(&StreamSettings {
        length_m: 60.0,
        width_m: 8.0,
        cell_m: 0.25,
        slope: 0.002,
        discharge_m3_s: 4.0,
        manning: 0.033,
        sill_x_m: 40.0,
        sill_height_m: 0.6,
        sill_length_m: 3.0,
        rocks: STREAM_ROCKS
            .iter()
            .map(|&(x_m, y_m, radius_m, height_m)| Rock {
                x_m,
                y_m,
                radius_m,
                height_m,
            })
            .collect(),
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
    // A minute and a half of the stream, which chaos does not touch: a steady flow is an attractor.
    // The GPU and the f64 solver must land on the same water.
    let mut water = stream();
    let mut gpu = on_gpu(&water);
    let mut seconds = 0.0;
    while seconds < 90.0 {
        seconds += f64::from(gpu.advance(1.0, 4000).elapsed);
    }
    water.advance(90.0);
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
    assert!((out / 4.0 - 1.0).abs() < 0.01, "{out} m³/s out");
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
