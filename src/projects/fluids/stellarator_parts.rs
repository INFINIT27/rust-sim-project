//! What goes into our stellarator and out of it: the plates of its divertor, and what stands between its coils to heat it, fuel it, pump it and carry its heat away.
//!
//! # The divertor
//!
//! It has no X-point to lead its heat down to plates far from it. What leaks out winds on outside the plasma until it meets the wall, on stripes that wind round with it ([`strikes`]). There the plates are ([`Divertor`]), and behind them the pumps.
//! How hot they get is **not** taken from how widely the lines spread, which is by a rate that is not known for it, but from a published simulation of a stellarator as large ([`REACTOR_STELLARATOR_PLATES_M2`]), which has the heat some ten times as narrow.
//!
//! # What goes through between the coils
//!
//! Each stands on a line straight out from the plasma's middle, where a test finds it clears the coils' cases and the shell between them. As the machine is alike, each is there four times ([`fittings`]).
//!
//! | | |
//! | --- | --- |
//! | Launchers | Microwaves to heat it, not to drive a current: it needs none. |
//! | A pellet's tube | From the outside, where there is room. A tokamak's is on the inner side, from where what boils off drifts further in; here that has no room, and that it goes less deep is not reckoned. |
//! | Gas | As in a tokamak. |
//! | Pumps | Right behind the plates. |
//! | Salt | Cool in from below, through the blanket up both sides of the plasma, and hot out above ([`salt_courses`]). |
//!
//! **Chosen**, all of it: where each is, and how wide. How it would be put together and mended was not looked at; nor what the neutrons do that come out through them.

use super::constants::*;
use super::reactor_flow::Path;
use super::reactor_water::{salt_kg_s, Circuit, Course};
use super::stellarator_shape::{in_scene, round_ring};
use crate::physics_utils::plasma::pellet;
use crate::physics_utils::plasma::power::{Discharge, PowerFlow};
use crate::physics_utils::plasma::stellarator::{Inside, Wall};
use crate::physics_utils::plasma::strikes::{strikes, Landed, CELLS};
use std::f64::consts::TAU;

type Place = [f64; 3];

/// What a fitting is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fitting {
    /// Microwaves that heat it.
    Launcher,
    /// Pellets.
    Pellets,
    /// Gas let in.
    Gas,
    /// What leaves, to a pump.
    Pump,
    /// Cool salt.
    SaltIn,
    /// Hot salt.
    SaltOut,
}

/// A pipe or a duct straight out between the coils.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fitted {
    /// What it is for.
    pub what: Fitting,
    /// How far round it is, in radians.
    pub phi: f64,
    /// Which way about the plasma's middle, from outwards, in radians.
    pub way: f64,
    /// How wide, from its middle, in metres.
    pub radius_m: f64,
}

impl Fitted {
    /// The place on its middle line `off_m` out from `wall`.
    pub fn at(&self, wall: &Wall, off_m: f64) -> Place {
        let (r, z) = wall.spot(self.way, self.phi);
        round_ring(
            (r + off_m * self.way.cos(), z + off_m * self.way.sin()),
            self.phi,
        )
    }

    /// Its mouth in `wall`, `off_m` out from it: rings of places from its middle to its rim.
    pub fn mouth(&self, wall: &Wall, off_m: f64) -> Vec<Vec<Place>> {
        let (r, z) = wall.spot(self.way, self.phi);
        let middle = wall.middle(self.phi);
        let away_m = (r - middle.0).hypot(z - middle.1);
        (0..=4)
            .map(|ring| {
                let wide_m = self.radius_m * f64::from(ring) / 4.0;
                (0..24)
                    .map(|k| {
                        let (s, c) = (TAU * f64::from(k) / 24.0).sin_cos();
                        let phi = self.phi + wide_m * s / r;
                        let way = self.way + wide_m * c / away_m;
                        let (r, z) = wall.spot(way, phi);
                        round_ring((r + off_m * way.cos(), z + off_m * way.sin()), phi)
                    })
                    .collect()
            })
            .collect()
    }

    /// Whether it is in the piece that is cut out to see in.
    pub fn is_in_lid(&self) -> bool {
        is_cut_out(self.phi)
    }
}

fn is_cut_out(phi: f64) -> bool {
    let round = (phi.to_degrees() + 180.0).rem_euclid(360.0) - 180.0;
    round.abs() < REACTOR_HALF_CUT_DEG
}

/// All of them: each of [`REACTOR_STELLARATOR_FITTINGS`] and its three likenesses.
pub fn fittings() -> Vec<Fitted> {
    let of = |&(what, phi, way, radius_m): &(Fitting, f64, f64, f64)| {
        [(1.0, 0.0), (1.0, 180.0), (-1.0, 0.0), (-1.0, 180.0)].map(|(side, on)| {
            let way: f64 = side * way;
            // Upside down, what went in is above, and goes out there.
            let what = match what {
                Fitting::SaltIn | Fitting::SaltOut if way > 0.0 => Fitting::SaltOut,
                Fitting::SaltIn | Fitting::SaltOut => Fitting::SaltIn,
                other => other,
            };
            Fitted {
                what,
                phi: (side * phi + on).rem_euclid(360.0).to_radians(),
                way: way.to_radians(),
                radius_m,
            }
        })
    };
    REACTOR_STELLARATOR_FITTINGS.iter().flat_map(of).collect()
}

/// Its divertor: the wall, what lands on it, and where it has plates.
#[derive(Clone, Debug)]
pub struct Divertor {
    /// The wall, and what lands on each cell of it.
    pub landed: Landed,
    /// Which cells are plates.
    pub is_plate: Vec<bool>,
    /// Their area, in square metres.
    pub plates_m2: f64,
}

impl Divertor {
    /// That of the plasma `inside`.
    pub fn new(inside: &Inside) -> Self {
        let hits = strikes(
            inside,
            REACTOR_STELLARATOR_WALL_M,
            REACTOR_STELLARATOR_WANDERS_M,
            REACTOR_STELLARATOR_STRIKES,
        );
        let landed = Landed::of(inside.outside(REACTOR_STELLARATOR_WALL_M), &hits);
        let (is_plate, plates_m2) = landed.catching(REACTOR_STELLARATOR_CAUGHT);
        Self {
            landed,
            is_plate,
            plates_m2,
        }
    }

    /// The corners of cell `n` of the `part`th of the parts that are alike, `off_m` further out than the wall.
    pub fn corners(&self, n: usize, part: usize, off_m: f64) -> [Place; 4] {
        let [along, about] = CELLS;
        let (i, j) = (n / about, n % about);
        [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(di, dj)| {
            let phi = 0.5 * TAU * (part as f64 + (i + di) as f64 / along as f64);
            let way = TAU * (j + dj) as f64 / about as f64;
            let (r, z) = self.landed.wall.spot(way, phi);
            round_ring((r + off_m * way.cos(), z + off_m * way.sin()), phi)
        })
    }
}

/// The heat on the plates where it is most, in watts a square metre, of what `flow` lets across the edge: half of that is taken to be radiated first, as in our tokamaks.
pub fn plates_w_m2(flow: &PowerFlow) -> f64 {
    flow.leaked_w * (1.0 - REACTOR_LEGS_RADIATE) * REACTOR_STELLARATOR_PLATES_M2
}

/// The share of what crosses the edge that has to be radiated for the plates to bear the rest.
pub fn must_radiate(flow: &PowerFlow) -> f64 {
    let all_w_m2 = flow.leaked_w * REACTOR_STELLARATOR_PLATES_M2;
    (1.0 - REACTOR_PLATES_BEAR_W_M2 / all_w_m2.max(f64::MIN_POSITIVE)).max(0.0)
}

/// Ways of what leaks out: from the plasma's edge to a plate, along behind the plates to the nearest pump, and out.
pub fn exhaust_paths(inside: &Inside, divertor: &Divertor) -> Vec<Path> {
    let wall = &divertor.landed.wall;
    let [along, about] = CELLS;
    let near = (REACTOR_STELLARATOR_PUMP_REACH_DEG).to_radians();
    let turned = |a: f64| (a + 0.5 * TAU).rem_euclid(TAU) - 0.5 * TAU;
    let pumps = fittings().into_iter().filter(|f| f.what == Fitting::Pump);
    pumps
        .flat_map(|pump| {
            // The plates it is behind, those most lands on first.
            let mut from: Vec<(usize, f64, f64)> = (0..2 * along * about)
                .filter(|n| divertor.is_plate[n % (along * about)])
                .map(|n| {
                    let phi = 0.5 * TAU * ((n / about) as f64 + 0.5) / along as f64;
                    (
                        n % (along * about),
                        phi,
                        TAU * ((n % about) as f64 + 0.5) / about as f64,
                    )
                })
                .filter(|(_, phi, way)| {
                    turned(phi - pump.phi).abs() < near && turned(way - pump.way).abs() < 2.0 * near
                })
                .collect();
            from.sort_by(|a, b| {
                divertor.landed.share_m2[b.0].total_cmp(&divertor.landed.share_m2[a.0])
            });
            let ways: Vec<Path> = from
                .into_iter()
                .step_by(3)
                .take(REACTOR_STELLARATOR_EXHAUST_WAYS)
                .map(|(_, phi, way)| {
                    let mut points = vec![round_ring(inside.spot(1.0, way, phi), phi)];
                    let (dphi, dway) = (turned(pump.phi - phi), turned(pump.way - way));
                    // Before the wall to the pump's mouth.
                    points.extend((0..=8).map(|k| {
                        let on = f64::from(k) / 8.0;
                        let phi = phi + on * dphi;
                        round_ring(wall.spot(way + on * dway, phi), phi)
                    }));
                    points.push(pump.at(wall, REACTOR_STELLARATOR_PIPE_M));
                    Path::part_gas(points.into_iter().map(scene).collect(), |k| k > 0)
                })
                .collect();
            ways
        })
        .collect()
}

/// Ways of the gas let in: from its pipes to the plasma's edge.
pub fn gas_paths(inside: &Inside, wall: &Wall) -> Vec<Path> {
    let pipes = fittings().into_iter().filter(|f| f.what == Fitting::Gas);
    pipes
        .map(|pipe| {
            let edge = round_ring(inside.spot(1.0, pipe.way, pipe.phi), pipe.phi);
            let points = [
                pipe.at(wall, REACTOR_STELLARATOR_PIPE_M),
                pipe.at(wall, 0.0),
                edge,
            ];
            Path::part_gas(points.map(scene).to_vec(), |_| true)
        })
        .collect()
}

fn scene(at: Place) -> Place {
    in_scene(at).map(f64::from)
}

/// The way of a pellet of `atoms` out of the first tube that is not cut away, and the share of it left at each of its places: as in a tokamak ([`pellet::track`]).
pub fn pellet_track(
    inside: &Inside,
    wall: &Wall,
    discharge: &Discharge,
    electrons_kev: f64,
    atoms: f64,
) -> Option<(Path, Vec<f64>)> {
    let tube = fittings()
        .into_iter()
        .find(|f| f.what == Fitting::Pellets && !f.is_in_lid())?;
    let across_m = discharge.machine.minor_radius_m;
    let points = pellet::track(
        atoms,
        wall.spot(tube.way, tube.phi),
        (-tube.way.cos(), -tube.way.sin()),
        REACTOR_PELLET_M_S,
        REACTOR_PELLET_STEP_M,
        4.0 * across_m,
        |r, z| {
            let level = inside.level((r, z), tube.phi);
            (level < 1.0).then(|| {
                (
                    discharge.electron_density_at_m3(level),
                    discharge.temperature_at_kev(electrons_kev, level),
                )
            })
        },
    );
    let left = points.iter().map(|p| p.1).collect();
    let places = points.iter().map(|p| scene(round_ring(p.0, tube.phi)));
    Some((Path::new(places.collect()), left))
}

/// The ways of `kg_s` of salt: in below, along under the blanket, up through it on both sides of the plasma, and along over it to where it goes out.
pub fn salt_courses(inside: &Inside, kg_s: f64) -> Vec<Course> {
    let [deep, back] = REACTOR_STELLARATOR_SALT_M.map(|m| inside.outside(m));
    let all = fittings();
    let of = |what: Fitting| all.iter().filter(move |f| f.what == what);
    let stations = REACTOR_STELLARATOR_SALT_WAYS;
    let mut courses = Vec::new();
    for from in of(Fitting::SaltIn) {
        // To the way out before it and the one after.
        for side in [-1.0, 1.0] {
            let apart = |to: &Fitted| (side * (to.phi - from.phi)).rem_euclid(TAU);
            let Some(to) = of(Fitting::SaltOut).min_by(|a, b| apart(a).total_cmp(&apart(b))) else {
                continue;
            };
            let on = side * apart(to);
            for k in 0..stations {
                let phi = from.phi + on * (k as f64 + 0.5) / stations as f64;
                for (share, turn) in [
                    ((TAU + from.way - to.way) / TAU, from.way - to.way + TAU),
                    ((to.way - from.way) / TAU, from.way - to.way),
                ] {
                    let mut points = vec![from.at(&back, REACTOR_STELLARATOR_PIPE_M)];
                    let mut warmed = vec![0.0];
                    let steps = 24;
                    for i in 0..=steps {
                        let phi = from.phi + (phi - from.phi) * i as f64 / steps as f64;
                        points.push(round_ring(back.spot(from.way, phi), phi));
                        warmed.push(0.0);
                    }
                    let steps = 48;
                    for i in 0..=steps {
                        let on = i as f64 / steps as f64;
                        points.push(round_ring(deep.spot(from.way - on * turn, phi), phi));
                        warmed.push(on);
                    }
                    let steps = 24;
                    for i in 0..=steps {
                        let phi = phi + (from.phi + on - phi) * i as f64 / steps as f64;
                        points.push(round_ring(back.spot(to.way, phi), phi));
                        warmed.push(1.0);
                    }
                    points.push(to.at(&back, REACTOR_STELLARATOR_PIPE_M));
                    warmed.push(1.0);
                    // Not where the machine is cut away.
                    let is_seen = !points.iter().any(|p| is_cut_out(p[1].atan2(p[0])));
                    if is_seen {
                        courses.push(Course {
                            circuit: Circuit::Blanket,
                            salt: true,
                            kg_s: share * kg_s / (2 * 4 * stations) as f64,
                            path: Path::new(points.into_iter().map(scene).collect()),
                            warmed,
                        });
                    }
                }
            }
        }
    }
    // And up both sides of the plasma on each face of the opening, where it is seen: as much as goes by one of the others.
    let ways = of(Fitting::SaltIn).next().zip(of(Fitting::SaltOut).next());
    if let Some((from, to)) = ways {
        for side in [-1.0, 1.0] {
            let phi = side * (REACTOR_HALF_CUT_DEG.to_radians() - REACTOR_WATER_SHOWN_RAD);
            for turn in [from.way - to.way + TAU, from.way - to.way] {
                let steps = 48;
                let on = |i: i32| f64::from(i) / f64::from(steps);
                let points = (0..=steps)
                    .map(|i| scene(round_ring(deep.spot(from.way - on(i) * turn, phi), phi)));
                courses.push(Course {
                    circuit: Circuit::Blanket,
                    salt: true,
                    kg_s: turn.abs() / TAU * kg_s / (2 * 4 * stations) as f64,
                    path: Path::new(points.collect()),
                    warmed: (0..=steps).map(on).collect(),
                });
            }
        }
    }
    courses
}

/// How fast the salt goes in its pipes, in metres a second, carrying `heat_w`.
pub fn salt_m_s(heat_w: f64) -> f64 {
    let pipes = fittings().into_iter().filter(|f| f.what == Fitting::SaltIn);
    let area_m2: f64 = pipes.map(|f| 0.5 * TAU * f.radius_m.powi(2)).sum();
    salt_kg_s(heat_w) / REACTOR_SALT_KG_M3 / area_m2
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/stellarator_parts_tests.rs"]
mod tests;
