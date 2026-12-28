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
            exchange_charge: f64::NAN,
            effective_charge: f64::NAN,
            pushed_a_m2: 0.0,
            temperature_peaking: 2.5,
            density_peaking: 1.33,
            fuel_peaking: 1.23,
            radiation_factor: 2.25,
            confinement_factor: 1.0,
            // Nor is this.
            mode: Mode::Low,
            core: Default::default(),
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
        heats_ions: 0.5,
        torque: Torque {
            beams_nm_w: 0.0,
            own_nm_w: 0.0,
        },
        edge: Edge::Kept(Mode::High),
        sawteeth: None,
        bursts: None,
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
    // Next to no current, or it would be warmed by it; and held all the same.
    life.discharge.machine.current_a = 1.0e3;
    life.discharge.confinement_factor = 1.0e6;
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
    let mut start = life.plasma_at(life.fuel_for(1.0e20), 9.0);
    // As much helium slowing down as gives up what is made.
    let (discharge, _, flow) = life.look(&start);
    start.fast_j = flow.charged_w * discharge.sharing(9.0).fast_s;
    let needed = discharge.heating_needed_w(9.0).unwrap();
    let after = |heating: f64| {
        let (end, ..) = life.advance(&start, heating, 0.1, 0.01);
        end.thermal_j() / start.thermal_j() - 1.0
    };
    // What burns and leaks meanwhile changes what is needed, but by little in so short a time.
    let held = after(needed).abs();
    assert!(after(needed + 5.0e7) > 20.0 * held);
    assert!(after(needed - 5.0e7) < -20.0 * held);
}

#[test]
fn electrons_and_ions_left_alone_come_to_one_temperature_and_lose_nothing_by_it() {
    let life = iter(1.0e20);
    let mut start = life.plasma_at(life.fuel_for(1.0e20), 8.0);
    let all = start.thermal_j();
    // The electrons at 12 keV, and the ions with what that leaves.
    start.electrons_j *= 1.5;
    start.ions_j = all - start.electrons_j;
    let apart = |p: &Plasma| {
        let (_, heat, _) = life.look(p);
        heat.electrons_kev - heat.ions_kev
    };
    let first = apart(&start);
    assert!(first > 5.0);
    let (_, _, flow) = life.look(&start);
    assert!(flow.exchanged_w > 0.0);
    // Its start is as steep as the flow says.
    let soon = life.shared(&start, 1.0e-4);
    assert!(near(
        start.electrons_j - soon.electrons_j,
        1.0e-4 * flow.exchanged_w,
        1.0e-3
    ));
    let mut later = start;
    for _ in 0..500 {
        later = life.shared(&later, 0.02);
    }
    assert!(apart(&later).abs() < 1.0e-6 * first, "{}", apart(&later));
    assert!(near(later.thermal_j(), all, 1.0e-12));
}

#[test]
fn helium_heats_the_plasma_only_as_it_slows() {
    // Fusing from the start, with nothing slowing down yet: what is made builds up, and is given later.
    let life = iter(1.0e20);
    let start = life.plasma_at(life.fuel_for(1.0e20), 10.0);
    let (discharge, heat, flow) = life.look(&start);
    let sharing = discharge.sharing(heat);
    assert_eq!(flow.from_helium_w(), 0.0);
    assert!((0.1..1.0).contains(&sharing.fast_s), "{}", sharing.fast_s);
    // Most of it to the electrons.
    assert!(
        (0.1..0.35).contains(&sharing.to_ions),
        "{}",
        sharing.to_ions
    );
    let mut plasma = start;
    let steps = (sharing.fast_s / 0.005).round() as usize;
    for _ in 0..steps {
        plasma = life.advance(&plasma, 0.0, 0.1, 0.005).0;
    }
    // After one such time `1 − 1/e` of what is made is being given.
    let (_, _, then) = life.look(&plasma);
    let given = then.from_helium_w() / then.charged_w;
    assert!((given - 0.632).abs() < 0.08, "{given}");
    // Energy is kept: what was made is held or was given.
    let quiet = life.shared(&plasma, 0.3);
    let total = |p: &Plasma| p.thermal_j() + p.fast_j;
    assert!(near(total(&quiet), total(&plasma), 1.0e-12));
}

#[test]
fn a_cold_dense_plasma_shares_its_heat_quicker_than_a_step_and_stays_sound() {
    // At 0.1 keV they share it in under a millisecond, and a step is twenty.
    let life = iter(1.0e21);
    let mut start = life.plasma_at(life.fuel_for(1.0e21), 0.1);
    start.electrons_j *= 3.0;
    let mut plasma = start;
    for _ in 0..50 {
        plasma = life.advance(&plasma, 2.0e7, 0.1, 0.02).0;
        let (_, heat, _) = life.look(&plasma);
        assert!(heat.ions_kev > 0.09 && heat.electrons_kev < 0.5, "{heat:?}");
        assert!(
            (heat.electrons_kev / heat.ions_kev - 1.0).abs() < 0.05,
            "{heat:?}"
        );
    }
}

#[test]
fn heating_the_ions_makes_them_the_hotter() {
    let mut life = iter(5.0e19);
    let start = life.plasma_at(life.fuel_for(5.0e19), 6.0);
    let mut after = |to_ions: f64| {
        life.heats_ions = to_ions;
        let (end, _) = run(&life, start, 5.0e7, 0.02, 50);
        let (_, heat, _) = life.look(&end);
        heat.ions_kev - heat.electrons_kev
    };
    assert!(after(1.0) > 0.0 && after(0.0) < 0.0);
}

#[test]
fn iter_turns_as_fast_as_predicted_and_a_pellet_slows_it() {
    // Chrystal et al. (2017): beams of 33 N m, 20 N m of its own at the edge; 10 krad/s there and 17 to 22 in the middle.
    let mut life = iter(7.0e19);
    life.torque = Torque {
        beams_nm_w: 33.0 / 5.0e7,
        own_nm_w: 20.0 / 1.2e8,
    };
    let start = life.plasma_at(life.fuel_for(7.0e19), 9.0);
    let (end, _) = run(&life, start, 5.0e7, 0.02, 1500);
    let turning = end.turning_rad_s(6.2);
    assert!((1.0e4..2.2e4).contains(&turning), "{turning}");
    // Steady: torque times time.
    let (_, _, flow) = life.look(&end);
    let torque = 33.0 + life.torque.own_nm_w * flow.leaked_w;
    assert!(near(end.spin_kg_m2_s, torque * flow.confinement_s, 0.1));
    // The same momentum in more mass.
    let mut short = end;
    short.contents = short.contents.times(0.9);
    let (fed, _) = life.fire(&short).expect("it is short");
    assert_eq!(fed.spin_kg_m2_s, short.spin_kg_m2_s);
    assert!(fed.turning_rad_s(6.2) < 0.95 * short.turning_rad_s(6.2));
    // Unpushed it slows down.
    life.torque.beams_nm_w = 0.0;
    life.torque.own_nm_w = 0.0;
    let (still, _) = run(&life, end, 5.0e7, 0.02, 1000);
    assert!(still.spin_kg_m2_s < 0.01 * end.spin_kg_m2_s);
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
    assert_eq!(end.thermal_j(), start.thermal_j());
    let more = now.electron_density_m3 / then.electron_density_m3;
    assert!(more > 1.05 && near(kev.ions_kev, was.ions_kev / more, 0.01));
    assert!(near(kev.electrons_kev, was.electrons_kev / more, 0.01));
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
    assert!(near(kev.ions_kev, hottest, 1.0e-9));
    let cool = life.plasma_at(life.fuel_for(7.0e19), 5.0);
    let (_, _, beyond) = life.advance(&cool, 0.0, 0.1, 0.01);
    assert!(!beyond);
}

#[test]
fn a_plasma_with_bursts_loses_no_nucleus_and_as_much_heat_as_one_without() {
    let smooth = iter(7.0e19);
    let mut bursting = iter(7.0e19);
    bursting.bursts = Some(Bursts {
        most_j: f64::INFINITY,
    });
    let start = smooth.plasma_at(smooth.fuel_for(7.0e19), 9.0);
    let (even, _) = run(&smooth, start, 5.0e7, 0.02, 500);
    let (mut plasma, mut tally, mut bursts, mut burst_j) = (start, Tally::default(), 0, 0.0);
    for _ in 0..500 {
        let (next, more) = run(&bursting, plasma, 5.0e7, 0.02, 1);
        plasma = next;
        tally = tally.plus(&more);
        if let Some((next, burst)) = bursting.burst(&plasma) {
            let taken = plasma.thermal_j() - next.thermal_j();
            assert!(near(taken, burst.heat_j, 1.0e-6));
            assert!(
                burst.count == 1
                    && next.due_j < 0.1 * burst.heat_j
                    && next.contents.fuel() < plasma.contents.fuel()
            );
            (plasma, bursts, burst_j) = (next, bursts + 1, burst_j + burst.heat_j);
        }
    }
    assert!((3..30).contains(&bursts), "{bursts}");
    let lost = plasma.contents.plus(&plasma.gas).plus(&tally.pumped);
    let put_in = start.contents.tritium + tally.shot.tritium - tally.spilt.tritium;
    assert!(near(lost.tritium + tally.fused, put_in, 1.0e-9));
    // Bursts carry three tenths of the leak, and what is held on the whole stays.
    let leaked_j = 10.0 * smooth.look(&even).2.leaked_w;
    assert!(
        (0.2..0.4).contains(&(burst_j / leaked_j)),
        "{}",
        burst_j / leaked_j
    );
    assert!(near(
        plasma.thermal_j() - 0.5 * plasma.due_j,
        even.thermal_j(),
        0.15
    ));
    // None in L-mode.
    let low = Plasma {
        mode: Mode::Low,
        due_j: 1.0e9,
        ..plasma
    };
    assert!(bursting.burst(&low).is_none());
    assert_eq!(bursting.crashed(&low, 3.0).core, Core::default());
}
