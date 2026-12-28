//! Tests for [`crate::projects::fluids::reactor_compare`], `#[path]`-included into it: the first design is still what was kept of it, and the second is better.

use super::*;
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::projects::fluids::constants::*;
use crate::projects::fluids::reactor::ReactorMachine;

/// `machine` as shipped, settled: the mean of a minute, over its pellets, crashes and bursts.
fn settled(machine: ReactorMachine) -> [f64; 8] {
    settled_with(ReactorSettings::default().with_machine(machine))
}

fn settled_with(settings: ReactorSettings) -> [f64; 8] {
    let volume = Equilibrium::new(settings.tokamak(), 0.0)
        .unwrap()
        .volume_m3();
    let life = settings.lifecycle(volume);
    let mut burn = Burn::new(&life, 1.0, 8.0).unwrap();
    let heating_w = settings.heating_mw * 1.0e6;
    burn.advance(&life, heating_w, 240.0);
    let mut sum = [0.0; 8];
    for _ in 0..240 {
        burn.advance(&life, heating_w, 0.25);
        let now = Figures::of(&settings, &burn).unwrap().each();
        sum = std::array::from_fn(|i| sum[i] + now[i] / 240.0);
    }
    sum
}

#[test]
fn the_first_is_still_what_was_kept_of_it() {
    let now = settled(ReactorMachine::Own);
    println!("the first: {now:?}");
    for (now, kept) in now.into_iter().zip(REACTOR_FIRST.each()) {
        assert!((now / kept - 1.0).abs() < 0.03, "{now:e}, kept as {kept:e}");
    }
}

#[test]
fn the_second_feeds_the_grid_and_the_first_does_not() {
    let now = settled(ReactorMachine::Large);
    println!("the second: {now:?}");
    let [_, gain, driven, grid_w, plates_w_m2, neon, ..] = now;
    assert!(REACTOR_FIRST.grid_w < 0.0 && grid_w > 2.5e7, "{now:?}");
    assert!(gain > 1.5 * REACTOR_FIRST.gain, "{now:?}");
    assert!(
        driven > 1.05 && plates_w_m2 < REACTOR_PLATES_BEAR_W_M2,
        "{now:?}"
    );
    // Its long leg makes up for its power: they are no harder to cool.
    assert!(neon < REACTOR_FIRST.neon, "{now:?}");
}

#[test]
fn the_second_is_still_what_was_kept_of_it_and_the_third_is_better() {
    let second = settled(ReactorMachine::Large);
    println!("the second: {second:?}");
    for (now, kept) in second.into_iter().zip(REACTOR_SECOND.each()) {
        assert!((now / kept - 1.0).abs() < 0.03, "{now:e}, kept as {kept:e}");
    }
    let third = settled(ReactorMachine::Largest);
    println!("the third: {third:?}");
    let [fusion_w, gain, driven, grid_w, plates_w_m2, ..] = third;
    assert!(
        fusion_w > 6.5e8 && gain > second[1] && grid_w > 1.0e8,
        "{third:?}"
    );
    assert!(
        driven > 1.05 && plates_w_m2 < REACTOR_PLATES_BEAR_W_M2,
        "{third:?}"
    );
}

#[test]
fn a_plasma_that_holds_its_heat_worse_still_burns_without_end_but_stops_paying() {
    let settings = |confinement: f64| ReactorSettings {
        confinement,
        ..ReactorSettings::default().with_machine(ReactorMachine::Large)
    };
    let [well, worse] = [1.0, 0.8].map(|h| settled_with(settings(h)));
    println!("{well:?}\n{worse:?}");
    assert!(worse[2] > 1.05, "driven {}", worse[2]);
    assert!(well[3] > 0.0 && worse[3] < 0.0);
    assert!(worse[4] < REACTOR_PLATES_BEAR_W_M2);
}
