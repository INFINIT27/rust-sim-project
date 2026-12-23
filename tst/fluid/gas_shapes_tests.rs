//! Tests for [`crate::fluid::gas_shapes`], `#[path]`-included into it: each shape's distance at
//! points where it is known, and the crossings. That the solver's links meet each shape's surface
//! is tested with the solver (`lattice_boltzmann_3d_tests.rs`).

use super::*;

#[test]
fn a_block_s_distance_is_quilez_s_rounded_box() {
    let block = Shape3d::Block {
        centre: [1.0, 2.0, 3.0],
        half: [4.0, 3.0, 2.0],
        rounding: 0.5,
    };
    // At the centre, the nearest face is the smallest half-size away.
    assert!((block.distance([1.0, 2.0, 3.0]) + 2.0).abs() < 1e-12);
    // Straight out of a face, the distance to it.
    assert!((block.distance([1.0 + 4.0 + 1.5, 2.0, 3.0]) - 1.5).abs() < 1e-12);
    // Out past an edge along z, the distance to its rounded edge, a quarter-circle about a line
    // `0.5` in from both faces.
    let (dx, dy) = (1.0, 2.0);
    let edge = block.distance([1.0 + 4.0 + dx, 2.0 + 3.0 + dy, 3.0]);
    assert!((edge - ((dx + 0.5f64).hypot(dy + 0.5) - 0.5)).abs() < 1e-12);
    // The very corner of the sharp box is outside the rounded one.
    assert!(!block.contains([5.0, 5.0, 5.0]));
}

#[test]
fn a_naca_section_has_report_460_s_thickness_and_camber() {
    // A 0012 is thickest near 30 % of its chord, at very nearly half its thickness either side.
    let half = naca_thickness(0.12, 0.3);
    assert!((half - 0.06).abs() < 1e-4, "{half}");
    // Pointed at the nose, and closed to a thin trailing edge (`0.00126` of the chord for 0012).
    assert_eq!(naca_thickness(0.12, 0.0), 0.0);
    assert!((naca_thickness(0.12, 1.0) - 0.00126).abs() < 1e-5);
    // A 2412's mean line is `m = 0.02` high at `p = 0.4`, smooth through it, and meets the chord at
    // both ends.
    assert!((naca_mean_line(0.02, 0.4, 0.4) - 0.02).abs() < 1e-15);
    assert!(naca_mean_line(0.02, 0.4, 0.0).abs() < 1e-15);
    assert!(naca_mean_line(0.02, 0.4, 1.0).abs() < 1e-15);
    let (a, b) = (
        naca_mean_line(0.02, 0.4, 0.4 - 1e-6),
        naca_mean_line(0.02, 0.4, 0.4 + 1e-6),
    );
    assert!((a - b).abs() < 1e-12);
    // A symmetric section has none.
    assert_eq!(naca_mean_line(0.0, 0.0, 0.5), 0.0);
}

#[test]
fn a_wing_s_surface_is_its_section_turned_by_its_angle() {
    let wing = |angle: f64| Shape3d::Wing {
        leading: [10.0, 5.0, 7.0],
        chord: 20.0,
        span: 8.0,
        camber: 0.0,
        camber_at: 0.0,
        thickness: 0.12,
        angle,
    };
    let level = wing(0.0);
    // At 30 % of the chord its surface is `0.06 c` above and below the chord line.
    let top = 7.0 + 20.0 * naca_thickness(0.12, 0.3);
    assert!(level.distance([16.0, 5.0, top]).abs() < 1e-12);
    assert!(level.distance([16.0, 5.0, 14.0 - top]).abs() < 1e-12);
    assert!(level.contains([16.0, 5.0, 7.0]));
    // Symmetric about its chord line, and bounded by its span.
    assert_eq!(
        level.distance([20.0, 5.0, 7.3]),
        level.distance([20.0, 5.0, 6.7])
    );
    assert!(!level.contains([16.0, 9.1, 7.0]));
    // Tilted nose up by 10°, its trailing edge drops `c sin 10°` below its leading edge.
    let tilted = wing(10f64.to_radians());
    let (sin, cos) = 10f64.to_radians().sin_cos();
    let near_tail = 0.95 * 20.0;
    assert!(tilted.contains([10.0 + near_tail * cos, 5.0, 7.0 - near_tail * sin]));
    assert!(!tilted.contains([10.0 + near_tail, 5.0, 7.0]));
}

#[test]
fn ahmed_s_body_has_its_published_proportions() {
    let length = 104.4;
    let slant = 25f64.to_radians();
    let car = Shape3d::Ahmed {
        nose: [0.0, 0.0, 5.0],
        length,
        slant,
    };
    let (width, height) = (38.9, 28.8);
    // Inside in the middle; its faces where the published sizes put them.
    assert!(car.contains([50.0, 0.0, 5.0 + 14.4]));
    assert!((car.distance([50.0, 0.5 * width + 2.0, 19.4]) - 2.0).abs() < 1e-9);
    assert!((car.distance([50.0, 0.0, 5.0 + height + 2.0]) - 2.0).abs() < 1e-9);
    assert!((car.distance([50.0, 0.0, 3.0]) - 2.0).abs() < 1e-9);
    assert!((car.distance([length + 2.0, 0.0, 10.0]) - 2.0).abs() < 1e-9);
    // Its nose is rounded by `100 mm`: a point just ahead of the front face's middle is outside,
    // and the corner where the front, the roof and a side would meet is cut away.
    assert!((car.distance([-1.0, 0.0, 19.4]) - 1.0).abs() < 1e-9);
    assert!(!car.contains([1.0, 0.5 * width - 1.0, 5.0 + height - 1.0]));
    // The slant: the roof ends `222 mm cos 25°` from the back, and the back is lower by
    // `222 mm sin 25°`.
    let roof_end = length - 22.2 * slant.cos();
    assert!(car.contains([roof_end - 1.0, 0.0, 5.0 + height - 0.1]));
    assert!(!car.contains([length - 0.1, 0.0, 5.0 + height - 0.1]));
    let back_top = 5.0 + height - 22.2 * slant.sin();
    assert!(car.contains([length - 0.1, 0.0, back_top - 0.2]));
    assert!(!car.contains([length - 0.1, 0.0, back_top + 0.2]));
}

#[test]
fn crossings_meet_the_surface_and_skip_nothing_thin() {
    let block = Shape3d::Block {
        centre: [0.0; 3],
        half: [1.0; 3],
        rounding: 0.0,
    };
    // From outside, straight in: the face, `0.3` of the way along.
    let q = block.crossing([1.3, 0.2, 0.1], [-1.0, 0.0, 0.0]).unwrap();
    assert!((q - 0.3).abs() < 1e-12, "{q}");
    // A thin plate in the middle of a link is found, not stepped over.
    let plate = Shape3d::Block {
        centre: [0.5, 0.0, 0.0],
        half: [0.02, 1.0, 1.0],
        rounding: 0.0,
    };
    let q = plate.crossing([0.0; 3], [1.0, 0.0, 0.0]).unwrap();
    assert!((q - 0.48).abs() < 1e-12, "{q}");
    // A link that misses has none.
    assert_eq!(plate.crossing([0.0, 3.0, 0.0], [1.0, 0.0, 0.0]), None);
}
