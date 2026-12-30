//! Choosing a reactor of our own: what a tokamak of a given size, field and current would come to, and whether it could burn without end.
//!
//! What ends a burn is something running out or filling up. So a machine that is to go on must, at once and with something to spare:
//!
//! 1. drive all its current without the solenoid, or the flux runs out: `f_bootstrap + f_driven ≥ 1`;
//! 2. keep its divertor's plates at what water can carry away for ever;
//! 3. stay under the limits that end a plasma: pressure, density and the edge's safety factor;
//! 4. have coils that fit, at a field and a stress they can be held at;
//! 5. hold H-mode on the power that crosses its edge, and let the waves that drive its current in;
//! 6. be a burning plasma at all, and not one that is only kept warm.
//!
//! [`appraise`] runs the same burning plasma as the sandbox ([`Burn`]) until it is settled, and asks these of it. Its shape is ITER's, larger or smaller.
//! How the choice came out is in this directory's `README.md`.

use crate::physics_utils::plasma::coils::{CoilDesign, InnerLeg};
use crate::physics_utils::plasma::constants::{ITER, VACUUM_PERMEABILITY};
use crate::physics_utils::plasma::conversion::Route;
use crate::physics_utils::plasma::edge::OuterLeg;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::plant::Plant;
use crate::physics_utils::plasma::power::{Discharge, PowerFlow};
use crate::projects::fluids::constants::*;
use crate::projects::fluids::hybrid;
use crate::projects::fluids::reactor::{Burn, BurstChoice, EdgeChoice, ReactorSettings};
use crate::projects::fluids::reactor_flow::{vessel_scale, Vessel};
use crate::projects::fluids::stellarator::{cold_w, flat_cold_skin_m2};

/// What a machine's toroidal coils are, and the field they are known to hold at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coils {
    /// What they are made of, and the room before them.
    pub design: CoilDesign,
    /// The most field at their face, in teslas.
    pub most_t: f64,
}

impl Coils {
    /// The same with `gap_m` before them.
    pub fn behind(self, gap_m: f64) -> Self {
        Self {
            design: CoilDesign {
                gap_m,
                ..self.design
            },
            ..self
        }
    }
}

/// A machine that might be built.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate {
    /// From the axis to the plasma's middle, in metres.
    pub major_radius_m: f64,
    /// The field there, in teslas.
    pub field_t: f64,
    /// The safety factor its current is set by.
    pub edge_q: f64,
    /// Its density along a line, over Greenwald's limit.
    pub crowded: f64,
    /// What heats it and drives its current, in megawatts.
    pub heating_mw: f64,
    /// Its plasma's half width over ITER's, for its size.
    pub girth: f64,
    /// Its toroidal coils.
    pub coils: Coils,
    /// How its heat becomes electricity.
    pub route: Route,
    /// Its divertor's outer leg.
    pub leg: OuterLeg,
    /// How long it holds its heat, over the fit used.
    pub confinement: f64,
    /// The most its waves are taken to drive, in `A/(W m²)`, however well they are reckoned to.
    pub waves_most_a_w_m2: f64,
    /// How many toroidal coils it has, and the share of their energy its helium nuclei get out with between them.
    pub held_by: (usize, f64),
}

/// What a [`Candidate`] comes to once settled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Appraisal {
    /// The machine.
    pub machine: Tokamak,
    /// Electrons per cubic metre, over the volume.
    pub density_m3: f64,
    /// The power it fuses.
    pub fusion_w: f64,
    /// Over what is put in.
    pub gain: f64,
    /// The share of its current its own pressure drives.
    pub bootstrap: f64,
    /// That and what the heating could drive, over what is needed. `1` or more: no flux is used.
    pub driven: f64,
    /// Normalised beta.
    pub beta: f64,
    /// The heat on the divertor's plates, over what ITER's are to bear for ever.
    pub plates: f64,
    /// Neutrons' power through each square metre of the plasma's surface.
    pub neutrons_w_m2: f64,
    /// The power across its edge over what H-mode takes.
    pub edge: f64,
    /// The density waves at the electrons' own frequency still get in at, over the middle's.
    pub access: f64,
    /// The neon it takes to cool what goes to its plates, over ITER's.
    pub neon: f64,
    /// What it gives the grid; under nought, what it takes.
    pub grid_w: f64,
    /// Its toroidal coils' inner leg.
    pub leg: InnerLeg,
    /// The most field that may be under.
    pub most_t: f64,
    /// What is left for the solenoid, in metres, if the leg is as much thicker than reckoned as published ones are.
    pub bore_m: f64,
}

impl Appraisal {
    /// Whether it could go on without end, with the margins of [`REACTOR_ENDLESS`].
    pub fn is_endless(&self) -> bool {
        let m = REACTOR_ENDLESS;
        self.driven >= m.driven
            && self.plates <= m.plates
            && self.beta <= m.beta
            && self.edge >= m.edge
            && self.gain >= m.gain
            && self.access >= 1.0
            && self.leg.field_t <= self.most_t
            && self.bore_m > 0.0
    }
}

/// What a machine without end has to keep to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Margins {
    /// The least of [`Appraisal::driven`].
    pub driven: f64,
    /// The most of [`Appraisal::plates`].
    pub plates: f64,
    /// The most of [`Appraisal::beta`].
    pub beta: f64,
    /// The least of [`Appraisal::edge`].
    pub edge: f64,
    /// The least of [`Appraisal::gain`].
    pub gain: f64,
}

/// The heat on the divertor's plates of `machine`, in watts a square metre: both strikes together are as long as ITER's, times how much larger round it is, and longer by what a long leg adds.
pub fn plates_w_m2(flow: &PowerFlow, machine: &Tokamak) -> f64 {
    let round_m =
        REACTOR_ITER_PLATES_M * vessel_scale(machine) + machine.leg.longer_round_m(machine);
    let plates_m2 = round_m * REACTOR_WETTED_M;
    flow.leaked_w * (1.0 - REACTOR_LEGS_RADIATE) / plates_m2
}

/// What the helium that gets out of the plasma of `machine`, a tokamak, heats its wall by where most of it lands, in watts a square metre: from and to, as unevenly as ITER's.
pub fn helium_on_wall_w_m2(flow: &PowerFlow, machine: &Tokamak) -> (f64, f64) {
    let even = flow.escaped_w / machine.surface_m2();
    let (least, most) = REACTOR_HELIUM_LANDS;
    (least * even, most * even)
}

/// The neon it takes to cool what goes to the plates of `discharge`, over what ITER's take.
pub fn neon_over_iter(discharge: &Discharge, crossing_w: f64) -> f64 {
    discharge.machine.leg.relief(discharge) * discharge.neon_asked(crossing_w) / REACTOR_ITER_NEON
}

/// What `machine` takes itself, in watts, plasma or not, but for pumping its coolant. ITER's needs ([`REACTOR_NEEDS_W`]), grown: the cold by the surface of the coils
/// that it leaks in through, so by how much larger the machine is round and across, and by how much more skin its coils have than if they were as many as ITER's; the buildings by the ground they stand on; the rest not at all. That they grow so is **chosen**, not from a plant.
pub fn own_needs_w(machine: &Tokamak) -> f64 {
    let [cold, buildings, rest] = REACTOR_NEEDS_W;
    let round = vessel_scale(machine);
    let cold_w = if machine.is_hybrid() {
        // Its coils are not ITER's made larger.
        cold_w(&hybrid::mains(machine).coils(), REACTOR_HYBRID_HOLDING)
    } else {
        let as_iters = Tokamak {
            coils: ITER.coils,
            ..*machine
        };
        let skin = flat_cold_skin_m2(machine) / flat_cold_skin_m2(&as_iters);
        cold * round * Vessel::of(machine).across * skin
    };
    cold_w + buildings * round * round + rest
}

/// `candidate`, settled. `volume_m3` is ITER's plasma's. `None` if it does not come to anything the reactivity is known for, or its coils have no room at all.
pub fn appraise(candidate: &Candidate, volume_m3: f64) -> Option<Appraisal> {
    let mut machine = Tokamak {
        major_radius_m: candidate.major_radius_m,
        field_t: candidate.field_t,
        gap_m: candidate.coils.design.gap_m,
        leg: candidate.leg,
        coils: candidate.held_by.0,
        loses_helium: candidate.held_by.1,
        ..ITER
    };
    let scale = vessel_scale(&machine);
    machine.minor_radius_m = ITER.minor_radius_m * scale * candidate.girth;
    let leg = candidate.coils.design.inner_leg(&machine)?;
    let size = scale.powi(3) * candidate.girth * candidate.girth;
    let settings = ReactorSettings {
        edge: EdgeChoice::High,
        sawteeth: false,
        bursts: BurstChoice::None,
        confinement: candidate.confinement,
        ..ReactorSettings::default()
    };
    let mut life = settings.lifecycle(volume_m3 * size);
    life.discharge.machine = machine;
    machine.current_a *= life.discharge.edge_safety_factor() / candidate.edge_q;
    life.discharge.machine = machine;
    let heating_w = candidate.heating_mw * 1.0e6;
    let along = life.discharge.line_density_m3() / life.discharge.electron_density_m3;
    let density_m3 = candidate.crowded * machine.greenwald_density_m3() / along;
    life.supply.pellet.volume_m3 *= size * density_m3 / life.supply.wanted_m3;
    life.supply.wanted_m3 = density_m3;
    life.discharge.electron_density_m3 = density_m3;
    let reckoned = life.discharge.waves_drive_a_w_m2(REACTOR_WAVES_HZ);
    life.discharge.pushed_a_m2 = heating_w * reckoned.min(candidate.waves_most_a_w_m2);
    life.exhaust.speed_m3_s *= scale * scale;
    life.exhaust.usual_m3_s *= scale * scale;

    let mut burn = Burn::new(&life, 1.0, 8.0)?;
    for _ in 0..240 {
        burn.advance(&life, heating_w, 0.25);
    }
    let (flow, now) = (burn.flow, burn.discharge);
    let crossing_w = flow.crossing_w(heating_w);
    let heat_w = REACTOR_OWN_PLANT.yields(&flow, heating_w).heat_w;
    let plant = Plant {
        turbine: candidate.route.efficiency(flow.leaked_w / heat_w)?,
        pumps: candidate.route.pumps,
        own_w: Some(own_needs_w(&machine)),
        ..REACTOR_OWN_PLANT
    };
    let magnetic_pa = machine.field_t.powi(2) / (2.0 * VACUUM_PERMEABILITY);
    let middle_m3 = now.electron_density_at_m3(0.0);
    Some(Appraisal {
        machine,
        density_m3,
        fusion_w: flow.fusion_w,
        gain: flow.fusion_w / heating_w,
        bootstrap: flow.driving.bootstrap,
        driven: flow.driving.bootstrap + now.driven_a() / machine.current_a,
        beta: machine.normalised_beta(now.mean_pressure_pa(burn.heat) / magnetic_pa),
        plates: plates_w_m2(&flow, &machine) / REACTOR_PLATES_BEAR_W_M2,
        neutrons_w_m2: (flow.fusion_w - flow.charged_w) / machine.surface_m2(),
        edge: crossing_w / now.threshold_w(),
        access: (28.0 * machine.field_t / 89.9).powi(2) * 1.0e20 / middle_m3,
        neon: neon_over_iter(&now, crossing_w),
        grid_w: plant.yields(&flow, heating_w).grid_w(),
        leg,
        most_t: candidate.coils.most_t,
        bore_m: leg.face_m - REACTOR_COILS_THICKER * leg.thickness_m(),
    })
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/reactor_design_tests.rs"]
mod tests;
