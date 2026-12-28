//! Tests for [`crate::projects::fluids::reactor_compare`], `#[path]`-included into it: the first design is still what was kept of it, and the second is better.

use super::*;
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::projects::fluids::reactor::ReactorMachine;

/// `machine` as shipped, settled: the mean of a minute, over its pellets, crashes and bursts.
fn settled(machine: ReactorMachine) -> [f64; 8] {
    let settings = ReactorSettings::default().with_machine(machine);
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
    assert!(REACTOR_FIRST.grid_w < 0.0 && grid_w > 4.0e7, "{now:?}");
    assert!(gain > 1.5 * REACTOR_FIRST.gain, "{now:?}");
    assert!(
        driven > 1.05 && plates_w_m2 < REACTOR_PLATES_BEAR_W_M2,
        "{now:?}"
    );
    // And what it costs: plates harder to cool.
    assert!(neon > REACTOR_FIRST.neon, "{now:?}");
}
