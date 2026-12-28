//! Tests for [`crate::physics_utils::plasma::disruption`].
//!
//! Compiled into `src/physics_utils/plasma/disruption.rs` via `#[path]`.

use super::*;
use crate::physics_utils::plasma::constants::{ITER, SPARC};

fn plasma() -> Plasma {
    Plasma {
        contents: Contents::mixed(4.0e22, 0.5),
        gas: Contents::default(),
        electrons_j: 1.6e8,
        ions_j: 1.5e8,
        fast_j: 4.0e7,
        spin_kg_m2_s: 100.0,
        mode: Default::default(),
        core: Default::default(),
        due_j: 0.0,
    }
}

#[test]
fn the_times_are_as_published() {
    // SPARC: 3.0 ms for the current (Sweeney et al., table 4, for 1.67 π κ_a a² ms with κ_a = 1.75), and between 50 µs and
    // 1 ms for the heat.
    let area = std::f64::consts::PI * 1.75 * 0.57 * 0.57;
    let volume = 2.0 * std::f64::consts::PI * 1.85 * area;
    let sparc = Disruption::new(Limit::Kink, &SPARC, volume, plasma());
    assert!(
        (sparc.current_s - 3.0e-3).abs() < 0.05e-3,
        "{}",
        sparc.current_s
    );
    assert!((50.0e-6..1.0e-3).contains(&sparc.thermal_s));
    // ITER: 1 to 2 ms, and its current no quicker than about the 35 ms its blanket is built for (Hollmann et al., §II).
    let iter = Disruption::new(Limit::Kink, &ITER, 840.0, plasma());
    assert!((1.0e-3..2.0e-3).contains(&iter.thermal_s));
    assert!(
        (0.033..0.040).contains(&iter.current_s),
        "{}",
        iter.current_s
    );
}

#[test]
fn the_heat_goes_first_and_the_current_after_it() {
    let mut d = Disruption::new(Limit::Density, &ITER, 840.0, plasma());
    assert_eq!((d.heat_left(), d.current_left()), (1.0, 1.0));
    assert_eq!(d.kev(9.0), 9.0);
    d.since_s = 0.5 * d.thermal_s;
    assert!((d.heat_left() - 0.5).abs() < 1.0e-12 && d.current_left() == 1.0);
    d.since_s = d.thermal_s + 0.25 * d.current_s;
    assert!((d.current_left() - 0.75).abs() < 1.0e-12);
    assert_eq!(d.kev(9.0), DISRUPTED_KEV);
    assert!((d.contents().fuel() / 3.0e22 - 1.0).abs() < 1.0e-9);
    assert!(!d.is_over());
    d.since_s = 1.0;
    assert!(d.is_over() && d.contents().fuel() > 0.0);
    // 350 MJ in 1.5 ms: over 200 GW.
    assert!((d.heat_w() / (3.5e8 / d.thermal_s) - 1.0).abs() < 1.0e-12);
    // What was colder already is not warmed.
    assert_eq!(d.kev(0.001), 0.001);
}
