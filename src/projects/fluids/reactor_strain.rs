//! How hard each place of what holds `experiment_14`'s reactors together is strained: [`reactor_frame`](super::reactor_frame)'s sums, laid out over the cut through the machine ([`VesselCut`]).
//!
//! A bar that is pulled and bent is strained most at one of its faces and least somewhere between them, so a coil's case and a divertor's carrier are reckoned place by place, along them and through them. What is known for a part only at its worst, a strut or the vessel's inner wall,
//! is the same all over. Each place is given as a share of what its own steel may bear: a coil's may bear five times what the vessel's may.
//!
//! The coils are as they are pushed at the moment. The vessel and what carries the divertor bear next to nothing until a plasma is lost: they are as they would be if it were lost now.
//!
//! # What is left out
//!
//! What `reactor_frame` leaves out. Those places are `NAN`: the solenoid and the rings, the vessel but for its inner wall, a short divertor's mounts, and all that holds nothing up. The braces are not in the cut, which goes through a coil.

use crate::physics_utils::plasma::constants::{
    CARRIER_MAY_PA, COIL_CASE_MAY_PA, COIL_LEG_MAY_PA, LONG_LEG, VESSEL_WALL_MAY_PA,
};
use crate::physics_utils::plasma::sideways::together_pa;
use crate::physics_utils::plasma::structure::{borne_all_along, Ends};
use crate::projects::fluids::constants::{
    REACTOR_COIL_STRAIGHT_M, REACTOR_HELD, REACTOR_HYBRID_CORNERS, REACTOR_HYBRID_MAINS,
    REACTOR_INNER_WALL_M,
};
use crate::projects::fluids::reactor_flow::Vessel;
use crate::projects::fluids::reactor_frame::{
    carrier, cassette_load_n, inner_leg_pa, inner_wall_pa, struts_pa, Strut, Sway,
};
use crate::projects::fluids::reactor_parts::{Part, VesselCut};
use crate::projects::fluids::stellarator::used;
use std::f64::consts::TAU;

/// Of the stretches of `way`, closed if `round`, the one nearest `at`: which, how far to the left of its middle line `at` is, and how far from it in all.
pub(super) fn nearest(
    way: &[(f64, f64)],
    count: usize,
    at: (f64, f64),
) -> Option<(usize, f64, f64)> {
    (0..count)
        .map(|i| {
            let (a, b) = (way[i], way[(i + 1) % way.len()]);
            let along = (b.0 - a.0, b.1 - a.1);
            let long = along.0.hypot(along.1);
            let from = (at.0 - a.0, at.1 - a.1);
            let t = ((from.0 * along.0 + from.1 * along.1) / (long * long)).clamp(0.0, 1.0);
            let off = (from.0 - t * along.0).hypot(from.1 - t * along.1);
            (i, (along.0 * from.1 - along.1 * from.0) / long, off)
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
}

/// For each square of `cut`, how much of what its steel may bear it does, or `NAN` where that is not reckoned.
pub fn strained_squares(cut: &VesselCut, sway: &Sway) -> Vec<f32> {
    let machine = &sway.machine;
    let vessel = Vessel::of(machine);
    let count = sway.strained_pa.len();
    let leg = inner_leg_pa(machine) / COIL_LEG_MAY_PA;
    // Of bent coils the hardest strained of all of them there, as no one of them is in the cut from end to end.
    let bent = sway.cage.as_ref().map(|cage| {
        let round: Vec<(f64, f64)> = (0..REACTOR_HYBRID_CORNERS)
            .map(|k| TAU * k as f64 / REACTOR_HYBRID_CORNERS as f64)
            .map(|u| REACTOR_HYBRID_MAINS.on_surface_m(u))
            .collect();
        let hardest: Vec<f64> = (0..round.len())
            .map(|k| cage.cases.iter().map(|c| used(&c[k])).fold(0.0, f64::max))
            .collect();
        (round, hardest)
    });
    let wall = inner_wall_pa(machine) / VESSEL_WALL_MAY_PA;
    let carried = (machine.leg == LONG_LEG).then(|| {
        let (way, sections) = carrier(machine);
        let (_, each) = borne_all_along(&way, &sections, cassette_load_n(machine), Ends::Pinned);
        let struts: Vec<((f64, f64), f64)> = REACTOR_HELD
            .iter()
            .flat_map(|part| {
                let strained_pa = struts_pa(machine, part);
                part.struts.iter().map(move |Strut { foot, .. }| {
                    let [a, b] = foot.map(|p| vessel.place(p));
                    ((0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1)), strained_pa)
                })
            })
            .collect();
        (way, sections, each, struts)
    });
    let of = |part: Part, model: (f64, f64)| -> Option<f64> {
        let at = vessel.place(model);
        match part {
            Part::ToroidalCoil => {
                if let Some((round, hardest)) = &bent {
                    let (i, _, _) = nearest(round, round.len(), at)?;
                    return Some(hardest[i]);
                }
                let (i, left_m, _) = nearest(&sway.joints, sway.joints.len(), at)?;
                if i >= count {
                    return Some(leg);
                }
                let (section, bears) = (&sway.sections[i], &sway.pulled[i]);
                let half = 0.5 * section.deep_m;
                let pulled =
                    section.along_pa(bears.pull_n, bears.bending_n_m, left_m.clamp(-half, half));
                let strained = together_pa(
                    pulled.abs() + section.bent_over_pa(sway.bent_over_n_m[i]),
                    section.sheared_pa(sway.borne.stretches[i].twist_n_m),
                );
                Some(strained / COIL_CASE_MAY_PA)
            }
            Part::Vessel => {
                let inner = model.0 < REACTOR_INNER_WALL_M.0 + REACTOR_INNER_WALL_M.2 + 0.05;
                (inner && model.1.abs() < REACTOR_COIL_STRAIGHT_M).then_some(wall)
            }
            Part::Carrier => {
                let (way, sections, each, struts) = carried.as_ref()?;
                let (i, left_m, off_m) = nearest(way, each.len(), at)?;
                let (section, bears) = (&sections[i], &each[i]);
                let half = 0.5 * section.deep_m;
                // A square is some centimetres wide, and may lie half outside.
                if off_m < half + 0.04 {
                    let left_m = left_m.clamp(-half, half);
                    let strained = section.along_pa(bears.pull_n, bears.bending_n_m, left_m);
                    return Some(strained.abs() / CARRIER_MAY_PA);
                }
                let far = |foot: &(f64, f64)| (foot.0 - at.0).hypot(foot.1 - at.1);
                struts
                    .iter()
                    .min_by(|a, b| far(&a.0).total_cmp(&far(&b.0)))
                    .map(|(_, strained_pa)| strained_pa / CARRIER_MAY_PA)
            }
            _ => None,
        }
    };
    (0..cut.parts.len())
        .map(|k| {
            let place = VesselCut::place_m(k % cut.wide, k / cut.wide);
            cut.parts[k]
                .and_then(|part| of(part, place))
                .map_or(f32::NAN, |share| share as f32)
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/reactor_strain_tests.rs"]
mod tests;
