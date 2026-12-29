//! What of `experiment_14` is drawn only of our hybrid: the bent coils in their cases with the shell that holds them apart, and what goes round the axis.
//!
//! All else of it is the slim tokamak's, drawn by [`reactor`](crate::render::reactor) from the same model without its coils ([`refit`](crate::projects::fluids::hybrid::refit)). The coils drawn are the ones whose field and steel are reckoned, corner for corner.
//!
//! While the panel shows the stress in it, the steel is coloured by how hard each piece is strained, as [`reactor_strain`](crate::render::reactor_strain) last found it: [`hybrid_steel_system`].

use std::f64::consts::TAU;
use std::sync::Arc;

use bevy::prelude::*;

use crate::physics_utils::plasma::cage::{Bears, Cage};
use crate::projects::fluids::constants::{
    REACTOR_HALF_CUT_DEG, REACTOR_HYBRID, REACTOR_HYBRID_CORNERS, REACTOR_HYBRID_HOLDING,
    REACTOR_HYBRID_MAINS,
};
use crate::projects::fluids::hybrid::{case_half_m, plates, windings};
use crate::projects::fluids::reactor::CutPage;
use crate::projects::fluids::stellarator::used;
use crate::projects::fluids::stellarator_shape::round_ring;
use crate::render::constants::{
    REACTOR_HYBRID_WOUND, REACTOR_STELLARATOR_PIECES, REACTOR_STELLARATOR_STEEL,
};
use crate::render::reactor::ReactorView;
use crate::render::reactor_strain::Strained;
use crate::render::stellarator::{is_lid, linear, strain_colour, Sheets};

/// Its bent steel as drawn, and what it is coloured by.
#[derive(Resource)]
pub struct HybridSteel {
    /// What is beside the opening, and what is in it.
    pub meshes: [Handle<Mesh>; 2],
    /// What the colours show: none, plain steel.
    shows: Option<Arc<Strained>>,
}

impl HybridSteel {
    /// Plain.
    pub fn new(meshes: [Handle<Mesh>; 2]) -> Self {
        Self {
            meshes,
            shows: None,
        }
    }
}

/// The cases of its coils and the shell between them: what is beside the opening, and what is in it. Coloured by how hard it is strained as `borne` has it, or plainly.
pub fn steel_meshes(borne: Option<&Cage>) -> [Mesh; 2] {
    let corners = REACTOR_HYBRID_CORNERS;
    let mains = &REACTOR_HYBRID_MAINS;
    let coils = mains.coils_cut(corners);
    let frames: Vec<_> = coils.iter().map(|coil| coil.frames()).collect();
    let lids: Vec<bool> = coils.iter().map(|coil| is_lid(&coil.middle)).collect();
    let colour = |plain: usize, bears: &dyn Fn(&Cage) -> Option<Bears>| match borne {
        Some(cage) => linear(strain_colour(bears(cage).as_ref().map_or(0.0, used))),
        None => REACTOR_STELLARATOR_STEEL[plain],
    };
    let mut sheets = [Sheets::default(), Sheets::default()];
    let (deep, wide) = case_half_m();
    for (c, coil) in coils.iter().enumerate() {
        let edges = [(deep, wide), (deep, -wide), (-deep, -wide), (-deep, wide)]
            .map(|(inwards, across)| coil.beside(&frames[c], inwards, across));
        for k in 0..4 {
            let face = [edges[k].clone(), edges[(k + 1) % 4].clone()];
            // Every fourth of the ring is like the first.
            sheets[usize::from(lids[c])].add(&face, [false, true], &|_, j| {
                colour(0, &|cage| {
                    let row = cage.cases.get(c % mains.each)?;
                    row.get(j).copied()
                })
            });
        }
    }
    let half_m = 0.5 * REACTOR_HYBRID_HOLDING.shell_m;
    for [one, other] in plates(corners) {
        let lid = lids[one.0] || lids[other.0];
        for off in [-half_m, half_m] {
            let rows = [0, 1].map(|on| {
                [one, other]
                    .map(|(coil, k)| {
                        let k = (k + on) % corners;
                        let (at, inwards) = (coils[coil].middle[k], frames[coil][k][1]);
                        [0, 1, 2].map(|i| at[i] + off * inwards[i])
                    })
                    .to_vec()
            });
            sheets[usize::from(lid)].add(&rows, [false; 2], &|on, _| {
                colour(1, &|cage| {
                    let row = cage.shells.get(other.0 % mains.each)?;
                    *row.get((other.1 + on) % corners)?
                })
            });
        }
    }
    sheets.map(Sheets::mesh)
}

/// What goes round its axis: what is beside the opening with the solenoid, which is whole, and the rings' part in it.
pub fn rings_meshes() -> [Mesh; 2] {
    let round = REACTOR_STELLARATOR_PIECES[1];
    let half = REACTOR_HALF_CUT_DEG.to_radians();
    let mut sheets = [Sheets::default(), Sheets::default()];
    let wound = |_: usize, _: usize| REACTOR_HYBRID_WOUND;
    for w in windings(&REACTOR_HYBRID) {
        let (r, z) = w.at_m;
        let (a, b) = (0.5 * w.wide_m, 0.5 * w.high_m);
        let corners = [
            (r - a, z - b),
            (r + a, z - b),
            (r + a, z + b),
            (r - a, z + b),
        ];
        // The solenoid is within the coils, and is not cut.
        let whole = r < REACTOR_HYBRID_MAINS.about_m.0 - REACTOR_HYBRID_MAINS.out_m(0.0);
        let arcs = [(half, TAU - half), (-half, half)];
        for (sheet, (from, to)) in sheets.iter_mut().zip(arcs) {
            let (from, to) = if whole { (0.0, TAU) } else { (from, to) };
            let last = if whole { round } else { round + 1 };
            let edges = corners.map(|at| {
                (0..last)
                    .map(|k| round_ring(at, from + (to - from) * k as f64 / round as f64))
                    .collect::<Vec<_>>()
            });
            for k in 0..4 {
                let face = [edges[k].clone(), edges[(k + 1) % 4].clone()];
                sheet.add(&face, [false, whole], &wound);
            }
            if whole {
                break;
            }
            // Its two ends.
            for end in [0, round] {
                let [a, b, c, d] = [0, 1, 2, 3].map(|k| edges[k][end]);
                sheet.add(&[vec![a, b], vec![d, c]], [false; 2], &wound);
            }
        }
    }
    sheets.map(Sheets::mesh)
}

/// Colour the steel by its strain while the panel's page of that is open, and plainly otherwise.
pub fn hybrid_steel_system(
    view: Option<Res<ReactorView>>,
    steel: Option<ResMut<HybridSteel>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (Some(view), Some(mut steel)) = (view, steel) else {
        return;
    };
    let on_stress = view.asked.show_cutaway && view.asked.cut_page == CutPage::Stress;
    let found = view.strain.found.clone().filter(|_| on_stress);
    let same = match (&found, &steel.shows) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    };
    if same {
        return;
    }
    let made = steel_meshes(found.as_ref().and_then(|f| f.sway.cage.as_ref()));
    for (handle, mesh) in steel.meshes.iter().zip(made) {
        meshes.insert(handle, mesh);
    }
    steel.shows = found;
}

#[cfg(test)]
#[path = "../../tst/render/hybrid_tests.rs"]
mod tests;
