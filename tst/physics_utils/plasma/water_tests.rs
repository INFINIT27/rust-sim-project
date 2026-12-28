//! Tests for [`crate::physics_utils::plasma::water`], `#[path]`-included into it: the release's own check values.

use super::*;

#[test]
fn water_boils_where_the_release_has_it() {
    // IAPWS R7-97(2012), table 36.
    for (pascals, kelvin) in [
        (0.1e6, 372.755_919),
        (1.0e6, 453.035_632),
        (10.0e6, 584.149_488),
    ] {
        let found = boils_c(pascals).unwrap() + 273.15;
        assert!((found - kelvin).abs() < 1e-6, "{pascals}: {found}");
    }
}

#[test]
fn in_a_vacuum_it_is_never_liquid() {
    // A reactor's vessel is at a few pascals at most.
    assert_eq!(boils_c(10.0), None);
    assert_eq!(boils_c(23.0e6), None);
}
