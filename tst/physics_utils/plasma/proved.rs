//! What Lean works out of the formulas it proves things of, at given numbers: `proofs/values.csv`, written by `lake exe values`. A test that holds the
//! Rust to them shows that it runs the same formulas.

/// Hold `value` to what Lean makes of `name`.
pub(crate) fn holds(name: &str, value: f64) {
    let proved: f64 = include_str!("../../../proofs/values.csv")
        .lines()
        .find_map(|line| line.split_once(',').filter(|(n, _)| *n == name))
        .unwrap_or_else(|| panic!("no {name} in proofs/values.csv"))
        .1
        .trim()
        .parse()
        .unwrap();
    assert!(
        (value - proved).abs() <= 1.0e-12 * proved.abs(),
        "{name}: {value} here, {proved} proved"
    );
}
