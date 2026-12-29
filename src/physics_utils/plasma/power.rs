//! The whole plasma's energy at one moment: what heats it, what cools it, and the gain that is left.
//! [`super::particles`] moves it on.
//!
//! ```text
//! dW_f/dt = P_charged − W_f/τ_f                                    Q = P_fusion / (P_aux + P_ohmic)
//! dW_e/dt = (1 − g) W_f/τ_f + P_ohmic + P_aux,e − P_rad − P_ei − W_e/τ_E
//! dW_i/dt =       g W_f/τ_f           + P_aux,i         + P_ei − W_i/τ_E
//! ```
//!
//! The charged products of fusion stay in the field and heat the plasma; the neutrons leave with the
//! rest. What balances them is radiation, and heat leaking across the field in the time `τ_E`.
//!
//! Heat is in three places: the electrons, `W_e`, which alone radiate; the ions, `W_i`, which alone fuse; and the helium
//! nuclei still slowing down, `W_f`, which give theirs up in the time `τ_f`, a share `g` of it to the ions
//! ([`super::collisions`]). Electrons and ions pass heat to each other, `P_ei`, whichever is hotter. That one `τ_E` is
//! both's, and the equations, are as in Vitela (2004), arXiv:physics/0410118, eqs. (3) and (4). His helium gives its energy
//! up as a function of its age. Here what is held is one number that decays: right when steady, as `τ_f = ½ (1 − g) τ_s` is how
//! long a nucleus's energy lasts on average, and in a change it follows at once and not after a delay. Both `τ_f` and `g` are
//! averaged over where fusion happens.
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
//!   electrons are at one temperature in theirs. Here each has its own, peaked alike.
//! - **`τ_E`**: their eq. (4.1), the ITER physics basis's fit to experiments, IPB98(y,2):
//!   `τ_E = 0.0562 H I^0.93 B^0.15 n₁₉^0.41 P^−0.69 R^1.97 κ_a^0.78 ε^0.58 M^0.19`, with `P` the power leaking
//!   out (not radiated), `n₁₉` the density averaged along a line, and `κ_a` the cross-section over `πa²`. That is for a plasma in
//!   H-mode, whose edge holds heat back. Below a certain heating it is in L-mode ([`Mode`]), and theirs for it is ITER's 1989 one,
//!   `τ_E = 0.048 H I^0.85 R^1.2 a^0.3 κ^0.5 n₂₀^0.1 B^0.2 M^0.5 P^−0.5`, as the UKAEA's PROCESS documents it ("Confinement time",
//!   <https://ukaea.github.io/PROCESS/physics-models/plasma_confinement/>, read 2026-12-27, after Uckan et al. (1990)).
//! - **What it takes to be in H-mode** ([`Discharge::threshold_w`]): `0.0488 n₂₀^0.717 B^0.803 S^0.941` MW, `S` the plasma's
//!   surface, by a fraction less for ions heavier than deuterium, `2/M`: Y. R. Martin, T. Takizuka et al. (2008), J. Phys.: Conf. Ser.
//!   123, 012033 (not read), as J. W. Hughes et al. (2020), J. Plasma Phys. 86, 865860504, doi:10.1017/S0022377820001300, §2, and
//!   PROCESS ("L-H transition") give it. Under a density `n_min` it rises again: theirs, eqs. (2.2) and (2.4), an ad hoc correction in
//!   their own words. The power held against it is all the heating less what is radiated, as Creely et al. do (§4).
//! - **The current's own heat**: [`super::current`].
//! - **Bremsstrahlung**: `C_B n_e² √T γ(Z_eff)`, Wurzel & Hsu (2022), Phys. Plasmas 29, 062103,
//!   arXiv:2105.10954, eqs. (7), (61) and (62), read in arXiv's HTML. Radiation by impurities is a factor on
//!   it ([`Discharge::radiation_factor`]).

use super::collisions::{critical_energy_kev, electron_collision_s, share_to_ions, slowing_s};
use super::constants::{
    ALPHA, BREMSSTRAHLUNG_W_M3_KEV, DEUTERON, ELECTRON_REST_KEV, H_MODE_KEPT, JOULES_PER_KEV,
    PROFILE_NODES,
};
use super::current::Driving;
use super::fusion::Reaction;
use super::instabilities::Core;
use super::machine::Tokamak;
use crate::physics_utils::relativity::constants::SPEED_OF_LIGHT_M_S;
use std::f64::consts::PI;
use std::sync::OnceLock;

/// How hot a plasma is. A bare number of keV is a plasma at one temperature, with nothing slowing down in it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heat {
    /// The electrons' average temperature.
    pub electrons_kev: f64,
    /// The ions'.
    pub ions_kev: f64,
    /// The energy of the helium nuclei that are still slowing down, in the whole plasma.
    pub fast_j: f64,
}

impl From<f64> for Heat {
    fn from(kev: f64) -> Self {
        Self {
            electrons_kev: kev,
            ions_kev: kev,
            fast_j: 0.0,
        }
    }
}

/// How well a plasma's edge holds its heat. With enough heating a tokamak's changes by itself, at once, from the first to
/// the second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// L-mode: low confinement.
    #[default]
    Low,
    /// H-mode: high, about twice as long.
    High,
}

/// How quickly heat goes from one place in the plasma to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sharing {
    /// `τ_f`: how long the energy of a helium nucleus lasts, on average.
    pub fast_s: f64,
    /// `g`: the share of it the ions get.
    pub to_ions: f64,
    /// What the electrons give the ions, for each keV they are hotter by.
    pub exchange_w_kev: f64,
}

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
    /// The ions' `Σ n Z²/A` over the electrons, `A` against a deuteron's mass: how well they and the electrons
    /// share heat. `1` in pure deuterium.
    pub exchange_charge: f64,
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
    /// `H`: how well it holds its heat, over the fit for its [`mode`](Self::mode). `1` is typical.
    pub confinement_factor: f64,
    /// Which of its two states it is in.
    pub mode: Mode,
    /// How its core stands between two crashes.
    pub core: Core,
    /// What beams and waves from outside push the current with: the sum of their powers, each times its efficiency, in `A/m²`
    /// ([`Discharge::driven_a`]). `0`: nothing does.
    pub pushed_a_m2: f64,
}

/// Where the power goes at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PowerFlow {
    /// All that fusion gives.
    pub fusion_w: f64,
    /// The share of it that stays, in fast helium nuclei.
    pub charged_w: f64,
    /// What of that flies out before it has slowed down ([`Tokamak::loses_helium`]).
    pub escaped_w: f64,
    /// What those give the electrons as they slow down.
    pub fast_to_electrons_w: f64,
    /// And the ions.
    pub fast_to_ions_w: f64,
    /// What the electrons give the ions; negative if the ions are the hotter.
    pub exchanged_w: f64,
    /// Light and X-rays.
    pub radiated_w: f64,
    /// Heat leaking across the field.
    pub leaked_w: f64,
    /// `τ_E`: the heat held over the heat leaking.
    pub confinement_s: f64,
    /// The heat the electrons and the ions hold.
    pub thermal_j: f64,
    /// What keeps the current going, and the heat of that.
    pub driving: Driving,
}

impl PowerFlow {
    /// What the helium gives the plasma.
    pub fn from_helium_w(&self) -> f64 {
        self.fast_to_electrons_w + self.fast_to_ions_w
    }

    /// `Q`: the fusion power over the heating put in, `heating_w` and the current's own.
    pub fn gain(&self, heating_w: f64) -> f64 {
        self.fusion_w / (heating_w + self.driving.ohmic_w)
    }

    /// What reaches the plasma's edge as heat, with `heating_w` from outside: what [`Discharge::threshold_w`] is held against.
    pub fn crossing_w(&self, heating_w: f64) -> f64 {
        self.from_helium_w() + self.driving.ohmic_w + heating_w - self.radiated_w
    }
}

/// `ν(1 − x)^{ν−1}`.
fn profile(peaking: f64, x: f64) -> f64 {
    peaking * (1.0 - x).powf(peaking - 1.0)
}

/// Gauss and Legendre's places between `0` and `1`, and what each counts for: the roots of Legendre's polynomial, by Newton's
/// method. With `n` of them a polynomial up to degree `2n − 1` is summed exactly.
fn nodes() -> &'static [(f64, f64); PROFILE_NODES] {
    static NODES: OnceLock<[(f64, f64); PROFILE_NODES]> = OnceLock::new();
    NODES.get_or_init(|| {
        let n = PROFILE_NODES as f64;
        std::array::from_fn(|i| {
            let mut z = (PI * (i as f64 + 0.75) / (n + 0.5)).cos();
            let mut slope = 1.0;
            for _ in 0..20 {
                let (mut before, mut here) = (1.0, z);
                for k in 2..=PROFILE_NODES {
                    let k = k as f64;
                    (before, here) = (here, ((2.0 * k - 1.0) * z * here - (k - 1.0) * before) / k);
                }
                slope = n * (z * here - before) / (z * z - 1.0);
                z -= here / slope;
            }
            (0.5 * (1.0 - z), 1.0 / ((1.0 - z * z) * slope * slope))
        })
    })
}

/// Places `x` through the volume and the share of it each stands for. The core out to `mixed` is a stretch of its own, as the
/// temperature jumps there. Towards the edge they crowd as `1 − x = (1 − mixed) s³`, for the profiles are powers of `1 − x`, whose slope there
/// is without end.
fn shells(mixed: f64) -> impl Iterator<Item = (f64, f64)> {
    let core = (mixed > 0.0).then(|| nodes().iter().map(move |(s, w)| (mixed * s, mixed * w)));
    let rest = 1.0 - mixed;
    let outside = nodes()
        .iter()
        .map(move |(s, w)| (1.0 - rest * s.powi(3), 3.0 * rest * s * s * w));
    core.into_iter().flatten().chain(outside)
}

impl Discharge {
    /// The mean over the volume of `f(x)`.
    fn volume_mean(&self, f: impl Fn(f64) -> f64) -> f64 {
        shells(self.core.mixed).map(|(x, share)| f(x) * share).sum()
    }

    /// The mean of `n T` over the means' product: hot where dense.
    pub(super) fn overlap(peaking: f64, temperature_peaking: f64) -> f64 {
        peaking * temperature_peaking / (peaking + temperature_peaking - 1.0)
    }

    /// The same, of a density peaked by `peaking` and the temperature as the core has it. Mixing the core moves heat out to where it is
    /// a little less dense, so that as much of it makes for a hair more degrees.
    pub(super) fn overlap_now(&self, peaking: f64) -> f64 {
        let Core { mixed, flattened } = self.core;
        let within = |peaking: f64| 1.0 - (1.0 - mixed).powf(peaking);
        let usual = Self::overlap(peaking, self.temperature_peaking);
        let peaked = usual * within(peaking + self.temperature_peaking - 1.0);
        let flat = if mixed > 0.0 {
            within(peaking) * within(self.temperature_peaking) / mixed
        } else {
            0.0
        };
        usual + flattened * (flat - peaked)
    }

    /// How much steeper than usual the core can be when a crash mixes `mixed` of the volume ([`Core::flattened`], but over nought): where
    /// that ends it takes the heat from, and there is only so much there. A tenth of that is left, **chosen**.
    pub fn steepest(&self, mixed: f64) -> f64 {
        if mixed <= 0.0 {
            return 0.0;
        }
        let there = profile(self.temperature_peaking, mixed);
        let mean = (1.0 - (1.0 - mixed).powf(self.temperature_peaking)) / mixed;
        0.9 * there / (mean - there)
    }

    /// The temperature where `inside` of the volume is further in, for an average of `temperature_kev`.
    pub fn temperature_at_kev(&self, temperature_kev: f64, inside: f64) -> f64 {
        let usual = profile(self.temperature_peaking, inside);
        let Core { mixed, flattened } = self.core;
        if inside >= mixed {
            return temperature_kev * usual;
        }
        let mean = (1.0 - (1.0 - mixed).powf(self.temperature_peaking)) / mixed;
        temperature_kev * (usual + flattened * (mean - usual))
    }

    /// Deuterium and tritium ions per cubic metre where `inside` of the volume is further in.
    pub fn fuel_density_at_m3(&self, inside: f64) -> f64 {
        self.fuel_fraction * self.electron_density_m3 * profile(self.fuel_peaking, inside)
    }

    /// Electrons per cubic metre where `inside` of the volume is further in.
    pub fn electron_density_at_m3(&self, inside: f64) -> f64 {
        self.electron_density_m3 * profile(self.density_peaking, inside)
    }

    /// The pressure of the plasma's electrons and ions where `inside` of the volume is further in, in pascals: without
    /// the helium that is slowing down, which [`mean_pressure_pa`](Self::mean_pressure_pa) counts.
    pub fn pressure_at_pa(&self, heat: impl Into<Heat>, inside: f64) -> f64 {
        let heat = heat.into();
        let ions =
            self.ion_fraction * self.electron_density_m3 * profile(self.fuel_peaking, inside);
        let electrons = self.electron_density_at_m3(inside);
        (electrons * self.temperature_at_kev(heat.electrons_kev, inside)
            + ions * self.temperature_at_kev(heat.ions_kev, inside))
            * JOULES_PER_KEV
    }

    /// Joules the electrons hold per keV of their average temperature, and the ions per keV of theirs.
    pub fn heat_capacities_j_kev(&self) -> [f64; 2] {
        let electrons = self.overlap_now(self.density_peaking);
        let ions = self.overlap_now(self.fuel_peaking);
        let each = 1.5 * self.electron_density_m3 * self.volume_m3 * JOULES_PER_KEV;
        [each * electrons, each * self.ion_fraction * ions]
    }

    /// The heat the electrons and ions hold.
    pub fn thermal_j(&self, heat: impl Into<Heat>) -> f64 {
        let heat = heat.into();
        let [electrons, ions] = self.heat_capacities_j_kev();
        electrons * heat.electrons_kev + ions * heat.ions_kev
    }

    /// The plasma's mean pressure: two thirds of its heat per volume, that of the helium slowing down with it, taken to
    /// go every way alike.
    pub fn mean_pressure_pa(&self, heat: impl Into<Heat>) -> f64 {
        let heat = heat.into();
        (self.thermal_j(heat) + heat.fast_j) / (1.5 * self.volume_m3)
    }

    /// How quickly the plasma's parts share their heat.
    pub fn sharing(&self, heat: impl Into<Heat>) -> Sharing {
        let heat = heat.into();
        let reaction = Reaction::DeuteriumTritium;
        let born_kev = reaction.product_energies_kev().0;
        // Never quite cold, or collisions would take no time at all.
        let electrons_at = |x: f64| {
            let kev = self.temperature_at_kev(heat.electrons_kev, x);
            (self.electron_density_at_m3(x), kev.max(1.0e-6))
        };
        let slows = |x: f64| {
            let (density, kev) = electrons_at(x);
            let to_ions = share_to_ions(born_kev / critical_energy_kev(ALPHA, kev));
            let lasts = 0.5 * (1.0 - to_ions) * slowing_s(ALPHA, density, kev);
            (lasts, to_ions)
        };
        let (mut fused, mut fast_s, mut to_ions, mut exchange) = (0.0, 0.0, 0.0, 0.0);
        for (x, step) in shells(self.core.mixed) {
            let kev = self.temperature_at_kev(heat.ions_kev, x);
            let here = step
                * profile(self.fuel_peaking, x).powi(2)
                * reaction.reactivity_m3_s(kev).unwrap_or(0.0);
            if here > 0.0 {
                let (lasts, share) = slows(x);
                fused += here;
                fast_s += here * lasts;
                to_ions += here * share;
            }
            let (density, kev) = electrons_at(x);
            let ions = self.electron_density_m3 * profile(self.fuel_peaking, x);
            exchange +=
                step * ions / electron_collision_s(density, kev) * self.temperature_at_kev(1.0, x);
        }
        let (fast_s, to_ions) = if fused > 0.0 {
            (fast_s / fused, to_ions / fused)
        } else {
            slows(0.0)
        };
        let electron_kg = ELECTRON_REST_KEV * JOULES_PER_KEV / SPEED_OF_LIGHT_M_S.powi(2);
        Sharing {
            fast_s,
            to_ions,
            exchange_w_kev: 3.0 * electron_kg / DEUTERON.mass_kg
                * self.exchange_charge
                * exchange
                * JOULES_PER_KEV
                * self.volume_m3,
        }
    }

    /// The electrons' density averaged along a line through the middle.
    pub fn line_density_m3(&self) -> f64 {
        // Out along `ρ = 1 − s³`, crowding to the edge as the shells do.
        let mean: f64 = nodes()
            .iter()
            .map(|(s, w)| {
                let rho = 1.0 - s.powi(3);
                profile(self.density_peaking, rho * rho) * 3.0 * s * s * w
            })
            .sum();
        self.electron_density_m3 * mean
    }

    /// The fusion power with the ions at `temperature_kev`.
    ///
    /// # Returns
    ///
    /// `None` if the middle is hotter than the reactivity is known for.
    pub fn fusion_w(&self, temperature_kev: f64) -> Option<f64> {
        let reaction = Reaction::DeuteriumTritium;
        let fuel = self.fuel_fraction * self.electron_density_m3;
        let pairs = self.tritium_share * (1.0 - self.tritium_share);
        reaction.reactivity_m3_s(self.temperature_at_kev(temperature_kev, 0.0))?;
        let mean = self.volume_mean(|x| {
            let density = fuel * profile(self.fuel_peaking, x);
            let kev = self.temperature_at_kev(temperature_kev, x);
            pairs * density * density * reaction.reactivity_m3_s(kev).unwrap_or(0.0)
        });
        Some(mean * reaction.energy_j() * self.volume_m3)
    }

    /// The power radiated with the electrons at `temperature_kev`.
    pub fn radiated_w(&self, temperature_kev: f64) -> f64 {
        let z = self.effective_charge;
        let mean = self.volume_mean(|x| {
            let density = self.electron_density_m3 * profile(self.density_peaking, x);
            let kev = self.temperature_at_kev(temperature_kev, x);
            let t = kev / ELECTRON_REST_KEV;
            let gamma = z * (1.0 + 1.78 * t.powf(1.34))
                + 2.12 * t * (1.0 + 1.1 * t + t * t - 1.25 * t.powf(2.5));
            density * density * kev.sqrt() * gamma
        });
        self.radiation_factor * BREMSSTRAHLUNG_W_M3_KEV * mean * self.volume_m3
    }

    /// `κ_a`: the cross-section over `πa²`. About its elongation where `95%` of the flux is inside.
    pub(super) fn area_elongation(&self) -> f64 {
        let m = &self.machine;
        self.volume_m3
            / (2.0 * std::f64::consts::PI * m.major_radius_m)
            / (std::f64::consts::PI * m.minor_radius_m.powi(2))
    }

    /// The power leaking across the field from `thermal_j` of heat: `W = P τ_E(P)` solved for `P`.
    pub fn leaked_w(&self, thermal_j: f64) -> f64 {
        let m = &self.machine;
        if m.is_stellarator() {
            return self.leaked_bent_w(thermal_j);
        }
        let area = self.area_elongation();
        let current_ma = m.current_a * 1.0e-6;
        let line_m3 = self.line_density_m3();
        // The fuel's mean mass is 2.5 atomic units when half of it is tritium.
        let mass = 2.0 + self.tritium_share;
        // τ_E at 1 MW, and how it falls with the power.
        let (at_1_mw, falls) = match self.mode {
            Mode::High => (
                0.0562
                    * current_ma.powf(0.93)
                    * m.field_t.powf(0.15)
                    * (line_m3 * 1.0e-19).powf(0.41)
                    * m.major_radius_m.powf(1.97)
                    * area.powf(0.78)
                    * m.inverse_aspect_ratio().powf(0.58)
                    * mass.powf(0.19),
                0.69,
            ),
            Mode::Low => (
                0.048
                    * current_ma.powf(0.85)
                    * m.major_radius_m.powf(1.2)
                    * m.minor_radius_m.powf(0.3)
                    * m.elongation.sqrt()
                    * (line_m3 * 1.0e-20).powf(0.1)
                    * m.field_t.powf(0.2)
                    * mass.sqrt(),
                0.5,
            ),
        };
        let held = thermal_j * 1.0e-6 / (self.confinement_factor * at_1_mw);
        1.0e6 * held.powf(1.0 / (1.0 - falls))
    }

    /// That of a stellarator. It holds its heat by another fit, ISS04, which has its twist where a tokamak's has its current:
    /// `τ_E = 0.134 H a^2.28 R^0.64 P^−0.61 n₁₉^0.54 B^0.84 ι^0.41`. H. Yamada et al. (2005), Nucl. Fusion 45, 1684 (not read), as J. Lion et al. (2025), "Stellaris: A high-field
    /// quasi-isodynamic stellarator for a prototypical fusion power plant", Fusion Eng. Des., doi:10.1016/j.fusengdes.2025.114868, §2.3, use it.
    fn leaked_bent_w(&self, thermal_j: f64) -> f64 {
        let m = &self.machine;
        let at_1_mw = 0.134
            * m.minor_radius_m.powf(2.28)
            * m.major_radius_m.powf(0.64)
            * (self.line_density_m3() * 1.0e-19).powf(0.54)
            * m.field_t.powf(0.84)
            * m.coils_twist.powf(0.41);
        let held = thermal_j * 1.0e-6 / (self.confinement_factor * at_1_mw);
        1.0e6 * held.powf(1.0 / (1.0 - 0.61))
    }

    /// The electrons per cubic metre, averaged along a line, at which H-mode takes the least power.
    pub fn easiest_m3(&self) -> f64 {
        let m = &self.machine;
        0.7e19
            * (m.current_a * 1.0e-6).powf(0.34)
            * m.field_t.powf(0.62)
            * m.minor_radius_m.powf(-0.95)
            * m.inverse_aspect_ratio().powf(-0.4)
    }

    /// The power across its edge at which it goes over to H-mode.
    pub fn threshold_w(&self) -> f64 {
        let line_m3 = self.line_density_m3();
        let thin = (self.easiest_m3() / line_m3).max(1.0).powi(2);
        0.0488e6
            * (line_m3 * 1.0e-20).powf(0.717)
            * self.machine.field_t.powf(0.803)
            * self.machine.surface_m2().powf(0.941)
            * 2.0
            / (2.0 + self.tritium_share)
            * thin
    }

    /// The mode it goes on in with `crossing_w` across its edge. It keeps H-mode down to [`H_MODE_KEPT`] of what it takes to get in.
    pub fn next_mode(&self, crossing_w: f64) -> Mode {
        // A stellarator's fit is for whatever its edge does.
        if self.machine.is_stellarator() {
            return Mode::Low;
        }
        let share = match self.mode {
            Mode::Low => 1.0,
            Mode::High => H_MODE_KEPT,
        };
        if crossing_w > share * self.threshold_w() {
            Mode::High
        } else {
            Mode::Low
        }
    }

    /// Where the power goes. `None` as [`fusion_w`](Self::fusion_w).
    pub fn flow(&self, heat: impl Into<Heat>) -> Option<PowerFlow> {
        let heat = heat.into();
        let fusion_w = self.fusion_w(heat.ions_kev)?;
        let thermal_j = self.thermal_j(heat);
        let leaked_w = self.leaked_w(thermal_j);
        let sharing = self.sharing(heat);
        let given_w = heat.fast_j / sharing.fast_s;
        Some(PowerFlow {
            fusion_w,
            charged_w: fusion_w * Reaction::DeuteriumTritium.charged_fraction(),
            escaped_w: self.machine.loses_helium
                * fusion_w
                * Reaction::DeuteriumTritium.charged_fraction(),
            fast_to_electrons_w: given_w * (1.0 - sharing.to_ions),
            fast_to_ions_w: given_w * sharing.to_ions,
            exchanged_w: sharing.exchange_w_kev * (heat.electrons_kev - heat.ions_kev),
            radiated_w: self.radiated_w(heat.electrons_kev),
            leaked_w,
            confinement_s: thermal_j / leaked_w,
            thermal_j,
            driving: self.driving(heat),
        })
    }

    /// The heating from outside that holds the plasma at `temperature_kev`, electrons and ions alike, once its helium
    /// gives up as much as is made. Negative if fusion alone more than holds it: it has ignited.
    pub fn heating_needed_w(&self, temperature_kev: f64) -> Option<f64> {
        let flow = self.flow(temperature_kev)?;
        Some(
            flow.radiated_w + flow.leaked_w + flow.escaped_w
                - flow.charged_w
                - flow.driving.ohmic_w,
        )
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/power_tests.rs"]
mod tests;
