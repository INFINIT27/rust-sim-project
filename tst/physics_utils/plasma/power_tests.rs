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
        // Their masses against a deuteron's: a triton's 1.5, helium's 2, oxygen's 8.
        exchange_charge: 0.425 * (1.0 + 1.0 / 1.5) + 0.06 * 2.0 + oxygen * 8.0,
        effective_charge: 1.5,
        pushed_a_m2: 0.0,
        temperature_peaking: 2.5,
        density_peaking: 1.33,
        // §4: the ions' peaking is the electrons' less 0.1.
        fuel_peaking: 1.23,
        radiation_factor: 2.25,
        confinement_factor: 1.0,
        mode: Mode::High,
        core: Default::default(),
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
    let heating = d.radiated_w(kev) + leaked - charged - 1.7e6;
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
    assert!((fusion / (heating + 1.7e6) - 11.0).abs() < 0.7);
}

#[test]
fn with_its_profiles_summed_sparc_gains_less() {
    // The module's own answer at the same temperature: a sixth more heat held, so more leaks.
    let d = sparc();
    let flow = d.flow(SPARC_KEV).unwrap();
    let (thermal, ..) = reckoned_from_averages(&d, SPARC_KEV);
    assert!((flow.thermal_j / thermal - 1.15).abs() < 0.02);
    let q = flow.gain(d.heating_needed_w(SPARC_KEV).unwrap());
    assert!((q - 6.0).abs() < 0.1, "{q}");
}

/// Table 2's "Full-field L-mode".
fn sparc_low() -> Discharge {
    Discharge {
        electron_density_m3: 1.4e20,
        fuel_peaking: 1.41,
        density_peaking: 1.51,
        mode: Mode::Low,
        ..sparc()
    }
}

#[test]
fn sparc_in_l_mode_fuses_as_published_and_holds_its_heat_a_quarter_less_long() {
    // 55 MW. Its heat is held 0.44 s in theirs; the fit as PROCESS prints it gives 0.33 with the same ingredients, and why is not
    // known: they do not write out the one they use.
    let d = sparc_low();
    let fusion = d.fusion_w(9.7).unwrap();
    let (thermal, _, _) = reckoned_from_averages(&d, 9.7);
    let leaked = d.leaked_w(thermal);
    println!(
        "{fusion:e} {} {leaked:e} {:e}",
        thermal / leaked,
        d.radiated_w(9.7)
    );
    assert!((fusion / 55.0e6 - 1.0).abs() < 0.1, "{fusion:e}");
    assert!((thermal / leaked - 0.33).abs() < 0.01);
}

#[test]
fn h_mode_takes_what_is_published_for_sparc() {
    // Hughes et al. (2020), §2: the least is at 1.9e20 along a line, and 21 MW there with half tritium.
    let easiest = sparc().easiest_m3();
    assert!((easiest / 1.9e20 - 1.0).abs() < 0.02, "{easiest:e}");
    let at = |line_m3: f64| {
        let d = sparc();
        Discharge {
            electron_density_m3: line_m3 / d.line_density_m3() * d.electron_density_m3,
            ..d
        }
    };
    let least = at(easiest).threshold_w();
    assert!((least / 21.0e6 - 1.0).abs() < 0.12, "{least:e}");
    assert!(at(0.7 * easiest).threshold_w() > least);
    assert!(at(1.5 * easiest).threshold_w() > least);
}

#[test]
fn h_mode_is_kept_on_less_than_it_takes_to_get_in() {
    let low = sparc_low();
    let takes = low.threshold_w();
    assert_eq!(low.next_mode(1.01 * takes), Mode::High);
    assert_eq!(low.next_mode(0.99 * takes), Mode::Low);
    let high = Discharge {
        mode: Mode::High,
        ..low
    };
    assert_eq!(high.next_mode(1.01 * H_MODE_KEPT * takes), Mode::High);
    assert_eq!(high.next_mode(0.99 * H_MODE_KEPT * takes), Mode::Low);
    // And holds more heat for the same power.
    let flow = |d: &Discharge| d.flow(8.0).unwrap();
    assert!(flow(&high).leaked_w < 0.6 * flow(&low).leaked_w);
}

#[test]
fn iters_surface_is_its_shapes() {
    // An ellipse's, by Ramanujan's perimeter, is within a few percent: the lean takes little.
    let (a, b) = (2.0_f64, 3.7_f64);
    let h = ((a - b) / (a + b)).powi(2);
    let round = PI * (a + b) * (1.0 + 3.0 * h / (10.0 + (4.0 - 3.0 * h).sqrt()));
    let ellipse = 2.0 * PI * 6.2 * round;
    let ours = ITER.surface_m2();
    println!("{ours} {ellipse}");
    assert!((ours / ellipse - 1.0).abs() < 0.05, "{ours} {ellipse}");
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
fn only_the_ions_fuse_and_only_the_electrons_shine() {
    let d = iter();
    let heat = Heat {
        electrons_kev: 6.0,
        ions_kev: 9.0,
        fast_j: 2.0e7,
    };
    let flow = d.flow(heat).unwrap();
    assert_eq!(flow.fusion_w, d.fusion_w(9.0).unwrap());
    assert_eq!(flow.radiated_w, d.radiated_w(6.0));
    assert!(flow.exchanged_w < 0.0, "the ions are the hotter");
    let [electrons, ions] = d.heat_capacities_j_kev();
    assert!((flow.thermal_j / (6.0 * electrons + 9.0 * ions) - 1.0).abs() < 1.0e-12);
    // The fast helium presses too.
    let more = d.mean_pressure_pa(heat) * 1.5 * d.volume_m3 - flow.thermal_j;
    assert!((more / 2.0e7 - 1.0).abs() < 1.0e-9);
}

#[test]
fn an_even_plasma_shares_heat_as_the_formula_says() {
    // No profiles, pure deuterium: 3 n (m_e/m_D)/τ_e, over the volume.
    let d = Discharge {
        temperature_peaking: 1.0,
        density_peaking: 1.0,
        fuel_peaking: 1.0,
        exchange_charge: 1.0,
        ..iter()
    };
    let by_hand =
        3.0 * 1.0e20 * 9.109_383_7e-31 / DEUTERON.mass_kg / electron_collision_s(1.0e20, 7.0)
            * JOULES_PER_KEV
            * 840.0;
    let ours = d.sharing(7.0).exchange_w_kev;
    assert!(
        (ours / by_hand - 1.0).abs() < 1.0e-6,
        "{ours:e} {by_hand:e}"
    );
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
        exchange_charge: 0.85,
        effective_charge: 1.5,
        pushed_a_m2: 0.0,
        temperature_peaking: 2.5,
        density_peaking: 1.3,
        fuel_peaking: 1.4,
        radiation_factor: 1.0,
        confinement_factor: 1.0,
        mode: Mode::High,
        core: Default::default(),
    };
    let steps = 10_000;
    let mean = (0..steps)
        .map(|k| discharge.pressure_at_pa(7.0, (f64::from(k) + 0.5) / f64::from(steps)))
        .sum::<f64>()
        / f64::from(steps);
    assert!((mean / discharge.mean_pressure_pa(7.0) - 1.0).abs() < 1.0e-4);
}

#[test]
fn a_crash_moves_heat_and_makes_none() {
    use crate::physics_utils::plasma::constants::CRASH_DEPTH;
    let d = sparc();
    let with = |flattened: f64| Discharge {
        core: Core {
            mixed: 0.5,
            flattened,
        },
        ..d
    };
    for flattened in [-0.5, 0.0, 0.5, 1.0] {
        let d = with(flattened);
        // The average temperature is still the average, and the heat what the profiles hold.
        let mean = d.volume_mean(|x| d.temperature_at_kev(7.3, x));
        assert!((mean / 7.3 - 1.0).abs() < 1.0e-3, "{mean}");
        let summed = 1.5 * d.volume_m3 * d.volume_mean(|x| d.pressure_at_pa(7.3, x));
        assert!((summed / d.thermal_j(7.3) - 1.0).abs() < 1.0e-3);
    }
    let flat = with(1.0);
    assert!(
        (flat.temperature_at_kev(7.3, 0.0) - flat.temperature_at_kev(7.3, 0.49)).abs() < 1.0e-9
    );
    // Rodriguez-Fernandez et al. (2020), §3: SPARC's fusion power varies by about 10% over one.
    let heat_j = d.thermal_j(7.3);
    let fusion = |d: Discharge| d.fusion_w(heat_j / d.thermal_j(1.0)).unwrap();
    let (before, after) = (with(-0.5 * CRASH_DEPTH), with(0.5 * CRASH_DEPTH));
    let varies = (fusion(before) - fusion(after)) / fusion(d);
    assert!((0.08..0.12).contains(&varies), "{varies}");
}

#[test]
fn no_core_is_so_steep_that_it_is_colder_than_nothing() {
    for mixed in [0.05, 0.3, 0.6, 0.8] {
        let usual = iter();
        let d = Discharge {
            core: Core {
                mixed,
                flattened: -usual.steepest(mixed),
            },
            ..usual
        };
        for step in 0..=1000 {
            let kev = d.temperature_at_kev(9.0, f64::from(step) * 1.0e-3);
            assert!(kev >= 0.0, "{mixed}: {kev}");
        }
        assert!(d.radiated_w(9.0).is_finite());
    }
    // What either machine mixes as it is run is not held back by it.
    assert!(iter().steepest(0.5) > 0.5);
    assert_eq!(iter().steepest(0.0), 0.0);
}

#[test]
fn a_dozen_places_sum_what_twenty_thousand_shells_do() {
    use crate::physics_utils::plasma::collisions::electron_collision_s;
    let even = |f: &dyn Fn(f64) -> f64| {
        let n = 20_000;
        (0..n)
            .map(|i| f((f64::from(i) + 0.5) / f64::from(n)))
            .sum::<f64>()
            / f64::from(n)
    };
    let reaction = Reaction::DeuteriumTritium;
    for (mixed, flattened) in [(0.0, 0.0), (0.2, 1.0), (0.35, 0.5)] {
        for kev in [3.0, 8.0, 18.0] {
            let d = Discharge {
                core: Core { mixed, flattened },
                ..sparc()
            };
            let fused = |x: f64| {
                d.fuel_density_at_m3(x).powi(2)
                    * reaction
                        .reactivity_m3_s(d.temperature_at_kev(kev, x))
                        .unwrap_or(0.0)
            };
            let shone =
                |x: f64| d.electron_density_at_m3(x).powi(2) * d.temperature_at_kev(kev, x).sqrt();
            let shared = |x: f64| {
                let electrons = (d.electron_density_at_m3(x), d.temperature_at_kev(kev, x));
                d.fuel_density_at_m3(x) * electrons.1
                    / electron_collision_s(electrons.0, electrons.1)
            };
            let along = |rho: f64| d.electron_density_at_m3(rho * rho);
            let close = |a: f64, b: f64, what: &str| {
                assert!(
                    (a / b - 1.0).abs() < 1.0e-3,
                    "{what} {mixed} {kev}: {a} {b}"
                );
            };
            close(d.volume_mean(fused), even(&fused), "fused");
            close(d.volume_mean(shone), even(&shone), "shone");
            close(d.volume_mean(shared), even(&shared), "shared");
            close(d.line_density_m3(), even(&along), "line");
        }
    }
}

#[test]
fn mixes_and_peaks_are_as_proved_of() {
    use crate::physics_utils::plasma::proved::holds;
    let mixed = |tritium_share: f64| Discharge {
        tritium_share,
        ..sparc()
    };
    let share = mixed(0.3).fusion_w(7.3).unwrap() / mixed(0.5).fusion_w(7.3).unwrap();
    holds("pairs", 0.25 * share);
    holds("overlap", Discharge::overlap(1.33, 2.5));
}
