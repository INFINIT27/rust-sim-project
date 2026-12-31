//! Tests for [`crate::projects::fluids::hybrid`], `#[path]`-included into it: what its coils give, where, and how much it hangs on how well they are made.

use super::*;
use crate::physics_utils::plasma::constants::VACUUM_PERMEABILITY;
use crate::physics_utils::plasma::twisters::twist_at;
use crate::projects::fluids::stellarator::used;
use std::sync::LazyLock;

/// Its plasma, which is the slim tokamak's, at a normalised beta of `2`, near what it burns at.
static PLASMA: LazyLock<Equilibrium> = LazyLock::new(|| {
    let machine = REACTOR_HYBRID;
    let magnetic = machine.field_t.powi(2) / (2.0 * VACUUM_PERMEABILITY);
    Equilibrium::with_mean_pressure(machine, 2.0 / machine.normalised_beta(1.0) * magnetic).unwrap()
});

/// The twist `coils` add where `20 m²` are inside, and the area of the last surface.
fn added(coils: &Mains) -> (f64, f64) {
    static PLAIN: LazyLock<Vec<Line>> = LazyLock::new(|| closed(&PLASMA, None).unwrap().1);
    let (_, lines) = closed(&PLASMA, Some(&evened(coils, &PLASMA))).unwrap();
    let twist = twist_at(&lines, 20.0).unwrap_or(0.0) - twist_at(&PLAIN, 20.0).unwrap();
    (twist, lines.last().unwrap().area_m2)
}

/// What its steel bears over what it may, the cases and the shell, held so.
fn uses(coils: &Mains, holding: Holding, corners: usize) -> [f64; 2] {
    static RINGS: LazyLock<Rings> =
        LazyLock::new(|| Rings::holding(&PLASMA, &windings(&REACTOR_HYBRID), 0.0, &[]).unwrap());
    let cage = strained(coils, Some(&RINGS), holding, corners).unwrap();
    [
        cage.cases.iter().flatten().map(used).fold(0.0, f64::max),
        cage.shells
            .iter()
            .flatten()
            .flatten()
            .map(used)
            .fold(0.0, f64::max),
    ]
}

/// The main coils led aside `share` as far.
fn led(share: f64) -> Mains {
    Mains {
        leans: REACTOR_HYBRID_MAINS.leans.map(|c| share * c),
        ..REACTOR_HYBRID_MAINS
    }
}

#[test]
fn its_coils_add_the_twist_it_is_given_and_leave_most_of_its_plasma_closed() {
    let (twist, area_m2) = added(&REACTOR_HYBRID_MAINS);
    assert!(
        (twist - REACTOR_HYBRID.coils_twist).abs() < 0.001,
        "{twist}"
    );
    assert!(area_m2 > 22.0, "{area_m2}");
    // Of flat ones, sixteen for the tokamak's eighteen, there is none.
    let (none, _) = added(&REACTOR_HYBRID_MAINS.straight());
    assert!(none.abs() < 0.002, "{none}");
}

#[test]
fn made_a_little_off_they_still_do() {
    for share in [0.95, 1.05] {
        let (twist, area_m2) = added(&led(share));
        println!("{share}: {twist:.4}, {area_m2:.1} m²");
        assert!((0.030..0.042).contains(&twist), "{share}: {twist}");
        assert!(area_m2 > 20.0, "{share}: {area_m2}");
    }
}

#[test]
fn their_twist_goes_about_as_the_square_of_how_far_they_are_led_aside() {
    let ratio = added(&led(1.0)).0 / added(&led(0.7)).0;
    println!("{ratio}");
    assert!((1.6..2.6).contains(&ratio), "{ratio}");
}

#[test]
fn its_field_is_the_slim_tokamaks_and_its_winding_can_stand_in_it() {
    use crate::physics_utils::plasma::bent::most_t;
    let coils = REACTOR_HYBRID_MAINS.coils();
    // Along the ring, on the plasma's middle and averaged round it.
    let count = 64;
    let middle: f64 = (0..count)
        .map(|k| {
            let (s, c) = (TAU * k as f64 / count as f64).sin_cos();
            let b = crate::physics_utils::plasma::bent::field_t(&coils, [13.0 * c, 13.0 * s, 0.0]);
            (b[1] * c - b[0] * s) / count as f64
        })
        .sum();
    assert!(
        (middle / REACTOR_SLIM.field_t - 1.0).abs() < 0.005,
        "{middle}"
    );
    // High-temperature superconductors do 20 T: SPARC's, for one.
    let most = (0..4).map(|k| most_t(&coils, k)).fold(0.0, f64::max);
    println!("{most:.1} T");
    assert!((16.5..18.0).contains(&most), "{most}");
}

#[test]
fn its_steel_holds_with_room_to_spare_however_finely_it_is_cut() {
    for corners in [72, REACTOR_HYBRID_CORNERS, 288] {
        let [cases, shell] = uses(&REACTOR_HYBRID_MAINS, REACTOR_HYBRID_HOLDING, corners);
        println!("{corners}: {cases:.2} {shell:.2}");
        assert!(cases < 0.9 && shell < 0.7, "{corners}: {cases} {shell}");
    }
}

#[test]
fn made_a_little_off_its_steel_still_holds() {
    for share in [0.95, 1.05] {
        let [cases, shell] = uses(&led(share), REACTOR_HYBRID_HOLDING, 144);
        println!("{share}: {cases:.2} {shell:.2}");
        assert!(cases < 0.9 && shell < 0.7, "{share}: {cases} {shell}");
    }
}

#[test]
fn open_all_along_or_with_a_thin_shell_it_does_not() {
    let slot = Holding {
        open: 0.05,
        ..REACTOR_HYBRID_HOLDING
    };
    let [cases, _] = uses(&REACTOR_HYBRID_MAINS, slot, 144);
    assert!(cases > 1.3, "{cases}");
    let thin = Holding {
        shell_m: 0.9,
        ..REACTOR_HYBRID_HOLDING
    };
    let [_, shell] = uses(&REACTOR_HYBRID_MAINS, thin, 144);
    assert!(shell > 1.1, "{shell}");
}

#[test]
fn no_case_touches_the_next() {
    let coils = REACTOR_HYBRID_MAINS.coils();
    let near = coils[..4]
        .iter()
        .enumerate()
        .flat_map(|(k, a)| {
            let b = &coils[k + 1];
            a.middle.iter().flat_map(move |p| {
                b.middle
                    .iter()
                    .map(move |q| (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f64>().sqrt())
            })
        })
        .fold(f64::INFINITY, f64::min);
    let wide = 2.0 * case_half_m().1;
    println!("{near:.3} m apart, {wide:.3} m wide");
    assert!(near > wide, "{near} {wide}");
}

#[test]
fn a_gap_is_as_wide_as_there_is_between_the_coils() {
    let coils = REACTOR_HYBRID_MAINS.coils_cut(720);
    for (at, around) in [
        ((19.2, 0.1), 1.0),
        ((17.0, -7.1), 1.5),
        ((17.0, 7.3), -2.5),
        ((18.4, 5.2), 4.0),
    ] {
        let (middle, clear_m) = gap_near(around, [at, at]);
        assert!(
            (middle - around).abs() < 0.4 && clear_m > 1.5,
            "{at:?}: {middle} {clear_m}"
        );
        // In the ring's own axes, where `z` of the scene is `-y`. Along the ring at that height, the nearest middle of a coil.
        let u = (at.1 - 0.08_f64).atan2(13.0 - at.0);
        let k = (u.rem_euclid(TAU) / TAU * 720.0).round() as usize % 720;
        let nearest = coils
            .iter()
            .map(|c| {
                let p = c.middle[k];
                let off = (p[1].atan2(p[0]) + middle + PI).rem_euclid(TAU) - PI;
                off.abs() * at.0
            })
            .fold(f64::INFINITY, f64::min);
        assert!(
            (nearest - case_half_m().1 - clear_m).abs() < 0.1,
            "{at:?}: {nearest} {clear_m}"
        );
    }
}

#[test]
fn what_goes_round_the_axis_is_clear_of_its_main_coils() {
    let (deep, _) = case_half_m();
    let all = windings(&REACTOR_HYBRID);
    assert_eq!(all.len(), windings(&REACTOR_SLIM).len());
    for w in &all {
        for k in 0..720 {
            let (r, z) = REACTOR_HYBRID_MAINS.on_surface_m(TAU * k as f64 / 720.0);
            let off = |at: f64, from: f64, wide: f64| ((at - from).abs() - 0.5 * wide).max(0.0);
            let far = off(r, w.at_m.0, w.wide_m).hypot(off(z, w.at_m.1, w.high_m));
            assert!(far > deep + 0.05, "{w:?}: {far} at {r} {z}");
        }
    }
}

/// How far `at`, in the ring's axes, is outside the nearest case of a main coil: less than nothing within one.
fn off_cases_m(coils: &[(BentCoil, Vec<[Place; 3]>)], at: Place) -> f64 {
    let (deep, wide) = case_half_m();
    coils
        .iter()
        .map(|(coil, frames)| {
            let away = |p: &Place| (0..3).map(|i| (at[i] - p[i]).powi(2)).sum::<f64>();
            let k = (0..coil.middle.len())
                .min_by(|&a, &b| away(&coil.middle[a]).total_cmp(&away(&coil.middle[b])))
                .unwrap();
            let along = |axis: &Place| {
                (0..3)
                    .map(|i| (at[i] - coil.middle[k][i]) * axis[i])
                    .sum::<f64>()
                    .abs()
            };
            (along(&frames[k][1]) - deep).max(along(&frames[k][2]) - wide)
        })
        .fold(f64::INFINITY, f64::min)
}

/// Its main coils, finely cut, with how each stands.
fn cased() -> Vec<(BentCoil, Vec<[Place; 3]>)> {
    let all = REACTOR_HYBRID_MAINS.coils_cut(360);
    all.into_iter()
        .map(|c| {
            let f = c.frames();
            (c, f)
        })
        .collect()
}

fn long_model() -> std::sync::Arc<Model> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/models/reactor_long.obj");
    crate::fluid::gas_mesh::read_model(&path.to_string_lossy()).unwrap()
}

/// No quick test does this: it takes every triangle of the model against every case. The pipes alone are
/// held by `none_of_its_pipes_goes_through_a_case`.
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn nothing_of_its_model_goes_through_a_case() {
    let model = refit(&long_model(), &REACTOR_HYBRID);
    let (vessel, coils) = (Vessel::of(&REACTOR_HYBRID), cased());
    let mut worst = std::collections::BTreeMap::<String, (f64, Spot, f64)>::new();
    for (triangle, &material) in model.triangles.iter().zip(&model.material_of) {
        let at = triangle.map(|k| model.corners[k as usize]);
        // Its corners, and between them where they are far apart.
        let long = (0..3)
            .map(|i| apart(at[i], at[(i + 1) % 3]))
            .fold(0.0, f64::max);
        let n = (long / 0.3).ceil().min(40.0) as usize;
        for i in 0..=n {
            for j in 0..=n - i {
                let (a, b) = (i as f64 / n as f64, j as f64 / n as f64);
                let p: Place =
                    std::array::from_fn(|k| a * at[0][k] + b * at[1][k] + (1.0 - a - b) * at[2][k]);
                let r = p[0].hypot(p[1]);
                let (big, up) = vessel.place((r, p[2]));
                let off = off_cases_m(&coils, [p[0] / r * big, p[1] / r * big, up]);
                let one = worst
                    .entry(model.materials[material as usize].name.clone())
                    .or_insert((f64::INFINITY, (0.0, 0.0), 0.0));
                if off < one.0 {
                    *one = (off, (r, p[2]), p[1].atan2(p[0]).to_degrees());
                }
            }
        }
    }
    for (name, at) in &worst {
        println!("{name}: {at:.2?}");
    }
    for (name, at) in &worst {
        assert!(at.0 > 0.0, "{name}: {at:?}");
    }
}

fn apart(a: Place, b: Place) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

#[test]
fn none_of_its_pipes_goes_through_a_case() {
    use crate::projects::fluids::reactor::ReactorMachine;
    use crate::projects::fluids::reactor_water::water_pipes;
    let (coils, rings) = (cased(), windings(&REACTOR_HYBRID));
    let mut least = f64::INFINITY;
    let mut count = 0;
    for pipe in water_pipes(ReactorMachine::Hybrid, &REACTOR_HYBRID) {
        count += 1;
        let path = crate::projects::fluids::reactor_flow::Path::new(pipe.points.clone());
        for k in 0..=(path.length_m() / 0.2) as usize {
            let [x, y, z] = path.at(0.2 * k as f64);
            let off = off_cases_m(&coils, [x, -z, y]) - pipe.radius_m;
            let ring = rings
                .iter()
                .map(|w| {
                    let out =
                        |at: f64, from: f64, wide: f64| ((at - from).abs() - 0.5 * wide).max(0.0);
                    out(x.hypot(z), w.at_m.0, w.wide_m).hypot(out(y, w.at_m.1, w.high_m))
                })
                .fold(f64::INFINITY, f64::min);
            // Nor through what goes round the axis.
            let off = off.min(ring - pipe.radius_m);
            if off < 0.1 {
                println!(
                    "{:?} {}: {off:.2} at R {:.1} up {y:.1} round {:.0}",
                    pipe.circuit,
                    pipe.back,
                    x.hypot(z),
                    z.atan2(x).to_degrees()
                );
            }
            least = least.min(off);
        }
    }
    println!("{count} pipes, {least:.2} m clear");
    assert!(count > 40 && least > 0.1, "{count} {least}");
}

#[test]
fn its_shell_is_drawn_where_its_steel_was_reckoned_to_have_it() {
    let corners = REACTOR_HYBRID_CORNERS;
    let drawn = plates(corners).len();
    let cage = strained(&REACTOR_HYBRID_MAINS, None, REACTOR_HYBRID_HOLDING, corners).unwrap();
    let all = REACTOR_HYBRID_MAINS.count() * corners;
    println!("{drawn} of {all}; {}", cage.shells.len());
    assert!(drawn > all / 2 && drawn < all, "{drawn} {all}");
}

#[test]
fn its_ions_fly_in_the_field_of_its_own_coils() {
    let since = std::time::Instant::now();
    let margin_m = REACTOR_MARGIN * REACTOR_HYBRID.minor_radius_m;
    let table = table(&PLASMA, margin_m, REACTOR_HYBRID_TABLE);
    println!("{:.1} s", since.elapsed().as_secs_f64());
    let theirs = evened(&REACTOR_HYBRID_MAINS, &PLASMA);
    let (mut worst, mut uneven) = (0.0_f64, 0.0_f64);
    for level in [0.1, 0.5, 0.9, 0.99] {
        for (r, z) in PLASMA.surface_m(level, 24).unwrap() {
            for k in 0..29 {
                let phi = TAU * f64::from(k) / 29.0;
                let (s, c) = phi.sin_cos();
                let at = [r * c, r * s, z];
                let (rest, coils) = (without_mains_t(&PLASMA, at), theirs.field_t(at));
                let [x, y, up] = [0, 1, 2].map(|i| rest[i] + coils[i]);
                let real = [x * c + y * s, y * c - x * s, up];
                let flat = PLASMA.field_components_t(r, z);
                let [got, _] = table.between([r, z], phi);
                let off = |a: [f64; 3], b: [f64; 3]| apart(a, b) / 7.7;
                worst = worst.max(off(got, real));
                uneven = uneven.max(off(real, [flat.0, flat.1, flat.2]));
            }
        }
    }
    println!("off by {worst:.5}, uneven by {uneven:.3}");
    assert!(worst < 2.0e-3 && uneven > 20.0 * worst, "{worst} {uneven}");
}

#[test]
fn as_much_of_it_is_closed_as_the_panel_says() {
    let (closed_m2, all_m2) = REACTOR_HYBRID_CLOSED_M2;
    let (_, area_m2) = added(&REACTOR_HYBRID_MAINS);
    let edge = PLASMA.surface_m(1.0, 400).unwrap();
    let round = edge.iter().zip(edge.iter().cycle().skip(1));
    let whole: f64 = round.map(|(a, b)| 0.5 * (a.0 * b.1 - b.0 * a.1)).sum();
    println!("{area_m2:.2} of {:.2} m²", whole.abs());
    assert!((area_m2 / closed_m2 - 1.0).abs() < 0.02);
    assert!((whole.abs() / all_m2 - 1.0).abs() < 0.02);
}

#[test]
fn keeping_its_coils_cold_goes_by_their_own_skin() {
    use crate::projects::fluids::reactor_design::own_needs_w;
    let [hybrid, slim] = [REACTOR_HYBRID, REACTOR_SLIM].map(|m| own_needs_w(&m));
    println!("{:.1} and {:.1} MW", hybrid * 1e-6, slim * 1e-6);
    // Fewer coils but thicker; the buildings and all else are the same.
    assert!((1.05..1.25).contains(&(hybrid / slim)), "{hybrid} {slim}");
    // And the slim one's twenty-four, though each is narrower, have more skin than eighteen would.
    let few = own_needs_w(&Tokamak {
        coils: 18,
        ..REACTOR_SLIM
    });
    assert!((6.0e6..1.6e7).contains(&(slim - few)), "{few}");
}

#[test]
fn the_most_field_in_its_winding_is_told_and_goes_with_its_field() {
    let most = winding_most_t(&REACTOR_HYBRID);
    let coils = REACTOR_HYBRID_MAINS.coils();
    let first = most_t(&coils, 0);
    assert!(
        (16.5..18.0).contains(&most) && first <= most,
        "{most} {first}"
    );
    let half = Tokamak {
        field_t: 0.5 * REACTOR_HYBRID.field_t,
        ..REACTOR_HYBRID
    };
    assert!((winding_most_t(&half) / most - 0.5).abs() < 1.0e-9);
    // That is what the panels show, for it and for no other.
    use crate::projects::fluids::reactor_magnets::winding_most_t as told;
    assert_eq!(told(&REACTOR_HYBRID), most);
    assert!(told(&REACTOR_SLIM) < 13.0);
}

#[test]
fn how_hard_its_steel_is_strained_goes_to_the_panel() {
    use crate::projects::fluids::reactor_frame::{checks, sway, Member};
    let sway = sway(&PLASMA, 0.0).unwrap();
    let all = checks(&REACTOR_HYBRID, Some(&sway));
    let of = |member| all.iter().find(|c| c.member == member).map(|c| c.used());
    let [cases, shell] = [Member::Coils, Member::Shell].map(|m| of(m).unwrap());
    println!("{cases:.3} {shell:.3}");
    assert!((0.7..0.9).contains(&cases) && (0.5..0.7).contains(&shell));
    // It has no brace, and no leg that leans on a wedge.
    assert!(of(Member::Braces).is_none() && of(Member::InnerLegs).is_none());
}
