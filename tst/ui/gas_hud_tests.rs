//! Tests for [`crate::ui::gas_hud`], `#[path]`-included into it. The panel's rows need a running
//! gas, on a GPU; what is pure is tested here.

use super::*;

#[test]
fn a_force_reads_in_the_unit_that_suits_it() {
    assert_eq!(newtons(2.5), "2.500 N");
    assert_eq!(newtons(0.0123), "12.300 mN");
    assert_eq!(newtons(-4.5e-6), "-4.500 µN");
}
