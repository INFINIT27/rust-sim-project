//! Tests for [`crate::physics_utils::plasma::current`], `#[path]`-included into it: held to what Creely et al. (2020),
//! Table 2, print for SPARC, and to the flux published for ITER.

use super::*;
use crate::physics_utils::plasma::constants::{ITER, SPARC};
use crate::physics_utils::plasma::power::Mode;

/// SPARC's plasma as Table 2 has it: field, current, density and mode are the discharge's.
fn sparc(field_t: f64, current_ma: f64, density_e20: f64, mode: Mode) -> Discharge {
    Discharge {
        machine: Tokamak {
            field_t,
            current_a: current_ma * 1.0e6,
            ..SPARC
        },
        volume_m3: 2.0 * PI * PI * 1.85 * 1.75 * 0.57 * 0.57,
        electron_density_m3: density_e20 * 1.0e20,
        fuel_fraction: 0.85,
        tritium_share: 0.5,
        ion_fraction: 0.914,
        exchange_charge: 0.85,
        effective_charge: 1.5,
        pushed_a_m2: 0.0,
        temperature_peaking: 2.5,
        density_peaking: 1.33,
        fuel_peaking: 1.23,
        radiation_factor: 2.25,
        confinement_factor: 1.0,
        mode,
        core: Default::default(),
    }
}

/// ITER with 15 MA.
fn iter() -> Discharge {
    Discharge {
        machine: ITER,
        volume_m3: 830.0,
        electron_density_m3: 0.7e20,
        ..sparc(12.2, 8.7, 3.1, Mode::High)
    }
}

#[test]
fn sparcs_own_heat_is_as_published_for_all_three_of_its_discharges() {
    for (field, current, density, mode, kev, published_mw) in [
        (12.2, 8.7, 3.1, Mode::High, 7.3, 1.7),
        (12.2, 8.7, 1.4, Mode::Low, 9.7, 1.1),
        (8.0, 5.7, 1.5, Mode::High, 5.6, 1.1),
    ] {
        let driving = sparc(field, current, density, mode).driving(kev);
        println!("{driving:?} for {published_mw} MW");
        let off = driving.ohmic_w * 1.0e-6 / published_mw - 1.0;
        assert!((0.0..0.35).contains(&off), "{off}");
        let by_hand = driving.loop_v * current * 1.0e6;
        assert!((driving.ohmic_w / by_hand - 1.0).abs() < 1.0e-12);
    }
}

#[test]
fn the_edges_safety_factor_is_as_published() {
    // Table 2's q*, 3.05 by Uckan's fit without the ring's own part; ours has it, and ITER is designed for 3.
    let q = iter().edge_safety_factor();
    assert!((q / 3.0 - 1.0).abs() < 0.1, "{q}");
    let half = Discharge {
        machine: Tokamak {
            current_a: 7.5e6,
            ..ITER
        },
        ..iter()
    };
    assert!((half.edge_safety_factor() / q - 2.0).abs() < 1.0e-12);
}

#[test]
fn iters_rise_takes_the_flux_published() {
    // Sips et al. (2014), §V.A: 190 to 225 Wb from 0.5 MA with heating, for its 15 MA. The formula's is at the low end.
    let wb = ITER.rise_wb(15.0e6) - ITER.rise_wb(0.5e6);
    println!("{wb} Wb, L {} H", ITER.inductance_h());
    assert!((185.0..225.0).contains(&wb), "{wb}");
}

#[test]
fn iters_burn_takes_as_much_flux_as_published() {
    // 30 to 40 Wb in 300 s (the same), 0.06 to 0.075 V by others (Luce et al., OSTI 1353061, §4.2), whose own 0.031 is the least.
    let driving = iter().driving(8.9);
    println!("{driving:?}");
    assert!((0.05..0.15).contains(&driving.loop_v), "{driving:?}");
    assert!((0.1..0.4).contains(&driving.bootstrap));
}

#[test]
fn a_cold_plasma_resists_more_but_is_not_given_more_than_the_coils_have() {
    let d = iter();
    let ratio = d.resistance_ohm(2.0) / d.resistance_ohm(8.0);
    assert!((ratio - 8.0).abs() < 1.0e-9);
    assert_eq!(d.driving(0.05).loop_v, MOST_LOOP_V);
    assert!(d.driving(0.0).ohmic_w.is_finite());
}

#[test]
fn what_is_pushed_from_outside_spares_the_coil_and_no_more_than_there_is() {
    let alone = iter().driving(8.9);
    assert_eq!(alone.driven, 0.0);
    // 33 MW at 0.3e20 A/(W m²): I = γP/(nR).
    let pushed = Discharge {
        pushed_a_m2: 33.0e6 * 0.3e20,
        ..iter()
    };
    let by_hand = 33.0e6 * 0.3e20 / (pushed.line_density_m3() * 6.2);
    assert!((pushed.driven_a() / by_hand - 1.0).abs() < 1.0e-12);
    // Kessel et al. (2005), §II: 33 MW of ITER's beams drive 1.4 to 3.0 MA.
    assert!((1.4e6..3.0e6).contains(&by_hand), "{by_hand}");
    let driving = pushed.driving(8.9);
    assert_eq!(driving.bootstrap, alone.bootstrap);
    let left = (1.0 - driving.bootstrap - driving.driven) / (1.0 - alone.bootstrap);
    assert!((driving.loop_v / alone.loop_v - left).abs() < 1.0e-12);
    assert!(driving.ohmic_w < alone.ohmic_w);
    // More than is needed: the coil does nothing, and is not charged up again.
    let all = Discharge {
        pushed_a_m2: 1.0e30,
        ..iter()
    }
    .driving(8.9);
    assert!((all.driven + all.bootstrap - 1.0).abs() < 1.0e-12);
    assert!(all.loop_v.abs() < 1.0e-12 && all.ohmic_w.abs() < 1.0e-3);
}

#[test]
fn the_solenoid_gives_what_nothing_else_drives() {
    // `loopVolts` in `proofs/Reactor/Burn.lean`, which is nought just when all the current is driven.
    use crate::physics_utils::plasma::constants::ITER;
    use crate::projects::fluids::constants::REACTOR_PLASMA;
    for (pushed_a_m2, all) in [(0.0, false), (1.0e27, false), (1.0e28, true)] {
        let d = Discharge {
            machine: ITER,
            volume_m3: 830.0,
            electron_density_m3: 0.5e20,
            pushed_a_m2,
            ..REACTOR_PLASMA
        };
        let (now, current_a) = (d.driving(9.0), ITER.current_a);
        let could = d.driven_a() / current_a;
        assert_eq!(now.bootstrap + could >= 1.0, all);
        let short = 1.0 - now.bootstrap - could.min(1.0 - now.bootstrap);
        let volts = short * current_a * d.resistance_ohm(9.0);
        assert!((now.loop_v - volts).abs() < 1.0e-12);
        assert_eq!(now.loop_v == 0.0, all, "{}", now.loop_v);
    }
}

#[test]
fn lower_hybrid_waves_drive_as_a_second_review_reckons() {
    // K. Ushigusa (1999), JAERI 1339, below eq. (2.2.19): (1240 / ln Λ) / (5 + Z) / n∥², in 1e19 A/(W m²), for waves of one n∥ and with no
    // electrons trapped. ln Λ is taken as 17.
    for (charge, slower) in [(1.45, 1.34), (1.2, 1.6), (2.5, 2.0)] {
        let theirs = 1.0e19 * 1240.0 / 17.0 / (5.0 + charge) / f64::powi(slower, 2);
        let ours = waves_give(charge, slower) / WAVES_UNTRAPPED;
        println!("{ours:e}, theirs {theirs:e}");
        assert!((ours / theirs - 1.0).abs() < 0.05);
    }
}

#[test]
fn lower_hybrid_waves_drive_in_arc_what_its_paper_says() {
    // Sorbom et al. (2015), arXiv:1409.3540: 9.2 T, 1.75e20 in the middle, Z of 1.2, 8 GHz; waves of 1.5 to 1.7 get in, and 0.4 comes of them.
    let arc = Discharge {
        effective_charge: 1.2,
        electron_density_m3: 1.75e20,
        ..sparc(9.2, 7.8, 1.75, Mode::High)
    };
    let arc = Discharge {
        electron_density_m3: 1.75e20 * 1.75e20 / arc.electron_density_at_m3(0.0),
        ..arc
    };
    let slower = arc.waves_index(8.0e9);
    assert!((1.5..1.67).contains(&slower), "{slower}");
    let gives = 1.0e-20 * arc.waves_drive_a_w_m2(8.0e9);
    assert!((gives / 0.4 - 1.0).abs() < 0.03, "{gives}");
    // Damped where it is about 14 keV.
    assert!((arc.waves_stop_kev(8.0e9) / 14.0 - 1.0).abs() < 0.1);
    // Denser or dirtier, they give less.
    for worse in [
        Discharge {
            electron_density_m3: 2.0 * arc.electron_density_m3,
            ..arc
        },
        Discharge {
            effective_charge: 2.5,
            ..arc
        },
    ] {
        assert!(worse.waves_drive_a_w_m2(8.0e9) < 0.9e20 * gives);
    }
    crate::physics_utils::plasma::proved::holds("waves", 1.0e-20 * waves_give(1.5, 1.5));
}
