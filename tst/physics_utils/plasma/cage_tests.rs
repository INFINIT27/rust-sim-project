//! Tests for [`crate::physics_utils::plasma::cage`], `#[path]`-included into it: beams held as textbooks have them bend, twist and are strained as they should be, and a part of the ring with its likenesses bears what the whole does.

use super::*;
use crate::physics_utils::plasma::bent::pushes_n_m;
use crate::physics_utils::plasma::stellarator::coils;
use std::f64::consts::PI;

/// A chain of beams of `bar` through `places`, its first joint held fast and `press` on its last: how the last moves and turns, and what the first piece bears.
fn held_fast(places: &[Place], beside: Place, bar: Bar, press: Place) -> ([f64; 6], Bears) {
    let mut members: Vec<Member> = places
        .windows(2)
        .enumerate()
        .map(|(k, pair)| {
            let along = less(pair[1], pair[0]);
            let end = end_follows(&ways(along, beside), [0.0; 3], [1.0; 3]);
            Member::new([k, k + 1], [end, end], bar, dot(along, along).sqrt())
        })
        .collect();
    // A stub far stiffer than the rest, whose other end does not move at all.
    let end = end_follows(&ways([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), [0.0; 3], [1.0; 3]);
    let stub = Bar::solid(3000.0, 3000.0);
    members.push(Member::new([0, 0], [end, [[0.0; 6]; 6]], stub, 1.0));
    let mut presses = vec![0.0; 6 * places.len()];
    let last = 6 * (places.len() - 1);
    presses[last..last + 3].copy_from_slice(&press);
    let moved = settle(&members, &vec![1.0; members.len()], presses).unwrap();
    let bears = members[0].bears(&moved, [0.0; 12]);
    (std::array::from_fn(|i| moved[last + i]), bears)
}

#[test]
fn a_beam_held_at_one_end_bends_as_it_should() {
    let bar = Bar::solid(0.4, 0.3);
    let (long, press) = (5.0, 1.0e6);
    let places: Vec<Place> = (0..=8)
        .map(|k| [long * f64::from(k) / 8.0, 0.0, 0.0])
        .collect();
    let shear_pa = 0.5 * STEEL_YOUNGS_PA / (1.0 + STEEL_POISSON);
    // `P L³/3EI + P L/κGA`, along either of its sides.
    for (way, bends, out) in [
        (1, 0.3 * 0.4_f64.powi(3) / 12.0, 0.2),
        (2, 0.4 * 0.3_f64.powi(3) / 12.0, 0.15),
    ] {
        let mut load = [0.0; 3];
        load[way] = press;
        let (moved, bears) = held_fast(&places, [0.0, 1.0, 0.0], bar, load);
        let exact = press * long.powi(3) / (3.0 * STEEL_YOUNGS_PA * bends)
            + press * long / (5.0 / 6.0 * 0.12 * shear_pa);
        assert!(
            (moved[way] / exact - 1.0).abs() < 1.0e-6,
            "{moved:?} {exact}"
        );
        let (bent, sheared) = (press * long * out / bends, press / (5.0 / 6.0 * 0.12));
        let all = (bent * bent + 3.0 * sheared * sheared).sqrt();
        assert!((bears.most_pa / all - 1.0).abs() < 1.0e-6);
    }
    // Pulled: `P L/EA`.
    let (moved, bears) = held_fast(&places, [0.0, 1.0, 0.0], bar, [press, 0.0, 0.0]);
    assert!((moved[0] / (press * long / (STEEL_YOUNGS_PA * 0.12)) - 1.0).abs() < 1.0e-6);
    assert!((bears.pulled_pa / (press / 0.12) - 1.0).abs() < 1.0e-6);
}

#[test]
fn a_bent_beam_pressed_out_of_its_plane_twists_and_bends() {
    // A quarter of a ring, held at one end and pressed at the other across its plane, by Castigliano's theorem:
    // `P R³ (π/4 / EI + (3π/4 − 2) / GJ)`, and `P R π/2 / κGA` for the shear.
    let bar = Bar::case(1.0, (0.3, 0.3));
    let (radius, press) = (6.0, 1.0e7);
    let count = 60;
    let places: Vec<Place> = (0..=count)
        .map(|k| {
            let (s, c) = (0.5 * PI * f64::from(k) / f64::from(count)).sin_cos();
            [radius * c, radius * s, 0.0]
        })
        .collect();
    let (moved, _) = held_fast(&places, [0.0, 0.0, 1.0], bar, [0.0, 0.0, press]);
    let shear_pa = 0.5 * STEEL_YOUNGS_PA / (1.0 + STEEL_POISSON);
    let exact = press
        * (radius.powi(3)
            * (0.25 * PI / (STEEL_YOUNGS_PA * bar.bends_m4[0])
                + (0.75 * PI - 2.0) / (shear_pa * bar.twists_m4))
            + 0.5 * PI * radius / (bar.sheared * bar.area_m2 * shear_pa));
    assert!(
        (moved[2] / exact - 1.0).abs() < 2.0e-3,
        "{} {exact}",
        moved[2]
    );
}

/// One of each kind of the stellarator's coils, and what they are pushed with.
fn sixth(corners: usize) -> (Vec<BentCoil>, Vec<Vec<Place>>) {
    let mut all = coils(13.0, 8.6, 20.0e6);
    for coil in &mut all {
        let every = coil.middle.len() / corners;
        coil.middle = coil.middle.iter().step_by(every).copied().collect();
    }
    let pushes = (0..6)
        .map(|k| pushes_n_m(&all, 4 * k, &|_| [0.0; 3]))
        .collect();
    ((0..6).map(|k| all[4 * k].clone()).collect(), pushes)
}

#[test]
fn a_part_with_its_likeness_bears_what_the_whole_does() {
    // Three parts on end: the six coils, their likenesses about `y` the other way about, and the six again half round the ring. With two parts alone the whole could slide along the line they are alike about.
    let (ones, pushes) = sixth(40);
    let holding = Holding {
        walls_m: (0.4, 0.3),
        shell_m: 0.3,
        open: 0.2,
        ports: &[],
        hub: (0.1, 0.5),
    };
    let ends = [Likeness::X, Likeness::Y];
    let part = cage(&ones, &pushes, ends, holding).unwrap();
    let mut all = ones.clone();
    let mut pushed = pushes.clone();
    for (coil, push) in ones.iter().zip(&pushes).rev() {
        let count = coil.middle.len();
        let turned = |p: Place| [-p[0], p[1], -p[2]];
        let middle = (0..count)
            .map(|k| turned(coil.middle[(count - k) % count]))
            .collect();
        all.push(BentCoil {
            middle,
            ..coil.clone()
        });
        pushed.push((0..count).map(|k| turned(push[count - 1 - k])).collect());
    }
    let half_round = |p: &Place| [-p[0], -p[1], p[2]];
    for (coil, push) in ones.iter().zip(&pushes) {
        let middle = coil.middle.iter().map(half_round).collect();
        all.push(BentCoil {
            middle,
            ..coil.clone()
        });
        pushed.push(push.iter().map(half_round).collect());
    }
    let whole = cage(&all, &pushed, ends, holding).unwrap();
    let most = part
        .moved
        .iter()
        .flatten()
        .map(|p| dot(*p, *p).sqrt())
        .fold(0.0, f64::max);
    for c in 0..6 {
        for k in 0..40 {
            let (a, b) = (part.moved[c][k], whole.moved[c][k]);
            let off = less(a, b);
            assert!(
                dot(off, off).sqrt() < 1.0e-4 * most,
                "coil {c}, {k}: {a:?} {b:?}"
            );
            let (a, b) = (part.cases[c][k].most_pa, whole.cases[c][k].most_pa);
            assert!((a - b).abs() < 1.0e-3 * a, "coil {c}, {k}: {a} {b}");
        }
    }
}

#[test]
fn told_in_fewer_pieces_it_bears_as_much_at_its_hardest() {
    let (ones, pushes) = sixth(40);
    let holding = Holding {
        walls_m: (0.4, 0.3),
        shell_m: 0.3,
        open: 0.2,
        ports: &[],
        hub: (0.1, 0.5),
    };
    let all = cage(&ones, &pushes, [Likeness::X, Likeness::Y], holding).unwrap();
    let few = all.in_fewer(4);
    let most = |of: &mut dyn Iterator<Item = &Bears>| of.map(|b| b.most_pa).fold(0.0, f64::max);
    for c in 0..6 {
        assert_eq!(few.cases[c].len(), 10);
        assert_eq!(few.hub[c].len(), 10);
        for k in 0..10 {
            // Those between two of its corners; and those within half a piece of a corner.
            let on = most(&mut all.cases[c][4 * k..4 * k + 4].iter());
            assert_eq!(few.cases[c][k].most_pa, on);
            let near = (0..5).map(|i| all.hub[c][(4 * k + 38 + i) % 40].as_ref());
            let near = most(&mut near.flatten());
            assert_eq!(few.hub[c][k].as_ref().map_or(0.0, |b| b.most_pa), near);
            let shell = most(&mut all.shells[c][4 * k..4 * k + 4].iter().flatten());
            assert_eq!(few.shells[c][k].as_ref().map_or(0.0, |b| b.most_pa), shell);
        }
    }
    assert_eq!(few.steel_m3, all.steel_m3);
}

#[test]
fn with_nothing_between_them_the_coils_are_not_held() {
    let (ones, pushes) = sixth(40);
    let holding = Holding {
        walls_m: (0.4, 0.3),
        shell_m: 0.3,
        open: 1.1,
        ports: &[],
        hub: (0.0, 0.0),
    };
    assert!(cage(&ones, &pushes, [Likeness::X, Likeness::Y], holding).is_none());
}
