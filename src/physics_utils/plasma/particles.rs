//! What the plasma is made of, as it changes: fuel shot and blown in, fuel burned, helium made, and all of
//! it leaking out to the divertor and pumped away, together with the heat.
//!
//! ```text
//! the plasma     dN_D/dt  = gas in − R − N_D/τ_p      dN_He/dt = R − N_He/τ_α      and pellets, each at once
//!                dN_T/dt  =        − R − N_T/τ_p      dW/dt    = P_charged + P_ohmic + P_aux − P_rad − W/τ_E
//! the divertor   dG/dt    = N/τ + gas that did not get in − G S/V                  for each of the three
//! ```
//!
//! `N` are ions in the whole plasma, `R` reactions a second, `G` atoms in the `V` of gas under the divertor,
//! and `S` the pumps' speed. The heat `W` is shared by whatever is in the plasma, so fuel, which comes in
//! cold, cools it; and as helium brings two electrons, at a density held steady it takes the place of
//! two ions of fuel.
//!
//! # Where it comes from
//!
//! The plasma's part is the model of J. E. Vitela (2004), "Stabilization of burn conditions in an ITER FEAT
//! like tokamak with uncertainties in the helium ash confinement time", arXiv:physics/0410118, eqs. (1) to (4)
//! averaged over the volume, and his statement that the electrons are as many as the ions' charges
//! (read 2026-12-26 in arXiv's HTML). From it too: `τ_α = 4.5 τ_E` and `τ_p = 0.6 τ_α`
//! ([`HELIUM_HOLD`], [`FUEL_HOLD`]). What differs:
//!
//! - deuterium and tritium are counted apart, so they need not be equal;
//! - fuel comes in pellets, one at a time ([`Lifecycle::fire`]), not as an even flow;
//! - a helium nucleus gives up its energy and joins the rest at once: he has it take `0.24 s`;
//! - impurities keep their share of the electrons, rather than their number, so the plasma can be filled
//!   from nearly empty.
//!
//! The pumps' part, `G S`, is that of J. F. Parisi et al. (2024), "Tritium-Lean Fusion Power Plants with
//! Asymmetric Deuterium-Tritium Transport and Pumping", arXiv:2410.05238, eq. (27) (read the same day). Helium
//! is pumped as fast as the rest.
//!
//! # Coming back from the wall
//!
//! `τ_p` and `τ_α` are long because most of what reaches the divertor's plates comes back: they are times to
//! be pumped away. An ion is taken to leave the plasma after `τ_E`, as heat does; at the plates it either
//! goes back in or gets down to the pumps, and the harder those pull, the more of it they get. With `s` how
//! hard they pull over how hard they were designed to, and `h` the time over `τ_E` at that,
//!
//! ```text
//! the share that comes back = (h − 1)/(h − 1 + s)          the time over τ_E = 1 + (h − 1)/s
//! ```
//!
//! which is Vitela's at `s = 1`, and for ever with the pumps off. **That split is this crate's own**, the
//! simplest there is: a real divertor's is worked out by codes that follow its gas and plasma together.

use super::constants::{
    ALPHA, BOLTZMANN_J_K, DEUTERON, FUEL_HOLD, GAS_K, GAS_REACHES, HELIUM_HOLD,
    LONGEST_HEAT_HOLD_S, MAX_REACTIVITY_KEV, NEUTRON, PELLET_ARRIVES, THINNEST_M3, TRITON,
};
use super::fusion::Reaction;
use super::pellet::Pellet;
use super::power::{Discharge, PowerFlow};

/// Ions, or atoms, of each kind but impurities: in the whole plasma, or in the gas under it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Contents {
    /// Deuterium.
    pub deuterium: f64,
    /// Tritium.
    pub tritium: f64,
    /// Helium.
    pub helium: f64,
}

impl Contents {
    /// `atoms` of fuel, `tritium_share` of them tritium.
    pub fn mixed(atoms: f64, tritium_share: f64) -> Self {
        Self {
            deuterium: atoms * (1.0 - tritium_share),
            tritium: atoms * tritium_share,
            helium: 0.0,
        }
    }

    /// `share` of each.
    pub fn times(&self, share: f64) -> Self {
        Self {
            deuterium: self.deuterium * share,
            tritium: self.tritium * share,
            helium: self.helium * share,
        }
    }

    /// Both together.
    pub fn plus(&self, more: &Self) -> Self {
        Self {
            deuterium: self.deuterium + more.deuterium,
            tritium: self.tritium + more.tritium,
            helium: self.helium + more.helium,
        }
    }

    /// Deuterium and tritium.
    pub fn fuel(&self) -> f64 {
        self.deuterium + self.tritium
    }

    /// The mass of each, in kilograms: deuterium, tritium, helium.
    pub fn masses_kg(&self) -> [f64; 3] {
        [
            self.deuterium * DEUTERON.mass_kg,
            self.tritium * TRITON.mass_kg,
            self.helium * ALPHA.mass_kg,
        ]
    }
}

/// What is in the plasma besides fuel and helium.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impurities {
    /// The share of the electrons they bring.
    pub electron_share: f64,
    /// Their charge.
    pub charge: f64,
    /// What heavier traces add to the effective charge, too few to count otherwise.
    pub traces_charge: f64,
}

/// How the plasma is fuelled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Supply {
    /// Electrons per cubic metre the pellets are to keep up.
    pub wanted_m3: f64,
    /// What is shot.
    pub pellet: Pellet,
    /// The most pellets a second.
    pub most_per_s: f64,
    /// Deuterium let in as gas, in atoms a second.
    pub gas_per_s: f64,
}

/// What takes away what leaves the plasma.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exhaust {
    /// The gas the pumps draw, in cubic metres a second, whatever its pressure.
    pub speed_m3_s: f64,
    /// What the divertor was designed for.
    pub usual_m3_s: f64,
    /// The room for gas under the divertor.
    pub volume_m3: f64,
}

impl Exhaust {
    /// How hard the pumps pull, over what they were designed to.
    fn pull(&self) -> f64 {
        self.speed_m3_s / self.usual_m3_s
    }

    /// The share of what reaches the plates that goes back into the plasma, of what stays `usual_hold` as long
    /// as heat when pumped as designed: see the module docs.
    pub fn returned(&self, usual_hold: f64) -> f64 {
        (usual_hold - 1.0) / (usual_hold - 1.0 + self.pull())
    }

    /// The pressure of `gas` under the divertor. Fuel is molecules of two atoms.
    pub fn pressure_pa(&self, gas: &Contents) -> f64 {
        (0.5 * gas.fuel() + gas.helium) * BOLTZMANN_J_K * GAS_K / self.volume_m3
    }
}

/// Atoms a second in a flow of `pa_m3_s` of deuterium gas, as gas flows are given.
pub fn gas_atoms_per_s(pa_m3_s: f64) -> f64 {
    2.0 * pa_m3_s / (BOLTZMANN_J_K * GAS_K)
}

/// What has gone in and out since the start, in ions.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Fuel shot, as it left the injector.
    pub shot: Contents,
    /// What of it was lost in the guide tube.
    pub spilt: Contents,
    /// Deuterium let in as gas.
    pub puffed: f64,
    /// Reactions: as many ions each of deuterium and tritium burned and of helium made.
    pub fused: f64,
    /// Pumped away from under the divertor.
    pub pumped: Contents,
}

impl Tally {
    /// Both together.
    pub fn plus(&self, more: &Self) -> Self {
        Self {
            shot: self.shot.plus(&more.shot),
            spilt: self.spilt.plus(&more.spilt),
            puffed: self.puffed + more.puffed,
            fused: self.fused + more.fused,
            pumped: self.pumped.plus(&more.pumped),
        }
    }

    /// The mass that is gone, turned to the energy of what fusion made, in kilograms.
    pub fn mass_to_energy_kg(&self) -> f64 {
        self.fused * mass_lost_kg()
    }

    /// The share of the tritium put in that has fused.
    pub fn tritium_burned(&self) -> f64 {
        self.fused / self.shot.tritium.max(1.0)
    }
}

/// The mass lost when one deuterium and one tritium nucleus become helium and a neutron, in kilograms.
pub fn mass_lost_kg() -> f64 {
    DEUTERON.mass_kg + TRITON.mass_kg - ALPHA.mass_kg - NEUTRON.mass_kg
}

/// The plasma at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plasma {
    /// Its ions.
    pub contents: Contents,
    /// The gas under its divertor, in atoms.
    pub gas: Contents,
    /// The heat in it.
    pub thermal_j: f64,
}

/// What a plasma's life follows from: its machine and profiles, its impurities, its fuelling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lifecycle {
    /// The machine, the volume, the profiles and the losses. Its density and what it is made of are not
    /// read: the [`Plasma`]'s are.
    pub discharge: Discharge,
    /// Everything but fuel and helium.
    pub impurities: Impurities,
    /// The fuelling.
    pub supply: Supply,
    /// The divertor and its pumps.
    pub exhaust: Exhaust,
}

/// The state and the tally as numbers to integrate: deuterium, tritium, helium, heat; the same three in the
/// divertor; reactions, gas let in, pumped away (three).
type Numbers = [f64; 12];

impl Lifecycle {
    /// The electrons `contents` come with, impurities' too.
    pub fn electrons(&self, contents: &Contents) -> f64 {
        (contents.fuel() + 2.0 * contents.helium) / (1.0 - self.impurities.electron_share)
    }

    /// Fuel alone, mixed as it is put in, for `electrons_m3` of electrons.
    pub fn fuel_for(&self, electrons_m3: f64) -> Contents {
        let fuel = electrons_m3 * self.discharge.volume_m3 * (1.0 - self.impurities.electron_share);
        Contents::mixed(fuel, self.supply.pellet.tritium_share)
    }

    /// The discharge as `contents` make it.
    pub fn discharge_of(&self, contents: &Contents) -> Discharge {
        let electrons = self.electrons(contents).max(1.0);
        let (fuel, helium) = (contents.fuel() / electrons, contents.helium / electrons);
        let dirt = &self.impurities;
        Discharge {
            electron_density_m3: electrons / self.discharge.volume_m3,
            fuel_fraction: fuel,
            tritium_share: if contents.fuel() > 0.0 {
                contents.tritium / contents.fuel()
            } else {
                self.supply.pellet.tritium_share
            },
            ion_fraction: fuel + helium + dirt.electron_share / dirt.charge,
            effective_charge: fuel
                + 4.0 * helium
                + dirt.electron_share * dirt.charge
                + dirt.traces_charge,
            ..self.discharge
        }
    }

    /// The hottest average temperature whose power is known: its middle is at [`MAX_REACTIVITY_KEV`].
    pub fn hottest_kev(&self) -> f64 {
        // A hair under, so rounding does not put the middle over.
        MAX_REACTIVITY_KEV / self.discharge.temperature_at_kev(1.0, 0.0) * (1.0 - 1.0e-12)
    }

    /// `contents` at an average of `kev`, over an empty divertor.
    pub fn plasma_at(&self, contents: Contents, kev: f64) -> Plasma {
        Plasma {
            contents,
            gas: Contents::default(),
            thermal_j: self.discharge_of(&contents).thermal_j(kev),
        }
    }

    /// The average temperature of `plasma`, made as `discharge` says.
    fn kev(discharge: &Discharge, plasma: &Plasma) -> f64 {
        plasma.thermal_j / discharge.thermal_j(1.0)
    }

    /// `plasma`'s discharge, its average temperature, no hotter than [`hottest_kev`](Self::hottest_kev),
    /// and where its power goes.
    pub fn look(&self, plasma: &Plasma) -> (Discharge, f64, PowerFlow) {
        let discharge = self.discharge_of(&plasma.contents);
        let kev = Self::kev(&discharge, plasma).clamp(0.0, self.hottest_kev());
        let flow = discharge
            .flow(kev)
            .expect("no hotter than the reactivity is known for");
        (discharge, kev, flow)
    }

    /// A pellet shot into `plasma`, if it is short of electrons by half of one's or more: the plasma with it, and
    /// what was used. When, at most [`Supply::most_per_s`], is the caller's to keep. `None` if it has enough, or is too thin to boil one: ITER's injector is not to fire
    /// without a plasma either (its *Design Requirements and Guidelines, Level 2*, 2001, §9.2.4, read 2026-12-26).
    pub fn fire(&self, plasma: &Plasma) -> Option<(Plasma, Tally)> {
        let supply = &self.supply;
        let shot = Contents::mixed(supply.pellet.atoms(), supply.pellet.tritium_share);
        let arriving = shot.times(PELLET_ARRIVES);
        let brought = self.electrons(&arriving);
        let there = self.electrons(&plasma.contents);
        let missing = supply.wanted_m3 * self.discharge.volume_m3 - there;
        let thin = there < THINNEST_M3 * self.discharge.volume_m3;
        if brought <= 0.0 || thin || missing < 0.5 * brought {
            return None;
        }
        let next = Plasma {
            contents: plasma.contents.plus(&arriving),
            ..*plasma
        };
        let tally = Tally {
            shot,
            spilt: shot.times(1.0 - PELLET_ARRIVES),
            ..Tally::default()
        };
        Some((next, tally))
    }

    /// Ions a second that leave `plasma` for good, of each kind: what comes back from the plates is as if it
    /// had never left.
    pub fn leaving_per_s(&self, plasma: &Plasma) -> Contents {
        let (discharge, _, flow) = self.look(plasma);
        self.leaving(&plasma.contents, &discharge, &flow)
    }

    fn leaving(&self, contents: &Contents, discharge: &Discharge, flow: &PowerFlow) -> Contents {
        // What is left once it is as thin as this is no plasma, and stays.
        if discharge.electron_density_m3 <= THINNEST_M3 {
            return Contents::default();
        }
        // Before any heat is in it, none leaks, and the time is no number: `min` takes the other.
        let heat_s = flow.confinement_s.min(LONGEST_HEAT_HOLD_S);
        let kept = |usual_hold: f64| (1.0 - self.exhaust.returned(usual_hold)) / heat_s;
        let fuel = kept(FUEL_HOLD * HELIUM_HOLD);
        Contents {
            deuterium: contents.deuterium * fuel,
            tritium: contents.tritium * fuel,
            helium: contents.helium * kept(HELIUM_HOLD),
        }
    }

    /// What `numbers` change by a second.
    fn rates(&self, numbers: &Numbers, heating_w: f64) -> Numbers {
        let ions = |at: usize| Contents {
            deuterium: numbers[at].max(0.0),
            tritium: numbers[at + 1].max(0.0),
            helium: numbers[at + 2].max(0.0),
        };
        let plasma = Plasma {
            contents: ions(0),
            gas: ions(4),
            thermal_j: numbers[3].max(0.0),
        };
        let (discharge, _, flow) = self.look(&plasma);
        let out = self.leaving(&plasma.contents, &discharge, &flow);
        let fused = flow.fusion_w / Reaction::DeuteriumTritium.energy_j();
        let let_in = self.supply.gas_per_s;
        let reaching = if discharge.electron_density_m3 > THINNEST_M3 {
            GAS_REACHES * let_in
        } else {
            0.0
        };
        let pumped = plasma
            .gas
            .times(self.exhaust.speed_m3_s / self.exhaust.volume_m3);
        let warming =
            flow.charged_w + discharge.ohmic_w + heating_w - flow.radiated_w - flow.leaked_w;
        [
            reaching - fused - out.deuterium,
            -fused - out.tritium,
            fused - out.helium,
            warming,
            out.deuterium + let_in - reaching - pumped.deuterium,
            out.tritium - pumped.tritium,
            out.helium - pumped.helium,
            fused,
            let_in,
            pumped.deuterium,
            pumped.tritium,
            pumped.helium,
        ]
    }

    /// `plasma` `step_s` later with `heating_w` from outside, by one fourth-order Runge–Kutta step, and
    /// what went in and out meanwhile, but for pellets ([`fire`](Self::fire)). Kept between `coldest_kev` and [`hottest_kev`](Self::hottest_kev);
    /// the last says whether it would have gone past that. `step_s` should be well under `τ_E`.
    pub fn advance(
        &self,
        plasma: &Plasma,
        heating_w: f64,
        coldest_kev: f64,
        step_s: f64,
    ) -> (Plasma, Tally, bool) {
        let (c, g) = (plasma.contents, plasma.gas);
        let mut start = [0.0; 12];
        start[..4].copy_from_slice(&[c.deuterium, c.tritium, c.helium, plasma.thermal_j]);
        start[4..7].copy_from_slice(&[g.deuterium, g.tritium, g.helium]);
        let after = |rates: &Numbers, span: f64| -> Numbers {
            std::array::from_fn(|i| start[i] + span * rates[i])
        };
        let k1 = self.rates(&start, heating_w);
        let k2 = self.rates(&after(&k1, 0.5 * step_s), heating_w);
        let k3 = self.rates(&after(&k2, 0.5 * step_s), heating_w);
        let k4 = self.rates(&after(&k3, step_s), heating_w);
        let end: Numbers = std::array::from_fn(|i| {
            start[i] + step_s / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i])
        });
        let ions = |at: usize| Contents {
            deuterium: end[at].max(0.0),
            tritium: end[at + 1].max(0.0),
            helium: end[at + 2].max(0.0),
        };
        let contents = ions(0);
        let one_kev = self.discharge_of(&contents).thermal_j(1.0);
        let (least, most) = (coldest_kev * one_kev, self.hottest_kev() * one_kev);
        let next = Plasma {
            contents,
            gas: ions(4),
            thermal_j: end[3].clamp(least, most),
        };
        let tally = Tally {
            fused: end[7],
            puffed: end[8],
            pumped: ions(9),
            ..Tally::default()
        };
        (next, tally, end[3] > most)
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/particles_tests.rs"]
mod tests;
