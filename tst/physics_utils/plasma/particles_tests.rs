//! Tests for [`crate::physics_utils::plasma::particles`].
//!
//! Compiled into `src/physics_utils/plasma/particles.rs` via `#[path]`.
//!
//! Nothing may be lost count of: what is in the plasma is what was, and went in, less what burned and
//! was pumped or is in the divertor. And the flows that hold Vitela (2004)'s ITER steady are held to the limits he gives.

use super::*;
use crate::physics_utils::plasma::constants::{ITER, JOULES_PER_KEV};
use crate::physics_utils::relativity::constants::SPEED_OF_LIGHT_M_S;

/// ITER at `wanted_m3`, given pellets of `92 mm³`, half tritium, and no gas.
fn iter(wanted_m3: f64) -> Lifecycle {
    Lifecycle {
        discharge: Discharge {
            machine: ITER,
            volume_m3: 840.0,
            // Not read: made nonsense so that it shows if it is.
            electron_density_m3: f64::NAN,
            fuel_fraction: f64::NAN,
            tritium_share: f64::NAN,
            ion_fraction: f64::NAN,
            effective_charge: f64::NAN,
            temperature_peaking: 2.5,
            density_peaking: 1.33,
            fuel_peaking: 1.23,
            radiation_factor: 2.25,
            confinement_factor: 1.0,
            ohmic_w: 0.0,
        },
        impurities: Impurities {
            electron_share: 0.03,
            charge: 8.0,
            traces_charge: 0.17,
        },
        supply: Supply {
            wanted_m3,
            pellet: Pellet {
                volume_m3: 92.0e-9,
                tritium_share: 0.5,
            },
            most_per_s: 50.0,
            gas_per_s: 0.0,
        },
        exhaust: Exhaust {
            speed_m3_s: 50.0,
            usual_m3_s: 50.0,
            volume_m3: 60.0,
        },
    }
}

/// `plasma` after `steps` of `step_s`, a pellet shot whenever it wants one, and all that went in and out.
fn run(
    life: &Lifecycle,
    mut plasma: Plasma,
    heating_w: f64,
    step_s: f64,
    steps: usize,
) -> (Plasma, Tally) {
    let mut tally = Tally::default();
    for _ in 0..steps {
        if let Some((next, more)) = life.fire(&plasma) {
            plasma = next;
            tally = tally.plus(&more);
        }
        let (next, more, _) = life.advance(&plasma, heating_w, 0.1, step_s);
        plasma = next;
        tally = tally.plus(&more);
    }
    (plasma, tally)
}

fn near(a: f64, b: f64, share: f64) -> bool {
    (a - b).abs() <= share * b.abs()
}

#[test]
fn every_nucleus_is_accounted_for() {
    let mut life = iter(7.0e19);
    life.supply.pellet.tritium_share = 0.4;
    life.supply.gas_per_s = 3.0e22;
    let start = life.plasma_at(life.fuel_for(2.0e19), 3.0);
    let (end, tally) = run(&life, start, 5.0e7, 0.02, 1500);
    let (was, is) = (start.contents, end.contents);
    assert!(tally.fused > 0.01 * is.fuel(), "it burned");
    assert!(tally.shot.fuel() > 5.0 * life.supply.pellet.atoms());
    // All there is out of the plasma: in the tube, in the divertor, in the pumps.
    let out = tally.spilt.plus(&end.gas).plus(&tally.pumped);
    let deuterium =
        was.deuterium + tally.shot.deuterium + tally.puffed - tally.fused - out.deuterium;
    let tritium = was.tritium + tally.shot.tritium - tally.fused - out.tritium;
    assert!(near(is.deuterium, deuterium, 1.0e-9));
    assert!(near(is.tritium, tritium, 1.0e-9));
    assert!(near(is.helium, tally.fused - out.helium, 1.0e-9));
    // And every gram: what is nowhere left as neutrons or as energy.
    let kg = |c: Contents| c.masses_kg().iter().sum::<f64>();
    let puffed = Contents::mixed(tally.puffed, 0.0);
    let gone = kg(was) + kg(tally.shot) + kg(puffed) - kg(is) - kg(out);
    let neutrons = tally.fused * NEUTRON.mass_kg;
    assert!(near(gone, neutrons + tally.mass_to_energy_kg(), 1.0e-5));
}

#[test]
fn the_mass_a_reaction_loses_is_the_energy_it_gives() {
    // 17.6 MeV, from the masses alone.
    let energy_j = mass_lost_kg() * SPEED_OF_LIGHT_M_S.powi(2);
    assert!(near(
        energy_j,
        Reaction::DeuteriumTritium.energy_j(),
        1.0e-3
    ));
    assert!(near(energy_j, 17_589.0 * JOULES_PER_KEV, 1.0e-3));
}

/// Vitela (2004), §2: `1.01e20` electrons, `837 m³`, the density even and the temperature as
/// `(1 − r²)^1.85` from `23.3 keV` (his electrons' and ions' mean), beryllium and argon, and nine alphas in ten
/// kept. His radiation is the bremsstrahlung alone.
fn vitela() -> (Lifecycle, f64) {
    let mut life = iter(1.01e20);
    life.discharge.volume_m3 = 837.0;
    life.discharge.temperature_peaking = 2.85;
    life.discharge.density_peaking = 1.0;
    life.discharge.fuel_peaking = 1.0;
    life.discharge.radiation_factor = 1.0;
    let (beryllium, argon) = (0.02, 0.0012);
    let share = 4.0 * beryllium + 17.0 * argon;
    life.impurities = Impurities {
        electron_share: share,
        charge: share / (beryllium + argon),
        traces_charge: 16.0 * beryllium + 289.0 * argon - share * share / (beryllium + argon),
    };
    (life, 23.3 / 2.85)
}

#[test]
fn vitelas_iter_is_steady_within_the_limits_he_gives_it() {
    // His nominal helium is `4.5%` of the electrons, and he can blow helium in as well as fuel: eq. (6) says up
    // to `5.7e20` and `2.3e22` a second, which "contain" what holds it steady. So must ours.
    let (life, kev) = vitela();
    let electrons = 1.01e20 * 837.0;
    let helium = 0.045 * electrons;
    let fuel = electrons * (1.0 - life.impurities.electron_share) - 2.0 * helium;
    let contents = Contents {
        deuterium: 0.5 * fuel,
        tritium: 0.5 * fuel,
        helium,
    };
    let (discharge, _, flow) = life.look(&life.plasma_at(contents, kev));
    // The makeup is his: Z_eff from his list.
    let charges = 1.0 - 0.02 * 4.0 - 0.0012 * 17.0 - 2.0 * 0.045;
    let z = charges + 4.0 * 0.045 + 16.0 * 0.02 + 289.0 * 0.0012;
    assert!(near(discharge.effective_charge, z, 1.0e-9));
    let helium_s = 4.5 * flow.confinement_s;
    let fused = flow.fusion_w / Reaction::DeuteriumTritium.energy_j();
    let blown_in = helium / helium_s - 0.9 * fused;
    let fuelled = fuel / (0.6 * helium_s) + 2.0 * fused;
    assert!((0.0..5.7e20).contains(&blown_in), "{blown_in:e}");
    assert!((0.0..2.3e22).contains(&fuelled), "{fuelled:e}");
    println!(
        "helium in {blown_in:e}, fuel in {fuelled:e}, tau {}",
        flow.confinement_s
    );
}

#[test]
fn a_cold_plasma_left_alone_drains_at_the_rate_it_should() {
    // Too cold to fuse, and its heat stays so long that the longest hold rules. No pellets.
    let mut life = iter(7.0e19);
    let mut contents = life.fuel_for(7.0e19);
    contents.helium = 0.05 * contents.deuterium;
    life.supply.pellet.volume_m3 = 0.0;
    let start = life.plasma_at(contents, 0.1);
    let (end, tally) = run(&life, start, 0.0, 0.05, 400);
    let after = |hold_s: f64| (-20.0 / hold_s).exp();
    let helium_s = 4.5 * LONGEST_HEAT_HOLD_S;
    let left = |now: f64, then: f64| now / then;
    let (is, was) = (end.contents, start.contents);
    assert!(near(
        left(is.deuterium, was.deuterium),
        after(0.6 * helium_s),
        1.0e-6
    ));
    assert!(near(left(is.helium, was.helium), after(helium_s), 1.0e-6));
    assert_eq!(tally.shot, Contents::default());
    // Pumped half as hard, more comes back; not at all, everything does.
    life.exhaust.speed_m3_s = 25.0;
    let (end, _) = run(&life, start, 0.0, 0.05, 400);
    let slower = after((1.0 + 2.0 * 3.5) * LONGEST_HEAT_HOLD_S);
    assert!(near(left(end.contents.helium, was.helium), slower, 1.0e-6));
    life.exhaust.speed_m3_s = 0.0;
    let (end, tally) = run(&life, start, 0.0, 0.05, 400);
    assert!(near(end.contents.fuel(), was.fuel(), 1.0e-9));
    assert_eq!(tally.pumped, Contents::default());
}

#[test]
fn once_too_thin_to_be_a_plasma_the_rest_stays() {
    let life = iter(7.0e19);
    let start = life.plasma_at(life.fuel_for(0.9 * THINNEST_M3), 1.0);
    let (end, _) = run(&life, start, 0.0, 0.02, 100);
    assert!(near(end.contents.fuel(), start.contents.fuel(), 1.0e-6));
}

#[test]
fn heating_holds_the_heat_and_less_or_more_moves_it() {
    let life = iter(1.0e20);
    let start = life.plasma_at(life.fuel_for(1.0e20), 9.0);
    let (discharge, ..) = life.look(&start);
    let needed = discharge.heating_needed_w(9.0).unwrap();
    let after = |heating: f64| {
        let (end, ..) = life.advance(&start, heating, 0.1, 0.01);
        end.thermal_j / start.thermal_j - 1.0
    };
    // What burns and leaks meanwhile changes what is needed, but by little in so short a time.
    let held = after(needed).abs();
    assert!(after(needed + 5.0e7) > 20.0 * held);
    assert!(after(needed - 5.0e7) < -20.0 * held);
}

#[test]
fn a_pellet_cools_what_is_there_and_is_shot_only_when_it_is_wanted() {
    // The same heat, shared out.
    let life = iter(8.0e19);
    let brought = life.electrons(&Contents::mixed(0.9 * life.supply.pellet.atoms(), 0.5));
    let full = 8.0e19 * 840.0;
    let short = |electrons: f64| {
        let contents = life.fuel_for((full - electrons) / 840.0);
        life.plasma_at(contents, 5.0)
    };
    let start = short(0.51 * brought);
    let (end, tally) = life.fire(&start).expect("half a pellet short");
    let ((then, was, _), (now, kev, _)) = (life.look(&start), life.look(&end));
    assert_eq!(end.thermal_j, start.thermal_j);
    let more = now.electron_density_m3 / then.electron_density_m3;
    assert!(more > 1.05 && near(kev, was / more, 0.01), "{kev} {was}");
    assert!(near(tally.spilt.fuel(), 0.1 * tally.shot.fuel(), 1.0e-9));
    assert_eq!(life.fire(&short(0.49 * brought)), None);
    // Nor into nothing.
    assert_eq!(
        life.fire(&life.plasma_at(life.fuel_for(0.9 * THINNEST_M3), 1.0)),
        None
    );
}

#[test]
fn four_pellets_a_second_are_vitelas_most() {
    // US ITER's largest and usual rate (fact sheet, September 2025), against his eq. (6): 2.3e22 a second.
    let shot = 4.0 * iter(7.0e19).supply.pellet.atoms();
    assert!(near(shot, 2.3e22, 0.05), "{shot:e}");
}

#[test]
fn the_gas_under_the_divertor_presses_as_it_is_blown_in_and_pumped() {
    // 100 Pa m³/s into a dead plasma, all of it straight to pumps of 50 m³/s: 2 Pa, after some V/S.
    let mut life = iter(7.0e19);
    life.supply.pellet.volume_m3 = 0.0;
    life.supply.gas_per_s = gas_atoms_per_s(100.0);
    let start = life.plasma_at(life.fuel_for(0.5 * THINNEST_M3), 0.1);
    let (end, tally) = run(&life, start, 0.0, 0.02, 1000);
    let pressure = life.exhaust.pressure_pa(&end.gas);
    assert!(near(pressure, 2.0, 1.0e-6), "{pressure}");
    assert!(near(tally.puffed, 20.0 * life.supply.gas_per_s, 1.0e-9));
    // US ITER's fact sheet gives the pellets' flow the same way: 111 Pa m³/s at most.
    let most = gas_atoms_per_s(111.0) / life_pellet_atoms();
    assert!((10.0..12.0).contains(&most), "{most}");
}

/// Atoms in a pellet of `92 mm³`.
fn life_pellet_atoms() -> f64 {
    iter(7.0e19).supply.pellet.atoms()
}

#[test]
fn one_fuel_alone_makes_no_helium() {
    let mut life = iter(7.0e19);
    life.supply.pellet.tritium_share = 0.0;
    let start = life.plasma_at(life.fuel_for(7.0e19), 5.0);
    let (end, tally) = run(&life, start, 5.0e7, 0.02, 200);
    assert_eq!((tally.fused, end.contents.helium), (0.0, 0.0));
    assert_eq!(end.contents.tritium, 0.0);
}

#[test]
fn the_heat_stays_where_fusion_is_known_and_says_when_it_would_not() {
    let life = iter(7.0e19);
    let hottest = life.hottest_kev();
    let start = life.plasma_at(life.fuel_for(7.0e19), hottest);
    let (end, _, beyond) = life.advance(&start, 1.0e10, 0.1, 0.01);
    assert!(beyond);
    let (_, kev, _) = life.look(&end);
    assert!(near(kev, hottest, 1.0e-9));
    let cool = life.plasma_at(life.fuel_for(7.0e19), 5.0);
    let (_, _, beyond) = life.advance(&cool, 0.0, 0.1, 0.01);
    assert!(!beyond);
}
