//! Tests for [`crate::physics_utils::plasma::structure`], `#[path]`-included into it: against a straight beam, a hoop, the forces of ITER's design documents, and
//! `proofs/Reactor/Structure.lean`.

use super::*;
use crate::physics_utils::plasma::constants::ITER;

/// So far from the axis that the push is the same everywhere: `1 N` a metre for a load of this.
const FAR: f64 = 1.0e7;

fn section(wide_m: f64, deep_m: f64) -> Section {
    Section { wide_m, deep_m }
}

/// An arc of a circle of `1 m`, `half` radians each way of its top, from left to right.
fn arc(half: f64) -> Vec<(f64, f64)> {
    (0..=60)
        .map(|k| {
            let a = half * (1.0 - f64::from(k) / 30.0);
            (FAR - a.sin(), a.cos())
        })
        .collect()
}

#[test]
fn a_straight_bar_bends_as_the_textbooks_have_it() {
    let way: Vec<_> = (0..=40).map(|k| (FAR + 0.1 * f64::from(k), 0.0)).collect();
    let bars = [section(0.8, 0.3); 40];
    // `p L² / 8` between hinges, slide or not, and `p L² / 12` where it is clamped.
    for (ends, bending) in [
        (Ends::Pinned, 2.0),
        (Ends::Sliding, 2.0),
        (Ends::Clamped, 4.0 / 3.0),
    ] {
        let found = borne(&way, &bars, FAR, ends);
        assert!(
            (found.bending_n_m.abs() / bending - 1.0).abs() < 0.01,
            "{ends:?}: {found:?}"
        );
        assert!(found.held_n.iter().all(|f| (f - 2.0).abs() < 1.0e-6));
    }
}

#[test]
fn a_hoop_between_two_hinges_is_only_pulled() {
    let way = arc(1.2);
    let bars = vec![section(1.0, 0.1); way.len() - 1];
    let held = borne(&way, &bars, FAR, Ends::Pinned);
    // `p R`: 1 N a metre, 1 m round.
    assert!((held.pull_n.abs() - 1.0).abs() < 0.01, "{held:?}");
    assert!(held.bending_n_m.abs() < 2.0e-3, "{held:?}");
    // Let slide, it is bent by `p / 2 (y² − x (L − x))` at its top.
    let slid = borne(&way, &bars, FAR, Ends::Sliding);
    let (half, high) = (1.2_f64.sin(), 1.0 - 1.2_f64.cos());
    let expected = 0.5 * (high * high - half * half);
    assert!(
        (slid.bending_n_m.abs() / expected.abs() - 1.0).abs() < 0.01,
        "{slid:?}"
    );
    assert!(slid.most_pa > 10.0 * held.most_pa);
}

#[test]
fn each_way_round_is_the_same_bar_pushed_the_other_way() {
    let way: Vec<(f64, f64)> = [(5.0, 0.0), (5.5, -0.8), (6.8, -1.0), (7.4, 0.3)].to_vec();
    let bars = [section(0.8, 0.2), section(0.8, 0.3), section(0.2, 0.3)];
    let mut back = way.clone();
    back.reverse();
    let mut turned = bars;
    turned.reverse();
    for ends in [Ends::Pinned, Ends::Clamped] {
        let one = borne(&way, &bars, 1.0e6, ends);
        let two = borne(&back, &turned, -1.0e6, ends);
        assert!((one.most_pa / two.most_pa - 1.0).abs() < 1.0e-6);
        assert!((one.held_n[0] / two.held_n[1] - 1.0).abs() < 1.0e-6);
    }
}

#[test]
fn iters_coil_pulls_as_hard_as_is_published() {
    // ITER, Plant Description Document (2001), ch. 2.1, Table 2.1.1-1: 9.13 MA in each of 18, and 205 MN up on half of one.
    let load_n = coil_load_n(&ITER, 18);
    let current_a = 2.0 * load_n / (ITER.field_t * ITER.major_radius_m);
    assert!((current_a / 9.13e6 - 1.0).abs() < 0.01, "{current_a}");
    // Over the winding, as modelled: from 2.71 m out to 10.75.
    let up_n = load_n * (10.75_f64 / 2.71).ln();
    assert!((up_n / 205.0e6 - 1.0).abs() < 0.03, "{up_n}");
}

#[test]
fn iters_halo_current_pushes_as_hard_as_is_published() {
    // The same, ch. 2.2, Table 2.2-7: 3.9 MPa at most, in the worst slow one downwards. The middle of its inner wall is about 3.4 m out.
    let found = halo_pressure_pa(&ITER, 3.425);
    assert!((found / 3.9e6 - 1.0).abs() < 0.03, "{found}");
    // And §2.4.6: 0.29 of 15 MA, twice, over 54 cassettes.
    assert!((halo_a(&ITER) / 54.0 - 161.0e3).abs() < 1.0e3);
}

#[test]
fn its_inner_wall_is_strained_about_as_published() {
    // The same, Table 2.2-10: 129 MPa right through it under the coils' fast discharge and a lesser halo current, 1.6 and 2.2 MPa (Table 2.2-7), its
    // weight and its water with them.
    let found = hoop_pa(1.6e6 + 2.2e6, 3.425, 0.12);
    assert!((0.8..1.0).contains(&(found / 129.0e6)), "{found}");
}

#[test]
fn an_unbent_coil_is_not_bent() {
    let (leg, outer) = (3.0, 11.0);
    let half = unbent(leg, outer, 200);
    assert_eq!(half[0], (outer, 0.0));
    assert!((half[200].0 - leg).abs() < 1.0e-9);
    let whole: Vec<(f64, f64)> = half
        .iter()
        .rev()
        .copied()
        .chain(half.iter().skip(1).map(|&(r, z)| (r, -z)))
        .collect();
    let bars = vec![section(0.7, 0.9); whole.len() - 1];
    let load_n = coil_load_n(&ITER, 18);
    let found = borne(&whole, &bars, load_n, Ends::Clamped);
    // The same pull everywhere: half of what pulls its halves apart.
    let pull_n = 0.5 * load_n * (outer / leg).ln();
    assert!(
        (found.pull_n.abs() / pull_n - 1.0).abs() < 0.01,
        "{found:?}"
    );
    let pulled = bars[0].strained_pa(pull_n, 0.0);
    assert!(found.most_pa < 1.05 * pulled, "{found:?}");
    // A round one between the same two places is.
    let round: Vec<(f64, f64)> = (0..=100)
        .map(|k| {
            let a = PI * (1.0 - f64::from(k) / 100.0);
            (7.0 + 4.0 * a.cos(), 4.0 * a.sin())
        })
        .collect();
    let bent = borne(&round, &vec![bars[0]; 100], load_n, Ends::Clamped);
    assert!(bent.most_pa > 1.5 * found.most_pa, "{bent:?}");
}

#[test]
fn its_outside_is_found_from_its_height() {
    let outer = unbent_outer_m(3.0, 7.0);
    let high = unbent(3.0, outer, 400)
        .iter()
        .map(|p| p.1)
        .fold(0.0, f64::max);
    assert!((high - 7.0).abs() < 1.0e-6);
    assert!(unbent_outer_m(3.0, 8.0) > outer);
}

#[test]
fn moving_its_hinges_strains_an_arch_and_less_if_it_is_thinner() {
    let way = arc(1.2);
    let thick = vec![section(1.0, 0.1); way.len() - 1];
    let thin = vec![section(1.0, 0.05); way.len() - 1];
    let [a, b] = [&thick, &thin].map(|bars| moved_apart_pa_m(&way, bars, 2.0e11));
    // Bending goes as the depth, for a given shape; the pull is small beside it.
    assert!((a / b - 2.0).abs() < 0.1, "{a} {b}");
    // By Castigliano: a thrust `E I / ∫ y² ds` a metre, and its bending at the top.
    let (half, base) = (1.2_f64, 1.2_f64.cos());
    let sum = half + half * 2.0 * base * base + half.sin() * half.cos() - 4.0 * base * half.sin();
    let expected = 2.0e11 * 0.05 / sum * (1.0 - base);
    assert!((a / expected - 1.0).abs() < 0.12, "{a} {expected}");
}

#[test]
fn the_formulas_are_the_ones_proved_of() {
    use crate::physics_utils::plasma::proved::holds;
    holds("strained", section(0.8, 0.3).strained_pa(2.5, 0.3));
    // As many coils more, each as much narrower: bent sideways the more, pulled and bent in its plane no more.
    holds("bent_over", section(0.3, 0.8).bent_over_pa(2.5));
    let share = 18.0 / 24.0;
    let more = section(share * 0.3, 0.8);
    holds("bent_over_more", more.bent_over_pa(share * 2.5));
    let [few, many] = [
        section(0.3, 0.8).strained_pa(2.5, 0.3),
        more.strained_pa(share * 2.5, share * 0.3),
    ];
    assert!((many / few - 1.0).abs() < 1.0e-12, "{many} {few}");
    let pressure = halo_pressure_pa(&ITER, 3.4) * 2.0 * PI * 1.0e-6;
    holds("halo_pressure", pressure);
    // `bending`, of a bar that goes from hinge to hinge by (1, −½), thrust and all: what the sum over its pieces comes to.
    let way = [(FAR, 0.0), (FAR + 1.0, -0.5), (FAR + 4.0, 0.0)];
    let bars = [section(1.0, 1.0); 2];
    let found = borne(&way, &bars, 3.0 * FAR, Ends::Sliding);
    let (x, y) = (found.at_m.0 - FAR, found.at_m.1);
    let expected = 1.5 * (x * (4.0 - x) - y * y);
    assert!((found.bending_n_m.abs() / expected - 1.0).abs() < 0.01);
}

#[test]
fn a_bar_is_stretched_on_the_side_it_is_pushed_to() {
    // Straight up at ten metres, pushed to its left, which is towards the axis; and down, pushed away from it.
    for up in [1.0, -1.0] {
        let way: Vec<_> = (0..=20).map(|k| (10.0, up * 0.2 * f64::from(k))).collect();
        let bars = vec![section(0.5, 0.4); 20];
        let (all, each) = borne_all_along(&way, &bars, 1.0e7, Ends::Pinned);
        let middle = each[10];
        let [left, right] =
            [0.2, -0.2].map(|m| bars[10].along_pa(middle.pull_n, middle.bending_n_m, m));
        assert!(left > 0.0 && right < 0.0, "{left} {right}");
        assert!((left / all.most_pa - 1.0).abs() < 1.0e-6, "{left} {all:?}");
    }
}
