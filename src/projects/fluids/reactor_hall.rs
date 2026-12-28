//! The turbine hall beside our own reactors: which pipe goes where, and what goes through it.
//!
//! The plasma's heat leaves the machine in molten salt, which warms carbon dioxide; that drives a turbine, and what the turbine cannot use
//! goes to the air ([`plant`](crate::physics_utils::plasma::plant), [`ROUTE_SALT`](crate::physics_utils::plasma::constants::ROUTE_SALT)). The generator's
//! electricity goes to the transformer; what the plant takes itself goes back to the machine, and the rest to the grid, or from it.
//!
//! What is drawn in a pipe is **as much as the power it carries**: `P L / k` streaks in a pipe of length `L` metres, `k` being
//! [`REACTOR_HALL_STREAK_W_M`], so that twice the power is twice as many past any place. All go equally fast, at a speed that is chosen. Where the pipes run and how
//! wide they are is **chosen** too, round the hall of `tools/blender/turbine_hall.py`.

use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::plant::Yield;
use crate::projects::fluids::constants::{
    REACTOR_FURTHEST_M, REACTOR_HALL_AT_M, REACTOR_HALL_BEND_M, REACTOR_HALL_PORTS_DEG,
    REACTOR_HALL_STREAK_LONG_M, REACTOR_HALL_STREAK_M_S, REACTOR_HALL_STREAK_W_M, REACTOR_SALT_C,
    REACTOR_SALT_J_KG_K, REACTOR_STREAK_PIECES,
};
use crate::projects::fluids::reactor_flow::{streaks, Divertor, Path, Vessel, SEGMENT_FLOATS};

/// What goes through a pipe, by which it is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    /// Salt from the blanket.
    HotSalt,
    /// Salt going back to it.
    CoolSalt,
    /// Carbon dioxide on its way to the turbine.
    HotGas,
    /// What has left the turbine, or been warmed by that.
    WarmGas,
    /// What the cooler has cooled.
    CoolGas,
    /// Water to the cooling towers and back, and the vapour that rises from them.
    Water,
    /// Electricity.
    Power,
}

impl Stream {
    /// All of them, as they are numbered.
    pub const ALL: [Self; 7] = [
        Self::HotSalt,
        Self::CoolSalt,
        Self::HotGas,
        Self::WarmGas,
        Self::CoolGas,
        Self::Water,
        Self::Power,
    ];
}

/// Whose power a pipe carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carries {
    /// All the heat.
    Heat,
    /// What the turbine leaves of it.
    Waste,
    /// The electricity made.
    Made,
    /// What the plant takes itself.
    Taken,
    /// What is left for the grid; from it, if under nought.
    Grid,
}

impl Carries {
    /// How much that is of `made`, in watts.
    pub fn watts(self, made: &Yield) -> f64 {
        match self {
            Self::Heat => made.heat_w,
            Self::Waste => made.waste_w(),
            Self::Made => made.electric_w,
            Self::Taken => made.electric_w - made.grid_w(),
            Self::Grid => made.grid_w(),
        }
    }
}

/// A pipe or a wire, or a way through the open air.
#[derive(Clone, Debug, PartialEq)]
pub struct Pipe {
    /// What goes through it.
    pub stream: Stream,
    /// How much.
    pub carries: Carries,
    /// The share of that: `1` but where several go side by side.
    pub share: f64,
    /// Its middle, the way it flows, in metres in the world.
    pub path: Path,
    /// `0` where there is nothing round it.
    pub radius_m: f64,
}

/// Where the middle of the floor of `machine`'s hall is, in the world: further off behind a larger one.
pub fn hall_at_m(machine: &Tokamak) -> [f64; 3] {
    let [x, up, behind] = REACTOR_HALL_AT_M;
    let furthest = Vessel::of(machine).place((REACTOR_FURTHEST_M, 0.0)).0;
    [x, up, -(furthest + behind)]
}

/// A place in the hall as `tools/blender/turbine_hall.py` has it, `z` up, in the world, if its floor's middle is `at_m`.
pub fn in_hall([x0, y0, z0]: [f64; 3], [x, y, z]: [f64; 3]) -> [f64; 3] {
    [x0 + x, y0 + z, z0 - y]
}

/// `knots` joined by straight lines, their corners rounded over `bend_m` each way or as much as there is room for.
pub fn rounded(knots: &[[f64; 3]], bend_m: f64) -> Vec<[f64; 3]> {
    let apart = |a: [f64; 3], b: [f64; 3]| {
        (0..3)
            .map(|i| (a[i] - b[i]).powi(2))
            .sum::<f64>()
            .sqrt()
            .max(f64::MIN_POSITIVE)
    };
    let along = |a: [f64; 3], b: [f64; 3], t: f64| [0, 1, 2].map(|i| a[i] + t * (b[i] - a[i]));
    let mut points = vec![knots[0]];
    for w in knots.windows(3) {
        let (before, after) = (apart(w[0], w[1]), apart(w[1], w[2]));
        let bend = bend_m.min(0.45 * before).min(0.45 * after);
        let from = along(w[1], w[0], bend / before);
        let to = along(w[1], w[2], bend / after);
        points.extend((0..=6).map(|k| {
            let t = f64::from(k) / 6.0;
            along(along(from, w[1], t), along(w[1], to, t), t)
        }));
    }
    points.push(knots[knots.len() - 1]);
    points
}

/// All the pipes and wires of `machine`'s hall.
pub fn pipes(machine: &Tokamak) -> Vec<Pipe> {
    use {Carries::*, Stream::*};
    let (vessel, port_m, at_m) = (
        Vessel::of(machine),
        Divertor::of(machine).port_m,
        hall_at_m(machine),
    );
    let port = |k: usize, out_m: f64| {
        let around = REACTOR_HALL_PORTS_DEG[k].to_radians();
        let (r, up) = vessel.place((port_m, 0.0));
        [(r + out_m) * around.cos(), up, -(r + out_m) * around.sin()]
    };
    let hall = |knots: &[[f64; 3]]| knots.iter().map(|k| in_hall(at_m, *k)).collect::<Vec<_>>();
    let pipe = |stream, carries, radius_m: f64, knots: Vec<[f64; 3]>| Pipe {
        stream,
        carries,
        share: 1.0,
        path: Path::new(rounded(&knots, REACTOR_HALL_BEND_M.max(2.0 * radius_m))),
        radius_m,
    };

    let mut all = Vec::new();
    // The salt, from a port of the machine to its exchanger, to its tank, and by a pump back.
    let out = port(0, 4.5);
    let mut knots = vec![port(0, 0.0), out];
    knots.extend(hall(&[[-4.0, -8.0, 7.2], [-4.0, -8.0, 5.2]]));
    let above = knots[2];
    knots.insert(2, [above[0], out[1], out[2]]);
    knots.insert(3, [above[0], above[1], out[2]]);
    all.push(pipe(HotSalt, Heat, 0.36, knots));
    all.push(pipe(
        CoolSalt,
        Heat,
        0.36,
        hall(&[
            [-12.0, -8.0, 5.2],
            [-12.0, -8.0, 8.6],
            [-19.0, -8.0, 8.6],
            [-19.0, -8.0, 6.6],
        ]),
    ));
    let back = port(1, 5.5);
    let mut knots = hall(&[
        [-19.0, -11.6, 1.6],
        [-17.0, -11.6, 1.6],
        [-17.0, -15.0, 1.6],
    ]);
    let low = knots[2][1];
    knots.extend([
        [back[0], low, knots[2][2]],
        [back[0], low, back[2]],
        back,
        port(1, 0.0),
    ]);
    all.push(pipe(CoolSalt, Heat, 0.36, knots));

    // The gas's round.
    for (stream, radius_m, knots) in [
        (
            HotGas,
            0.26,
            hall(&[
                [-2.2, -8.0, 3.2],
                [-0.6, -8.0, 3.2],
                [-0.6, -8.0, 6.4],
                [-0.6, 0.0, 6.4],
                [-0.6, 0.0, 5.0],
            ]),
        ),
        (
            WarmGas,
            0.36,
            hall(&[
                [3.6, 0.0, 5.4],
                [3.6, 0.0, 6.9],
                [4.0, 8.0, 6.9],
                [4.0, 8.0, 5.0],
            ]),
        ),
        (
            WarmGas,
            0.32,
            hall(&[
                [-5.0, 8.0, 5.0],
                [-5.0, 8.0, 6.6],
                [-11.0, 8.0, 6.6],
                [-11.0, 8.0, 4.6],
            ]),
        ),
        (
            CoolGas,
            0.30,
            hall(&[
                [-17.0, 8.0, 4.6],
                [-17.0, 8.0, 6.2],
                [-17.0, 0.0, 6.2],
                [-9.6, 0.0, 6.2],
                [-9.6, 0.0, 4.7],
            ]),
        ),
        (
            CoolGas,
            0.22,
            hall(&[
                [-6.4, 0.0, 4.7],
                [-6.4, 0.0, 5.8],
                [-6.4, 5.5, 5.8],
                [-8.6, 5.5, 5.8],
                [-8.6, 5.5, 3.2],
                [-8.6, 8.0, 3.2],
                [-7.0, 8.0, 3.2],
            ]),
        ),
        (
            WarmGas,
            0.26,
            hall(&[
                [6.0, 8.0, 3.2],
                [7.6, 8.0, 3.2],
                [7.6, 8.0, 7.9],
                [7.6, -5.4, 7.9],
                [-15.4, -5.4, 7.9],
                [-15.4, -5.4, 3.2],
                [-15.4, -8.0, 3.2],
                [-13.8, -8.0, 3.2],
            ]),
        ),
    ] {
        all.push(pipe(stream, Heat, radius_m, knots));
    }

    // What is left, to the towers, and off them.
    all.push(pipe(
        Water,
        Waste,
        0.32,
        hall(&[
            [-12.0, 9.5, 3.0],
            [-12.0, 13.0, 3.0],
            [-8.0, 13.0, 3.0],
            [-8.0, 13.0, 6.0],
            [-8.0, 21.0, 6.0],
        ]),
    ));
    all.push(pipe(
        Water,
        Waste,
        0.32,
        hall(&[
            [-14.0, 17.2, 1.0],
            [-14.0, 13.0, 1.0],
            [-16.0, 13.0, 1.0],
            [-16.0, 13.0, 3.0],
            [-16.0, 9.5, 3.0],
        ]),
    ));
    for x in [-17.0, -11.0, -5.0, 1.0] {
        all.push(Pipe {
            share: 0.25,
            ..pipe(
                Water,
                Waste,
                0.0,
                hall(&[[x, 21.0, 6.5], [x + 0.6, 21.5, 11.0], [x + 3.0, 22.5, 16.0]]),
            )
        });
    }

    // The electricity.
    all.push(pipe(
        Power,
        Made,
        0.12,
        hall(&[
            [11.0, 0.0, 5.2],
            [11.0, 0.0, 6.8],
            [20.0, 0.0, 6.8],
            [20.0, 0.0, 6.0],
        ]),
    ));
    for side in [-1.0, 0.0, 1.0] {
        // Hanging a little, to the pylon and on past it.
        let hung = |from: [f64; 3], to: [f64; 3], sag: f64| {
            (0..=8).map(move |k| {
                let t = f64::from(k) / 8.0;
                let mut p = [0, 1, 2].map(|i| from[i] + t * (to[i] - from[i]));
                p[2] -= 4.0 * sag * t * (1.0 - t);
                p
            })
        };
        let pylon = [34.0, 5.0 * side, 19.0];
        let wire: Vec<_> = hung([22.0, 0.9 * side, 6.6], pylon, 0.7)
            .chain(hung(pylon, [84.0, 5.0 * side, 19.0], 3.0).skip(1))
            .collect();
        all.push(Pipe {
            share: 1.0 / 3.0,
            path: Path::new(hall(&wire)),
            ..pipe(Power, Grid, 0.05, hall(&wire))
        });
    }
    let mut knots = hall(&[
        [21.0, -2.0, 3.0],
        [21.0, -4.0, 3.0],
        [21.0, -4.0, 0.3],
        [21.0, -15.5, 0.3],
    ]);
    let into = port(2, 5.0);
    let [_, low, edge] = knots[3];
    knots.extend([
        [into[0], low, edge],
        [into[0], low, into[2]],
        into,
        port(2, 0.0),
    ]);
    all.push(pipe(Power, Taken, 0.12, knots));
    all
}

/// How many streaks are in `pipe` when the plant makes `made`, and whether they go the other way.
pub fn streaks_in(pipe: &Pipe, made: &Yield) -> (usize, bool) {
    let watts = pipe.share * pipe.carries.watts(made);
    let count = watts.abs() * pipe.path.length_m() / REACTOR_HALL_STREAK_W_M;
    (count.round() as usize, watts < 0.0)
}

/// The streaks of `stream` in `pipes` at `clock_s`, as [`streaks`] has them, of no more than `room`, and all of that room written. None without `made`.
pub fn hall_streaks(
    pipes: &[Pipe],
    stream: Stream,
    made: Option<&Yield>,
    room: usize,
    clock_s: f64,
) -> Vec<f32> {
    let mut segments = Vec::new();
    if let Some(made) = made {
        let of: Vec<_> = pipes
            .iter()
            .filter(|p| p.stream == stream)
            .map(|p| (p, streaks_in(p, made)))
            .collect();
        let all: usize = of.iter().map(|(_, (count, _))| count).sum();
        // Too many for the room: fewer in each alike.
        let fit = (room as f64 / all.max(1) as f64).min(1.0);
        for (k, (pipe, (count, back))) in of.into_iter().enumerate() {
            let count = (count as f64 * fit) as usize;
            let path = if back {
                Path::new(pipe.path.points().iter().rev().copied().collect())
            } else {
                pipe.path.clone()
            };
            let looks = (REACTOR_HALL_STREAK_M_S, REACTOR_HALL_STREAK_LONG_M);
            segments.extend(streaks(&[path], count, count, k, clock_s, looks, false));
        }
    }
    segments.resize(room * REACTOR_STREAK_PIECES * SEGMENT_FLOATS, 0.0);
    segments
}

/// The salt it takes to carry `heat_w`, in kilograms a second: `P / (c ΔT)`.
pub fn salt_kg_s(heat_w: f64) -> f64 {
    let (cool_c, hot_c) = REACTOR_SALT_C;
    heat_w / (REACTOR_SALT_J_KG_K * (hot_c - cool_c))
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/reactor_hall_tests.rs"]
mod tests;
