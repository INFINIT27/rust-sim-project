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
    // 5.3 T at 6.2 m is 11.4 T where the coil's winding begins, 2.88 m out behind 0.24 m of its case: 51.7 MPa.
    let push = |part| loads.state(part).pressure_pa.unwrap();
    assert!((push(Part::ToroidalCoil) / 51.7e6 - 1.0).abs() < 0.01);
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
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn a_burst_left_to_itself_melts_the_plates_and_a_controlled_one_does_not() {
    use crate::projects::fluids::reactor::BurstChoice;
    // What ITER's plates are to bear, and three times that, which melts them in places: Lang et al. (2013), §1.
    let hot =
        |j_m2: f64| soaking_surface_c(j_m2 / REACTOR_BURST_LASTS_S, 1000.0, REACTOR_BURST_LASTS_S);
    assert!(hot(0.5e6) < REACTOR_TUNGSTEN_MELTS_C && hot(1.5e6) > REACTOR_TUNGSTEN_MELTS_C);
    assert!((burst_j_m2(ReactorMachine::Iter, 0.66e6) / 0.5e6 - 1.0).abs() < 1.0e-9);
    for machine in ReactorMachine::TOKAMAKS {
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
    for machine in ReactorMachine::TOKAMAKS {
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

/// The cuts of `model` without which shell each is of.
fn outlines(model: &Model, shell_of: &[u32], degrees: f64) -> Vec<Outline> {
    let all = super::outlines(model, shell_of, degrees);
    all.into_iter().map(|(_, outline)| outline).collect()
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

#[test]
fn the_coils_are_drawn_where_and_as_thick_as_they_are_reckoned() {
    use crate::physics_utils::plasma::constants::ITER;
    use crate::projects::fluids::constants::{
        REACTOR_COIL_WOUND, REACTOR_LARGE, REACTOR_LARGEST, REACTOR_OWN, REACTOR_SLIM,
    };
    use crate::projects::fluids::reactor_flow::Vessel;
    use crate::projects::fluids::reactor_frame::{coil, windings};
    type Place = (f64, f64);
    let middle = |a: Place, b: Place| (0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1));
    for (file, machine) in [
        ("reactor.obj", ITER),
        ("reactor.obj", REACTOR_OWN),
        ("reactor_long.obj", REACTOR_LARGE),
        ("reactor_long.obj", REACTOR_LARGEST),
        ("reactor_long_24.obj", REACTOR_SLIM),
    ] {
        let model = read_model(&models_dir().join(file).to_string_lossy()).unwrap();
        let shell_of = shells(&model);
        let vessel = Vessel::of(&machine);
        let size = machine.major_radius_m;
        // What a plane at some angle cuts of `material`, as it is drawn for this machine.
        let cut = |material: &str, degrees: f64| -> Vec<Vec<[Place; 2]>> {
            outlines(&model, &shell_of, degrees)
                .into_iter()
                .filter(|(of, _)| model.materials[*of as usize].name == material)
                .map(|(_, outline)| {
                    outline
                        .into_iter()
                        .map(|piece| piece.map(|p| vessel.place(p)))
                        .collect()
                })
                .collect()
        };

        // The rings and the solenoid's modules: each is one that is drawn, as wide and as high. A module goes right through to the axis in the model.
        let drawn: Vec<(Place, Place)> = [cut("winding", 180.0), cut("solenoid", 180.0)]
            .concat()
            .iter()
            .map(|outline| {
                let far = f64::INFINITY;
                outline
                    .iter()
                    .flatten()
                    .fold(((far, far), (-far, -far)), |(low, high), p| {
                        (
                            (low.0.min(p.0), low.1.min(p.1)),
                            (high.0.max(p.0), high.1.max(p.1)),
                        )
                    })
            })
            .collect();
        let reckoned = windings(&machine);
        assert_eq!(drawn.len(), reckoned.len());
        for (k, winding) in reckoned.iter().enumerate() {
            let ((r, z), wide, high) = (winding.at_m, 0.5 * winding.wide_m, 0.5 * winding.high_m);
            let off = |(low, top): &(Place, Place)| {
                let inner = if k < 6 {
                    (low.0 - (r - wide)).abs()
                } else {
                    0.0
                };
                inner
                    .max((top.0 - (r + wide)).abs())
                    .max((low.1 - (z - high)).abs())
                    .max((top.1 - (z + high)).abs())
            };
            let nearest = drawn.iter().map(off).fold(f64::INFINITY, f64::min);
            assert!(nearest < 0.02, "{file} {size} m, coil {k}: {nearest} m off");
        }

        // The toroidal coils: straight through them at each stretch of their middle line.
        let (way, sections) = coil(&machine);
        for (material, share) in [("coil_case", 1.0), ("winding", REACTOR_COIL_WOUND)] {
            // Of all that is of it there, the coil has by far the most corners.
            // The coil just short of half-way round.
            let all = cut(material, 180.0 * (1.0 - 1.0 / machine.coils as f64));
            let outline = all.iter().max_by_key(|o| o.len()).unwrap();
            // How far off its thickness is at worst, as a share, and its middle, in metres.
            let mut worst = (0.0_f64, 0.0_f64);
            for (section, pair) in sections.iter().zip(way.windows(2)) {
                let (at, along) = (
                    middle(pair[0], pair[1]),
                    (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1),
                );
                let long = along.0.hypot(along.1);
                let across = (along.1 / long, -along.0 / long);
                let hits: Vec<f64> = outline
                    .iter()
                    .filter_map(|[a, b]| {
                        let side = (b.0 - a.0, b.1 - a.1);
                        let turned = across.0 * side.1 - across.1 * side.0;
                        let from = (a.0 - at.0, a.1 - at.1);
                        let on = (from.0 * across.1 - from.1 * across.0) / turned;
                        let far = (from.0 * side.1 - from.1 * side.0) / turned;
                        (0.0..=1.0).contains(&on).then_some(far)
                    })
                    .collect();
                let out = hits
                    .iter()
                    .filter(|t| **t > 0.0)
                    .fold(f64::MAX, |m, t| m.min(*t));
                let back = hits
                    .iter()
                    .filter(|t| **t < 0.0)
                    .fold(f64::MIN, |m, t| m.max(*t));
                let (deep, aside) = (out - back, 0.5 * (out + back));
                let is = share * section.deep_m;
                worst = (
                    worst.0.max((deep / is - 1.0).abs()),
                    worst.1.max(aside.abs()),
                );
            }
            println!("{file} {size} m, {material}: {worst:.4?}");
            // The coil is reckoned as straight pieces, which cut its bends short by some centimetres.
            assert!(
                worst.0 < 0.05 && worst.1 < 0.04,
                "{file} {size} m, {material}: {worst:?}"
            );
        }
    }
}

/// How wide what is between the `outline`'s sides is across `at`, square to `along`, as `vessel` places it, and how far its middle is from there. `None` if `at` is not in it.
fn across_m(
    vessel: &crate::projects::fluids::reactor_flow::Vessel,
    outline: &[[(f64, f64); 2]],
    at: (f64, f64),
    along: (f64, f64),
) -> Option<(f64, f64)> {
    let long = along.0.hypot(along.1);
    let square = (along.1 / long, -along.0 / long);
    let (mut back, mut out) = (f64::MIN, f64::MAX);
    for piece in outline {
        let [a, b] = piece.map(|p| vessel.place(p));
        let side = (b.0 - a.0, b.1 - a.1);
        let turned = square.0 * side.1 - square.1 * side.0;
        let from = (a.0 - at.0, a.1 - at.1);
        let on = (from.0 * square.1 - from.1 * square.0) / turned;
        if (0.0..=1.0).contains(&on) {
            let far = (from.0 * side.1 - from.1 * side.0) / turned;
            if far > 0.0 {
                out = out.min(far);
            } else {
                back = back.max(far);
            }
        }
    }
    (back > f64::MIN && out < f64::MAX).then_some((out - back, 0.5 * (out + back)))
}

/// The least room between the coils of `file` as modelled, reckoned as `machine`'s, turned by `turned` degrees, and what goes in and out between them: in metres of the model, under nought if one is in the other.
fn room_between_coils_m(
    file: &str,
    machine: &crate::physics_utils::plasma::machine::Tokamak,
    turned: f64,
    of_these: &[&str],
) -> f64 {
    use crate::projects::fluids::reactor_flow::Vessel;
    use crate::projects::fluids::reactor_frame::{coil, coil_wide_m};
    let model = read_model(&models_dir().join(file).to_string_lossy()).unwrap();
    let vessel = Vessel::of(machine);
    let (way, sections) = coil(machine);
    let way: Vec<_> = way.iter().map(|&p| vessel.model(p)).collect();
    let deep: Vec<f64> = sections.iter().map(|s| s.deep_m / vessel.across).collect();
    let pitch = std::f64::consts::TAU / machine.coils as f64;
    let mut least = f64::INFINITY;
    for (triangle, of) in model.triangles.iter().zip(&model.material_of) {
        let name = model.materials[*of as usize].name.as_str();
        if !of_these.contains(&name) {
            continue;
        }
        let corners = triangle.map(|k| model.corners[k as usize].map(f64::from));
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let (a, b) = (corners[a], corners[b]);
            let long = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
            let steps = (long / 0.05).ceil().max(1.0) as usize;
            for k in 0..=steps {
                let t = k as f64 / steps as f64;
                let [x, y, z] = [0, 1, 2].map(|i| a[i] + t * (b[i] - a[i]));
                let round = y.atan2(x) + turned.to_radians();
                // From the middle of the nearest coil.
                let off = (round / pitch).rem_euclid(1.0) * pitch - 0.5 * pitch;
                let (r, aside) = (x.hypot(y) * off.cos(), x.hypot(y) * off.sin().abs());
                let near = way.windows(2).zip(&deep).any(|(w, deep)| {
                    let at = (0.5 * (w[0].0 + w[1].0), 0.5 * (w[0].1 + w[1].1));
                    (at.0 - r).hypot(at.1 - z) < 0.5 * deep
                });
                if near {
                    // The winding stands proud of the case by 2.5 cm.
                    least = least.min(aside - 0.5 * coil_wide_m(machine, r) - 0.025);
                }
            }
        }
    }
    least
}

#[test]
fn nothing_that_goes_in_or_out_goes_through_a_coil() {
    use crate::physics_utils::plasma::constants::ITER;
    use crate::projects::fluids::constants::{REACTOR_LARGEST, REACTOR_SLIM};
    let (ports, pipes) = (["port_steel", "pump_case"], ["guide_tube"]);
    let mut through = Vec::new();
    for (file, machine) in [
        ("reactor.obj", ITER),
        ("reactor_long.obj", REACTOR_LARGEST),
        ("reactor_long_24.obj", REACTOR_SLIM),
    ] {
        let half = 180.0 / machine.coils as f64;
        for these in [&ports[..], &pipes[..]] {
            let room_m = room_between_coils_m(file, &machine, 0.0, these);
            println!("{file}, {these:?}: {room_m:.3} m");
            if room_m < 0.0 {
                through.push((file, these[0]));
            }
            // The check can fail: with the coils further on, they would be in them.
            let turned = [0.25, 0.5, 0.75, 1.0].map(|on| on * half);
            let deepest = turned
                .map(|by| room_between_coils_m(file, &machine, by, these))
                .into_iter()
                .fold(f64::INFINITY, f64::min);
            assert!(deepest < -0.2, "{file}, {these:?}: {deepest}");
        }
    }
    // All that does, by name: with eighteen coils the pellets' tube is drawn into the side of the one that stands at the opening's edge, which is seen only with the machine closed.
    let known = ["reactor.obj", "reactor_long.obj"].map(|file| (file, "guide_tube"));
    assert_eq!(through, known);
}

#[test]
fn what_braces_and_carries_is_drawn_as_thick_as_it_is_reckoned() {
    use crate::physics_utils::plasma::constants::{ITER, LONG_LEG};
    use crate::projects::fluids::constants::{
        REACTOR_CARRIER_NARROWS, REACTOR_CARRIER_SECTIONS, REACTOR_HELD, REACTOR_INNER_WALL_M,
        REACTOR_LARGE, REACTOR_LARGEST, REACTOR_OWN, REACTOR_SLIM,
    };
    use crate::projects::fluids::reactor_flow::{Divertor, Vessel};
    use crate::projects::fluids::reactor_frame::{braced, carrier};
    for (file, machine) in [
        ("reactor.obj", ITER),
        ("reactor.obj", REACTOR_OWN),
        ("reactor_long.obj", REACTOR_LARGE),
        ("reactor_long.obj", REACTOR_LARGEST),
        ("reactor_long_24.obj", REACTOR_SLIM),
    ] {
        let size = machine.major_radius_m;
        let model = read_model(&models_dir().join(file).to_string_lossy()).unwrap();
        let shell_of = shells(&model);
        let vessel = Vessel::of(&machine);
        let cut = |material: &str, degrees: f64| -> Vec<Vec<[(f64, f64); 2]>> {
            outlines(&model, &shell_of, degrees)
                .into_iter()
                .filter(|(of, _)| model.materials[*of as usize].name == material)
                .map(|(_, outline)| outline)
                .collect()
        };

        // The braces, cut in the middle of a bay. A plate goes straight from coil to coil, so there it is nearer the axis than where it meets them.
        let (joints, sections, braces) = braced(&machine);
        // It is drawn straight between corners that are where this machine has them, so those are placed before it is cut.
        let mut placed = crate::fluid::gas_mesh::Model::clone(&model);
        for corner in &mut placed.corners {
            let [x, y, z] = *corner;
            let from = x.hypot(y).max(1.0e-6);
            let (r, z) = vessel.place((from, z));
            *corner = [x * r / from, y * r / from, z];
        }
        let as_placed = Vessel::of(&ITER);
        let bay = 180.0 - 360.0 / machine.coils as f64;
        let near: Vec<_> = outlines(&placed, &shell_of, bay)
            .into_iter()
            .filter(|(of, _)| model.materials[*of as usize].name == "brace")
            .map(|(_, outline)| outline)
            .collect();
        for brace in &braces[..6] {
            let k = (brace.joints.0 + brace.joints.1) / 2;
            let (at, from, to) = (joints[k], joints[k - 1], joints[k + 1]);
            let round = std::f64::consts::PI / machine.coils as f64
                - (0.5 * sections[k].wide_m / at.0).asin();
            let at = (at.0 * round.cos(), at.1);
            let (thick, aside) = near
                .iter()
                .filter_map(|o| across_m(&as_placed, o, at, (to.0 - from.0, to.1 - from.1)))
                .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .unwrap();
            println!(
                "{size} m, brace at {at:.1?}: {thick:.3} m for {:.3}, {aside:.3} aside",
                brace.thick_m
            );
            assert!((thick / brace.thick_m - 1.0).abs() < 0.03 && aside.abs() < 0.04);
        }

        // The vessel's inner wall at the middle: two shells, each as thick, and so far apart.
        let (from, thick, apart) = REACTOR_INNER_WALL_M;
        let mut radii: Vec<f64> = cut("vessel_steel", 160.0)
            .iter()
            .flatten()
            .filter(|[a, b]| (a.1 >= 0.0) != (b.1 >= 0.0))
            .map(|[a, b]| a.0 - a.1 / (b.1 - a.1) * (b.0 - a.0))
            .filter(|r| *r < 5.0)
            .collect();
        radii.sort_by(f64::total_cmp);
        let meant = [from, from + thick, from + apart - thick, from + apart];
        assert_eq!(radii.len(), 4, "{radii:?}");
        for (r, meant) in radii.iter().zip(meant) {
            assert!((r - meant).abs() < 1.0e-3, "{file}: {radii:?}");
        }
        if machine.leg != LONG_LEG {
            continue;
        }

        // The carrier, in the middle of a cassette.
        let each = 360.0 / Divertor::of(&machine).cassettes as f64;
        let (way, stretches) = carrier(&machine);
        let drawn = cut("carrier", 24.5 * each);
        for (section, pair) in stretches.iter().zip(way.windows(2)) {
            let at = (0.5 * (pair[0].0 + pair[1].0), 0.5 * (pair[0].1 + pair[1].1));
            let along = (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1);
            let (deep, aside) = drawn
                .iter()
                .filter_map(|o| across_m(&vessel, o, at, along))
                .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .unwrap();
            assert!(
                (deep / section.deep_m - 1.0).abs() < 0.03 && aside.abs() < 0.01,
                "{size} m, carrier at {at:?}: {deep} m for {section:?}, {aside} aside"
            );
        }
        // How much of the cassette's share of the ring there is of `material` at a place, as so many looks round it find.
        let share = |material: &str, at: (f64, f64)| {
            let looks = 100;
            let within = |k: usize| {
                let degrees = (24.0 + (k as f64 + 0.5) / looks as f64) * each;
                cut(material, degrees).iter().any(|o| {
                    let (low, high) = super::reach(o, at.0);
                    (low..high).contains(&at.1)
                })
            };
            (0..looks).filter(|&k| within(k)).count() as f64 / looks as f64
        };
        for (k, meant) in [(4, 0), (12, 1)] {
            assert_eq!(usize::from(k >= REACTOR_CARRIER_NARROWS), meant);
            let is = share("carrier", vessel.model(way[k]));
            assert!(
                (is - REACTOR_CARRIER_SECTIONS[meant].1).abs() < 0.015,
                "{is}"
            );
        }
        // The struts: each of their corners is one of the model's, and they are as wide round the ring.
        for strut in REACTOR_HELD.iter().flat_map(|part| part.struts) {
            for corner in strut.foot.iter().chain(&strut.top) {
                let nearest = model
                    .triangles
                    .iter()
                    .zip(&model.material_of)
                    .filter(|(_, of)| model.materials[**of as usize].name == "strut")
                    .flat_map(|(triangle, _)| triangle)
                    .map(|k| {
                        let [x, y, z] = model.corners[*k as usize];
                        (x.hypot(y) - corner.0).hypot(z - corner.1)
                    })
                    .fold(f64::INFINITY, f64::min);
                assert!(nearest < 2.0e-3, "{corner:?}: {nearest} m off");
            }
            let all = strut.foot.iter().chain(&strut.top);
            let sum = all.fold((0.0, 0.0), |s, p| (s.0 + 0.25 * p.0, s.1 + 0.25 * p.1));
            let is = share("strut", sum);
            assert!((is - strut.share).abs() < 0.015, "{sum:?}: {is}");
        }
    }
}
