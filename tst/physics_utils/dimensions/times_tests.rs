//! Tests for [`crate::physics_utils::dimensions::times`].

use super::*;
use crate::physics_utils::plasma::proved::holds;

#[test]
fn the_formula_is_the_one_proved_of() {
    holds("dim_turning", turning_squared(1.5, 2.5));
}

/// The wave put into its equation, by differences: `u_tt + u_ss = u_xx`, `s` being the second time.
#[test]
fn such_a_wave_obeys_the_wave_equation() {
    let (k, q) = (1.3_f64, 2.1_f64);
    let rate = growth_rate(k, q);
    let u = |t: f64, s: f64, x: f64| (rate * t).exp() * (q * s).cos() * (k * x).cos();
    let (t, s, x, h) = (0.4, 0.3, 0.2, 1.0e-3);
    let second = |f: &dyn Fn(f64) -> f64| (f(h) - 2.0 * f(0.0) + f(-h)) / (h * h);
    let left =
        second(&|d| u(t + d, s, x)) + second(&|d| u(t, s + d, x)) - second(&|d| u(t, s, x + d));
    assert!(left.abs() < 1.0e-5, "{left}");
}

/// Twice as fine a fault along the second time grows some twice as fast, with no end to it; with one time none grows.
#[test]
fn finer_faults_grow_faster_and_with_one_time_none_does() {
    for i in 0..20 {
        let q = 10.0 * 2.0_f64.powi(i);
        assert!(growth_rate(1.0, 2.0 * q) > 1.99 * growth_rate(1.0, q));
        assert_eq!(growth_rate(q, 0.0), 0.0);
    }
}
