//! Tests for [`crate::projects::fluids::reactor_strain`], `#[path]`-included into it: the picture says what the sums do.

use super::*;
use crate::fluid::gas_mesh::read_model;
use crate::physics_utils::plasma::constants::ITER;
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::projects::fluids::constants::{REACTOR_LARGEST, REACTOR_SLIM};
use crate::projects::fluids::gas::models_dir;
use crate::projects::fluids::reactor_frame::{checks, sway, Member};

fn drawn(machine: Tokamak, model: &str) -> (VesselCut, Sway, Vec<f32>) {
    let path = models_dir().join(model);
    let cut = VesselCut::new(&read_model(&path.to_string_lossy()).unwrap());
    let plasma = Equilibrium::with_mean_pressure(machine, 2.5e5).unwrap();
    let sway = sway(&plasma, -50.0).unwrap();
    let began = std::time::Instant::now();
    let squares = strained_squares(&cut, &sway);
    println!("laid out in {:?}", began.elapsed());
    (cut, sway, squares)
}

/// The most and the least known in `part`.
fn reach(cut: &VesselCut, squares: &[f32], part: Part) -> (f64, f64) {
    let known = cut
        .parts
        .iter()
        .zip(squares)
        .filter(|(p, share)| **p == Some(part) && !share.is_nan());
    known.fold((0.0, f64::MAX), |(most, least), (_, share)| {
        (most.max(f64::from(*share)), least.min(f64::from(*share)))
    })
}

#[test]
fn the_picture_is_strained_as_the_sums_have_it() {
    for (machine, model) in [
        (ITER, "reactor.obj"),
        (REACTOR_LARGEST, "reactor_long.obj"),
        (REACTOR_SLIM, "reactor_long.obj"),
    ] {
        let (cut, sway, squares) = drawn(machine, model);
        let all = checks(&machine, Some(&sway));
        let used = |members: &[Member]| {
            let of = all.iter().filter(|c| members.contains(&c.member));
            of.map(|c| c.used()).fold(0.0, f64::max)
        };
        // A square's middle is a little under the skin, where the most is.
        for (part, members) in [
            (Part::ToroidalCoil, &[Member::Coils, Member::InnerLegs][..]),
            (Part::Vessel, &[Member::InnerWall]),
            (Part::Carrier, &[Member::Carrier, Member::Struts]),
        ] {
            if part == Part::Carrier && machine == ITER {
                // Its divertor's mounts are not reckoned.
                assert_eq!(reach(&cut, &squares, part).0, 0.0);
                continue;
            }
            let ((most, least), expected) = (reach(&cut, &squares, part), used(members));
            println!("{model} {part:?}: {least:.2} to {most:.2}, {expected:.2}");
            assert!(
                most <= expected + 1.0e-6 && most > 0.9 * expected,
                "{part:?}"
            );
        }
        let (most, least) = reach(&cut, &squares, Part::ToroidalCoil);
        assert!(least < 0.5 * most, "a bent coil is strained unevenly");
        // Nothing is said of what is not reckoned.
        assert_eq!(reach(&cut, &squares, Part::Solenoid).0, 0.0);
        assert_eq!(reach(&cut, &squares, Part::Blanket).0, 0.0);
    }
}
