//! Tests for [`crate::physics_utils::plasma::traced`], `#[path]`-included into it: in a tokamak's plasma, where all of it is known, lines are found where they are and wind as they should.

use super::*;
use crate::physics_utils::plasma::constants::ITER;
use crate::physics_utils::plasma::equilibrium::Equilibrium;

fn iter() -> Equilibrium {
    Equilibrium::with_mean_pressure(ITER, 2.6e5).unwrap()
}

/// The plasma's field with `z` up.
fn field(plasma: &Equilibrium) -> impl Fn(Place) -> Place + Sync + '_ {
    |[x, y, z]| {
        let r = x.hypot(y);
        let (radial, round, up) = plasma.field_components_t(r, z);
        let (c, s) = (x / r, y / r);
        [radial * c - round * s, radial * s + round * c, up]
    }
}

#[test]
fn a_tokamaks_middle_and_its_twist_are_what_its_flux_has() {
    let plasma = iter();
    let field = field(&plasma);
    let traced = Traced {
        field: &field,
        alike: 4,
        steps: 40,
    };
    let middle = traced.middle((6.3, 0.2)).unwrap();
    assert!((middle.0 - plasma.axis_radius_m()).abs() < 1.0e-5);
    assert!((middle.1 - plasma.axis_height_m()).abs() < 1.0e-5);
    for level in [0.2, 0.5, 0.8] {
        let at = plasma.surface_m(level, 1).unwrap()[0];
        let line = traced.line(middle, at, 400).unwrap();
        let q = plasma.safety_factor(level).unwrap();
        assert!(
            (line.twist.abs() * q - 1.0).abs() < 2.0e-3,
            "{} {q}",
            line.twist
        );
        assert!(line.rough < 2.0e-3, "{}", line.rough);
        // And its marks are on one surface.
        for (r, z) in &line.marks {
            assert!((plasma.normalised_flux(*r, *z) - level).abs() < 1.0e-3);
        }
        let surface = plasma.surface_m(level, 400).unwrap();
        let ring = surface.iter().zip(surface.iter().cycle().skip(1));
        let area: f64 = 0.5 * ring.map(|(a, b)| a.0 * b.1 - a.1 * b.0).sum::<f64>();
        assert!((line.area_m2 / area.abs() - 1.0).abs() < 5.0e-3);
    }
}

#[test]
fn half_the_steps_change_nothing() {
    let plasma = iter();
    let field = field(&plasma);
    let of = |steps: usize| {
        let traced = Traced {
            field: &field,
            alike: 4,
            steps,
        };
        let middle = traced.middle((6.3, 0.2)).unwrap();
        let at = plasma.surface_m(0.6, 1).unwrap()[0];
        traced.line(middle, at, 200).unwrap().twist
    };
    let (fine, coarse) = (of(40), of(20));
    assert!((fine / coarse - 1.0).abs() < 1.0e-4, "{fine} {coarse}");
}

#[test]
fn a_line_that_leaves_is_not_said_to_close() {
    // A field straight up: nothing goes round.
    let up = |_: Place| [0.0, 0.0, 1.0];
    let traced = Traced {
        field: &up,
        alike: 1,
        steps: 50,
    };
    assert!(traced.middle((5.0, 0.0)).is_none());
    assert!(traced.line((5.0, 0.0), (5.5, 0.0), 10).is_none());
}
