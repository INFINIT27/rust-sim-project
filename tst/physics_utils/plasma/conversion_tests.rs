//! Tests for [`crate::physics_utils::plasma::conversion`], `#[path]`-included into it.

use super::*;
use crate::physics_utils::plasma::constants::{ROUTE_HELIUM, ROUTE_SALT, ROUTE_WATER};

#[test]
fn the_eus_demo_makes_what_is_published() {
    // Barucca et al. (2022), Tables 5 and 9: 33.9% with water, 37.6% with helium, whose divertor gives 251.2 of its 2366.2 MW.
    let water = ROUTE_WATER.efficiency(0.1).unwrap();
    assert!((water - 0.339).abs() < 0.003, "{water}");
    let helium = ROUTE_HELIUM.efficiency(251.2 / 2366.2).unwrap();
    assert!((helium - 0.376).abs() < 0.003, "{helium}");
}

#[test]
fn helium_gives_back_at_its_pumps_what_it_gains_at_the_turbine() {
    let left = |route: Route| route.efficiency(0.106).unwrap() - route.pumps;
    assert!((left(ROUTE_HELIUM) - left(ROUTE_WATER)).abs() < 0.01);
    assert!(left(ROUTE_SALT) > left(ROUTE_WATER) + 0.08);
}

#[test]
fn hotter_is_better_and_nothing_is_said_of_what_is_not_known() {
    let at = |turbine_c: f64| Route {
        turbine_c,
        ..ROUTE_SALT
    };
    assert!(at(700.0).efficiency(0.0) > at(600.0).efficiency(0.0));
    assert_eq!(at(800.0).efficiency(0.0), None);
    // Carbon dioxide passes steam only at some 600 °C.
    let steam = |turbine_c: f64| Route {
        turbine_c,
        ..ROUTE_HELIUM
    };
    assert!(at(550.0).efficiency(0.0) < steam(550.0).efficiency(0.0));
    assert!(at(640.0).efficiency(0.0) > steam(640.0).efficiency(0.0));
}
