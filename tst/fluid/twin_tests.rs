//! Tests for [`crate::fluid::twin`], `#[path]`-included into it: the `f32` twin against the `f64`
//! solver, step for step, and against SWASHES's exact solutions, as the `f64` solver is.

use super::*;
use crate::fluid::analytic::{ritter, stoker};
use crate::fluid::shallow_water::Physics;

const G: f64 = 9.81;

/// A closed basin, `nx × ny` cells of `0.5 m`, an uneven bed with a mound of water on it, Manning
/// friction `0.03`.
fn basin(nx: usize, ny: usize) -> ShallowWater {
    let mut water = ShallowWater::new(
        nx,
        ny,
        0.5,
        0.5,
        Physics {
            gravity: G,
            manning: 0.03,
        },
        Boundaries::CLOSED,
    );
    for j in 0..ny {
        for i in 0..nx {
            let (x, y) = water.centre(i, j);
            water.set_bed(i, j, 0.1 * (0.3 * x).sin() * (0.2 * y).cos() + 0.002 * x);
            let mound = 0.4 * (-((x - 6.0).powi(2) + (y - 5.0).powi(2)) / 4.0).exp();
            water.set_water(i, j, 0.05 + mound, (0.0, 0.0));
        }
    }
    water
}

/// A row channel with every kind of side: inflow west, held depth east, a wall south and outflow
/// north, over a bump.
fn channel() -> ShallowWater {
    let mut water = ShallowWater::new(
        60,
        6,
        0.25,
        0.25,
        Physics {
            gravity: G,
            manning: 0.02,
        },
        Boundaries {
            west: Boundary::Inflow {
                discharge: 0.3,
                depth: None,
                span: None,
            },
            east: Boundary::Depth { depth: 0.4 },
            south: Boundary::Wall,
            north: Boundary::Outflow,
        },
    );
    for j in 0..6 {
        for i in 0..60 {
            let (x, _) = water.centre(i, j);
            let bump = (0.15 - 0.05 * (x - 7.5).powi(2)).max(0.0);
            water.set_bed(i, j, bump);
            water.set_water(i, j, 0.4 - bump, (0.3, 0.0));
        }
    }
    water
}

/// The largest difference between the twin and the `f64` water, in depth and in discharge.
fn difference(twin: &ShallowWaterTwin, water: &ShallowWater) -> (f64, f64) {
    let nx = twin.params.nx as usize;
    let (mut depth, mut discharge): (f64, f64) = (0.0, 0.0);
    for (k, c) in twin.cells.iter().enumerate() {
        let (i, j) = (k % nx, k / nx);
        let (qx, qy) = water.discharge(i, j);
        depth = depth.max((f64::from(c[0]) - water.depth(i, j)).abs());
        discharge = discharge
            .max((f64::from(c[1]) - qx).abs())
            .max((f64::from(c[2]) - qy).abs());
    }
    (depth, discharge)
}

#[test]
fn the_parameters_carry_every_kind_of_side() {
    let p = Params::of(&channel());
    assert_eq!((p.nx, p.ny), (60, 6));
    assert_eq!((p.dx, p.dy), (0.25, 0.25));
    assert_eq!(p.kind, [INFLOW, DEPTH, WALL, OUTFLOW]);
    assert_eq!(p.discharge[WEST], 0.3);
    assert_eq!(p.depth[WEST], -1.0, "at the inside cell's depth");
    assert_eq!(p.depth[EAST], 0.4);
    assert_eq!(p.manning, 0.02);
}

#[test]
fn a_face_and_its_twin_agree() {
    // A wet face over a step in the bed, either way of flowing.
    for (left, right) in [
        ([0.5, 0.2, 0.05, 0.1], [0.3, 0.4, -0.1, 0.2]),
        ([0.2, -0.3, 0.0, 0.0], [0.6, -0.1, 0.2, 0.05]),
        ([0.0, 0.0, 0.0, 0.5], [0.4, 0.1, 0.0, 0.0]),
    ] {
        let (l64, r64) =
            crate::fluid::shallow_water::face_flux(G, left.map(f64::from), right.map(f64::from));
        let face = face_flux(G as f32, left, right);
        for a in 0..3 {
            assert!(
                (f64::from(face.left[a]) - l64[a]).abs() < 1e-6,
                "{left:?} {right:?}"
            );
            assert!(
                (f64::from(face.right[a]) - r64[a]).abs() < 1e-6,
                "{left:?} {right:?}"
            );
        }
    }
}

#[test]
fn the_twin_follows_the_f64_solver_step_for_step() {
    // Equal steps, so the only difference is f32 against f64 (and gather against scatter).
    for water in [basin(24, 20), channel()] {
        let mut water = water;
        let mut twin = ShallowWaterTwin::of(&water);
        let dt = 0.2 * water.stable_step();
        for _ in 0..200 {
            water.step(dt);
            twin.step(dt as f32);
        }
        let (depth, discharge) = difference(&twin, &water);
        assert!(depth < 2e-5, "depth differs by {depth}");
        assert!(discharge < 2e-5, "discharge differs by {discharge}");
    }
}

#[test]
fn the_twins_step_is_the_f64_solvers() {
    let water = basin(24, 20);
    let twin = ShallowWaterTwin::of(&water);
    let p = &twin.params;
    let dt = plan(p, fastest(&twin.cells, p), 100.0);
    assert!((f64::from(dt) / water.stable_step() - 1.0).abs() < 1e-6);
    assert_eq!(plan(p, 1.0, 0.001), 0.001, "what is left, when shorter");
    assert_eq!(plan(p, 1.0, 0.0), 0.0, "nothing left");
    assert_eq!(plan(p, 0.0, 9.0), 0.25, "still water: C times the cell");
}

#[test]
fn an_advance_keeps_to_its_budget_and_says_what_is_left() {
    let mut twin = ShallowWaterTwin::of(&basin(24, 20));
    let all = twin.advance(1.0, 10_000);
    assert_eq!(all.left, 0.0);
    assert!((all.elapsed - 1.0).abs() < 1e-6);
    assert!((twin.time - f64::from(all.elapsed)).abs() < 1e-12);
    let short = twin.advance(1.0, 3);
    assert_eq!(short.steps, 3);
    assert!(short.left > 0.0);
    assert!((short.elapsed + short.left - 1.0).abs() < 1e-6);
    assert!(short.last_dt > 0.0);
}

#[test]
fn walls_keep_the_water_to_f32_round_off() {
    let mut twin = ShallowWaterTwin::of(&basin(40, 30));
    let volume = |t: &ShallowWaterTwin| t.cells.iter().map(|c| f64::from(c[0])).sum::<f64>();
    let start = volume(&twin);
    twin.advance(10.0, 100_000);
    assert!((volume(&twin) / start - 1.0).abs() < 1e-5);
    assert!(twin.cells.iter().all(|c| c[0] >= 0.0));
}

#[test]
fn a_lake_at_rest_stays_at_rest_in_f32() {
    // SWASHES §3.1.1, the immersed bump: h + z = 0.5.
    let mut water = ShallowWater::new(
        250,
        1,
        0.1,
        1.0,
        Physics {
            gravity: G,
            manning: 0.0,
        },
        Boundaries::CLOSED,
    );
    for i in 0..250 {
        let x = water.centre(i, 0).0;
        let z = if x > 8.0 && x < 12.0 {
            0.2 - 0.05 * (x - 10.0).powi(2)
        } else {
            0.0
        };
        water.set_bed(i, 0, z);
        water.set_water(i, 0, 0.5 - z, (0.0, 0.0));
    }
    let mut twin = ShallowWaterTwin::of(&water);
    twin.advance(20.0, 100_000);
    for c in &twin.cells {
        assert!((c[0] + c[3] - 0.5).abs() < 1e-6, "{c:?}");
        assert!(c[1].abs() < 1e-6, "{c:?}");
    }
}

#[test]
fn the_dam_breaks_come_out_as_the_f64_solvers_do() {
    // SWASHES §4.1: x0 = 5 m, L = 10 m, T = 6 s; Ritter on a dry bed, Stoker on a wet one.
    for (hl, hr) in [(0.005, 0.0), (0.005, 0.001)] {
        let mut water = ShallowWater::new(
            400,
            1,
            0.025,
            1.0,
            Physics {
                gravity: G,
                manning: 0.0,
            },
            Boundaries {
                west: Boundary::Wall,
                east: Boundary::Outflow,
                south: Boundary::Wall,
                north: Boundary::Wall,
            },
        );
        for i in 0..400 {
            let h = if water.centre(i, 0).0 <= 5.0 { hl } else { hr };
            water.set_water(i, 0, h, (0.0, 0.0));
        }
        let mut twin = ShallowWaterTwin::of(&water);
        let done = twin.advance(6.0, 100_000);
        assert_eq!(done.left, 0.0);
        let exact = |x: f64| {
            if hr == 0.0 {
                ritter(hl, 5.0, G, 6.0, x).0
            } else {
                stoker(hl, hr, 5.0, G, 6.0, x).0
            }
        };
        let (mut error, mut total) = (0.0, 0.0);
        for (i, c) in twin.cells.iter().enumerate() {
            let h = exact(water.centre(i, 0).0);
            error += (f64::from(c[0]) - h).abs();
            total += h;
        }
        // The f64 solver's own error on this grid is 1.4% (Ritter) and 0.8% (Stoker).
        assert!(error / total < 0.02, "hr {hr}: {}", error / total);
    }
}

#[test]
fn written_back_the_twin_is_the_water_it_stepped() {
    let mut water = channel();
    let mut twin = ShallowWaterTwin::of(&water);
    twin.advance(2.0, 100_000);
    twin.write_into(&mut water);
    assert_eq!(water.time(), twin.time);
    let (depth, discharge) = difference(&twin, &water);
    assert_eq!((depth, discharge), (0.0, 0.0));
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
fn the_span_goes_to_the_twin_and_steps_as_the_f64_solvers() {
    let water = part_inflow();
    let twin = ShallowWaterTwin::of(&water);
    assert_eq!(twin.params.span_from[WEST], 2.0);
    assert_eq!(twin.params.span_to[WEST], 5.0);
    assert_eq!(
        twin.params.span_from[EAST], -WHOLE_SIDE,
        "no span: the whole side"
    );
    assert_eq!(side_kind(&twin.params, WEST, 3.5), INFLOW);
    assert_eq!(side_kind(&twin.params, WEST, 5.5), WALL);
    assert_eq!(along_x_side(&twin.params, 3), 3.5);
    assert_eq!(along_y_side(&twin.params, 0), 0.5);
    // Forty steps of the water spreading from the inlet, alike in both.
    let mut f64_water = part_inflow();
    let mut twin = twin;
    for _ in 0..40 {
        let dt = 0.05;
        f64_water.step(dt);
        twin.step(dt as f32);
    }
    for j in 0..8 {
        for i in 0..10 {
            let c = twin.cells[j * 10 + i];
            assert!(
                (f64::from(c[0]) - f64_water.depth(i, j)).abs() < 1e-5,
                "({i}, {j})"
            );
        }
    }
}

/// `nx × ny` cells of `1 m` all `depth` deep moving at `(u, v)`, on a flat bed at `bed`.
fn uniform(nx: u32, ny: u32, depth: f32, u: f32, v: f32, bed: f32) -> (Params, Vec<Cell4>) {
    let water = ShallowWater::new(
        nx as usize,
        ny as usize,
        1.0,
        1.0,
        Physics {
            gravity: G,
            manning: 0.0,
        },
        Boundaries::CLOSED,
    );
    let params = Params::of(&water);
    let cells = vec![[depth, depth * u, depth * v, bed]; (nx * ny) as usize];
    (params, cells)
}

#[test]
fn a_tracer_rides_uniform_flow_exactly_and_ages() {
    let (params, cells) = uniform(10, 4, 1.0, 0.5, -0.25, 0.2);
    let tracer = Tracer::new([3.0, 2.0], 1.0);
    let moved = advect_tracer(&cells, &params, tracer, 2.0);
    assert!(
        (moved.at[0] - 4.0).abs() < 1e-6 && (moved.at[1] - 1.5).abs() < 1e-6,
        "{moved:?}"
    );
    assert_eq!(moved.velocity, [0.5, -0.25]);
    assert_eq!(moved.age, 3.0);
    assert!(
        (moved.surface - 1.2).abs() < 1e-6,
        "the water's surface under it"
    );
    assert!(moved.alive);
    // Round-trips through the GPU's floats.
    assert_eq!(Tracer::from_floats(&moved.to_floats()), moved);
}

#[test]
fn the_velocity_between_cells_is_interpolated_and_none_on_dry_bed_or_off_the_grid() {
    let (params, mut cells) = uniform(4, 3, 1.0, 0.0, 0.0, 0.0);
    for j in 0..3 {
        cells[j * 4 + 1] = [1.0, 2.0, 0.0, 0.0];
        cells[j * 4 + 2] = [0.0, 0.0, 0.0, 0.0];
    }
    // At a cell centre, that cell's velocity; halfway between two, the mean.
    assert_eq!(velocity_at(&cells, &params, 1.5, 1.5), Some([2.0, 0.0]));
    assert_eq!(velocity_at(&cells, &params, 1.0, 1.5), Some([1.0, 0.0]));
    assert_eq!(velocity_at(&cells, &params, 2.5, 1.5), None, "dry");
    assert_eq!(
        velocity_at(&cells, &params, -0.1, 1.5),
        None,
        "off the grid"
    );
    assert_eq!(velocity_at(&cells, &params, 1.5, 3.1), None, "off the grid");
    assert_eq!(cell_under(&params, 3.5, 2.5), Some(11));
}

#[test]
fn a_tracer_that_runs_aground_or_off_the_grid_stops_and_a_stopped_one_stays() {
    let (params, mut cells) = uniform(6, 2, 0.5, 2.0, 0.0, 0.0);
    for j in 0..2 {
        cells[j * 6 + 4] = [0.0, 0.0, 0.0, 0.3];
    }
    let tracer = Tracer::new([3.2, 1.0], 0.0);
    let aground = advect_tracer(&cells, &params, tracer, 1.0);
    assert!(!aground.alive);
    assert_eq!(aground.at, tracer.at, "it stops where it was");
    assert_eq!(advect_tracer(&cells, &params, aground, 1.0), aground);
    let (params, cells) = uniform(6, 2, 0.5, 2.0, 0.0, 0.0);
    let off = advect_tracer(&cells, &params, Tracer::new([5.5, 1.0], 0.0), 1.0);
    assert!(!off.alive, "it left the grid");
}

#[test]
fn the_figures_are_the_waters_sums_and_maxima() {
    // Two rows of three `1 × 0.5 m` cells; the last column carries `0.3` and `0.5 m²/s` out.
    let water = ShallowWater::new(
        3,
        2,
        1.0,
        0.5,
        Physics {
            gravity: G,
            manning: 0.0,
        },
        Boundaries::CLOSED,
    );
    let params = Params::of(&water);
    let mut cells = vec![[0.25, 0.0, 0.0, 0.0]; 6];
    cells[2] = [0.25, 0.3, 0.0, 0.0];
    cells[5] = [0.25, 0.5, 0.0, 0.0];
    cells[0] = [0.1, 0.0, 0.4, 0.0];
    cells[4] = [0.0, 0.0, 0.0, 0.0];
    // A film a millimetre deep at `5 m/s`: Froude `50`, but under a centimetre, so not counted.
    cells[1] = [0.001, 0.005, 0.0, 0.0];
    let all = stats(&cells, &params);
    assert!(
        (all.depth_sum - 0.851).abs() < 1e-6,
        "0.1 + 0.001 + 3 × 0.25"
    );
    assert!((all.outflow - 0.4).abs() < 1e-6, "(0.3 + 0.5) × 0.5 m");
    assert!((all.max_speed - 4.0).abs() < 1e-6, "0.4 / 0.1 m");
    assert!((all.max_froude - 4.0 / (9.81f32 * 0.1).sqrt()).abs() < 1e-5);
    // Combining is order-free, as a GPU's reduction needs.
    let (a, b) = (
        cell_stats(&params, 0, cells[0]),
        cell_stats(&params, 5, cells[5]),
    );
    assert_eq!(combine(a, b), combine(b, a));
    assert_eq!(combine(Stats::default(), a), a);
}
