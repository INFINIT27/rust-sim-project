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
    assert!(shot.state(Part::ToroidalCoil).pressure_pa.unwrap() > 2.0e8);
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
