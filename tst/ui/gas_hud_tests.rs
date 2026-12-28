//! Tests for [`crate::ui::gas_hud`], `#[path]`-included into it. The panel's rows need a running
//! gas, on a GPU; what is pure is tested here.

use super::*;

#[test]
fn a_force_reads_in_the_unit_that_suits_it() {
    assert_eq!(newtons(2.5), "2.500 N");
    assert_eq!(newtons(0.0123), "12.300 mN");
    assert_eq!(newtons(-4.5e-6), "-4.500 µN");
}

#[test]
fn the_layer_reads_as_its_height_above_the_floor_and_its_row() {
    let grid = GridView {
        size: [40, 20, 11],
        cell_m: 0.001,
    };
    // The first row is half a node above the floor.
    assert_eq!(layer_text(&grid, 0.0), "0.05 cm up, row 1 of 11");
    assert_eq!(layer_text(&grid, 1.0), "1.05 cm up, row 11 of 11");
}

#[test]
fn a_shape_the_grid_thickens_is_said_to_be_and_by_how_much() {
    assert_eq!(thickened_text(1.0), None);
    assert_eq!(thickened_text(1.04), None);
    let text = thickened_text(1.19).unwrap();
    assert!(text.contains("19% larger than drawn"), "{text}");
}
