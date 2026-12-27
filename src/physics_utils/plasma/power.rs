//! The whole plasma's energy at one moment: what heats it, what cools it, and the gain that is left.
//! [`super::particles`] moves it on.
//!
//! ```text
//! dW/dt = P_charged + P_ohmic + P_aux − P_rad − W/τ_E        Q = P_fusion / (P_aux + P_ohmic)
//! ```
//!
//! The charged products of fusion stay in the field and heat the plasma; the neutrons leave with the
//! rest. What balances them is radiation, and heat leaking across the field in the time `τ_E`.
//!
//! The method is that of the zero-dimensional (POPCON) analysis of Creely et al. (2020), "Overview of
//! the SPARC tokamak", J. Plasma Phys. 86, 865860502, doi:10.1017/S0022377820001257, §4, read as its open
//! PDF. The tests hold it to their Table 2, with one difference: their figures come out only if the heat
//! held is taken as average density times average temperature, and the confinement fit is given the
//! volume's average density (our reading: they do not say). Put together so, SPARC's `Q` is `10.6` for
//! their `11`. Here the profiles are summed, which is `15%` more heat for the same average temperature,
//! as the plasma is hot where it is dense, and `Q` is `6.0`.
//!
//! - **Profiles.** Temperature and density are averages over the volume, peaked in the middle as
//!   `ν(1 − x)^{ν−1}`, `x` the share of the volume inside, so `ν` is the peak over the average, as they
//!   define it. The shape between is this crate's choice: they do not print theirs. Ions and
//!   electrons are at one temperature, as theirs.
//! - **`τ_E`**: their eq. (4.1), the ITER physics basis's fit to experiments, IPB98(y,2):
//!   `τ_E = 0.0562 H I^0.93 B^0.15 n₁₉^0.41 P^−0.69 R^1.97 κ_a^0.78 ε^0.58 M^0.19`, with `P` the power leaking
//!   out (not radiated), `n₁₉` the density averaged along a line, and `κ_a` the cross-section over `πa²`.
//! - **Bremsstrahlung**: `C_B n_e² √T γ(Z_eff)`, Wurzel & Hsu (2022), Phys. Plasmas 29, 062103,
//!   arXiv:2105.10954, eqs. (7), (61) and (62), read in arXiv's HTML. Radiation by impurities is a factor on
//!   it ([`Discharge::radiation_factor`]).

use super::constants::{BREMSSTRAHLUNG_W_M3_KEV, ELECTRON_REST_KEV, JOULES_PER_KEV, PROFILE_STEPS};
use super::fusion::Reaction;
use super::machine::Tokamak;

/// A discharge in a tokamak at one moment: everything about its plasma but how hot it is. What it is made
/// of changes as it burns: [`super::particles::Lifecycle`] keeps count, and moves the heat on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Discharge {
    /// The machine.
    pub machine: Tokamak,
    /// The plasma's volume ([`super::equilibrium::Equilibrium::volume_m3`]).
    pub volume_m3: f64,
    /// Electrons per cubic metre, averaged over the volume.
    pub electron_density_m3: f64,
    /// Deuterium and tritium ions, over the electrons. Under `1` as impurities bring electrons.
    pub fuel_fraction: f64,
    /// The share of those that is tritium.
    pub tritium_share: f64,
    /// Ions of every kind, over the electrons.
    pub ion_fraction: f64,
    /// `Z_eff`: how much more the impurities make it radiate than pure hydrogen.
    pub effective_charge: f64,
    /// The temperature in the middle over the average.
    pub temperature_peaking: f64,
    /// The electrons' density in the middle over the average.
    pub density_peaking: f64,
    /// The fuel's density in the middle over the average.
    pub fuel_peaking: f64,
    /// All the radiation over the bremsstrahlung alone.
    pub radiation_factor: f64,
    /// `H`: how well it holds its heat, over the fit. `1` is typical.
    pub confinement_factor: f64,
    /// The heat the plasma's current makes in it.
    pub ohmic_w: f64,
}

/// Where the power goes at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PowerFlow {
    /// All that fusion gives.
    pub fusion_w: f64,
    /// The share of it that heats the plasma.
    pub charged_w: f64,
    /// Light and X-rays.
    pub radiated_w: f64,
    /// Heat leaking across the field.
    pub leaked_w: f64,
    /// `τ_E`: the heat held over the heat leaking.
    pub confinement_s: f64,
    /// The heat held.
    pub thermal_j: f64,
}

/// `ν(1 − x)^{ν−1}`.
fn profile(peaking: f64, x: f64) -> f64 {
    peaking * (1.0 - x).powf(peaking - 1.0)
}

/// The mean over the volume of `f(x)`, by the midpoint rule.
fn volume_mean(f: impl Fn(f64) -> f64) -> f64 {
    let step = 1.0 / PROFILE_STEPS as f64;
    (0..PROFILE_STEPS)
        .map(|i| f((i as f64 + 0.5) * step) * step)
        .sum()
}

impl Discharge {
    /// The mean of `n T` over the means' product: hot where dense.
    fn overlap(peaking: f64, temperature_peaking: f64) -> f64 {
        peaking * temperature_peaking / (peaking + temperature_peaking - 1.0)
    }

    /// The temperature where `inside` of the volume is further in, for an average of `temperature_kev`.
    pub fn temperature_at_kev(&self, temperature_kev: f64, inside: f64) -> f64 {
        temperature_kev * profile(self.temperature_peaking, inside)
    }

    /// Deuterium and tritium ions per cubic metre where `inside` of the volume is further in.
    pub fn fuel_density_at_m3(&self, inside: f64) -> f64 {
        self.fuel_fraction * self.electron_density_m3 * profile(self.fuel_peaking, inside)
    }

    /// Electrons per cubic metre where `inside` of the volume is further in.
    pub fn electron_density_at_m3(&self, inside: f64) -> f64 {
        self.electron_density_m3 * profile(self.density_peaking, inside)
    }

    /// The plasma's pressure where `inside` of the volume is further in, for an average of `temperature_kev`: its
    /// electrons' and its ions', in pascals.
    pub fn pressure_at_pa(&self, temperature_kev: f64, inside: f64) -> f64 {
        let ions =
            self.ion_fraction * self.electron_density_m3 * profile(self.fuel_peaking, inside);
        let all = self.electron_density_at_m3(inside) + ions;
        all * self.temperature_at_kev(temperature_kev, inside) * JOULES_PER_KEV
    }

    /// Joules held per keV of average temperature.
    fn heat_capacity_j_kev(&self) -> f64 {
        let electrons = Self::overlap(self.density_peaking, self.temperature_peaking);
        let ions = Self::overlap(self.fuel_peaking, self.temperature_peaking);
        1.5 * self.electron_density_m3
            * (electrons + self.ion_fraction * ions)
            * self.volume_m3
            * JOULES_PER_KEV
    }

    /// The heat the plasma holds at `temperature_kev`.
    pub fn thermal_j(&self, temperature_kev: f64) -> f64 {
        self.heat_capacity_j_kev() * temperature_kev
    }

    /// The plasma's mean pressure at `temperature_kev`: two thirds of its heat per volume.
    pub fn mean_pressure_pa(&self, temperature_kev: f64) -> f64 {
        self.thermal_j(temperature_kev) / (1.5 * self.volume_m3)
    }

    /// The electrons' density averaged along a line through the middle.
    pub fn line_density_m3(&self) -> f64 {
        let step = 1.0 / PROFILE_STEPS as f64;
        let mean: f64 = (0..PROFILE_STEPS)
            .map(|i| {
                let rho = (i as f64 + 0.5) * step;
                profile(self.density_peaking, rho * rho) * step
            })
            .sum();
        self.electron_density_m3 * mean
    }

    /// The fusion power at `temperature_kev`.
    ///
    /// # Returns
    ///
    /// `None` if the middle is hotter than the reactivity is known for.
    pub fn fusion_w(&self, temperature_kev: f64) -> Option<f64> {
        let reaction = Reaction::DeuteriumTritium;
        let fuel = self.fuel_fraction * self.electron_density_m3;
        let pairs = self.tritium_share * (1.0 - self.tritium_share);
        reaction.reactivity_m3_s(profile(self.temperature_peaking, 0.0) * temperature_kev)?;
        let mean = volume_mean(|x| {
            let density = fuel * profile(self.fuel_peaking, x);
            let kev = profile(self.temperature_peaking, x) * temperature_kev;
            pairs * density * density * reaction.reactivity_m3_s(kev).unwrap_or(0.0)
        });
        Some(mean * reaction.energy_j() * self.volume_m3)
    }

    /// The power radiated at `temperature_kev`.
    pub fn radiated_w(&self, temperature_kev: f64) -> f64 {
        let z = self.effective_charge;
        let mean = volume_mean(|x| {
            let density = self.electron_density_m3 * profile(self.density_peaking, x);
            let kev = profile(self.temperature_peaking, x) * temperature_kev;
            let t = kev / ELECTRON_REST_KEV;
            let gamma = z * (1.0 + 1.78 * t.powf(1.34))
                + 2.12 * t * (1.0 + 1.1 * t + t * t - 1.25 * t.powf(2.5));
            density * density * kev.sqrt() * gamma
        });
        self.radiation_factor * BREMSSTRAHLUNG_W_M3_KEV * mean * self.volume_m3
    }

    /// The power leaking across the field from `thermal_j` of heat: `W = P τ_E(P)` solved for `P`.
    pub fn leaked_w(&self, thermal_j: f64) -> f64 {
        let m = &self.machine;
        let area = self.volume_m3
            / (2.0 * std::f64::consts::PI * m.major_radius_m)
            / (std::f64::consts::PI * m.minor_radius_m.powi(2));
        // τ_E at 1 MW. The fuel's mean mass is 2.5 atomic units when half of it is tritium.
        let at_1_mw = 0.0562
            * self.confinement_factor
            * (m.current_a * 1.0e-6).powf(0.93)
            * m.field_t.powf(0.15)
            * (self.line_density_m3() * 1.0e-19).powf(0.41)
            * m.major_radius_m.powf(1.97)
            * area.powf(0.78)
            * m.inverse_aspect_ratio().powf(0.58)
            * (2.0 + self.tritium_share).powf(0.19);
        1.0e6 * (thermal_j * 1.0e-6 / at_1_mw).powf(1.0 / (1.0 - 0.69))
    }

    /// Where the power goes at `temperature_kev`, averaged over the volume. `None` as
    /// [`fusion_w`](Self::fusion_w).
    pub fn flow(&self, temperature_kev: f64) -> Option<PowerFlow> {
        let fusion_w = self.fusion_w(temperature_kev)?;
        let thermal_j = self.thermal_j(temperature_kev);
        let leaked_w = self.leaked_w(thermal_j);
        Some(PowerFlow {
            fusion_w,
            charged_w: fusion_w * Reaction::DeuteriumTritium.charged_fraction(),
            radiated_w: self.radiated_w(temperature_kev),
            leaked_w,
            confinement_s: thermal_j / leaked_w,
            thermal_j,
        })
    }

    /// The heating from outside that holds the plasma at `temperature_kev`. Negative if fusion alone
    /// more than holds it: it has ignited.
    pub fn heating_needed_w(&self, temperature_kev: f64) -> Option<f64> {
        let flow = self.flow(temperature_kev)?;
        Some(flow.radiated_w + flow.leaked_w - flow.charged_w - self.ohmic_w)
    }

    /// `Q`: the fusion power over the heating put in, `heating_w` and the current's own.
    pub fn gain(&self, fusion_w: f64, heating_w: f64) -> f64 {
        fusion_w / (heating_w + self.ohmic_w)
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/power_tests.rs"]
mod tests;
