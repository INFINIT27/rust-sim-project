//! Tests for [`crate::compute::plasma_ions`] that open a GPU, `#[path]`-included into it.
//!
//! One ion is held to the same ion pushed in `f64` through the exact field; the crowd to what the
//! physics keeps: speed, toroidal momentum, and the ions themselves.
//!
//! These fail without a GPU, as the other GPU tests do. They are compiled only with the `gpu-tests`
//! feature (the default); see `tst/README.md`.

use super::*;
use crate::physics_utils::plasma::bent::field_t;
use crate::physics_utils::plasma::constants::{ALPHA, DEUTERON, ITER, JOULES_PER_KEV};
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::physics_utils::plasma::orbit::{self, Particle, Species};
use crate::physics_utils::plasma::stellarator::{coils, Inside};
use crate::physics_utils::plasma::tables::births;
use crate::projects::fluids::reactor::{fusion_at, ReactorMachine, ReactorSettings};
use bevy::math::DVec3;

fn device() -> GpuDevice {
    GpuDevice::request().expect("no GPU found: these tests need one (lavapipe will do)")
}

fn iter() -> Equilibrium {
    Equilibrium::with_mean_pressure(ITER, 2.6e5).unwrap()
}

/// `count` of `species`, born over the plasma as `1 − x`: at `kev` if `thermal`, else of that energy.
fn group(e: &Equilibrium, species: Species, kev: f64, thermal: bool, count: u32) -> IonGroup {
    let speed = if thermal {
        (kev * JOULES_PER_KEV / species.mass_kg).sqrt()
    } else {
        orbit::speed_m_s(species, kev * JOULES_PER_KEV)
    };
    IonGroup {
        count,
        charge_per_mass: species.charge_c / species.mass_kg,
        births: births(e, 8192, |x| 1.0 - x)
            .iter()
            .map(|b| [b.r_m, b.z_m, speed].map(|v| v as f32))
            .collect(),
        around: Vec::new(),
        thermal,
        life_steps: 0,
        confined: true,
        opposite: false,
        seed: 7,
        sample_steps: 2,
        trail_points: 16,
        unit_speed_m_s: speed,
    }
}

fn plasma(e: &Equilibrium, groups: Vec<IonGroup>) -> GpuPlasma {
    let table = FieldTable::new(e, 0.2);
    let step = orbit::step_s(ALPHA, table.strongest_t());
    GpuPlasma::new(device(), &table, step, groups).unwrap()
}

fn vector(v: [f32; 3]) -> DVec3 {
    DVec3::from_array(v.map(f64::from))
}

fn healthy(p: &GpuPlasma) {
    let failed = p.gpu.failed.load(std::sync::atomic::Ordering::Relaxed);
    assert!(!failed, "the GPU reported an error");
}

#[test]
fn an_ion_goes_where_the_exact_field_takes_it() {
    let e = iter();
    for (species, kev, thermal, near) in [
        (DEUTERON, 10.0, true, 2.0e-3),
        (ALPHA, 3_500.0, false, 10.0e-3),
    ] {
        let mut p = plasma(&e, vec![group(&e, species, kev, thermal, 64)]);
        p.submit(1);
        let start = p.read_ions(0);
        for _ in 0..40 {
            p.submit(100);
        }
        let end = p.read_ions(0);
        let step = p.step_s;
        let mut compared = 0;
        for (from, to) in start.iter().zip(&end) {
            if to.births != from.births {
                continue; // lost on the way
            }
            let mut exact = Particle {
                species,
                position_m: vector(from.position_m),
                velocity_m_s: vector(from.velocity_m_s),
            };
            for _ in 0..4000 {
                exact.step(step, DVec3::ZERO, e.field_t(exact.position_m));
            }
            let off = (exact.position_m - vector(to.position_m)).length();
            // Two hundred turns on; an alpha has gone thirty-odd metres.
            assert!(off < near, "{species:?}: {off} m");
            compared += 1;
        }
        assert!(compared > 50, "{compared}");
        healthy(&p);
    }
}

#[test]
fn a_crowd_keeps_its_speed_and_its_momentum_round_the_ring() {
    let e = iter();
    let mut p = plasma(
        &e,
        vec![
            group(&e, DEUTERON, 10.0, true, 4096),
            group(&e, ALPHA, 3_500.0, false, 4096),
        ],
    );
    p.submit(1);
    let start = [p.read_ions(0), p.read_ions(1)];
    for _ in 0..500 {
        p.submit(100);
    }
    for (k, species) in [DEUTERON, ALPHA].into_iter().enumerate() {
        let whole = species.charge_c * e.axis_flux();
        let momentum = |ion: &IonState| {
            let v = vector(ion.velocity_m_s);
            let at = vector(ion.position_m) - 0.5 * p.step_s * v;
            let (r, z) = Equilibrium::cylindrical(at);
            species.mass_kg * (at.z * v.x - at.x * v.z) + species.charge_c * e.flux(r, z)
        };
        let end = p.read_ions(k);
        let mut kept = 0;
        for (from, to) in start[k].iter().zip(&end) {
            if to.births != from.births {
                continue;
            }
            kept += 1;
            let (v, w) = (vector(from.velocity_m_s), vector(to.velocity_m_s));
            assert!((w.length() / v.length() - 1.0).abs() < 1.0e-6);
            let strayed = (momentum(to) - momentum(from)).abs() / whole;
            assert!(strayed < 5.0e-3, "{species:?}: {strayed}");
        }
        eprintln!("{species:?}: {kept} of 4096 held");
        // Forty microseconds: an alpha has covered half a kilometre, and few have been lost.
        assert!(kept > 3900, "{species:?}: {kept}");
    }
    healthy(&p);
}

#[test]
fn without_the_plasmas_current_the_alphas_are_lost() {
    let e = iter();
    let mut table = FieldTable::new(&e, 0.2);
    for node in &mut table.nodes {
        node[0] = 0.0;
        node[2] = 0.0;
    }
    let step = orbit::step_s(ALPHA, table.strongest_t());
    let alphas = group(&e, ALPHA, 3_500.0, false, 1024);
    let mut p = GpuPlasma::new(device(), &table, step, vec![alphas]).unwrap();
    // It drifts up or down at (v∥² + v⊥²/2)/(ωR), at least half v²/(ωR), and ωR is the same everywhere:
    // the time that takes to cross the plasma from bottom to top.
    let turning = orbit::gyrofrequency_rad_s(ALPHA, ITER.field_t) * ITER.major_radius_m;
    let speed = orbit::speed_m_s(ALPHA, 3_500.0 * JOULES_PER_KEV);
    let height = 2.0 * ITER.elongation * ITER.minor_radius_m;
    let crossing = height / (0.5 * speed * speed / turning);
    p.submit(1);
    while p.time_s() < 1.05 * crossing {
        p.submit(500);
    }
    // Every one has been lost, and another born.
    assert!(p.read_ions(0).iter().all(|i| i.births > 1));
    healthy(&p);
}

#[test]
fn ions_are_born_hot_in_every_direction_and_where_they_should_be() {
    let e = iter();
    let count = 65_536;
    let mut p = plasma(&e, vec![group(&e, DEUTERON, 10.0, true, count)]);
    p.submit(1);
    let ions = p.read_ions(0);
    let n = f64::from(count);
    let mean = |f: &dyn Fn(&IonState) -> f64| ions.iter().map(f).sum::<f64>() / n;
    let spread = 10.0 * JOULES_PER_KEV / DEUTERON.mass_kg;
    for axis in 0..3 {
        let along = |i: &IonState| f64::from(i.velocity_m_s[axis]);
        // Four standard errors: 1/√n of the mean, √(2/n) of the variance, √(24/n) of the kurtosis.
        assert!(mean(&along).abs() < 4.0 * (spread / n).sqrt());
        assert!((mean(&|i| along(i).powi(2)) / spread - 1.0).abs() < 4.0 * (2.0 / n).sqrt());
        let fourth = mean(&|i| along(i).powi(4)) / (spread * spread);
        assert!((fourth - 3.0).abs() < 4.0 * (96.0 / n).sqrt(), "{fourth}");
    }
    // Round the ring evenly, and as far out as the places they were given.
    assert!(mean(&|i| f64::from(i.position_m[0])).abs() < 0.08);
    assert!(mean(&|i| f64::from(i.position_m[2])).abs() < 0.08);
    let given = births(&e, 8192, |x| 1.0 - x);
    let wanted = given.iter().map(|b| b.r_m).sum::<f64>() / 8192.0;
    let got = mean(&|i| f64::from(i.position_m[0].hypot(i.position_m[2])));
    assert!((got - wanted).abs() < 0.02, "{got} {wanted}");
    healthy(&p);
}

#[test]
fn a_reactions_two_products_leave_one_place_in_opposite_directions() {
    let e = iter();
    let alphas = IonGroup {
        life_steps: 512,
        ..group(&e, ALPHA, 3_500.0, false, 512)
    };
    let neutrons = IonGroup {
        charge_per_mass: 0.0,
        opposite: true,
        confined: false,
        births: alphas.births.iter().map(|b| [b[0], b[1], 5.1e7]).collect(),
        ..alphas.clone()
    };
    let mut p = plasma(&e, vec![alphas, neutrons]);
    // One is born each step, the last in the list first.
    p.submit(4);
    let (alphas, neutrons) = (p.read_ions(0), p.read_ions(1));
    let mut pairs = 0;
    for (a, n) in alphas.iter().zip(&neutrons) {
        assert_eq!((a.births, a.age), (n.births, n.age));
        if a.births == 0 {
            assert_eq!(a.velocity_m_s, [0.0; 3]);
            continue;
        }
        pairs += 1;
        let v = vector(n.velocity_m_s);
        // The neutron flies straight: back to where it was born.
        let steps = f64::from(n.age) + 1.5;
        let place = vector(n.position_m) - steps * p.step_s * v;
        let gone = (vector(a.position_m) - place).length();
        assert!(gone < 1.3e7 * steps * p.step_s * 1.01, "{gone}");
        if a.age == 0 {
            // One step's turn, a twentieth of a circle at most, from straight back.
            let back = v.normalize().dot(vector(a.velocity_m_s).normalize());
            assert!(back < -0.94, "{back}");
        }
    }
    assert_eq!(pairs, 4);
    // A tenth of a microsecond: every neutron has left, every alpha of a life has been born.
    p.submit(512);
    let flying = |ions: &[IonState]| {
        let moving = |i: &&IonState| i.velocity_m_s != [0.0; 3];
        ions.iter().filter(moving).count()
    };
    assert!(flying(&p.read_ions(0)) > 480);
    assert!(flying(&p.read_ions(1)) < 300);
    healthy(&p);
}

#[test]
fn a_trail_is_the_path_and_never_joins_two_lives() {
    let e = iter();
    let mut alphas = group(&e, ALPHA, 3_500.0, false, 256);
    alphas.life_steps = 100;
    let mut p = plasma(&e, vec![alphas]);
    let longest = 1.3e7 * 2.0 * p.step_s * 1.01;
    // Uneven frames: the trail must not care.
    let mut faded = 0;
    for steps in [33, 64, 1, 90, 7, 121] {
        p.submit(steps);
        let ions = p.read_ions(0);
        for (ion, trail) in ions.iter().zip(p.read_trails(0).chunks_exact(15)) {
            for pair in trail.windows(2) {
                assert_eq!(pair[0][4..7], pair[1][0..3], "one runs on from the last");
            }
            for s in trail.iter().filter(|s| s[3] > 0.0) {
                let (a, b) = ([s[0], s[1], s[2]], [s[4], s[5], s[6]]);
                let length = (vector(b) - vector(a)).length();
                assert!(length > 0.0 && length < longest, "{length}");
            }
            faded += trail.iter().filter(|s| s[3] == 0.0).count();
            if ion.velocity_m_s != [0.0; 3] && ion.age > 4 {
                let newest = trail[14];
                assert_eq!(newest[3], 1.0);
                let behind = vector(ion.position_m) - vector([newest[4], newest[5], newest[6]]);
                assert!(behind.length() < longest);
            }
        }
    }
    assert!(faded > 0);
    healthy(&p);
}

#[test]
fn a_running_plasma_can_be_warmed_and_its_reactions_and_field_changed() {
    let e = iter();
    let mut alphas = group(&e, ALPHA, 3_500.0, false, 8192);
    alphas.life_steps = 100;
    let neutrons = IonGroup {
        opposite: true,
        ..alphas.clone()
    };
    let hot = group(&e, DEUTERON, 10.0, true, 1024);
    let mut p = plasma(&e, vec![hot, alphas, neutrons]);
    p.submit(1);
    let before = p.read_ions(0);
    // Four times as hot, once, however many frames follow; and asked twice before a step.
    p.warm(0, 1.6);
    p.warm(0, 1.25);
    p.submit(0);
    p.submit(1);
    p.submit(1);
    for (a, b) in before.iter().zip(&p.read_ions(0)) {
        if a.births == b.births {
            let ratio = vector(b.velocity_m_s).length() / vector(a.velocity_m_s).length();
            assert!((ratio - 2.0).abs() < 1.0e-5, "{ratio}");
        }
    }
    // A quarter of the reactions: the same ones in both groups.
    p.set_active(1, 2048);
    p.set_active(2, 2048);
    p.submit(200);
    let flying = |ions: Vec<IonState>| -> Vec<bool> {
        ions.iter().map(|i| i.velocity_m_s != [0.0; 3]).collect()
    };
    let (a, n) = (flying(p.read_ions(1)), flying(p.read_ions(2)));
    let count = a.iter().filter(|&&f| f).count();
    assert!((1850..2250).contains(&count), "{count}");
    let same = a.iter().zip(&n).filter(|(a, n)| a == n).count();
    assert!(same > 8100, "{same}");
    // No field at all: they fly straight.
    let mut table = FieldTable::new(&e, 0.2);
    for node in &mut table.nodes {
        *node = [0.0, 0.0, 0.0, node[3]];
    }
    p.set_field(&table).unwrap();
    let before = p.read_ions(0);
    p.submit(50);
    for (a, b) in before.iter().zip(&p.read_ions(0)) {
        if a.births == b.births {
            let flown = vector(b.position_m) - vector(a.position_m);
            let straight = 50.0 * p.step_s * vector(a.velocity_m_s);
            assert!((flown - straight).length() < 1.0e-4);
        }
    }
    assert!(p.set_births(0, vec![[6.2, 0.0, 1.0]]).is_err());
    assert!(p.set_births(9, Vec::new()).is_err());
    let one_place = vec![[6.2, 0.0, 0.0]; 8192];
    p.set_births(1, one_place.clone()).unwrap();
    healthy(&p);
}

/// Not a check but a figure for `src/compute/README.md`: run with `--nocapture`.
#[test]
fn the_ions_speed_is_measured() {
    let e = iter();
    let mut p = plasma(&e, vec![group(&e, DEUTERON, 10.0, true, 200_000)]);
    p.submit(64);
    p.read_ions(0);
    let start = std::time::Instant::now();
    for _ in 0..20 {
        p.submit(64);
    }
    p.read_ions(0);
    let steps = 200_000.0 * 64.0 * 20.0;
    let rate = steps / start.elapsed().as_secs_f64();
    eprintln!("{:.0} million ion steps a second", rate * 1.0e-6);
    healthy(&p);
}

#[test]
fn the_fuel_goes_round_with_the_plasma() {
    let e = iter();
    // As the current goes: the field it makes points down outside the axis.
    assert!(e.field_components_t(7.5, 0.5).2 < 0.0);
    let mut p = plasma(&e, vec![group(&e, DEUTERON, 1.0, false, 16_384)]);
    p.submit(1);
    // In rad/s, each ion's own.
    let turning = |p: &GpuPlasma| {
        let ions = p.read_ions(0);
        let sum: f64 = ions
            .iter()
            .map(|i| {
                let (at, v) = (vector(i.position_m), vector(i.velocity_m_s));
                let out = DVec3::new(at.x, 0.0, at.z);
                v.dot(DVec3::Y.cross(out)) / out.length_squared()
            })
            .sum();
        sum / ions.len() as f64
    };
    // A thermal 2.2e5 m/s at 6 m over the root of the count: some 300 rad/s.
    let still = turning(&p);
    assert!(still.abs() < 1.5e3, "{still}");
    p.turn(0, 2.0e4);
    p.submit(1);
    let turned = turning(&p) - still;
    assert!((turned / 2.0e4 - 1.0).abs() < 0.02, "{turned}");
    // Once is enough, and warming does not spoil the count.
    p.warm(0, 2.0);
    p.submit(1);
    let warm = turning(&p) - 2.0 * still;
    assert!((warm / 2.0e4 - 1.0).abs() < 0.04, "{warm}");
    p.turn(0, 0.0);
    p.submit(1);
    assert!((turning(&p) - 2.0 * still).abs() < 800.0);
    healthy(&p);
}

#[test]
fn fuel_let_in_cold_warms_evenly_to_the_heat_of_the_rest() {
    let e = iter();
    let mut fuel = group(&e, DEUTERON, 10.0, false, 4096);
    fuel.unit_speed_m_s = 0.0;
    let full = f64::from(fuel.births[0][2]);
    let mut p = plasma(&e, vec![fuel]);
    p.set_active(0, 2048);
    p.submit(64);
    let there = p.read_ions(0);
    p.set_cloud(0, Some([6.2, 0.4, 0.5, 0.05]));
    p.set_cold(0, 0.1, 640);
    p.set_active(0, 4096);
    let speeds = |p: &GpuPlasma| -> Vec<f64> {
        p.read_ions(0)
            .iter()
            .zip(&there)
            .filter(|(now, was)| was.births == 0 && now.births == 1)
            .map(|(now, _)| vector(now.velocity_m_s).length() / full)
            .collect()
    };
    let all = |speeds: &[f64], meant: f64| {
        assert!(speeds.len() > 1500, "{}", speeds.len());
        for v in speeds {
            assert!((v - meant).abs() < 1e-3, "{v} and not {meant}");
        }
    };
    p.submit(64);
    all(&speeds(&p), 0.1);
    // Halfway: 1 % of the energy, and five tenths more.
    for _ in 0..5 {
        p.submit(64);
    }
    all(&speeds(&p), 0.51_f64.sqrt());
    // As its trail says, the others' being warm.
    let shown: Vec<f32> = p.read_trails(0).iter().map(|s| s[7]).collect();
    assert!(shown.iter().any(|n| (n - 0.714).abs() < 0.002) && shown.contains(&1.0));
    for _ in 0..6 {
        p.submit(64);
    }
    all(&speeds(&p), 1.0);
    healthy(&p);
}

/// Our stellarator's coils, and what is inside them in a table of so many nodes across and layers round.
fn stellarator(
    across: usize,
    round: usize,
) -> (Vec<crate::physics_utils::plasma::bent::BentCoil>, Inside) {
    let coils = coils(13.0, 8.3, 20.0e6);
    let field = |at| field_t(&coils, at);
    let inside = Inside::new(13.0, &field, [across, across], round, 0.3).unwrap();
    (coils, inside)
}

/// `species` born in it, as [`group`].
fn group_in(inside: &Inside, species: Species, kev: f64, thermal: bool, count: u32) -> IonGroup {
    let born = inside.births(8192, |x| 1.0 - x);
    let mut group = group(&iter(), species, kev, thermal, count);
    let speed = group.births[0][2];
    group.births = born
        .iter()
        .map(|b| [b.0[0] as f32, b.0[1] as f32, speed])
        .collect();
    group.around = born.iter().map(|b| b.0[2] as f32).collect();
    group
}

/// Where the ion of `from` is after `steps` in the field `magnetic_t`, pushed in `f64`.
fn pushed(
    species: Species,
    from: (DVec3, DVec3),
    (step_s, steps): (f64, usize),
    magnetic_t: &dyn Fn(DVec3) -> DVec3,
) -> DVec3 {
    let mut ion = Particle {
        species,
        position_m: from.0,
        velocity_m_s: from.1,
    };
    for _ in 0..steps {
        ion.step(step_s, DVec3::ZERO, magnetic_t(ion.position_m));
    }
    ion.position_m
}

#[test]
fn an_ion_goes_where_bent_coils_take_it() {
    let (coils, inside) = stellarator(97, 96);
    let coarse = stellarator(49, 48).1;
    let step = orbit::step_s(ALPHA, inside.table.strongest_within_t(1.4));
    // The app's `y` is up, and its `z` the ring's `−y`.
    let exact_t = |p: DVec3| {
        let [x, y, z] = field_t(&coils, [p.x, -p.z, p.y]);
        DVec3::new(x, z, -y)
    };
    let in_table_t = |table: &FieldTable, p: DVec3| {
        let (r, phi) = (p.x.hypot(p.z), (-p.z).atan2(p.x));
        let [[out, along, up], _] = table.between([r, p.y], phi);
        let (sin, cos) = phi.sin_cos();
        DVec3::new(out * cos - along * sin, up, -(out * sin + along * cos))
    };
    let steps = 4000;
    for (species, kev, thermal) in [(DEUTERON, 10.0, true), (ALPHA, 3_500.0, false)] {
        let groups = vec![group_in(&inside, species, kev, thermal, 32)];
        let mut p = GpuPlasma::new(device(), &inside.table, step, groups).unwrap();
        p.submit(1);
        let start = p.read_ions(0);
        for _ in 0..steps / 100 {
            p.submit(100);
        }
        let end = p.read_ions(0);
        let (mut shader, mut tabled, mut coarser, mut flown) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        for (from, to) in start.iter().zip(&end) {
            assert_eq!(to.births, from.births);
            let begun = (vector(from.position_m), vector(from.velocity_m_s));
            let push =
                |field: &dyn Fn(DVec3) -> DVec3| pushed(species, begun, (step, steps), field);
            let twin = push(&|p| in_table_t(&inside.table, p));
            let exact = push(&exact_t);
            shader = shader.max((twin - vector(to.position_m)).length());
            tabled = tabled.max((twin - exact).length());
            let rough = push(&|p| in_table_t(&coarse.table, p));
            coarser = coarser.max((rough - exact).length());
            flown = flown.max(begun.1.length() * step * steps as f64);
        }
        println!("{species:?}, {flown:.1} m: the shader is off by {shader:.5} m, the table by {tabled:.4} m, one half as fine by {coarser:.4} m");
        healthy(&p);
        // The shader does what its twin does; and the table is near enough to the coils, and nearer the finer it is.
        assert!(shader < 1.0e-3, "{species:?}: {shader} m");
        assert!(
            tabled < 2.0e-3 * flown,
            "{species:?}: {tabled} m of {flown}"
        );
        assert!(
            coarser > 2.0 * tabled,
            "{species:?}: {coarser} m, {tabled} m"
        );
    }
}

#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "a long GPU run; runs with the heavy-tests feature"
)]
fn bent_coils_let_some_of_the_helium_out() {
    // A finer table than the app's: what gets out is not to be the table's doing.
    let (_, inside) = stellarator(145, 144);
    let machine = ReactorMachine::Stellarator;
    let run = ReactorSettings::default().with_machine(machine);
    let d = run.discharge(1240.0);
    let step = orbit::step_s(ALPHA, inside.table.strongest_within_t(1.4));
    let mut alphas = group(&iter(), ALPHA, 3_500.0, false, 2048);
    let born = inside.births(8192, |x| fusion_at(&d, 6.8, x) / fusion_at(&d, 6.8, 0.0));
    let speed = alphas.births[0][2];
    alphas.births = born
        .iter()
        .map(|b| [b.0[0] as f32, b.0[1] as f32, speed])
        .collect();
    alphas.around = born.iter().map(|b| b.0[2] as f32).collect();
    let mut p = GpuPlasma::new(device(), &inside.table, step, vec![alphas]).unwrap();
    p.submit(1);
    let start = p.read_ions(0);
    let mut lost_s: Vec<Option<f64>> = vec![None; start.len()];
    // Those lost by then took most of what is ever lost: in 0.3 s, 9.6% of the energy (of 4096), and 8.6% by now.
    while p.time_s() < 0.15 {
        for _ in 0..40 {
            p.submit(1000);
        }
        for (when, (a, b)) in lost_s.iter_mut().zip(start.iter().zip(&p.read_ions(0))) {
            if when.is_none() && a.births != b.births {
                *when = Some(p.time_s());
            }
        }
    }
    // An alpha gives its energy up as `e^{−2t/τ}`, in `τ = 0.25 s`.
    let energy: f64 = lost_s
        .iter()
        .flatten()
        .map(|t| (-2.0 * t / 0.25).exp())
        .sum();
    let share = energy / lost_s.len() as f64;
    println!("{share:.3} of the energy out by {:.3} s", p.time_s());
    let reckoned = machine.tokamak().loses_helium;
    // No more than is reckoned with, and most of it: by the scatter of two thousand, some one part in a hundred.
    assert!((0.7 * reckoned..reckoned).contains(&share), "{share}");
    healthy(&p);
}

/// The share of their energy that newly made alphas take out of `machine`'s plasma: from `count`, flown for `for_s`. Each gives it up as `e^{−2t/τ}`, and is lost at its first step over the edge.
fn helium_out(
    machine: ReactorMachine,
    table: &FieldTable,
    plasma: &Equilibrium,
    count: u32,
    for_s: f64,
) -> f64 {
    let run = ReactorSettings::default().with_machine(machine);
    let d = run.discharge(1500.0);
    let kev = 11.0;
    let slowing_s =
        crate::physics_utils::plasma::collisions::slowing_s(ALPHA, d.electron_density_m3, kev);
    let step = orbit::step_s(ALPHA, table.strongest_within_t(1.4));
    let mut alphas = group(plasma, ALPHA, 3_500.0, false, count);
    let speed = alphas.births[0][2];
    alphas.births = births(plasma, 8192, |x| fusion_at(&d, kev, x))
        .iter()
        .map(|b| [b.r_m as f32, b.z_m as f32, speed])
        .collect();
    let mut p = GpuPlasma::new(device(), table, step, vec![alphas]).unwrap();
    p.submit(1);
    let start = p.read_ions(0);
    let mut lost_s: Vec<Option<f64>> = vec![None; start.len()];
    while p.time_s() < for_s {
        for _ in 0..20 {
            p.submit(1000);
        }
        for (when, (a, b)) in lost_s.iter_mut().zip(start.iter().zip(&p.read_ions(0))) {
            if when.is_none() && a.births != b.births {
                *when = Some(p.time_s());
            }
        }
    }
    let out = |by: f64| {
        lost_s
            .iter()
            .flatten()
            .filter(|t| **t < by)
            .map(|t| (-2.0 * t / slowing_s).exp())
            .sum::<f64>()
            / f64::from(count)
    };
    println!(
        "{machine:?}: slowed in {slowing_s:.2} s; out by {:.3?}: {:.4?}",
        [0.02, 0.1, 0.3, 0.6, 1.0].map(|s| s * for_s),
        [0.02, 0.1, 0.3, 0.6, 1.0].map(|s| out(s * for_s))
    );
    out(for_s)
}

#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "a long GPU run; runs with the heavy-tests feature"
)]
fn the_hybrids_bent_coils_let_some_of_the_helium_out() {
    use crate::projects::fluids::constants::{
        REACTOR_HYBRID, REACTOR_HYBRID_TABLE, REACTOR_MARGIN,
    };
    let plasma = Equilibrium::with_mean_pressure(REACTOR_HYBRID, 2.6e5).unwrap();
    let margin_m = REACTOR_MARGIN * REACTOR_HYBRID.minor_radius_m;
    let bent = crate::projects::fluids::hybrid::table(&plasma, margin_m, REACTOR_HYBRID_TABLE);
    let flat = FieldTable::new(&plasma, margin_m);
    let [bent, flat] = [(&bent, 0.03), (&flat, 0.01)]
        .map(|(t, for_s)| helium_out(ReactorMachine::Hybrid, t, &plasma, 2048, for_s));
    // Two thirds of what is reckoned with get out by then, and the same plasma held evenly keeps them all.
    let reckoned = REACTOR_HYBRID.loses_helium;
    assert!((0.55 * reckoned..0.85 * reckoned).contains(&bent), "{bent}");
    assert!(flat.abs() < 0.005, "{flat}");
}

#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "a long GPU run; runs with the heavy-tests feature"
)]
fn eighteen_coils_hold_iters_helium_and_not_our_slim_ones() {
    use crate::projects::fluids::constants::REACTOR_SLIM;
    use crate::projects::fluids::uneven::rippled;
    let share = |machine: ReactorMachine, kev: f64, coils: usize, for_s: f64| {
        let run = ReactorSettings::default().with_machine(machine);
        let mean_pa = run.discharge(1500.0).mean_pressure_pa(kev);
        let plasma = Equilibrium::with_mean_pressure(machine.tokamak(), mean_pa).unwrap();
        let table = rippled(&plasma, 0.2, [128, 256], coils);
        helium_out(machine, &table, &plasma, 4096, for_s)
    };
    // Without the iron that evens its field ITER loses "0.5% or less" in its short run: Kramer et al. (2009), §IV.
    let iter = share(ReactorMachine::Iter, 8.9, 18, 0.02);
    assert!((0.0005..0.0075).contains(&iter), "{iter}");
    // With as many, three quarters of the 0.28 our slim one was reckoned to lose are gone by then; with its own, next to none.
    let few = share(ReactorMachine::Slim, 11.0, 18, 0.03);
    assert!((0.65 * 0.28..0.9 * 0.28).contains(&few), "{few}");
    let slim = REACTOR_SLIM;
    let own = share(ReactorMachine::Slim, 11.0, slim.coils, 0.03);
    assert!(own < 0.1 * few && own < slim.loses_helium, "{own}");
}
