//! Tests for [`crate::fluid::analytic`], `#[path]`-included into it: each solution against what
//! SWASHES says of it, before the solver is held to it.

use super::*;

const G: f64 = 9.81;

#[test]
fn the_critical_depth_is_where_the_froude_number_is_one() {
    for q in [0.18, 1.53, 4.42] {
        let h = critical_depth(q, G);
        let froude = (q / h) / (G * h).sqrt();
        assert!((froude - 1.0).abs() < 1e-12, "q {q}: Fr {froude}");
    }
}

#[test]
fn both_bernoulli_depths_keep_the_head() {
    let (q, z) = (4.42, 0.1);
    let head = 2.0 + q * q / (2.0 * G * 4.0);
    for branch in [Branch::Subcritical, Branch::Supercritical] {
        let h = bernoulli_depth(z, q, head, G, branch);
        let kept = h + z + q * q / (2.0 * G * h * h);
        assert!((kept - head).abs() < 1e-10, "{branch:?}: {kept}");
        let froude = (q / h) / (G * h).sqrt();
        match branch {
            Branch::Subcritical => assert!(froude < 1.0),
            Branch::Supercritical => assert!(froude > 1.0),
        }
    }
    // Above the crest of what the head can carry, the critical depth.
    let crest = head - 1.5 * critical_depth(q, G);
    let h = bernoulli_depth(crest + 0.01, q, head, G, Branch::Subcritical);
    assert!((h - 2.0 * (head - crest - 0.01) / 3.0).abs() < 1e-12);
}

#[test]
fn ritters_parabola_joins_the_reservoir_and_the_dry_bed() {
    // SWASHES §4.1.2: h_l = 0.005 m, x0 = 5 m, at T = 6 s.
    let (hl, x0, t) = (0.005, 5.0, 6.0);
    let c = (G * hl).sqrt();
    let (xa, xb) = (x0 - t * c, x0 + 2.0 * t * c);
    assert_eq!(ritter(hl, x0, G, t, xa - 1e-9), (hl, 0.0));
    assert!((ritter(hl, x0, G, t, xa + 1e-9).0 - hl).abs() < 1e-9);
    assert!(ritter(hl, x0, G, t, xb - 1e-9).0 < 1e-12);
    assert_eq!(ritter(hl, x0, G, t, xb + 1e-9), (0.0, 0.0));
    // At the dam the depth is 4/9 of the reservoir's, moving at 2/3 of its wave speed.
    let (h, u) = ritter(hl, x0, G, t, x0);
    assert!((h / hl - 4.0 / 9.0).abs() < 1e-12);
    assert!((u / c - 2.0 / 3.0).abs() < 1e-12);
}

#[test]
fn stokers_shock_conserves_mass_and_momentum() {
    // SWASHES §4.1.1: h_l = 0.005 m, h_r = 0.001 m, x0 = 5 m, T = 6 s.
    let (hl, hr, x0, t) = (0.005, 0.001, 5.0, 6.0);
    let cm = stoker_middle_celerity(hl, hr, G);
    let (hm, um) = (cm * cm / G, 2.0 * ((G * hl).sqrt() - cm));
    // The shock's speed from x_C, and Rankine–Hugoniot across it from the middle state to h_r at
    // rest: mass s(h_m − h_r) = h_m u_m; momentum s h_m u_m = h_m u_m² + g(h_m² − h_r²)/2.
    let s = 2.0 * cm * cm * ((G * hl).sqrt() - cm) / (cm * cm - G * hr);
    assert!((s * (hm - hr) - hm * um).abs() < 1e-12);
    assert!((s * hm * um - (hm * um * um + 0.5 * G * (hm * hm - hr * hr))).abs() < 1e-12);
    // The pieces join: the rarefaction's foot is the middle state.
    let xb = x0 + t * (2.0 * (G * hl).sqrt() - 3.0 * cm);
    let (h, u) = stoker(hl, hr, x0, G, t, xb - 1e-9);
    assert!((h - hm).abs() < 1e-9 && (u - um).abs() < 1e-8);
    assert_eq!(stoker(hl, hr, x0, G, t, 9.99), (hr, 0.0));
}

#[test]
fn a_jump_between_conjugate_depths_has_no_residual() {
    // Bélanger's conjugate depth, h2 = (h1/2)(√(1 + 8Fr₁²) − 1), is where the residual vanishes.
    let (q, h1) = (0.18, 0.05);
    let froude = (q / h1) / (G * h1).sqrt();
    let h2 = 0.5 * h1 * ((1.0 + 8.0 * froude * froude).sqrt() - 1.0);
    assert!(hydraulic_jump_residual(q, h1, h2, G).abs() < 1e-12);
    assert!(hydraulic_jump_residual(q, h1, 1.1 * h2, G).abs() > 1e-4);
}
