//! Tests for [`crate::fluid::jet`], `#[path]`-included into it. The falling sheet itself runs on the
//! GPU: `tst/compute/shallow_water_gpu_tests.rs`.

use super::*;
use crate::fluid::shallow_water::{face_flux, Boundaries, Physics, ShallowWater};

const G: f64 = 9.81;

fn params() -> Params {
    Params::of(&ShallowWater::new(
        100,
        20,
        0.1,
        0.1,
        Physics {
            gravity: G,
            manning: 0.0,
        },
        Boundaries::CLOSED,
    ))
}

#[test]
fn a_brink_lies_on_a_face_of_the_grid() {
    let brink = Brink {
        x_m: 4.02,
        foot_m: 4.35,
        drop_m: 1.0,
    };
    let jet = JetParams::of(&brink, &params());
    assert_eq!((jet.brink, jet.foot, jet.slots), (40, 44, JET_SLOTS));
    assert_eq!(jet.parcels(20), 20 * JET_SLOTS);
    assert_eq!(JetParams::NONE.parcels(20), 0);
    // A row's parcels come round again after `1.5` times the fall.
    let round = f64::from(jet.interval) * f64::from(JET_SLOTS - 1);
    assert!((round - 1.5 * (2.0 / G).sqrt()).abs() < 1e-6, "{round}");
}

#[test]
#[should_panic(expected = "the brink must be in the grid")]
fn a_brink_off_the_grid_is_refused() {
    let brink = Brink {
        x_m: 12.0,
        foot_m: 12.5,
        drop_m: 1.0,
    };
    JetParams::of(&brink, &params());
}

#[test]
fn critical_flow_leaves_the_brink_at_three_halves_of_its_speed() {
    // The module docs' `F₀ = h(u + c)/2` and `F₁/F₀ = u + c/2`, against the solver's own flux into
    // a dry cell.
    let h: f64 = 0.4;
    let c = (G * h).sqrt();
    for froude in [0.0, 0.3, 0.7, 1.0] {
        let u = froude * c;
        let (left, _) = face_flux(G, [h, h * u, 0.0, 1.0], [0.0, 0.0, 0.0, 0.0]);
        assert!((left[0] - 0.5 * h * (u + c)).abs() < 1e-12);
        assert!((left[1] / left[0] - (u + 0.5 * c)).abs() < 1e-12);
    }
    let (q, v) = (h * c, launch_speed(h * c, G));
    assert!((v - 1.5 * c).abs() < 1e-12);
    // The sheet `2/3` of the critical depth, under Rouse's `0.715` at the brink.
    assert!((q / v / h - 2.0 / 3.0).abs() < 1e-12);
    // It gains no energy: the jet's head over the brink is under the critical flow's `3/2 h`.
    let head = v * v / (2.0 * G) + 0.5 * q / v;
    assert!(head < 1.5 * h && head > 1.4 * h, "{head}");
}

#[test]
fn a_parcel_goes_to_the_gpu_and_back_whole() {
    for state in [
        ParcelState::Empty,
        ParcelState::Filling,
        ParcelState::Flying,
    ] {
        let parcel = Parcel {
            at: [1.0, 2.0, 3.0],
            volume: 4.0,
            velocity: [5.0, 6.0, -7.0],
            state,
        };
        let floats = parcel.to_floats();
        assert_eq!(floats[..7], [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, -7.0]);
        assert_eq!(Parcel::from_floats(&floats), parcel);
    }
}
