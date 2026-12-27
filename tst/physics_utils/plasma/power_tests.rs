//! Tests for [`crate::physics_utils::plasma::power`] and [`crate::physics_utils::plasma::machine`].
//!
//! Compiled into `src/physics_utils/plasma/power.rs` via `#[path]`.
//!
//! The check that counts is SPARC's: Creely et al. (2020) print what goes into their power balance and
//! what comes out (Table 2, "Full-field H-mode"), and ours is given only the first.

use super::*;
use crate::physics_utils::plasma::constants::{
    ELEMENTARY_CHARGE_C, ITER, SPARC, VACUUM_PERMEABILITY,
};
use crate::physics_utils::relativity::constants::SPEED_OF_LIGHT_M_S;
use std::f64::consts::PI;

/// Table 2's inputs. The ions are 85% fuel and 6% helium, and enough of charge 8 to balance the
/// electrons (§4), and radiate 2.25 times the bremsstrahlung.
fn sparc() -> Discharge {
    let oxygen = (1.0 - 0.85 - 2.0 * 0.06) / 8.0;
    Discharge {
        machine: SPARC,
        // κ_a = 1.75 (§4).
        volume_m3: 2.0 * PI * PI * 1.85 * 1.75 * 0.57 * 0.57,
        electron_density_m3: 3.1e20,
        fuel_fraction: 0.85,
        tritium_share: 0.5,
        ion_fraction: 0.85 + 0.06 + oxygen,
        effective_charge: 1.5,
        temperature_peaking: 2.5,
        density_peaking: 1.33,
        // §4: the ions' peaking is the electrons' less 0.1.
        fuel_peaking: 1.23,
        radiation_factor: 2.25,
        confinement_factor: 1.0,
        ohmic_w: 1.7e6,
    }
}

const SPARC_KEV: f64 = 7.3;

/// What the ingredients give put together the way Creely et al. seem to: average density times average
/// temperature for the heat held, and the volume's average density in the confinement fit. Returns the
/// heat held, the power leaking and the heating needed.
fn reckoned_from_averages(d: &Discharge, kev: f64) -> (f64, f64, f64) {
    let thermal =
        1.5 * d.electron_density_m3 * (1.0 + d.ion_fraction) * kev * JOULES_PER_KEV * d.volume_m3;
    let leaked = d.leaked_w(thermal)
        * (d.line_density_m3() / d.electron_density_m3).powf(0.41 / (1.0 - 0.69));
    let charged = d.fusion_w(kev).unwrap() * Reaction::DeuteriumTritium.charged_fraction();
    let heating = d.radiated_w(kev) + leaked - charged - d.ohmic_w;
    (thermal, leaked, heating)
}

#[test]
fn sparc_performs_as_published() {
    let d = sparc();
    // 131 MW for 140: their densities are printed to two figures, and squared.
    let fusion = d.fusion_w(SPARC_KEV).unwrap();
    assert!((fusion / 140.0e6 - 1.0).abs() < 0.07, "{fusion:e}");
    let (thermal, leaked, heating) = reckoned_from_averages(&d, SPARC_KEV);
    // 0.81 s for 0.77 s, 10.6 MW for 11.1 MW, Q 10.6 for 11.0.
    assert!((thermal / leaked / 0.77 - 1.0).abs() < 0.06);
    assert!((heating - 11.1e6).abs() < 1.0e6, "{heating:e}");
    assert!((d.gain(fusion, heating) - 11.0).abs() < 0.7);
}

#[test]
fn with_its_profiles_summed_sparc_gains_less() {
    // The module's own answer at the same temperature: a sixth more heat held, so more leaks.
    let d = sparc();
    let flow = d.flow(SPARC_KEV).unwrap();
    let (thermal, ..) = reckoned_from_averages(&d, SPARC_KEV);
    assert!((flow.thermal_j / thermal - 1.15).abs() < 0.02);
    let q = d.gain(flow.fusion_w, d.heating_needed_w(SPARC_KEV).unwrap());
    assert!((q - 6.0).abs() < 0.1, "{q}");
}

#[test]
fn sparcs_limits_are_as_published() {
    let d = sparc();
    assert!((d.electron_density_m3 / SPARC.greenwald_density_m3() - 0.37).abs() < 0.02);
    let (thermal, ..) = reckoned_from_averages(&d, SPARC_KEV);
    let pressure = thermal / (1.5 * d.volume_m3);
    let beta = pressure * 2.0 * VACUUM_PERMEABILITY / SPARC.field_t.powi(2);
    assert!((beta - 0.012).abs() < 0.0005, "{beta}");
    assert!((SPARC.normalised_beta(beta) - 1.0).abs() < 0.08);
}

fn iter() -> Discharge {
    Discharge {
        machine: ITER,
        volume_m3: 840.0,
        electron_density_m3: 1.0e20,
        ..sparc()
    }
}

#[test]
fn the_leak_is_the_fit_solved() {
    let d = iter();
    let w = d.thermal_j(8.0);
    let leak = d.leaked_w(w);
    let kappa = d.volume_m3 / (2.0 * PI * PI * 6.2 * 4.0);
    let fit = 0.0562
        * 15.0_f64.powf(0.93)
        * 5.3_f64.powf(0.15)
        * (d.line_density_m3() / 1.0e19).powf(0.41)
        * (leak * 1.0e-6).powf(-0.69)
        * 6.2_f64.powf(1.97)
        * kappa.powf(0.78)
        * (2.0_f64 / 6.2).powf(0.58)
        * 2.5_f64.powf(0.19);
    assert!((w / leak / fit - 1.0).abs() < 1.0e-12);
}

#[test]
fn the_shells_are_fine_enough() {
    let d = sparc();
    let fine = |f: &dyn Fn(f64) -> f64| {
        (0..20_000)
            .map(|i| f((f64::from(i) + 0.5) / 20_000.0) / 20_000.0)
            .sum::<f64>()
    };
    let dt = Reaction::DeuteriumTritium;
    let fuel = 0.5 * 0.85 * 3.1e20;
    let fusion = fine(&|x| {
        (fuel * profile(1.23, x)).powi(2) * dt.reactivity_m3_s(profile(2.5, x) * 7.3).unwrap()
    }) * dt.energy_j()
        * d.volume_m3;
    assert!((d.fusion_w(7.3).unwrap() / fusion - 1.0).abs() < 1.0e-3);
    assert!(
        (fine(&|x| profile(2.5, x)) - 1.0).abs() < 1.0e-6,
        "ν is peak over mean"
    );
    let overlap = fine(&|x| profile(1.33, x) * profile(2.5, x));
    assert!((overlap / Discharge::overlap(1.33, 2.5) - 1.0).abs() < 1.0e-5);
}

#[test]
fn an_electrons_rest_energy_is_its_mass() {
    let kev = 9.109_383_701_5e-31 * SPEED_OF_LIGHT_M_S.powi(2) / ELEMENTARY_CHARGE_C * 1.0e-3;
    assert!((kev / ELECTRON_REST_KEV - 1.0).abs() < 1.0e-8, "{kev}");
}

#[test]
fn too_hot_for_the_reactivity_is_no_answer() {
    // The middle would be at 125 keV.
    assert_eq!(sparc().fusion_w(50.0), None);
    assert_eq!(sparc().flow(50.0), None);
}

#[test]
fn an_even_mix_fuses_most_and_one_fuel_alone_not_at_all() {
    let with = |tritium_share: f64| Discharge {
        tritium_share,
        ..sparc()
    };
    let even = with(0.5).fusion_w(7.3).unwrap();
    // As the product of the two.
    let lean = with(0.2).fusion_w(7.3).unwrap();
    assert!((lean / even - 0.16 / 0.25).abs() < 1.0e-12);
    assert_eq!(with(0.0).fusion_w(7.3), Some(0.0));
    assert_eq!(with(1.0).fusion_w(7.3), Some(0.0));
}

#[test]
fn the_pressure_from_place_to_place_averages_to_the_mean() {
    let discharge = Discharge {
        machine: super::super::constants::SPARC,
        volume_m3: 20.0,
        electron_density_m3: 3.0e20,
        fuel_fraction: 0.85,
        tritium_share: 0.5,
        ion_fraction: 0.92,
        effective_charge: 1.5,
        temperature_peaking: 2.5,
        density_peaking: 1.3,
        fuel_peaking: 1.4,
        radiation_factor: 1.0,
        confinement_factor: 1.0,
        ohmic_w: 0.0,
    };
    let steps = 10_000;
    let mean = (0..steps)
        .map(|k| discharge.pressure_at_pa(7.0, (f64::from(k) + 0.5) / f64::from(steps)))
        .sum::<f64>()
        / f64::from(steps);
    assert!((mean / discharge.mean_pressure_pa(7.0) - 1.0).abs() < 1.0e-4);
}
