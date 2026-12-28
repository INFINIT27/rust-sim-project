//! Tests for [`crate::projects::fluids::reactor_parts`], `#[path]`-included into it: where the machine's parts are
//! in the cut through its model, and how hot and hard pressed they are.

use super::*;
use crate::fluid::gas_mesh::read_model;
use crate::physics_utils::plasma::disruption::Limit;
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::projects::fluids::gas::models_dir;
use crate::projects::fluids::reactor::hold;
use std::sync::OnceLock;

/// The cut through the shipped model: made once, as reading it takes a while.
fn cut() -> &'static VesselCut {
    static CUT: OnceLock<VesselCut> = OnceLock::new();
    CUT.get_or_init(|| {
        let path = models_dir().join("reactor.obj");
        VesselCut::new(&read_model(&path.to_string_lossy()).unwrap())
    })
}

/// `machine` as shipped after `time_s`, and what it does to its parts.
fn run(machine: ReactorMachine, time_s: f64) -> (Loads, Burn, HeldPlasma) {
    let settings = ReactorSettings::default().with_machine(machine);
    let volume = Equilibrium::new(machine.tokamak(), 0.0)
        .unwrap()
        .volume_m3();
    let life = settings.lifecycle(volume);
    let mut burn = Burn::new(&life, 0.5, 5.0).unwrap();
    burn.advance(&life, settings.heating_mw * 1.0e6, time_s);
    let held = hold(&burn.discharge, burn.heat).unwrap();
    (loads(&settings, &held, &life, &burn), burn, held)
}

#[test]
fn every_part_is_where_it_is_modelled() {
    let cut = cut();
    for (r, z, part) in [
        (0.7, 0.0, Part::Solenoid),
        (1.75, 1.0, Part::Solenoid),
        (2.7, 0.0, Part::ToroidalCoil),
        (10.5, 1.5, Part::ToroidalCoil),
        // Its outer leg is behind a port, at the middle's height.
        (10.75, 0.5, Part::Other),
        (3.28, 0.0, Part::Vessel),
        (3.85, 1.5, Part::Blanket),
        (4.07, 1.5, Part::FirstWall),
        (4.2, 7.75, Part::PoloidalCoil),
        (12.0, -2.4, Part::PoloidalCoil),
        (5.2, -4.75, Part::Divertor),
        (4.52, -4.6, Part::Target),
        (6.5, -5.2, Part::Pump),
        (10.0, -5.6, Part::Pump),
        (3.73, -0.8, Part::Other),
    ] {
        assert_eq!(cut.at(r, z), Some(part), "at ({r}, {z})");
    }
    // Nothing where the plasma is, nor beyond the edge of the picture.
    let plasma = Equilibrium::new(ITER, 0.0).unwrap();
    for row in 0..cut.high {
        for column in 0..cut.wide {
            let (r, z) = VesselCut::place_m(column, row);
            if plasma.contains(r, z) {
                assert_eq!(cut.at(r, z), None, "in the plasma at ({r}, {z})");
            }
        }
    }
    assert_eq!(cut.at(-1.0, 0.0), None);
    assert_eq!(cut.at(99.0, 0.0), None);
}

#[test]
fn iters_parts_are_as_loaded_and_as_hot_as_they_were_designed_for() {
    let (loads, burn, _) = run(ReactorMachine::Iter, 150.0);
    println!("iter loads {loads:?}");
    // Four fifths of the power, over a torus with an ellipse's section: 4π²·6.2·2·√((1 + 1.7²)/2) = 684 m².
    let ellipse = 0.8 * burn.flow.fusion_w / 684.0;
    assert!((loads.neutrons_w_m2 / ellipse - 1.0).abs() < 0.1);
    assert!((loads.target_w_m2 / 10.0e6 - 1.0).abs() < 0.1);
    let hot = |part| loads.state(part).temperature_c.unwrap();
    assert!((100.0..150.0).contains(&hot(Part::Blanket)));
    assert!(hot(Part::FirstWall) > hot(Part::Blanket));
    assert!((800.0..1500.0).contains(&hot(Part::Target)));
    assert!((hot(Part::Solenoid) + 268.65).abs() < 1e-9);
    // 5.3 T at 6.2 m is 10.5 T at the coil's face, 3.12 m out: 44 MPa.
    let push = |part| loads.state(part).pressure_pa.unwrap();
    assert!((push(Part::ToroidalCoil) / 44.1e6 - 1.0).abs() < 0.01);
    assert!(push(Part::Solenoid) > push(Part::ToroidalCoil));
    assert!((1.0..10.0).contains(&push(Part::Pump)));
    assert_eq!(loads.state(Part::Other), PartState::default());
    assert!(burn.flow.fusion_w > 4.0e8);
}

#[test]
fn sparcs_plates_go_on_warming_and_what_is_not_known_of_it_is_not_said() {
    let (shot, ..) = run(ReactorMachine::Sparc, 10.0);
    let (long, ..) = run(ReactorMachine::Sparc, 90.0);
    println!("sparc loads {shot:?}");
    let plates = |loads: &Loads| loads.state(Part::Target).temperature_c.unwrap();
    // They bear a shot, and three times the warming in nine times as long, give or take the power.
    assert!(
        (200.0..1500.0).contains(&plates(&shot)),
        "{}",
        plates(&shot)
    );
    let ratio = (plates(&long) - 100.0) / (plates(&shot) - 100.0);
    assert!((2.0..4.5).contains(&ratio), "{ratio}");
    for part in [Part::Blanket, Part::Vessel, Part::Divertor] {
        assert_eq!(shot.state(part), PartState::default(), "{part:?}");
    }
    assert_eq!(shot.state(Part::Solenoid).pressure_pa, None);
    assert!(shot.state(Part::ToroidalCoil).pressure_pa.unwrap() > 1.6e8);
}

#[test]
fn each_danger_is_critical_only_once_it_is_one_and_the_worst_is_first() {
    let (calm, burn, held) = run(ReactorMachine::Iter, 60.0);
    let as_run = ReactorSettings::default().with_machine(ReactorMachine::Iter);
    let told = |settings: &ReactorSettings, held: &HeldPlasma, burn: &Burn, loads: &Loads| {
        let all = criticals(settings, held, burn, loads);
        all.into_iter().map(|c| c.cause).collect::<Vec<_>>()
    };
    assert_eq!(told(&as_run, &held, &burn, &calm), [""; 0]);

    // The wall and the plates melt, and each says so; the plates' heat is said too, last.
    let mut melting = calm.clone();
    melting.target_w_m2 = 30.0e6;
    for part in [Part::FirstWall, Part::Target] {
        let k = Part::NAMED.iter().position(|&p| p == part).unwrap();
        melting.states[k].temperature_c = Some(3500.0);
    }
    let said = told(&as_run, &held, &burn, &melting);
    assert_eq!(
        said,
        [
            "temperature melts the inner wall",
            "temperature melts the divertor's plates",
            "too much heat on the divertor's plates"
        ]
    );

    // The coils' steel yields at √1.5 times the field they are made for, and not a little under.
    let mut strong = as_run.clone();
    // (That they quench first is another test's.)
    strong.field_t = 5.3 * 1.49_f64.sqrt();
    assert_eq!(told(&strong, &held, &burn, &calm), [""; 0]);
    strong.field_t = 5.3 * 1.51_f64.sqrt();
    let all = criticals(&strong, &held, &burn, &calm);
    assert!(all[0].cause.contains("structural stress"), "{all:?}");
    assert!(all[0].detail.contains("1007 MPa"), "{all:?}");
    let sparc = ReactorSettings {
        field_t: 16.0,
        ..ReactorSettings::default().with_machine(ReactorMachine::Sparc)
    };
    let all = criticals(&sparc, &held, &burn, &calm);
    assert!(
        all.iter().any(|c| c.detail.contains("not known")),
        "{all:?}"
    );

    // A limit of the plasma's, till it is lost to it; then that it was.
    let kinked = HeldPlasma { q95: 1.6, ..held };
    let said = told(&as_run, &kinked, &burn, &calm);
    assert_eq!(said, [Limit::Kink.threatens()]);
    let mut lost = burn;
    lost.watch(Some(Limit::Kink), 2.0);
    let said = told(&as_run, &kinked, &lost, &calm);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("the plasma disrupted"));
}

#[test]
fn a_legs_heat_is_most_where_it_strikes() {
    assert_eq!(struck(0.0, 1.0), 1.0);
    assert!(struck(0.1, 1.0) > struck(0.2, 1.0) && struck(1.0, 1.0) < 1e-6);
    assert!((struck(0.1, 1.0) - struck(0.03, 0.3)).abs() < 1e-12);
}

#[test]
fn a_plasma_let_go_at_the_end_of_its_pulse_is_not_critical() {
    let settings = ReactorSettings::default().with_machine(ReactorMachine::Iter);
    let volume = 782.0;
    let life = settings.lifecycle(volume);
    let mut burn = Burn::new(&life, 0.3, 1.0).unwrap();
    let held = crate::projects::fluids::reactor::hold(&burn.discharge, burn.heat).unwrap();
    burn.let_go();
    let loads = loads(&settings, &held, &life, &burn);
    assert_eq!(criticals(&settings, &held, &burn, &loads), []);
}

#[test]
fn a_burst_left_to_itself_melts_the_plates_and_a_controlled_one_does_not() {
    use crate::projects::fluids::reactor::BurstChoice;
    // What ITER's plates are to bear, and three times that, which melts them in places: Lang et al. (2013), §1.
    let hot =
        |j_m2: f64| soaking_surface_c(j_m2 / REACTOR_BURST_LASTS_S, 1000.0, REACTOR_BURST_LASTS_S);
    assert!(hot(0.5e6) < REACTOR_TUNGSTEN_MELTS_C && hot(1.5e6) > REACTOR_TUNGSTEN_MELTS_C);
    assert!((burst_j_m2(ReactorMachine::Iter, 0.66e6) / 0.5e6 - 1.0).abs() < 1.0e-9);
    for machine in ReactorMachine::ALL {
        for (bursts, melts) in [
            (BurstChoice::Controlled, false),
            (BurstChoice::Natural, true),
        ] {
            let settings = ReactorSettings {
                bursts,
                sawteeth: false,
                edge: crate::projects::fluids::reactor::EdgeChoice::High,
                ..ReactorSettings::default().with_machine(machine)
            };
            let volume = Equilibrium::new(machine.tokamak(), 0.0)
                .unwrap()
                .volume_m3();
            let life = settings.lifecycle(volume);
            let mut burn = Burn::new(&life, 0.9, 7.0).unwrap();
            burn.advance(&life, settings.heating_mw * 1.0e6, 8.0);
            let held = hold(&burn.discharge, burn.heat).unwrap();
            let loads = loads(&settings, &held, &life, &burn);
            assert!(loads.burst.is_some(), "{machine:?} {bursts:?}");
            let told = criticals(&settings, &held, &burn, &loads)
                .iter()
                .any(|c| c.cause.contains("bursts"));
            assert_eq!(told, melts, "{machine:?} {bursts:?} {:?}", loads.burst);
        }
    }
}

/// `settings` for 60 s at full current, and what it does to the machine.
fn run_by(settings: &ReactorSettings) -> (Loads, Burn, HeldPlasma) {
    let volume = 782.0;
    let life = settings.lifecycle(volume);
    let mut burn = Burn::new(&life, 0.5, 5.0).unwrap();
    burn.advance(&life, settings.heating_mw * 1.0e6, 60.0);
    let held = hold(&burn.discharge, burn.heat).unwrap();
    (loads(settings, &held, &life, &burn), burn, held)
}

#[test]
fn iters_coils_quench_before_their_steel_yields_and_the_plasma_is_lost() {
    let at = |field_t: f64| ReactorSettings {
        field_t,
        ..ReactorSettings::default().with_machine(ReactorMachine::Iter)
    };
    let (calm, burn, _) = run_by(&at(5.3));
    assert!((calm.coil_margin_k.unwrap() - 0.8).abs() < 0.03);
    assert_eq!(machine_failed(&at(5.3), &calm), None);
    assert_eq!(harms(&burn, &calm), []);
    let strong = at(5.8);
    let (loads, mut burn, held) = run_by(&strong);
    assert_eq!(machine_failed(&strong, &loads), Some(Limit::Quench));
    let said = criticals(&strong, &held, &burn, &loads);
    assert_eq!(said[0].cause, Limit::Quench.threatens());
    // Only once the plasma is lost to it is the coil taken to have been warmed.
    assert_eq!(harms(&burn, &loads), []);
    burn.watch(Some(Limit::Quench), 2.0);
    assert_eq!(harms(&burn, &loads), [Harm::Quenched]);
    assert_eq!(
        machine_failed(&at(7.0), &run_by(&at(7.0)).0),
        Some(Limit::Steel)
    );
}

#[test]
fn a_wall_that_melts_ends_the_plasma_and_stays_harmed() {
    let (mut loads, burn, _) = run(ReactorMachine::Iter, 60.0);
    let settings = ReactorSettings::default().with_machine(ReactorMachine::Iter);
    loads.states[0].temperature_c = Some(3500.0);
    assert_eq!(machine_failed(&settings, &loads), Some(Limit::Melt));
    assert_eq!(harms(&burn, &loads), [Harm::Wall]);
    // SPARC's tiles soak its heat up, and last out a pulse and its rise.
    let (sparc, ..) = run(ReactorMachine::Sparc, 45.0);
    assert!(!melts(&sparc, Part::Target) && !melts(&sparc, Part::FirstWall));
    assert_eq!(sparc.coil_margin_k, None);
}

#[test]
fn a_disruptions_heat_strikes_the_wall_and_soaks_in() {
    for machine in ReactorMachine::ALL {
        let settings = ReactorSettings::default().with_machine(machine);
        let volume = Equilibrium::new(machine.tokamak(), 0.0)
            .unwrap()
            .volume_m3();
        let life = settings.lifecycle(volume);
        let mut burn = Burn::new(&life, 1.0, 8.0).unwrap();
        let held = hold(&burn.discharge, burn.heat).unwrap();
        burn.watch(Some(Limit::Kink), 2.0);
        let mut wall = |span_s: f64| {
            burn.advance(&life, 0.0, span_s);
            loads(&settings, &held, &life, &burn)
                .state(Part::FirstWall)
                .temperature_c
                .unwrap()
        };
        let thermal_s = burn_quench_s(machine);
        let before = wall(0.0);
        let struck = wall(thermal_s);
        let after = wall(1.0);
        println!("{machine:?}: {before:.0}, {struck:.0}, {after:.0} C");
        assert!(struck > before + 200.0, "{before} to {struck}");
        assert!(after < before + 0.05 * (struck - before), "{after}");
    }
}

/// How long the heat of `machine`'s plasma takes to go.
fn burn_quench_s(machine: ReactorMachine) -> f64 {
    crate::physics_utils::plasma::constants::THERMAL_QUENCH_S_M * machine.tokamak().minor_radius_m
}

/// The least distance between the pieces of two outlines; nought if they cross.
fn apart_m(a: &[[(f64, f64); 2]], b: &[[(f64, f64); 2]]) -> f64 {
    let off = |p: (f64, f64), [u, v]: [(f64, f64); 2]| {
        let along = (v.0 - u.0, v.1 - u.1);
        let long = along.0 * along.0 + along.1 * along.1;
        let t = ((p.0 - u.0) * along.0 + (p.1 - u.1) * along.1) / long.max(1.0e-12);
        let t = t.clamp(0.0, 1.0);
        (p.0 - u.0 - t * along.0).hypot(p.1 - u.1 - t * along.1)
    };
    let side = |p: (f64, f64), [u, v]: [(f64, f64); 2]| {
        (v.0 - u.0) * (p.1 - u.1) - (v.1 - u.1) * (p.0 - u.0)
    };
    let mut least = f64::INFINITY;
    for &s in a {
        for &t in b {
            let crossed =
                side(s[0], t) * side(s[1], t) < 0.0 && side(t[0], s) * side(t[1], s) < 0.0;
            if crossed {
                return 0.0;
            }
            least = least
                .min(off(s[0], t))
                .min(off(s[1], t))
                .min(off(t[0], s))
                .min(off(t[1], s));
        }
    }
    least
}

/// Of the shells of `file` cut at `degrees`, those wanted: whether each is held by the vessel, through whatever it touches.
fn held_by_the_vessel(file: &str, degrees: f64, without: &str) -> Vec<(String, f64, f64, bool)> {
    let model = read_model(&models_dir().join(file).to_string_lossy()).unwrap();
    let all = outlines(&model, &shells(&model), degrees);
    let name = |material: u16| model.materials[material as usize].name.as_str();
    let mut held: Vec<bool> = all.iter().map(|o| name(o.0) == "vessel_steel").collect();
    let mut new: Vec<usize> = (0..all.len()).filter(|&k| held[k]).collect();
    while let Some(k) = new.pop() {
        for (j, other) in all.iter().enumerate() {
            let is_part = matches!(
                name(other.0),
                "tungsten" | "tungsten_dark" | "strut" | "carrier"
            );
            let touches = !held[j] && is_part && name(other.0) != without;
            if touches && apart_m(&all[k].1, &other.1) < 1.0e-3 {
                held[j] = true;
                new.push(j);
            }
        }
    }
    all.iter()
        .zip(held)
        .filter(|(o, _)| name(o.0).starts_with("tungsten"))
        .map(|((material, outline), held)| {
            let points: Vec<_> = outline.iter().flatten().collect();
            let mean = |of: fn(&(f64, f64)) -> f64| {
                points.iter().map(|p| of(p)).sum::<f64>() / points.len() as f64
            };
            (
                name(*material).to_string(),
                mean(|p| p.0),
                mean(|p| p.1),
                held,
            )
        })
        .collect()
}

#[test]
fn nothing_in_the_vessel_floats() {
    for file in ["reactor.obj", "reactor_long.obj"] {
        // Where a cassette's pairs of struts are, its middle ones, and the blanket's stubs.
        let cuts = [141.0, 143.33, 142.0].map(|degrees| held_by_the_vessel(file, degrees, ""));
        let mut parts = 0;
        for (_, r, z, _) in &cuts[0] {
            let somewhere = cuts
                .iter()
                .flatten()
                .any(|(_, r1, z1, held)| *held && (r - r1).abs() < 0.05 && (z - z1).abs() < 0.05);
            assert!(somewhere, "{file}: what is at ({r:.2}, {z:.2}) floats");
            parts += 1;
        }
        println!("{file}: {parts} parts held");
        assert!(parts >= 11 + 3, "{parts}");
    }
    // As the long leg's were before they had a carrier: the check can fail.
    let bare = held_by_the_vessel("reactor_long.obj", 143.33, "strut");
    assert!(bare.iter().any(|(_, _, z, held)| *z < -5.0 && !held));
}

#[test]
fn the_coils_clear_the_vessel_and_the_rings() {
    for file in ["reactor.obj", "reactor_long.obj"] {
        let model = read_model(&models_dir().join(file).to_string_lossy()).unwrap();
        let all = outlines(&model, &shells(&model), 150.0);
        let of = |wanted: &str, corners: std::ops::Range<usize>| {
            all.iter()
                .filter(|o| model.materials[o.0 as usize].name == wanted)
                .filter(|o| corners.contains(&o.1.len()) && o.1.iter().any(|p| p[0].0 > 3.4))
                .map(|o| &o.1)
                .collect::<Vec<_>>()
        };
        // A coil's case is cut into many pieces, a ring's section into few.
        let coil = of("coil_case", 30..usize::MAX);
        let (vessel, rings) = (of("vessel_steel", 30..usize::MAX), of("winding", 1..30));
        assert_eq!((coil.len(), vessel.len(), rings.len()), (1, 2, 6), "{file}");
        for (near, least) in [(vessel, 0.1), (rings, 0.05)] {
            for other in near {
                let apart = apart_m(coil[0], other);
                println!("{file}: {apart:.2} m");
                assert!(apart > least, "{file}: {apart}");
            }
        }
    }
}

#[test]
fn a_long_legs_carrier_is_in_the_cut() {
    let path = models_dir().join("reactor_long.obj");
    let cut = VesselCut::new(&read_model(&path.to_string_lossy()).unwrap());
    // Its middle, where it is wide and where it is narrow, and the coil outside it.
    for (r, z) in [(4.82, -6.25), (6.35, -6.66), (7.92, -5.55)] {
        assert_eq!(cut.at(r, z), Some(Part::Carrier), "({r}, {z})");
    }
    assert_eq!(cut.at(12.5, -4.15), Some(Part::ToroidalCoil));
    assert_eq!(cut.at(2.7, -4.0), Some(Part::ToroidalCoil));
    assert_eq!(cut.at(13.75, -4.6), Some(Part::PoloidalCoil));
}
