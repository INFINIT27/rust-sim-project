//! Tests for [`crate::projects::fluids::reactor`], `#[path]`-included into it: the plasma it makes of its
//! settings, how that burns, and the field that holds it. Settings are written out, but where the
//! shipped run itself is what is tested.

use super::*;
use crate::physics_utils::plasma::particles::mass_lost_kg;
use std::sync::OnceLock;

/// `machine` with 50 MW, at `density_e20`, from 5 keV.
fn settings(machine: ReactorMachine, density_e20: f64) -> ReactorSettings {
    ReactorSettings {
        machine,
        scenario: Scenario::Power,
        field_t: machine.tokamak().field_t,
        current_ma: machine.tokamak().current_a * 1.0e-6,
        density_e20,
        heating_mw: 50.0,
        pellet_mm3: if machine == ReactorMachine::Iter {
            92.0
        } else {
            10.0
        },
        pellets_per_s: 16.0,
        tritium_share: 0.5,
        gas_pa_m3_s: 0.0,
        pumping: 1.0,
        confinement: 1.0,
        drives_current: false,
        wave_drive: 1.0,
        cooling: 1.0,
        edge: EdgeChoice::High,
        bursts: BurstChoice::None,
        sawteeth: false,
        pulse: false,
        start_kev: 5.0,
        start_fill: 0.5,
        discharge_pace: 1.0,
        fuel_ions: 100,
        reactions: 10,
        steps_per_frame: 4,
        show_fuel: true,
        show_alphas: true,
        show_neutrons: true,
        show_exhaust: true,
        show_field_lines: true,
        show_magnetic_field: false,
        show_glow: true,
        show_machine: true,
        show_cutaway: true,
        cut_page: CutPage::Temperature,
        show_water: true,
        disruptions: false,
        protection: false,
        cut_open: true,
        show_section: true,
        section: SectionQuantity::Temperature,
        camera_speed_m_s: 5.0,
    }
}

/// ITER's volume here: its shape's.
fn iter_discharge() -> Discharge {
    let volume = Equilibrium::new(ITER, 0.0).unwrap().volume_m3();
    settings(ReactorMachine::Iter, 0.7).discharge(volume)
}

/// How ITER at `density_e20` lives, in its own volume.
fn iter_life(density_e20: f64) -> Lifecycle {
    settings(ReactorMachine::Iter, density_e20).lifecycle(iter_discharge().volume_m3)
}

/// ITER at 8 keV, held: made once, as it takes a while.
fn held() -> &'static HeldPlasma {
    static HELD: OnceLock<HeldPlasma> = OnceLock::new();
    HELD.get_or_init(|| hold(&iter_discharge(), 8.0).unwrap())
}

/// The fusion power of `burn` over its next 30 s: with every pellet it dips and comes back.
fn mean_fusion_w(life: &Lifecycle, burn: &mut Burn, heating_w: f64) -> f64 {
    let mut sum = 0.0;
    for _ in 0..600 {
        assert!(burn.advance(life, heating_w, 0.05));
        sum += burn.flow.fusion_w;
    }
    sum / 600.0
}

/// ITER or SPARC exactly as shipped.
fn shipped(machine: ReactorMachine) -> ReactorSettings {
    ReactorSettings {
        // In the mode its figures are for, whatever it takes to get there.
        edge: EdgeChoice::High,
        ..ReactorSettings::default().with_machine(machine)
    }
}

/// Where `life` settles with `heating_w`, from half full at 5 keV.
fn settled(life: &Lifecycle, heating_w: f64) -> Burn {
    let mut burn = Burn::new(life, 0.5, 5.0).unwrap();
    for _ in 0..150 {
        assert!(burn.advance(life, heating_w, 1.0));
    }
    burn
}

#[test]
fn iter_as_shipped_settles_at_its_500_megawatts_and_ten_times_its_heating() {
    // The shipped density was chosen for this: `REACTOR_ITER_RUN`.
    let s = shipped(ReactorMachine::Iter);
    let life = s.lifecycle(iter_discharge().volume_m3);
    let mut burn = settled(&life, s.heating_mw * 1.0e6);
    assert!((burn.time_s - 150.0).abs() < 1e-9);
    let before = (burn.pellets, burn.tally);
    let power = mean_fusion_w(&life, &mut burn, s.heating_mw * 1.0e6);
    println!("iter {:?} {:?}", burn.heat, burn.flow);
    println!(
        "iter at {} keV {power:e}, {} pellets/s, {} Pa, helium {} in gas {}, burned {}",
        burn.kev,
        (burn.pellets - before.0) as f64 / 30.0,
        life.exhaust.pressure_pa(&burn.plasma.gas),
        burn.contents().helium / burn.contents().fuel(),
        burn.plasma.gas.helium / burn.plasma.gas.fuel(),
        (burn.tally.fused - before.1.fused) / (burn.tally.shot.tritium - before.1.shot.tritium)
    );
    assert!((power / 500.0e6 - 1.0).abs() < 0.03, "{power:e}");
    let gain = power / (50.0e6 + burn.flow.driving.ohmic_w);
    assert!((gain / 10.0 - 1.0).abs() < 0.05, "{gain}");
}

#[test]
fn a_burn_goes_out_without_heating_and_only_its_current_warms_it() {
    let mut life = iter_life(0.7);
    let mut burn = settled(&life, 50.0e6);
    let hot = burn.kev;
    life.discharge.confinement_factor = 0.5;
    for _ in 0..100 {
        assert!(burn.advance(&life, 0.0, 1.0));
    }
    // Its own current keeps it from going quite cold.
    assert!(hot > 5.0 && burn.kev < 2.5, "{hot} → {}", burn.kev);
    assert!(burn.kev >= REACTOR_COLDEST_KEV);
    assert!(burn.flow.fusion_w < 1.0e7);
}

#[test]
fn pellets_come_no_faster_than_they_may_and_as_often_as_what_leaves_asks() {
    let mut life = iter_life(0.7);
    life.supply.most_per_s = 2.0;
    // A tenth full, it is short of many: one each half second.
    let mut burn = Burn::new(&life, 0.1, 5.0).unwrap();
    for _ in 0..40 {
        burn.advance(&life, 50.0e6, 0.05);
    }
    assert!((4..=5).contains(&burn.pellets), "{}", burn.pellets);
    assert!((burn.pellets_per_s() - 2.0).abs() < 0.1);
    // Settled, they make up what is pumped, burned and lost in the tube.
    life.supply.most_per_s = 16.0;
    let mut burn = settled(&life, 50.0e6);
    let (then, was) = (burn.tally, *burn.contents());
    mean_fusion_w(&life, &mut burn, 50.0e6);
    let gone = |t: &Tally| t.pumped.fuel() + 2.0 * t.fused + t.spilt.fuel();
    let kept = burn.contents().fuel() - was.fuel();
    let shot = burn.tally.shot.fuel() - then.shot.fuel();
    let used = gone(&burn.tally) - gone(&then) + kept;
    assert!((shot / used - 1.0).abs() < 0.02, "{shot:e} {used:e}");
    // A stopped clock shoots none.
    let pellets = burn.pellets;
    burn.advance(&life, 50.0e6, 0.0);
    assert_eq!(burn.pellets, pellets);
}

#[test]
fn the_share_inside_a_surface_runs_from_nothing_to_all() {
    let h = held();
    assert_eq!((h.inside_at(0.0), h.inside_at(1.0)), (0.0, 1.0));
    let k = REACTOR_SURFACES / 2;
    assert!((h.inside_at(h.levels[k]) - h.inside[k]).abs() < 1e-12);
    let between = h.inside_at(0.5 * (h.levels[k] + h.levels[k + 1]));
    assert!((between - 0.5 * (h.inside[k] + h.inside[k + 1])).abs() < 1e-12);
}

#[test]
fn too_much_gas_under_the_divertor_is_cautioned() {
    let life = iter_life(0.7);
    let gas = |pascals: f64| {
        let one = life.exhaust.pressure_pa(&Contents::mixed(1.0e20, 0.5));
        Contents::mixed(1.0e20 * pascals / one, 0.5)
    };
    assert_eq!(choked(&life, &gas(9.0)), None);
    assert!(choked(&life, &gas(25.0)).unwrap().starts_with("25 Pa"));
}

#[test]
fn a_burn_does_not_depend_on_how_the_frames_fall() {
    let life = iter_life(0.7);
    let run = |frames: usize| {
        let mut burn = Burn::new(&life, 0.2, 2.0).unwrap();
        for _ in 0..frames {
            burn.advance(&life, 50.0e6, 4.0 / frames as f64);
        }
        [burn.kev, burn.contents().fuel(), burn.contents().helium]
    };
    for (coarse, fine) in run(40).into_iter().zip(run(400)) {
        assert!((coarse / fine - 1.0).abs() < 0.01, "{coarse} {fine}");
    }
}

#[test]
fn hotter_than_the_reactivity_is_known_the_burn_holds_and_says_so() {
    let mut life = iter_life(0.7);
    life.discharge.confinement_factor = 3.0;
    let mut burn = Burn::new(&life, 1.0, 20.0).unwrap();
    let ran_away = (0..200).any(|_| !burn.advance(&life, 2.0e8, 0.5));
    assert!(ran_away, "it never did");
    assert!(burn.kev <= life.hottest_kev() * (1.0 + 1e-9));
    assert_eq!(Burn::new(&life, 1.0, 50.0), None);
}

#[test]
fn the_field_holds_the_pressure_and_everything_drawn_lies_in_the_plasma() {
    let h = held();
    let d = iter_discharge();
    assert!((h.pressure_pa / d.mean_pressure_pa(8.0) - 1.0).abs() < 1e-12);
    // ITER's edge is about 3.
    assert!((2.0..5.0).contains(&h.q95), "{}", h.q95);
    assert_eq!(h.surfaces.len(), REACTOR_SURFACES);
    assert_eq!(h.levels.len(), h.inside.len());
    assert!(h.inside.windows(2).all(|w| w[0] < w[1]));
    assert!((h.inside[REACTOR_SURFACES - 1] - 1.0).abs() < 0.02);
    for b in h.fuel.iter().chain(&h.reactions) {
        assert!(h.equilibrium.contains(b.r_m, b.z_m));
    }
    // The fuel fuses further in than it lies.
    let mean =
        |places: &[Birth]| places.iter().map(|b| b.inside).sum::<f64>() / places.len() as f64;
    assert!(mean(&h.reactions) < 0.7 * mean(&h.fuel));
    let count: usize = REACTOR_FIELD_LINES.iter().map(|l| l.1).sum();
    assert_eq!(h.lines.len(), count);
    for (level, line) in &h.lines {
        assert_eq!(line.len(), REACTOR_LINE_POINTS);
        for [x, y, z] in line {
            let flux = h.equilibrium.normalised_flux(x.hypot(*z), *y);
            assert!((flux - level).abs() < 0.02, "{flux} for {level}");
        }
    }
}

#[test]
fn a_current_too_weak_for_the_pressure_is_refused() {
    let mut d = iter_discharge();
    d.machine.current_a = 0.5e6;
    let why = hold(&d, 15.0).unwrap_err();
    assert!(why.contains("0.5 MA"), "{why}");
}

#[test]
fn the_section_is_brightest_in_the_middle_and_fusion_fades_soonest() {
    let d = iter_discharge();
    let full = d.fuel_density_at_m3(0.0);
    let at = |q| section_values(held(), &d, 8.0, q, full);
    let (heat, fuel, fusion) = (
        at(SectionQuantity::Temperature),
        at(SectionQuantity::Density),
        at(SectionQuantity::Fusion),
    );
    for values in [&heat, &fuel, &fusion] {
        assert_eq!(values.len(), REACTOR_SURFACES + 1);
        assert!(values.windows(2).all(|w| w[1] <= w[0]));
    }
    assert_eq!(fuel[0], 1.0);
    let half = |values: &[f64]| values[REACTOR_SURFACES / 2] / values[0];
    assert!(half(&fusion) < half(&heat) && half(&heat) < half(&fuel));
    // Half the fuel shows half as bright.
    let mut thin = d;
    thin.fuel_fraction *= 0.5;
    let thin = section_values(held(), &thin, 8.0, SectionQuantity::Density, full);
    assert!((thin[0] - 0.5).abs() < 1e-12);
}

#[test]
fn the_section_of_a_cold_plasma_is_dark_and_of_one_at_the_top_of_the_scale_full() {
    let d = iter_discharge();
    let full = d.fuel_density_at_m3(0.0);
    let top = REACTOR_HOTTEST_C * BOLTZMANN_J_K / JOULES_PER_KEV;
    let average = top / d.temperature_at_kev(1.0, 0.0);
    for quantity in [SectionQuantity::Temperature, SectionQuantity::Fusion] {
        let middle = |kev| section_values(held(), &d, kev, quantity, full)[0];
        assert!((middle(average) - 1.0).abs() < 1e-9);
        assert!(middle(0.5 * average) < 0.51);
        // As a disruption leaves it.
        assert!(middle(0.01) < 0.01);
    }
}

#[test]
fn the_fuel_is_as_hot_as_the_plasma_where_it_is_born_and_the_products_as_fast_as_they_should_be() {
    let d = iter_discharge();
    let h = held();
    use crate::physics_utils::plasma::constants::DEUTERON;
    for (b, [r, _, spread]) in h.fuel.iter().zip(fuel_births(h, &d, DEUTERON, 8.0)) {
        assert_eq!(b.r_m as f32, r);
        let kev = DEUTERON.mass_kg * f64::from(spread).powi(2) / JOULES_PER_KEV;
        assert!((kev / d.temperature_at_kev(8.0, b.inside) - 1.0).abs() < 1e-5);
    }
    // 3.5 and 14.1 MeV: some 13 and 51 thousand km/s, the momenta equal and opposite.
    let [alpha, neutron] = product_speeds_m_s();
    assert!((alpha / 1.30e7 - 1.0).abs() < 0.01, "{alpha:e}");
    assert!((neutron / 5.13e7 - 1.0).abs() < 0.02, "{neutron:e}");
}

#[test]
fn only_a_limit_that_is_passed_is_said_to_be() {
    let h = held();
    let calm = settings(ReactorMachine::Iter, 0.7);
    let volume = h.equilibrium.volume_m3();
    let passed = |s: &ReactorSettings, h: &HeldPlasma, kev: f64| {
        let discharge = s.discharge(volume);
        let all = limits_passed(s, h, &discharge, kev);
        assert_eq!(
            limit_passed(s, h, &discharge, kev),
            all.first().map(|p| p.0)
        );
        all
    };
    assert!(passed(&calm, h, 8.0).is_empty());
    let crowded = settings(ReactorMachine::Iter, 1.5);
    let said = passed(&crowded, h, 8.0);
    assert!(
        said[0].0 == Limit::Density && said[0].1.contains("Greenwald"),
        "{said:?}"
    );
    let mut weak = settings(ReactorMachine::Iter, 0.9);
    weak.field_t = 2.0;
    let said = passed(&weak, h, 9.0);
    assert!(
        said.iter()
            .any(|(limit, by)| *limit == Limit::Pressure && by.contains("beta")),
        "{said:?}"
    );
    let kinked = HeldPlasma {
        q95: 1.6,
        ..h.clone()
    };
    let said = passed(&calm, &kinked, 8.0);
    assert!(
        said[0].0 == Limit::Kink && said[0].1.contains("kinks"),
        "{said:?}"
    );
}

#[test]
fn choosing_a_machine_sets_its_run_and_every_key_reads_back() {
    for machine in ReactorMachine::ALL {
        let run = machine.operation();
        let s = settings(ReactorMachine::Iter, 0.2).with_machine(machine);
        assert_eq!((s.machine, s.field_t), (machine, run.field_t));
        assert_eq!(
            (s.density_e20, s.heating_mw),
            (run.density_e20, run.heating_mw)
        );
        assert_eq!(
            (s.pellet_mm3, s.pellets_per_s, s.gas_pa_m3_s),
            (run.pellet_mm3, run.pellets_per_s, run.gas_pa_m3_s)
        );
        assert_eq!(s.start_kev, 5.0, "the rest is kept");
        assert!(s.check().is_ok());
        assert_eq!(ReactorMachine::from_key(machine.key()), Some(machine));
    }
    for page in CutPage::ALL {
        assert_eq!(CutPage::from_key(page.key()), Some(page));
    }
    for quantity in SectionQuantity::ALL {
        assert_eq!(SectionQuantity::from_key(quantity.key()), Some(quantity));
    }
    let mut bad = settings(ReactorMachine::Iter, 0.7);
    bad.current_ma = f64::NAN;
    assert!(bad.check().unwrap_err().contains("current_ma"));
}

#[test]
fn sparc_as_shipped_settles_at_the_power_its_docs_give() {
    // 120 MW, for Creely et al.'s 140: `REACTOR_SPARC_RUN`.
    let s = shipped(ReactorMachine::Sparc);
    let volume = Equilibrium::new(s.tokamak(), 0.0).unwrap().volume_m3();
    let life = s.lifecycle(volume);
    let mut burn = settled(&life, s.heating_mw * 1.0e6);
    let shot = burn.pellets;
    let megawatts = mean_fusion_w(&life, &mut burn, s.heating_mw * 1.0e6) * 1.0e-6;
    println!("sparc {:?} {:?}", burn.heat, burn.flow);
    println!(
        "sparc {megawatts}, {} pellets/s, {} Pa, helium {}",
        (burn.pellets - shot) as f64 / 30.0,
        life.exhaust.pressure_pa(&burn.plasma.gas),
        burn.contents().helium / life.electrons(burn.contents())
    );
    assert!((megawatts - 120.0).abs() < 1.5, "{megawatts}");
}

#[test]
fn iter_catches_in_some_six_seconds_and_its_helium_takes_a_minute() {
    // `REACTOR_START_KEV`: nine tenths of the way to where it settles; and its helium the same.
    let run = ReactorMachine::Iter.operation();
    let life = shipped(ReactorMachine::Iter).lifecycle(iter_discharge().volume_m3);
    let end = settled(&life, run.heating_mw * 1.0e6);
    let mut burn = Burn::new(&life, REACTOR_START_FILL, REACTOR_START_KEV).unwrap();
    let mut caught = None;
    while burn.contents().helium < 0.98 * end.contents().helium && burn.time_s < 200.0 {
        assert!(burn.advance(&life, run.heating_mw * 1.0e6, 0.1));
        if caught.is_none() && burn.kev > 0.9 * end.kev {
            caught = Some(burn.time_s);
        }
    }
    let caught = caught.expect("it caught");
    println!("caught {caught}, helium {}", burn.time_s);
    assert!((4.0..8.0).contains(&caught), "{caught}");
    assert!((35.0..65.0).contains(&burn.time_s), "{}", burn.time_s);
}

#[test]
fn helium_takes_the_place_of_fuel_and_the_power_falls() {
    // Full of fuel and hot, at one density: as helium gathers there is less fuel, and less power.
    let life = iter_life(0.7);
    let mut burn = Burn::new(&life, 1.0, 10.0).unwrap();
    for _ in 0..50 {
        burn.advance(&life, 50.0e6, 0.1);
    }
    let (early, first) = (*burn.contents(), burn.flow.fusion_w);
    for _ in 0..600 {
        burn.advance(&life, 50.0e6, 0.1);
    }
    let late = burn.contents();
    assert!(late.helium > 2.0 * early.helium);
    assert!(burn.flow.fusion_w < 0.97 * first);
    // Two ions of fuel for each of helium, the electrons being as many.
    // Of each, over the electrons: those go up and down with the pellets.
    let of = |c: &Contents| {
        let electrons = life.electrons(c);
        (c.fuel() / electrons, c.helium / electrons)
    };
    let ((fuel, ash), (less, more)) = (of(&early), of(late));
    let swapped = (fuel - less) / (more - ash);
    assert!((swapped - 2.0).abs() < 0.05, "{swapped}");
    // Pumped a quarter as hard, it comes back and chokes the fire further.
    let mut kept = life;
    kept.exhaust.speed_m3_s *= 0.25;
    let choked = settled(&kept, 50.0e6);
    assert!(choked.contents().helium > 1.3 * late.helium);
    assert!(choked.flow.fusion_w < 0.9 * burn.flow.fusion_w);
}

#[test]
fn with_its_fuel_cut_off_the_plasma_empties_and_goes_out() {
    let mut life = iter_life(0.7);
    let mut burn = settled(&life, 50.0e6);
    let (full, power) = (burn.contents().fuel(), burn.flow.fusion_w);
    life.supply.most_per_s = 0.0;
    let put_in = burn.tally.shot;
    for _ in 0..300 {
        burn.advance(&life, 50.0e6, 0.1);
    }
    assert_eq!(burn.tally.shot, put_in);
    assert!(burn.contents().fuel() < 0.1 * full);
    assert!(burn.flow.fusion_w < 0.05 * power);
    // Until there is next to nothing, which the panel says.
    for _ in 0..3000 {
        burn.advance(&life, 0.0, 0.1);
    }
    let s = settings(ReactorMachine::Iter, 0.7);
    let said = starved(&s, &burn.discharge).unwrap();
    assert!(said.contains("needs fuel"), "{said}");
    assert_eq!(starved(&s, &s.discharge(burn.discharge.volume_m3)), None);
}

#[test]
fn the_impurities_are_what_the_published_shares_leave() {
    // SPARC's 85% fuel and 6% helium with `REACTOR_IMPURITIES` make the plasma of `REACTOR_PLASMA`.
    let life = settings(ReactorMachine::Sparc, 3.1).lifecycle(20.0);
    let electrons = 3.1e20 * 20.0;
    let d = life.discharge_of(&Contents {
        deuterium: 0.425 * electrons,
        tritium: 0.425 * electrons,
        helium: 0.06 * electrons,
    });
    for (made, published) in [
        (d.electron_density_m3, 3.1e20),
        (d.fuel_fraction, REACTOR_PLASMA.fuel_fraction),
        (d.ion_fraction, REACTOR_PLASMA.ion_fraction),
        (d.effective_charge, REACTOR_PLASMA.effective_charge),
        (d.tritium_share, REACTOR_PLASMA.tritium_share),
    ] {
        assert!((made / published - 1.0).abs() < 1e-9, "{made} {published}");
    }
}

#[test]
fn as_many_ions_are_drawn_as_there_are_and_all_stand_for_the_same() {
    let s = settings(ReactorMachine::Iter, 0.7);
    let life = iter_life(0.7);
    let volume = life.discharge.volume_m3;
    let each = s.ions_each(volume);
    let mut contents = life.fuel_for(0.7e20);
    // As it is meant to be, half of the hundred each.
    let room = [75, 75, 25];
    assert_eq!(ions_drawn(&contents, each, room), ([50, 50, 0], each));
    contents.helium = 0.1 * contents.fuel();
    assert_eq!(ions_drawn(&contents, each, room).0, [50, 50, 10]);
    // Twice as dense there is no room: fewer, each for more, and still in proportion.
    contents.deuterium *= 2.0;
    contents.tritium *= 2.0;
    let (drawn, more) = ions_drawn(&contents, each, room);
    assert_eq!(drawn, [75, 75, 8]);
    assert!((more / each - 4.0 / 3.0).abs() < 1e-9);
}

#[test]
fn the_history_goes_back_to_the_start_and_never_grows_too_long() {
    let life = iter_life(0.7);
    let mut burn = Burn::new(&life, 0.2, 2.0).unwrap();
    let mut history = History::default();
    history.note(Moment::of(&burn, 50.0e6));
    let first = history.points()[0];
    assert_eq!(
        (first.time_s, first.masses_kg),
        (0.0, burn.contents().masses_kg())
    );
    let put_in = 50.0e6 + burn.flow.driving.ohmic_w;
    assert_eq!(first.gain(), burn.flow.fusion_w / put_in);
    assert_eq!(Moment::of(&burn, 0.0).gain(), 0.0);
    for k in 1..5000 {
        // Only the clock matters here.
        burn.time_s = 0.1 * f64::from(k);
        history.note(Moment::of(&burn, 50.0e6));
        assert!(history.points().len() <= REACTOR_HISTORY_POINTS);
    }
    let points = history.points();
    assert_eq!(points[0], first);
    assert!(points.len() > REACTOR_HISTORY_POINTS / 3);
    assert!(points.windows(2).all(|w| w[1].time_s > w[0].time_s));
    assert!(points[points.len() - 1].time_s > 490.0);
}

#[test]
fn a_minute_at_500_megawatts_costs_a_third_of_a_milligram() {
    // What the panel should read, by hand: 500 MW for 60 s is 3e10 J, and over c² a third of a milligram.
    let reactions = 500.0e6 * 60.0 / Reaction::DeuteriumTritium.energy_j();
    let mg = reactions * mass_lost_kg() * 1.0e6;
    assert!((mg - 0.334).abs() < 0.002, "{mg}");
}

#[test]
fn a_plasma_past_a_limit_is_lost_and_one_that_comes_back_in_time_is_not() {
    let life = iter_life(0.7);
    let mut burn = settled(&life, 50.0e6);
    let s = settings(ReactorMachine::Iter, 0.7);
    assert_eq!(limit_passed(&s, held(), &burn.discharge, burn.heat), None);
    burn.watch(Some(Limit::Density), 0.9);
    burn.watch(None, 0.1);
    burn.watch(Some(Limit::Density), 0.9);
    assert_eq!(burn.disruption, None);
    let before = burn;
    burn.watch(Some(Limit::Density), 0.2);
    let begun = burn.disruption.expect("past it for over a second");
    // Some 300 MJ and the fast helium's, in 1.5 ms.
    assert!(
        (3.0e8..4.0e8).contains(&begun.heat_j()),
        "{}",
        begun.heat_j()
    );
    let count = |b: &Burn| b.contents().plus(&b.plasma.gas).plus(&b.tally.pumped);
    let mut last = burn.kev;
    while !burn.disruption.unwrap().is_over() {
        assert!(burn.advance(&life, 50.0e6, 1.0e-4));
        assert!(burn.kev <= last * (1.0 + 1.0e-9));
        last = burn.kev;
    }
    // Cold, empty, still, and nothing fuses; every ion is in the gas or the pumps, for all the heating.
    assert!(
        burn.kev < 0.02 && burn.flow.fusion_w < 1.0,
        "{:?}",
        burn.heat
    );
    assert!(burn.contents().fuel() < 1.0e-5 * before.contents().fuel());
    let (was, is) = (count(&before), count(&burn));
    assert!((is.fuel() / was.fuel() - 1.0).abs() < 1.0e-9);
    assert!((is.helium / was.helium - 1.0).abs() < 1.0e-9);
    assert!((0.03..0.04).contains(&(burn.time_s - before.time_s)));
    // Nor is it fed.
    burn.advance(&life, 50.0e6, 5.0);
    assert_eq!(burn.pellets, before.pellets);
    assert!(burn.heat.electrons_kev.is_finite() && burn.flow.confinement_s.is_finite());
}

#[test]
fn each_limit_is_told_apart() {
    let h = held();
    let volume = h.equilibrium.volume_m3();
    let calm = settings(ReactorMachine::Iter, 0.7);
    let crowded = settings(ReactorMachine::Iter, 1.5);
    assert_eq!(
        limit_passed(&crowded, h, &crowded.discharge(volume), 5.0),
        Some(Limit::Density)
    );
    let mut weak = settings(ReactorMachine::Iter, 0.9);
    weak.field_t = 2.0;
    assert_eq!(
        limit_passed(&weak, h, &weak.discharge(volume), 9.0),
        Some(Limit::Pressure)
    );
    let kinked = HeldPlasma {
        q95: 1.6,
        ..h.clone()
    };
    assert_eq!(
        limit_passed(&calm, &kinked, &calm.discharge(volume), 8.0),
        Some(Limit::Kink)
    );
}

#[test]
fn every_machine_as_shipped_stays_within_their_limits_from_the_start() {
    for machine in ReactorMachine::TOKAMAKS {
        let s = shipped(machine);
        let volume = Equilibrium::new(s.tokamak(), 0.0).unwrap().volume_m3();
        let life = s.lifecycle(volume);
        let mut burn = Burn::new(&life, s.start_fill, s.start_kev).unwrap();
        for _ in 0..600 {
            burn.advance(&life, s.heating_mw * 1.0e6, 0.1);
            let d = &burn.discharge;
            assert!(d.line_density_m3() < s.tokamak().greenwald_density_m3());
            assert!(normalised_beta(&s, d, burn.heat) < REACTOR_BETA_CAUTION);
        }
        println!("{machine:?} turns at {} rad/s", burn.turning_rad_s());
        let expected = match machine {
            ReactorMachine::Iter => 1.0e4..2.2e4,
            ReactorMachine::Sparc => 1.0e4..1.0e5,
            // As large as ITER, and without its beams to push it round.
            _ => 1.0e3..1.0e4,
        };
        assert!(expected.contains(&burn.turning_rad_s()));
        let end = hold(&burn.discharge, burn.heat).unwrap();
        assert_eq!(limit_passed(&s, &end, &burn.discharge, burn.heat), None);
    }
}

#[test]
fn a_pellet_cools_the_plasma_by_as_much_as_it_adds_to_share_its_heat() {
    let life = iter_life(0.69);
    let mut burn = Burn::new(&life, 0.5, 5.0).unwrap();
    burn.advance(&life, 50.0e6, 120.0);
    let ions = |burn: &Burn| {
        let d = &burn.discharge;
        d.electron_density_m3 * (1.0 + d.ion_fraction)
    };
    let (mut fired, mut least, mut most) = (0, f64::INFINITY, 0.0_f64);
    let mut dilutes = 0.0;
    while fired < 10 {
        let (was, there, count) = (burn.kev, ions(&burn), burn.pellets);
        burn.advance(&life, 50.0e6, 0.002);
        (least, most) = (least.min(burn.kev), most.max(burn.kev));
        if burn.pellets > count {
            fired += 1;
            dilutes = ions(&burn) / there;
            // No push, no heat of its own: what was there warms it.
            assert!((was / burn.kev / dilutes - 1.0).abs() < 0.01);
        }
    }
    let heat = burn.discharge.mean_pressure_pa(burn.kev) * 1.5 * burn.discharge.volume_m3;
    println!(
        "pellet: {least:.2} to {most:.2} keV, {dilutes:.4} times as many, {:.1} MJ held, {:.1} to warm it",
        heat * 1.0e-6,
        heat * (dilutes - 1.0) * 1.0e-6
    );
    assert!((1.02..1.2).contains(&dilutes));
}

#[test]
fn a_cores_crashes_come_on_time_and_cost_no_heat_of_their_own() {
    let mut asked = settings(ReactorMachine::Iter, 0.7);
    asked.sawteeth = true;
    let life = asked.lifecycle(iter_discharge().volume_m3);
    let mut burn = Burn::new(&life, 1.0, 9.0).unwrap();
    let (mut crashes, mut last) = (0, burn.since_crash_s);
    for _ in 0..1000 {
        let was = burn;
        assert!(burn.advance(&life, 5.0e7, 0.1));
        if burn.since_crash_s < last {
            crashes += 1;
            let middle = |b: &Burn| b.discharge.temperature_at_kev(b.kev, 0.0);
            assert!(middle(&burn) < 0.85 * middle(&was), "the middle cools");
            let lost = was.plasma.thermal_j() - burn.plasma.thermal_j();
            assert!(lost.abs() < 0.02 * was.plasma.thermal_j(), "{lost}");
        }
        last = burn.since_crash_s;
    }
    // From half way between two: at 20, 60 and 100 s.
    assert!((2..=3).contains(&crashes), "{crashes}");
}

#[test]
fn iters_own_bursts_are_huge_and_rare_and_controlled_ones_small_and_often() {
    let volume = iter_discharge().volume_m3;
    let run = |bursts| {
        let mut asked = settings(ReactorMachine::Iter, 0.7);
        asked.bursts = bursts;
        let life = asked.lifecycle(volume);
        let mut burn = Burn::new(&life, 1.0, 9.0).unwrap();
        burn.advance(&life, 5.0e7, 60.0);
        let power = mean_fusion_w(&life, &mut burn, 5.0e7);
        (burn, power)
    };
    let (none, usual_w) = run(BurstChoice::None);
    let (small, small_w) = run(BurstChoice::Controlled);
    let (own, own_w) = run(BurstChoice::Natural);
    assert_eq!(none.bursts_per_s(), 0.0);
    // Kirk (2015), §3: about one a second of some 20 MJ; Perillo et al. (2026): 12% of what it holds.
    assert!(
        (0.3..2.0).contains(&own.bursts_per_s()),
        "{}",
        own.bursts_per_s()
    );
    assert!((2.0e7..6.0e7).contains(&own.last_burst.heat_j));
    assert!(
        (small.last_burst.heat_j - 0.66e6).abs() < 1.0,
        "{}",
        small.last_burst.heat_j
    );
    assert!(
        (30.0..160.0).contains(&small.bursts_per_s()),
        "{}",
        small.bursts_per_s()
    );
    // As the fit for how long heat is held is of plasmas that burst, how it goes changes little.
    for power in [small_w, own_w] {
        assert!((power / usual_w - 1.0).abs() < 0.1, "{power} for {usual_w}");
    }
}

#[test]
fn iters_plant_would_take_about_what_it_makes_and_a_lost_plasma_makes_nothing() {
    let asked = settings(ReactorMachine::Iter, 0.69);
    let life = asked.lifecycle(iter_discharge().volume_m3);
    let mut burn = Burn::new(&life, 1.0, 9.0).unwrap();
    burn.advance(&life, 5.0e7, 60.0);
    let made = burn.yields(ReactorMachine::Iter, 5.0e7).unwrap();
    // All that fusion, breeding and heating give, once nothing in it changes much.
    let heat_w = burn.flow.fusion_w * (17.6 + 4.78) / 17.6 + 5.0e7;
    assert!(
        (made.heat_w / heat_w - 1.0).abs() < 0.05,
        "{} for {heat_w}",
        made.heat_w
    );
    // 144 MW for its heating and 88 for the rest, of some 210: it was never to make electricity.
    assert!((-60.0e6..0.0).contains(&made.grid_w()), "{}", made.grid_w());
    burn.disruption = Some(Disruption::new(
        Limit::Density,
        &burn.discharge.machine,
        burn.discharge.volume_m3,
        burn.plasma,
    ));
    assert!(burn.yields(ReactorMachine::Iter, 0.0).is_none());
}

#[test]
fn a_scenario_sets_its_run_and_the_heating_it_has() {
    let mut s = settings(ReactorMachine::Iter, 0.2);
    for scenario in Scenario::ALL {
        for machine in ReactorMachine::ALL {
            s = s.with_scenario(scenario).with_machine(machine);
            assert_eq!(s.operation(), machine.run_in(scenario));
            assert!(s.check().is_ok());
            assert!(s.heating_mw <= machine.installed_mw(scenario) + 1.0e-9);
        }
        assert_eq!(Scenario::from_key(scenario.key()), Some(scenario));
    }
    // As built: Creely et al. (2020), Table 1.
    let built = ReactorMachine::ALL.map(|m| m.installed_mw(Scenario::Power));
    assert_eq!(
        built,
        [73.0, 25.0, 100.0, 100.0, 150.0, 150.0, 150.0, 150.0]
    );
}

#[test]
fn the_beams_drive_first_and_the_ion_waves_not_at_all() {
    let mut s = settings(ReactorMachine::Iter, 0.7);
    s.drives_current = true;
    let push = |s: &mut ReactorSettings, mw: f64| {
        s.heating_mw = mw;
        s.discharge(840.0).pushed_a_m2 * 1.0e-26
    };
    assert_eq!(push(&mut s, 0.0), 0.0);
    assert!((push(&mut s, 20.0) - 6.0).abs() < 1.0e-9);
    assert!((push(&mut s, 53.0) - 13.4).abs() < 1.0e-9);
    assert_eq!(push(&mut s, 73.0), push(&mut s, 53.0));
    s.wave_drive = 0.5;
    assert!((push(&mut s, 53.0) - 6.7).abs() < 1.0e-9);
    s.drives_current = false;
    assert_eq!(push(&mut s, 53.0), 0.0);
    // SPARC as built has nothing that can.
    let mut sparc = settings(ReactorMachine::Sparc, 3.0);
    sparc.drives_current = true;
    assert_eq!(push(&mut sparc, 25.0), 0.0);
}

#[test]
fn iters_hybrid_run_fuses_as_much_as_published() {
    // Parail et al., arXiv:1310.8437, §6: a gain of 7.8, 39% of the current by the plasma itself and some 35% by the heating, at 0.8 of Greenwald's
    // density. Ours at 0.76, with beams that drive less than theirs.
    let s = ReactorSettings {
        density_e20: 0.65,
        edge: EdgeChoice::High,
        ..shipped(ReactorMachine::Iter).with_scenario(Scenario::Long)
    };
    let s = ReactorSettings {
        density_e20: 0.65,
        ..s
    };
    let volume = Equilibrium::new(s.tokamak(), 0.0).unwrap().volume_m3();
    let life = s.lifecycle(volume);
    let mut burn = settled(&life, s.heating_mw * 1.0e6);
    let gain = mean_fusion_w(&life, &mut burn, s.heating_mw * 1.0e6) / (s.heating_mw * 1.0e6);
    let driving = burn.flow.driving;
    println!("gain {gain}, {driving:?}");
    assert!((gain / 7.8 - 1.0).abs() < 0.08, "{gain}");
    assert!((0.25..0.39).contains(&driving.bootstrap), "{driving:?}");
    assert!((0.2..0.36).contains(&driving.driven), "{driving:?}");
}

#[test]
fn iters_cooling_lasts_as_published_and_sparcs_is_not_known() {
    let mut s = settings(ReactorMachine::Iter, 0.7);
    let plant = s.cooling_plant().unwrap();
    // Dell'Orco et al. (2008), Table I: 1270 MW in the reference pulse, which lasts 400 s; 900 MW and 3000 s at 350 MW.
    assert!((plant.over_w(500.0e6) / 820.0e6 - 1.0).abs() < 1.0e-12);
    assert!((plant.lasts_s(350.0e6, 0.0).unwrap() - 3000.0).abs() < 1.0e-6);
    assert!(plant.lasts_s(500.0e6, 0.0).unwrap() > 400.0);
    // The rest of the reference pulse's 1800 s empties the basin again.
    assert!(820.0e6 * 400.0 + 1400.0 * (150.0e6 - plant.towers_w) < 0.0);
    // The basin's water would be 16 degrees warmer, full: 20 000 m³ at 4.18 MJ/(m³ K).
    let warmer = plant.holds_j / (20_000.0 * 4.18e6);
    assert!((15.0..17.0).contains(&warmer), "{warmer}");
    let steady_w = plant.steady_w();
    assert!((160.0e6..175.0e6).contains(&steady_w), "{steady_w}");
    assert!(plant.lasts_s(0.99 * steady_w, 0.0).is_none());
    // Bigger towers carry more, and the basin is as it was.
    s.cooling = 2.0;
    let bigger = s.cooling_plant().unwrap();
    assert_eq!((bigger.towers_w, bigger.holds_j), (9.0e8, plant.holds_j));
    s.machine = ReactorMachine::Sparc;
    assert_eq!(s.cooling_plant(), None);
}

#[test]
fn the_towers_and_the_basin_are_as_proved_of() {
    use crate::physics_utils::plasma::proved::holds;
    let plant = |towers_w: f64| Cooling {
        towers_w,
        holds_j: 1.35e6,
        idle_w: 36.7,
        each_w: 2.467,
    };
    holds("cooling_over", plant(720.0).over_w(251.0));
    holds("cooling_steady", plant(720.0).steady_w());
    holds("cooling_lasts", plant(450.0).lasts_s(251.0, 9.0e4).unwrap());
    assert_eq!(plant(720.0).lasts_s(251.0, 9.0e4), None);
}

#[test]
fn each_machine_steps_by_how_long_it_holds_its_heat() {
    // At a coarse frame the mean power is within a few parts in a hundred of a fine one's.
    for machine in ReactorMachine::TOKAMAKS {
        let s = settings_for_pace(machine);
        let life = s.lifecycle(
            crate::physics_utils::plasma::equilibrium::Equilibrium::new(s.tokamak(), 0.0)
                .unwrap()
                .volume_m3(),
        );
        let mean = |frame_s: f64| {
            let mut burn = Burn::new(&life, 1.0, 8.0).unwrap();
            burn.advance(&life, s.heating_mw * 1.0e6, 20.0);
            let frames = (20.0 / frame_s) as usize;
            (0..frames)
                .map(|_| {
                    burn.advance(&life, s.heating_mw * 1.0e6, frame_s);
                    burn.flow.fusion_w
                })
                .sum::<f64>()
                / frames as f64
        };
        let (coarse, fine) = (mean(1.0 / 3.0), mean(0.005));
        assert!(
            (coarse / fine - 1.0).abs() < 0.03,
            "{machine:?} {coarse:e} {fine:e}"
        );
    }
}

/// `machine` as shipped, held in H-mode without crashes or bursts, so that only the steps differ.
fn settings_for_pace(machine: ReactorMachine) -> ReactorSettings {
    ReactorSettings {
        edge: EdgeChoice::High,
        sawteeth: false,
        bursts: BurstChoice::None,
        ..ReactorSettings::default().with_machine(machine)
    }
}
