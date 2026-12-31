//! Unit tests for the [`crate::projects::interstellar::attitude`] module.
//!
//! Compiled as a private `#[cfg(test)] mod tests` inside `src/projects/interstellar/attitude.rs` via
//! `#[path]`.

use bevy::math::DVec3;

use super::*;
use crate::projects::interstellar::constants::ATTITUDES;

/// A direction in a scene as the body's own latitude and longitude, degrees.
fn seen_from(turn: DQuat, towards: DVec3) -> (f64, f64) {
    let own = turn.inverse() * towards.normalize();
    (
        own.y.asin().to_degrees(),
        (-own.z).atan2(own.x).to_degrees(),
    )
}

#[test]
fn it_is_noon_at_greenwich_at_the_start_of_j2000() {
    // J2000 is noon on 1 January 2000 in terrestrial time, which ran 64 seconds ahead of Greenwich's:
    // 0.27° of turning. The Sun was at ecliptic longitude 280.37°, 23.03° south, and 3.3 minutes
    // behind the clock, 0.83° (NOAA's low-precision solar formulas): over 1.10° east in all.
    let earth = attitude_of("Earth").unwrap();
    let sun = 280.37_f64.to_radians();
    let (latitude, longitude) = seen_from(earth.after(0.0), DVec3::new(sun.cos(), 0.0, -sun.sin()));
    assert!((latitude + 23.03).abs() < 0.05, "{latitude}");
    assert!((longitude - 1.10).abs() < 0.1, "{longitude}");

    // Six hours on, it is noon 90° further west.
    let (_, later) = seen_from(
        earth.after(21_600.0),
        DVec3::new(sun.cos(), 0.0, -sun.sin()),
    );
    assert!((later - longitude + 90.0).abs() < 0.3, "{later}");
}

#[test]
fn every_planet_leans_as_published() {
    // The obliquity to its own orbit, and that orbit's inclination to the ecliptic, degrees: NASA's
    // Planetary Fact Sheet, <https://nssdc.gsfc.nasa.gov/planetary/factsheet/>. The scenes put every
    // orbit in the ecliptic, so the two differ by up to the inclination.
    for (name, obliquity, inclination) in [
        ("Mercury", 0.034, 7.0),
        ("Venus", 177.4, 3.4),
        ("Earth", 23.4, 0.0),
        ("Mars", 25.2, 1.8),
        ("Jupiter", 3.1, 1.3),
        ("Saturn", 26.7, 2.5),
        ("Uranus", 97.8, 0.8),
        ("Neptune", 28.3, 1.8),
    ] {
        let attitude = attitude_of(name).unwrap();
        // The IAU's north is the pole on the ecliptic's north side; the fact sheet's is the one the
        // body turns anticlockwise about.
        let about = attitude.pole() * attitude.spin_deg_day.signum();
        let lean = about.y.acos().to_degrees();
        assert!(
            (lean - obliquity).abs() <= inclination + 0.1,
            "{name}: {lean}"
        );
    }
}

#[test]
fn the_turn_carries_the_pole_and_spins_about_it_the_right_way() {
    for attitude in ATTITUDES {
        let turn = attitude.after(0.0);
        assert!((turn * DVec3::Y - attitude.pole()).length() < 1e-12);
        // An hour on, longitude 0 has moved about the pole by its rate, eastward if that is positive.
        let hour = 3_600.0;
        let (before, after) = (turn * DVec3::X, attitude.after(hour) * DVec3::X);
        let swept = before.cross(after).dot(attitude.pole()).asin().to_degrees();
        assert!(
            (swept - attitude.spin_deg_day / 24.0).abs() < 1e-9,
            "{}: {swept}",
            attitude.name
        );
    }
}

#[test]
fn a_facing_moon_shows_longitude_zero_and_keeps_its_pole() {
    let moon = attitude_of("Moon").unwrap();
    assert_eq!(moon.faces, Some("Earth"));
    for k in 0..12 {
        let along = f64::from(k) * 0.5;
        let towards = DVec3::new(along.cos(), 0.0, -along.sin()) * 0.384;
        let turn = moon.facing(towards).unwrap();
        let (latitude, longitude) = seen_from(turn, towards);
        assert!(longitude.abs() < 1e-9, "{longitude}");
        // The Moon's equator leans 1.5° to the ecliptic, so the Earth goes that far north and south;
        // the nodding of its pole that is left out adds up to 1.6°.
        assert!(latitude.abs() < 3.2, "{latitude}");
        assert!((turn * DVec3::Y - moon.pole()).length() < 1e-12);
    }
    assert!(moon.facing(moon.pole()).is_none());
}
