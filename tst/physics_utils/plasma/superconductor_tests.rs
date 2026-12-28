//! Tests for [`crate::physics_utils::plasma::superconductor`]: ITER's strand and cable against what is published of them.
//!
//! Compiled into `src/physics_utils/plasma/superconductor.rs` via `#[path]`.

use super::*;

/// ITER's toroidal cable: 900 strands, 68 kA, 11.8 T, 5 K, squeezed by `strain`.
fn cable(strain: f64) -> Cable {
    Cable {
        strands: 900.0,
        current_a: 68.0e3,
        field_t: 11.8,
        kelvin: 5.0,
        strain,
    }
}

#[test]
fn a_strand_carries_about_what_iters_were_bought_for() {
    // 190 A at 12 T and 4.2 K: Védrine (2014), arXiv:1501.07169, Table 8. A bare strand is hardly strained.
    let bare = strand_a(12.0, 4.2, -0.001);
    assert!((bare / 190.0 - 1.0).abs() < 0.1, "{bare}");
}

#[test]
fn field_heat_and_strain_each_cost_current_and_too_much_ends_it() {
    let usual = strand_a(11.8, 5.0, -0.005);
    assert!(strand_a(12.8, 5.0, -0.005) < usual);
    assert!(strand_a(11.8, 6.0, -0.005) < usual);
    assert!(strand_a(11.8, 5.0, -0.007) < usual);
    assert_eq!(strand_a(40.0, 5.0, 0.0), 0.0);
    assert_eq!(strand_a(1.0, 17.0, 0.0), 0.0);
    assert_eq!(strand_a(5.0, 5.0, -0.5), 0.0);
}

#[test]
fn iters_coils_have_the_margin_published_and_lose_it_a_little_past_their_field() {
    let cable = cable(-0.0068);
    let margin = cable.margin_k(1.0);
    assert!((margin - 0.8).abs() < 0.03, "{margin}");
    assert!(cable.margin_k(0.9) > margin);
    assert!(cable.margin_k(1.05) > 0.0 && cable.margin_k(1.07) < 0.0);
}
