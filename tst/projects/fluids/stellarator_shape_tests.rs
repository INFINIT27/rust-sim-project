//! Tests for [`crate::projects::fluids::stellarator_shape`], `#[path]`-included into it: what is drawn is where the coils, the shell and the plasma are reckoned to be, and as strained.

use super::*;
use crate::projects::fluids::reactor::{ReactorMachine, ReactorSettings};
use std::sync::OnceLock;

fn shape() -> &'static Shape {
    static SHAPE: OnceLock<Shape> = OnceLock::new();
    SHAPE.get_or_init(|| {
        let settings = ReactorSettings::default().with_machine(ReactorMachine::Stellarator);
        let started = std::time::Instant::now();
        let shape = Shape::new(&REACTOR_STELLARATOR, &settings.discharge(1240.0), 7.0).unwrap();
        println!("{:.1?}", started.elapsed());
        shape
    })
}

fn apart_m(a: Place, b: Place) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

#[test]
fn the_shell_goes_from_each_coil_to_the_one_beside_it() {
    let shape = shape();
    assert_eq!(shape.coils.len(), 4 * KINDS);
    let round = |coil: usize| {
        let middle = &shape.coils[coil].middle;
        let sum = middle
            .iter()
            .fold([0.0; 2], |s, p| [s[0] + p[0], s[1] + p[1]]);
        sum[1].atan2(sum[0])
    };
    let mut order: Vec<usize> = (0..shape.coils.len()).collect();
    order.sort_by(|a, b| round(*a).total_cmp(&round(*b)));
    // Every two neighbours round the ring are joined, and no others.
    let mut joined: Vec<[usize; 2]> = shape
        .plates
        .iter()
        .map(|p| {
            let [a, b] = p.ends.map(|e| e.0);
            [a.min(b), a.max(b)]
        })
        .collect();
    joined.sort();
    joined.dedup();
    let mut beside: Vec<[usize; 2]> = (0..order.len())
        .map(|k| {
            let (a, b) = (order[k], order[(k + 1) % order.len()]);
            [a.min(b), a.max(b)]
        })
        .collect();
    beside.sort();
    assert_eq!(joined, beside);
    for plate in &shape.plates {
        let [a, b] = plate.ends.map(|(coil, k)| shape.coils[coil].middle[k]);
        assert!(apart_m(a, b) < 6.0, "{plate:?}: {}", apart_m(a, b));
    }
}

#[test]
fn a_likeness_is_strained_as_its_like_and_no_harder_than_the_cage() {
    let shape = shape();
    let [cases, shell, hub] = shape.most_used();
    println!("{cases:.3} {shell:.3} {hub:.3}");
    let most = shape.plates.iter().map(|p| p.used).fold(0.0, f64::max);
    assert_eq!(most, shell);
    assert!([cases, shell, hub].iter().all(|u| (0.2..0.9).contains(u)));
    assert_eq!(shape.case_used(0, 7), shape.case_used(3, 7));
    assert_eq!(Shape::pushed(2.0 * REACTOR_STELLARATOR.field_t), 4.0);
}

#[test]
fn its_field_lines_stay_on_their_surfaces() {
    let shape = shape();
    let wanted: usize = REACTOR_FIELD_LINES.iter().map(|l| l.1).sum();
    assert_eq!(shape.lines.len(), wanted);
    let mut worst = 0.0_f64;
    for (level, line) in &shape.lines {
        for at in line.iter().step_by(8) {
            let r = at[0].hypot(at[1]);
            let here = shape.inside.level((r, at[2]), at[1].atan2(at[0]));
            worst = worst.max((here.sqrt() - level.sqrt()).abs());
        }
    }
    println!("{worst} of the way out");
    assert!(worst < 0.02, "{worst}");
}

#[test]
fn a_cut_has_the_plasma_the_blanket_and_the_steel_each_in_its_place() {
    let shape = shape();
    let machine = REACTOR_STELLARATOR;
    let count = REACTOR_STELLARATOR_CUT_SQUARES;
    let square_m2 = (2.0 * REACTOR_STELLARATOR_CUT_M / count as f64).powi(2);
    for (cut, phi) in shape.cuts.iter().zip([0.0, 0.25 * TAU]) {
        assert_eq!(cut.len(), count * count);
        // The plasma's area by squares is that of its edge.
        let edge = |k: usize| edge_m(machine.major_radius_m, TAU * k as f64 / 720.0, phi);
        let area: f64 = (0..720)
            .map(|k| 0.5 * (edge(k).0 * edge(k + 1).1 - edge(k + 1).0 * edge(k).1))
            .sum::<f64>()
            .abs();
        let of = |part| cut.iter().filter(|s| s.part == part).count() as f64 * square_m2;
        println!("{} of {area} m²", of(CutPart::Plasma));
        assert!((of(CutPart::Plasma) / area - 1.0).abs() < 0.02);
        assert!(of(CutPart::Blanket) > area && of(CutPart::Shell) > 3.0);
        // Its plates are on the wall, where they are on the whole wall.
        let plates = (0..cut.len()).filter(|&k| cut[k].part == CutPart::Plate);
        let mut found = 0;
        for (column, row) in plates.map(|k| (k % count, k / count)) {
            let place = square_m(&machine, column, row);
            let wall = &shape.divertor.landed.wall;
            assert!(shape.divertor.is_plate[Landed::cell(wall, place, phi)]);
            assert!(wall.is_past(place, phi));
            found += 1;
        }
        println!("{found} squares of plates");
        assert!(found > 4);
        for square in cut {
            let is_steel = matches!(square.part, CutPart::Shell | CutPart::Coil);
            assert_eq!(is_steel, square.used >= 0.0);
            assert!(square.teslas.is_finite());
        }
    }
    // The field in a square is the one the ions fly in there.
    for (cut, phi) in shape.cuts.iter().zip([0.0, 0.25 * TAU]) {
        let plasma = (0..cut.len()).filter(|&k| cut[k].part == CutPart::Plasma);
        for (column, row) in plasma.step_by(97).map(|k| (k % count, k / count)) {
            let here = cut[row * count + column];
            let (r, z) = square_m(&machine, column, row);
            let [[x, y, up], _] = shape.inside.table.between([r, z], phi);
            let ratio = f64::from(here.teslas) / x.hypot(y).hypot(up);
            assert!((ratio - 1.0).abs() < 1.0e-3, "{here:?}: {ratio}");
        }
    }
}

#[test]
fn what_is_asked_for_twice_is_worked_out_once() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let (latest, made) = (Latest(Mutex::new(None)), AtomicUsize::new(0));
    let get = |of: i32| {
        latest.get(of, || {
            // Long enough that the others ask before it is done.
            std::thread::sleep(std::time::Duration::from_millis(50));
            made.fetch_add(1, Ordering::SeqCst);
            Some(10 * of)
        })
    };
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| assert_eq!(get(1).as_deref(), Some(&10)));
        }
    });
    assert_eq!(made.load(Ordering::SeqCst), 1);
    // Another is, and one that cannot be made is not kept.
    assert_eq!(get(2).as_deref(), Some(&20));
    assert!(latest.get(3, || None).is_none());
    assert_eq!(get(2).as_deref(), Some(&20));
    assert_eq!(made.load(Ordering::SeqCst), 2);
}
