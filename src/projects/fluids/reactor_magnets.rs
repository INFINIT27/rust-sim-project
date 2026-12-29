//! The magnetic field the reactor's coils make: as surfaces it runs along, to be drawn in space, and as a map over the cut through the machine.
//!
//! Two fields are kept apart, as they come from different coils:
//!
//! - **the toroidal coils'**, the `D`s round the ring: round the axis, as strong as `B₀R₀/R` inside the coils, by Ampère's law, and nought outside them. It holds the plasma. It is drawn as tubes round the ring that each hold as much flux ([`tubes`]);
//! - **that of all that goes round the axis**, the solenoid, the ring coils and the plasma's own current. Its lines lie in planes through the axis, followed along [`Rings::field`] from places that are chosen ([`loops`]). As it is the same all round, each line turned about the axis is a surface that no field crosses. It shapes the plasma and
//!   drives its current, and changes as the solenoid's flux is used.
//!
//! In the plasma the two together make the lines that wind round it, which are drawn as its field lines ([`hold`](crate::projects::fluids::reactor::hold)); no surface of this field's is followed in it.
//!
//! # What is left out
//!
//! That the toroidal coils are eighteen and not a sheet: the field ripples a little near them, and leaks out between. What the plasma adds to their field or takes, some hundredths at most, but on the map. The currents in the vessel's walls, as in [`Rings`]. How many surfaces there are says nothing of the strength: the colour does.

use std::f64::consts::TAU;

use crate::physics_utils::plasma::constants::SPARC;
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::rings::Rings;
use crate::projects::fluids::constants::{
    REACTOR_COIL_WOUND, REACTOR_HYBRID_MAINS, REACTOR_MAGNET_BORE, REACTOR_MAGNET_BOX_M,
    REACTOR_MAGNET_MAP_EVERY, REACTOR_MAGNET_POINTS, REACTOR_MAGNET_ROUNDS_M,
    REACTOR_MAGNET_SEEDS_M, REACTOR_MAGNET_SHOWN_T, REACTOR_MAGNET_STEP_M, REACTOR_MAGNET_TUBE_M,
    REACTOR_MAGNET_TUBE_SIDES,
};
use crate::projects::fluids::hybrid::{self, case_half_m};
use crate::projects::fluids::reactor_flow::Vessel;
use crate::projects::fluids::reactor_frame::coil;
use crate::projects::fluids::reactor_parts::{Part, VesselCut};
use crate::projects::fluids::reactor_strain::nearest;

/// A place on a line, `(R, Z)` in metres, and how strong the field is there, in teslas.
pub type Along = ((f64, f64), f64);

/// The toroidal coils' field at `r_m` from the axis, inside them, in teslas: `B₀R₀/R`.
pub fn toroidal_t(machine: &Tokamak, r_m: f64) -> f64 {
    machine.field_t * machine.major_radius_m / r_m
}

/// How much of the depth of `machine`'s toroidal coils' cases is their winding.
fn wound_share(machine: &Tokamak) -> f64 {
    if machine.is_hybrid() {
        return 0.5 * REACTOR_HYBRID_MAINS.pack_m.0 / case_half_m().0;
    }
    REACTOR_COIL_WOUND
}

/// How far from the axis the winding of `machine`'s toroidal coils begins on the inner side, seen from the plasma, in metres: where their field is most. Before it is the case's steel. SPARC's own coils are not drawn: theirs is where its case would end.
pub fn winding_face_m(machine: &Tokamak) -> f64 {
    if machine.major_radius_m == SPARC.major_radius_m {
        return machine.coil_face_m();
    }
    let (_, sections) = coil(machine);
    machine.coil_face_m() - 0.5 * (1.0 - wound_share(machine)) * sections[0].deep_m
}

/// The most field in the winding of `machine`'s toroidal coils, in teslas: where it begins on the inner side, or of bent ones wherever it is.
pub fn winding_most_t(machine: &Tokamak) -> f64 {
    if machine.is_hybrid() {
        return hybrid::winding_most_t(machine);
    }
    toroidal_t(machine, winding_face_m(machine))
}

/// How strong the field of what goes round the axis is at `at`, in teslas.
pub fn poloidal_t(rings: &Rings, at: (f64, f64)) -> f64 {
    let (_, out, up) = rings.field(at);
    out.hypot(up)
}

/// How a field of `teslas` is coloured: `0` for the weakest shown, `1` for the strongest, evenly by how many times stronger.
pub fn shade(teslas: f64) -> f64 {
    let (weak, strong) = REACTOR_MAGNET_SHOWN_T;
    ((teslas / weak).ln() / (strong / weak).ln()).clamp(0.0, 1.0)
}

/// The line of `rings`' field through `start`, by Runge and Kutta's fourth-order method, one step after another of the same length, each put back on the flux `Ψ` it set out with, along which `B_R = −∂Ψ/∂z / R` and `B_Z = ∂Ψ/∂R / R` lead. So it comes out of a winding, whose field is taken as so many rings', where it should. Once round, or both ways to the edge of what is drawn.
fn line(vessel: &Vessel, rings: &Rings, start: (f64, f64)) -> Vec<Along> {
    let step_m = REACTOR_MAGNET_STEP_M * vessel.across;
    let (far, high) = REACTOR_MAGNET_BOX_M;
    let far_m = vessel.place((far, 0.0)).0;
    let high_m = high * vessel.across;
    let is_in = |(r, z): (f64, f64)| r > 0.2 * step_m && r < far_m && z.abs() < high_m;
    let flux = rings.field(start).0;
    let put_back = |(r, z): (f64, f64)| {
        let (there, out, up) = rings.field((r, z));
        // Newton's step along the slope of the flux, no longer than one along the line.
        let slope = (r * up, -r * out);
        let steep = slope.0.hypot(slope.1).max(f64::MIN_POSITIVE);
        let by = ((flux - there) / steep).clamp(-step_m, step_m) / steep;
        (r + by * slope.0, z + by * slope.1)
    };
    let mut ways = [Vec::new(), Vec::new()];
    let mut room = REACTOR_MAGNET_POINTS - 1;
    for (way, sense) in ways.iter_mut().zip([1.0, -1.0]) {
        let slope = |(r, z): (f64, f64)| {
            let (_, out, up) = rings.field((r.max(1e-3), z));
            let strong = out.hypot(up).max(f64::MIN_POSITIVE);
            (sense * out / strong, sense * up / strong)
        };
        let on = |p: (f64, f64), s: (f64, f64), t: f64| (p.0 + t * s.0, p.1 + t * s.1);
        let mut at = start;
        let mut gone = 0;
        while room > 0 {
            let a = slope(at);
            let b = slope(on(at, a, 0.5 * step_m));
            let c = slope(on(at, b, 0.5 * step_m));
            let d = slope(on(at, c, step_m));
            let sum = |i: fn((f64, f64)) -> f64| (i(a) + 2.0 * i(b) + 2.0 * i(c) + i(d)) / 6.0;
            at = on(at, (sum(|s| s.0), sum(|s| s.1)), step_m);
            if is_in(at) {
                at = put_back(at);
            }
            if !is_in(at) {
                break;
            }
            gone += 1;
            room -= 1;
            if gone > 3 && (at.0 - start.0).hypot(at.1 - start.1) < step_m {
                // Round once: closed.
                way.push((start, poloidal_t(rings, start)));
                return [vec![(start, poloidal_t(rings, start))], std::mem::take(way)].concat();
            }
            way.push((at, poloidal_t(rings, at)));
        }
    }
    let [on, back] = ways;
    let mut all: Vec<Along> = back.into_iter().rev().collect();
    all.push((start, poloidal_t(rings, start)));
    all.extend(on);
    all
}

/// Where they start, `(R, Z)` in metres: up the bore of the solenoid, the last of `rings`, and outside.
fn seeds(machine: &Tokamak, rings: &Rings) -> Vec<(f64, f64)> {
    let vessel = Vessel::of(machine);
    let bore_m = rings
        .coils
        .last()
        .map_or(0.0, |(w, _)| w.at_m.0 - 0.5 * w.wide_m);
    let bore = REACTOR_MAGNET_BORE.map(|share| (share * bore_m, 0.0));
    let outside = REACTOR_MAGNET_SEEDS_M.map(|seed| vessel.place(seed));
    bore.into_iter().chain(outside).collect()
}

/// The lines of `rings`' field in a plane through `machine`'s axis.
pub fn loops(machine: &Tokamak, rings: &Rings) -> Vec<Vec<Along>> {
    let vessel = Vessel::of(machine);
    seeds(machine, rings)
        .into_iter()
        .map(|start| line(&vessel, rings, start))
        .collect()
}

/// The tubes of the toroidal coils' field where a plane through `machine`'s axis cuts them, each a circle that ends where it began. As the field falls off as `1/R`, those further out are thicker: each holds the same flux.
pub fn tubes(machine: &Tokamak) -> Vec<Vec<Along>> {
    let vessel = Vessel::of(machine);
    REACTOR_MAGNET_ROUNDS_M
        .into_iter()
        .map(|place| {
            let (r, z) = vessel.place(place);
            let thick_m =
                REACTOR_MAGNET_TUBE_M * vessel.across * (r / machine.major_radius_m).sqrt();
            (0..=REACTOR_MAGNET_TUBE_SIDES)
                .map(|k| {
                    let k = k % REACTOR_MAGNET_TUBE_SIDES;
                    let turn = TAU * k as f64 / REACTOR_MAGNET_TUBE_SIDES as f64;
                    let at = (r + thick_m * turn.cos(), z + thick_m * turn.sin());
                    (at, toroidal_t(machine, at.0))
                })
                .collect()
        })
        .collect()
}

/// How strong the field is in each square of the machine's cut, in teslas; `NAN` where it is not known.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldSquares {
    /// The toroidal coils'.
    pub toroidal: Vec<f32>,
    /// That of the solenoid, the ring coils and the plasma's current.
    pub poloidal: Vec<f32>,
}

/// The map of `machine`'s field over `cut`. In the plasma it is `plasma`'s own; outside it that of `rings`, if they are known.
pub fn field_squares(
    cut: &VesselCut,
    machine: &Tokamak,
    plasma: Option<&Equilibrium>,
    rings: Option<&Rings>,
) -> FieldSquares {
    let vessel = Vessel::of(machine);
    let (way, sections) = coil(machine);
    // From the middle of the case inwards, over how thick its winding is.
    let wound = |off_m: f64, deep_m: f64| 0.5 + off_m / (wound_share(machine) * deep_m);
    // The inner leg, which closes the way, leans in from its ends to where its face is meant to be.
    let (end_m, high_m) = way[0];
    let leg_deep_m = sections[0].deep_m;
    let leans_m = end_m - (machine.coil_face_m() - 0.5 * leg_deep_m);
    let leg_m = |z: f64| end_m - leans_m * (1.0 - (z / high_m).powi(2)).max(0.0);
    let place = |k: usize| vessel.place(VesselCut::place_m(k % cut.wide, k / cut.wide));
    let toroidal = (0..cut.parts.len()).map(|k| {
        let at = place(k);
        let Some((i, left_m, off_m)) = nearest(&way, way.len(), at) else {
            return f32::NAN;
        };
        // The way goes round with its inside on the right. Through a winding the field falls evenly to nothing, as what is left of the current does.
        let share = match sections.get(i) {
            Some(section) => wound(-off_m.copysign(left_m), section.deep_m),
            None => wound(at.0 - leg_m(at.1), leg_deep_m),
        };
        // In the plasma it is as the plasma leaves it.
        let within = plasma.filter(|p| cut.parts[k].is_none() && p.contains(at.0, at.1));
        let teslas = within.map_or_else(
            || share.clamp(0.0, 1.0) * toroidal_t(machine, at.0),
            |p| p.field_components_t(at.0, at.1).1.abs(),
        );
        teslas as f32
    });

    // Of the rest, each way by itself at every few squares.
    let every = REACTOR_MAGNET_MAP_EVERY;
    let across = cut.wide.div_ceil(every) + 1;
    let up = cut.high.div_ceil(every) + 1;
    let known: Vec<(f64, f64)> = rings.map_or_else(Vec::new, |rings| {
        (0..across * up)
            .map(|k| {
                let at = VesselCut::place_m((k % across) * every, (k / across) * every);
                let (_, out, up) = rings.field(vessel.place(at));
                (out, up)
            })
            .collect()
    });
    let between = |k: usize| {
        let (column, row) = (k % cut.wide, k / cut.wide);
        let part = |i: usize| (i % every) as f64 / every as f64;
        let (s, t) = (part(column), part(row));
        let first = row / every * across + column / every;
        let corners = [
            (first, (1.0 - s) * (1.0 - t)),
            (first + 1, s * (1.0 - t)),
            (first + across, (1.0 - s) * t),
            (first + across + 1, s * t),
        ];
        let (out, up) = corners.iter().fold((0.0, 0.0), |sum, &(k, share)| {
            (sum.0 + share * known[k].0, sum.1 + share * known[k].1)
        });
        out.hypot(up)
    };
    let poloidal = (0..cut.parts.len()).map(|k| {
        // No part of the machine is in the plasma.
        let (r, z) = place(k);
        let within = plasma.filter(|p| cut.parts[k].is_none() && p.contains(r, z));
        let teslas = match within {
            Some(plasma) => {
                let (out, _, up) = plasma.field_components_t(r, z);
                out.hypot(up)
            }
            None if known.is_empty() => f64::NAN,
            None => between(k),
        };
        teslas as f32
    });
    FieldSquares {
        toroidal: toroidal.collect(),
        poloidal: poloidal.collect(),
    }
}

/// Which squares of `cut` are on the edge of one of its parts.
pub fn edges(cut: &VesselCut) -> Vec<bool> {
    let kind = |k: usize| {
        cut.parts[k].map(|part| match part {
            Part::FirstWall => Part::Blanket,
            Part::Target | Part::Carrier => Part::Divertor,
            other => other,
        })
    };
    (0..cut.parts.len())
        .map(|k| {
            let right = k % cut.wide + 1 < cut.wide && kind(k) != kind(k + 1);
            let below = k + cut.wide < cut.parts.len() && kind(k) != kind(k + cut.wide);
            right || below
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/reactor_magnets_tests.rs"]
mod tests;
