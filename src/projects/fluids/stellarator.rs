//! Our stellarator, as a power plant: what its plasma comes to, whether its coils are held, and what it would give the grid.
//!
//! It is the same burning plasma as the tokamaks' ([`Burn`]), with the two things that are its own: how it holds its heat and how dense it may be ([`Tokamak::is_stellarator`]). It has no current, so nothing in it runs out: no solenoid, no waves to drive a current
//! with, and no current to be lost all at once.
//!
//! Its coils are what is hard. [`strained`] is what the steel that holds them bears.
//!
//! [`stellarator_run`](super::stellarator_run) runs it from being lit to being let go, for the app.

use crate::physics_utils::plasma::bent::{pushes_n_m, BentCoil};
use crate::physics_utils::plasma::cage::{cage, Bears, Cage, Holding, Likeness};
use crate::physics_utils::plasma::constants::{
    COIL_CASE_MAY_PA, COIL_LEG_MAY_PA, ITER, ROUTE_SALT, VACUUM_PERMEABILITY,
};
use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::plant::Plant;
use crate::physics_utils::plasma::stellarator::{coils, coils_cut, edge_m, ALIKE};
use crate::projects::fluids::constants::*;
use crate::projects::fluids::reactor::{Burn, ReactorMachine, ReactorSettings};
use crate::projects::fluids::reactor_flow::vessel_scale;
use crate::projects::fluids::reactor_frame::coil;
use std::f64::consts::{PI, TAU};
use std::sync::OnceLock;

/// How many kinds of coil it has: the first of each is every fourth of [`coils`].
pub const KINDS: usize = 6; // ALGORITHM CONSTANT: as found, not to be tuned

/// Its plasma's volume, in cubic metres.
pub fn volume_m3(machine: &Tokamak) -> f64 {
    let (round, across) = (90 * ALIKE, 200);
    let step = TAU / round as f64;
    // By `∮ ½ R² dZ` at each place round the ring.
    (0..round)
        .map(|i| {
            let phi = i as f64 * step;
            let at = |k: usize| edge_m(machine.major_radius_m, TAU * k as f64 / across as f64, phi);
            let slice: f64 = (0..across)
                .map(|k| {
                    let (a, b) = (at(k), at(k + 1));
                    0.125 * (a.0 + b.0).powi(2) * (b.1 - a.1)
                })
                .sum();
            slice * step
        })
        .sum::<f64>()
        .abs()
}

/// The area of its plasma's surface, in square metres. A round ring as large, which [`Tokamak::surface_m2`] is of, has a quarter less: by that its wall is reckoned to wear faster than it would.
pub fn surface_m2(machine: &Tokamak) -> f64 {
    let (round, across) = (90 * ALIKE, 200);
    let place = |i: usize, k: usize| {
        let phi = TAU * i as f64 / round as f64;
        let way = TAU * k as f64 / across as f64;
        let (r, z) = edge_m(machine.major_radius_m, way, phi);
        [r * phi.cos(), r * phi.sin(), z]
    };
    let mut sum = 0.0;
    for i in 0..round {
        for k in 0..across {
            let corner = place(i, k);
            let [a, b] = [place(i + 1, k), place(i, k + 1)]
                .map(|p| [p[0] - corner[0], p[1] - corner[1], p[2] - corner[2]]);
            let x = a[1] * b[2] - a[2] * b[1];
            let y = a[2] * b[0] - a[0] * b[2];
            let z = a[0] * b[1] - a[1] * b[0];
            sum += (x * x + y * y + z * z).sqrt();
        }
    }
    sum
}

/// Its coils.
pub fn windings(machine: &Tokamak) -> Vec<BentCoil> {
    coils(
        machine.major_radius_m,
        machine.field_t,
        REACTOR_STELLARATOR_WINDING_A_M2,
    )
}

/// How the steel bears what its coils push with, each cut into `corners` pieces. `None` if it does not hold them at all.
pub fn strained(machine: &Tokamak, holding: Holding, corners: usize) -> Option<Cage> {
    let all = coils_cut(
        machine.major_radius_m,
        machine.field_t,
        REACTOR_STELLARATOR_WINDING_A_M2,
        corners,
    );
    let pushes: Vec<_> = (0..KINDS)
        .map(|k| pushes_n_m(&all, 4 * k, &|_| [0.0; 3]))
        .collect();
    let ones: Vec<_> = (0..KINDS).map(|k| all[4 * k].clone()).collect();
    cage(&ones, &pushes, [Likeness::X, Likeness::Y], holding)
}

/// What a piece bears over what it may, all told or pulled alone, whichever is more.
pub fn used(bears: &Bears) -> f64 {
    (bears.most_pa / COIL_CASE_MAY_PA).max(bears.pulled_pa / COIL_LEG_MAY_PA)
}

/// The skin of the cases of `coils`, in square metres: what the cold leaks in through.
fn cold_skin_m2(coils: &[BentCoil], holding: Holding) -> f64 {
    let (deep, wide) = holding.walls_m;
    coils
        .iter()
        .map(|c| c.round_m() * (4.0 * c.pack_m.0 + 4.0 * (deep + wide)))
        .sum()
}

/// That of a tokamak's flat ones.
pub(super) fn flat_cold_skin_m2(machine: &Tokamak) -> f64 {
    let (way, sections) = coil(machine);
    let round: f64 = way
        .windows(2)
        .zip(&sections)
        .map(|(p, s)| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1) * 2.0 * (s.wide_m + s.deep_m))
        .sum();
    let (top, bottom) = (way[0], way[way.len() - 1]);
    let leg = (top.0 - bottom.0).hypot(top.1 - bottom.1);
    machine.coils as f64 * (round + leg * 2.0 * (sections[0].wide_m + sections[0].deep_m))
}

/// What keeping `coils` cold in their cases takes, in watts: ITER's, by the skin.
pub fn cold_w(coils: &[BentCoil], holding: Holding) -> f64 {
    REACTOR_NEEDS_W[0] * cold_skin_m2(coils, holding) / flat_cold_skin_m2(&ITER)
}

/// What it takes itself, in watts, but for pumping its coolant: ITER's needs ([`REACTOR_NEEDS_W`]), the cold by its coils' skin and the buildings by the ground they stand on, as
/// [`own_needs_w`](super::reactor_design::own_needs_w) has a tokamak's.
pub fn needs_w(machine: &Tokamak, holding: Holding) -> f64 {
    let [_, buildings, rest] = REACTOR_NEEDS_W;
    cold_w(&windings(machine), holding) + buildings * vessel_scale(machine).powi(2) + rest
}

/// The power plant round it: as our tokamaks', with what it needs itself.
pub fn plant() -> Plant {
    static OWN_W: OnceLock<f64> = OnceLock::new();
    let own_w = OWN_W.get_or_init(|| needs_w(&REACTOR_STELLARATOR, REACTOR_STELLARATOR_HOLDING));
    Plant {
        turbine: ROUTE_SALT.efficiency(0.0).unwrap_or_default(),
        own_w: Some(*own_w),
        ..REACTOR_OWN_PLANT
    }
}

/// How hard a plasma of `mean_pa` presses, over `machine`'s field.
pub fn beta(machine: &Tokamak, mean_pa: f64) -> f64 {
    mean_pa * 2.0 * VACUUM_PERMEABILITY / machine.field_t.powi(2)
}

/// What it comes to once settled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settled {
    /// The power it fuses.
    pub fusion_w: f64,
    /// Over what is put in.
    pub gain: f64,
    /// Its density over the most it could hold.
    pub crowded: f64,
    /// How hard its plasma presses, over its field.
    pub beta: f64,
    /// The heat into each metre of its ring.
    pub heat_w_m: f64,
    /// What it gives the grid; under nought, what it takes.
    pub grid_w: f64,
    /// How much its heat still changes, in a second, over what there is.
    pub changes: f64,
}

/// `machine` at a density of `density_e20` on `heating_mw`, holding its heat `confinement` times as long as is reckoned. `None` if it is hotter than is known about.
///
/// It is brought up on [`REACTOR_LARGEST_DRIVERS`]' power, as much as our third reactor has, and then left at its own.
pub fn settled(
    machine: &Tokamak,
    (density_e20, heating_mw): (f64, f64),
    confinement: f64,
) -> Option<Settled> {
    let volume_m3 = volume_m3(machine);
    let settings = ReactorSettings {
        confinement,
        density_e20,
        ..ReactorSettings::default().with_machine(ReactorMachine::Stellarator)
    };
    let mut life = settings.lifecycle(volume_m3);
    life.discharge.machine = *machine;

    let start_w = 1.0e6 * REACTOR_LARGEST_DRIVERS.iter().map(|d| d.0).sum::<f64>();
    let heating_w = heating_mw * 1.0e6;
    let mut burn = Burn::new(&life, 1.0, 8.0)?;
    let mut before_j = 0.0;
    for step in 0..480 {
        let warming = step < 80;
        burn.advance(&life, if warming { start_w } else { heating_w }, 0.25);
        if step == 439 {
            before_j = burn.flow.thermal_j;
        }
    }
    let (flow, now) = (burn.flow, burn.discharge);
    let into_w = heating_w + flow.from_helium_w();
    let plant = Plant {
        own_w: Some(needs_w(machine, REACTOR_STELLARATOR_HOLDING)),
        ..plant()
    };
    Some(Settled {
        fusion_w: flow.fusion_w,
        gain: flow.fusion_w / heating_w,
        crowded: now.line_density_m3() / machine.density_limit_m3(into_w),
        beta: beta(machine, now.mean_pressure_pa(burn.heat)),
        heat_w_m: into_w / machine.major_radius_m,
        grid_w: plant.yields(&flow, heating_w).grid_w(),
        changes: (flow.thermal_j / before_j - 1.0).abs() / 10.0,
    })
}

/// Half the width of a round plasma that holds as much as `machine`'s.
pub fn round_half_width_m(machine: &Tokamak) -> f64 {
    (volume_m3(machine) / (2.0 * PI * PI * machine.major_radius_m)).sqrt()
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/stellarator_tests.rs"]
mod tests;
