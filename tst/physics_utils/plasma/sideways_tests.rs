//! Tests for [`crate::physics_utils::plasma::sideways`], `#[path]`-included into it.

use super::*;

const STEEL: (f64, f64) = (200.0e9, 0.3);

fn section(wide_m: f64, deep_m: f64) -> Section {
    Section { wide_m, deep_m }
}

/// `J` and the most shear for `Gθ = 1`, of a bar `a` by `b`: `∇²φ = −2` with `φ = 0` round it, on a grid.
fn relaxed(a: f64, b: f64) -> (f64, f64) {
    let (n, m) = ((40.0 * a / b) as usize, 40);
    let h = b / m as f64;
    let mut phi = vec![vec![0.0_f64; m + 1]; n + 1];
    for _ in 0..4000 {
        for i in 1..n {
            for j in 1..m {
                let around = phi[i - 1][j] + phi[i + 1][j] + phi[i][j - 1] + phi[i][j + 1];
                phi[i][j] += 1.85 * (0.25 * (around + 2.0 * h * h) - phi[i][j]);
            }
        }
    }
    let j = 2.0 * h * h * phi.iter().flatten().sum::<f64>();
    let middle = &phi[n / 2];
    (j, (4.0 * middle[1] - middle[2]) / (2.0 * h))
}

#[test]
fn a_bar_twists_as_its_equation_has_it() {
    for (ratio, known) in [
        (1.0, 0.141),
        (1.5, 0.196),
        (2.0, 0.229),
        (4.0, 0.281),
        (10.0, 0.312),
    ] {
        assert!((twists(ratio, 1.0).0 - known).abs() < 0.001, "{ratio}");
    }
    for ratio in [1.0, 1.5, 3.0] {
        let (j, most) = relaxed(ratio, 1.0);
        let (c1, c2) = twists(ratio, 1.0);
        assert!((c1 * ratio / j - 1.0).abs() < 0.005, "{ratio}: {c1} {j}");
        // `τ = T / c₂ab²` with `T = J`.
        assert!(
            (c1 / c2 / most - 1.0).abs() < 0.005,
            "{ratio}: {} {most}",
            c1 / c2
        );
    }
}

/// A square coil far from the axis, `side` across, in `each` pieces a side.
fn square(side: f64, each: usize) -> Vec<(f64, f64)> {
    let far = 1.0e6;
    let corners = [(0.0, 0.0), (0.0, side), (side, side), (side, 0.0)];
    (0..4)
        .flat_map(|k| {
            let (a, b) = (corners[k], corners[(k + 1) % 4]);
            (0..each).map(move |i| {
                let t = i as f64 / each as f64;
                (far + a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1))
            })
        })
        .collect()
}

#[test]
fn between_stiff_braces_it_is_bent_as_a_beam_is() {
    // Braces that hardly give all round it, but for `2.4 m` in the middle of its top and of its bottom: each of those is a beam kept level at both ends.
    let joints = square(4.0, 40);
    let bars = vec![section(0.4, 0.6); joints.len()];
    let brace = |from, to| Brace {
        joints: (from, to),
        thick_m: 1.0e3,
        clear_m: 0.0,
    };
    let braces = [brace(152, 48), brace(72, 128)];
    // `1 MN` over the middle `0.8 m`, and as much the other way below.
    let mut pushes = vec![0.0; joints.len()];
    pushes[56..64].fill(1.0e6 / 8.0);
    pushes[136..144].fill(-1.0e6 / 8.0);
    let found = wrung(&joints, &bars, &pushes, &braces, 18 * 1_500_000, STEEL).unwrap();
    let end = 1.0e6 * (3.0 * 2.4 * 2.4 - 0.8 * 0.8) / (24.0 * 2.4);
    for (k, x, past) in [(48, 0.05, 0.0), (52, 0.45, 0.0), (60, 1.25, 0.45)] {
        let expected: f64 = 0.5e6 * x - end - 0.5 * 1.25e6 * past * past;
        let made = found.stretches[k].bending_n_m;
        let apart = made.abs() - expected.abs();
        assert!(apart.abs() < 0.04 * end, "{k}: {made} {expected}");
    }
}

#[test]
fn braced_all_round_it_is_a_shell_and_the_braces_bear_the_torque() {
    // A slight coil near the axis, pushed one way over the middle and the other way under it by as much torque, `R F`, with a brace of `0.2 m` beside every sixth part of it.
    let joints: Vec<(f64, f64)> = (0..120)
        .map(|k| {
            let a = 2.0 * PI * (f64::from(k) - 0.5) / 120.0;
            (7.0 - 4.0 * a.cos(), 5.0 * a.sin())
        })
        .collect();
    let next = |i: usize| joints[(i + 1) % 120];
    let out = |i: usize| 0.5 * (joints[i].0 + next(i).0);
    let long = |i: usize| (joints[i].0 - next(i).0).hypot(joints[i].1 - next(i).1);
    let bars = vec![section(0.06, 0.06); 120];
    let torque = |i: usize| match i {
        0 | 60 => 0.0,
        i if i < 60 => 1.0e6,
        _ => -1.0e6,
    };
    let pushes: Vec<f64> = (0..120).map(|i| torque(i) / out(i)).collect();
    let braces: Vec<Brace> = (0..12)
        .map(|k| Brace {
            joints: (10 * k, (10 * k + 10) % 120),
            thick_m: 0.2,
            clear_m: 0.0,
        })
        .collect();
    let found = wrung(&joints, &bars, &pushes, &braces, 18, STEEL).unwrap();
    // The shear `q` on each metre passes on the torque so far: `q R · 2πR/18 = T₀ − T(s)`. And what it is strained by must close up on itself: `∮ q / R ds = 0`.
    let mut sum = 0.0;
    let passed: Vec<f64> = (0..120)
        .map(|i| {
            sum += torque(i);
            sum - 0.5 * torque(i)
        })
        .collect();
    let pitch = |i: usize| 2.0 * PI * out(i) / 18.0;
    let around = |f: &dyn Fn(usize) -> f64| (0..120).map(|i| f(i) * long(i)).sum::<f64>();
    let whole = around(&|i| passed[i] / (out(i) * out(i) * pitch(i)));
    let first = whole / around(&|i| 1.0 / (out(i) * out(i) * pitch(i)));
    for (k, made) in found.braces_n.iter().enumerate() {
        let expected: f64 = (10 * k..10 * k + 10)
            .map(|i| (first - passed[i]) / (out(i) * pitch(i)) * long(i))
            .sum();
        assert!(
            (made - expected).abs() < 0.03 * 1.2e8,
            "{k}: {made:.3e} {expected:.3e}"
        );
    }
    // Pushed twice as hard, all is twice as much.
    let twice: Vec<f64> = pushes.iter().map(|p| 2.0 * p).collect();
    let double = wrung(&joints, &bars, &twice, &braces, 18, STEEL).unwrap();
    assert!((double.braces_n[1] / found.braces_n[1] - 2.0).abs() < 1.0e-6);
}

#[test]
fn pulled_and_sheared_at_once_is_more_than_either() {
    assert_eq!(together_pa(3.0, 2.0), 5.0);
    assert_eq!(together_pa(-3.0, 0.0), 3.0);
}
