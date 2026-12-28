//! Tests for [`crate::projects::fluids::reactor_design`], `#[path]`-included into it: that our own reactor is what the search for it came to.

use super::*;
use crate::physics_utils::plasma::constants::{ROUTE_HELIUM, ROUTE_SALT, ROUTE_WATER};
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::projects::fluids::reactor::{hold, ReactorMachine};

/// ITER's plasma's volume.
fn volume_m3() -> f64 {
    Equilibrium::new(ITER, 0.0).unwrap().volume_m3()
}

/// The machine that was chosen, as it was asked about.
const CHOSEN: Candidate = Candidate {
    major_radius_m: 7.0,
    field_t: 6.0,
    edge_q: 5.0,
    crowded: 0.7,
    heating_mw: 90.0,
    girth: 1.0,
    coils: REACTOR_OWN_COILS,
    route: ROUTE_SALT,
};

#[test]
fn the_one_chosen_could_burn_without_end() {
    let found = appraise(&CHOSEN, volume_m3()).unwrap();
    assert!(found.is_endless(), "{found:?}");
    // And it is the machine there is to run.
    let own = REACTOR_OWN;
    assert!((found.machine.current_a / own.current_a - 1.0).abs() < 0.01);
    assert!((found.machine.minor_radius_m / own.minor_radius_m - 1.0).abs() < 1.0e-9);
    assert_eq!(found.machine.field_t, own.field_t);
    assert!((found.density_m3 / (1.0e20 * REACTOR_OWN_RUN.0) - 1.0).abs() < 0.02);
    assert_eq!(CHOSEN.heating_mw, REACTOR_OWN_RUN.1);
}

/// The second, as it was asked about.
const LARGE: Candidate = Candidate {
    major_radius_m: 10.0,
    girth: 0.75,
    field_t: 7.5,
    edge_q: 5.0,
    crowded: 0.85,
    heating_mw: 100.0,
    ..CHOSEN
};

#[test]
fn the_second_could_burn_without_end_and_feed_the_grid() {
    let found = appraise(&LARGE, volume_m3()).unwrap();
    assert!(found.is_endless(), "{found:?}");
    assert!((6.0e7..9.0e7).contains(&found.grid_w), "{found:?}");
    let large = REACTOR_LARGE;
    assert!((found.machine.current_a / large.current_a - 1.0).abs() < 0.01);
    assert!((found.machine.minor_radius_m / large.minor_radius_m - 1.0).abs() < 1.0e-9);
    assert_eq!(found.machine.field_t, large.field_t);
    assert!((found.density_m3 / (1.0e20 * REACTOR_LARGE_RUN.0) - 1.0).abs() < 0.02);
    assert_eq!(LARGE.heating_mw, REACTOR_LARGE_RUN.1);
}

#[test]
fn its_waves_still_drive_as_well_once_it_burns() {
    // They are reckoned in the plasma asked for; what it settles to is a little cleaner, and they do no worse in it.
    let own = ReactorSettings::default().with_machine(ReactorMachine::Own);
    let life = own.lifecycle(1129.0);
    let mut burn = Burn::new(&life, 1.0, 8.0).unwrap();
    burn.advance(&life, own.heating_mw * 1.0e6, 60.0);
    let [asked, settled] =
        [life.discharge, burn.discharge].map(|d| d.waves_drive_a_w_m2(REACTOR_WAVES_HZ));
    assert!(
        (0.99..1.06).contains(&(settled / asked)),
        "{settled:e} {asked:e}"
    );
    // And they do not stop at the edge: it is hot enough for that only well inside.
    let stops = burn.discharge.waves_stop_kev(REACTOR_WAVES_HZ);
    assert!((10.0..20.0).contains(&stops), "{stops}");
}

#[test]
fn neither_a_smaller_one_nor_less_power_would_do() {
    let volume_m3 = volume_m3();
    let smaller = Candidate {
        major_radius_m: 6.5,
        ..CHOSEN
    };
    let weaker = Candidate {
        heating_mw: 80.0,
        ..CHOSEN
    };
    for other in [smaller, weaker] {
        let found = appraise(&other, volume_m3).unwrap();
        assert!(!found.is_endless(), "{other:?} {found:?}");
    }
}

#[test]
fn iter_as_it_is_run_would_not_last() {
    // At its full current far too little of it is driven.
    let iter = Candidate {
        major_radius_m: 6.2,
        field_t: 5.3,
        edge_q: 3.0,
        crowded: 0.8,
        heating_mw: 50.0,
        ..CHOSEN
    };
    let found = appraise(&iter, volume_m3()).unwrap();
    assert!(found.driven < 0.7, "{found:?}");
    assert!(!found.is_endless());
}

#[test]
fn the_plates_ring_is_iters() {
    let iter = ReactorSettings::default().with_machine(ReactorMachine::Iter);
    let held = hold(&iter.discharge(volume_m3()), 8.0).unwrap();
    let round: f64 = held
        .legs
        .iter()
        .filter_map(|leg| leg.last())
        .map(|end| std::f64::consts::TAU * end.0)
        .sum();
    assert!(
        (round / REACTOR_ITER_PLATES_M - 1.0).abs() < 0.01,
        "{round}"
    );
}

/// Those of `asked` that come to something.
fn appraised(asked: &[Candidate], volume_m3: f64) -> Vec<(Candidate, Appraisal)> {
    let each = asked.len() / 10 + 1;
    std::thread::scope(|scope| {
        let parts: Vec<_> = asked
            .chunks(each)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .filter_map(|c| appraise(c, volume_m3).map(|a| (*c, a)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    })
}

/// The whole search, which takes ten seconds in a release build: `cargo test --release -- --ignored the_search --nocapture`.
#[test]
#[ignore = "a survey, not a check"]
fn the_search() {
    let volume_m3 = volume_m3();
    let mut asked = Vec::new();
    for major_radius_m in [6.0, 6.5, 7.0, 7.5, 8.0] {
        for field_t in [5.0, 5.5, 6.0, 6.5, 7.0, 7.5] {
            for edge_q in [3.5, 4.0, 4.5, 5.0, 5.5] {
                for crowded in [0.4, 0.5, 0.6, 0.7, 0.8] {
                    for heating_mw in [50.0, 60.0, 70.0, 80.0, 90.0, 100.0] {
                        asked.push(Candidate {
                            major_radius_m,
                            field_t,
                            edge_q,
                            crowded,
                            heating_mw,
                            ..CHOSEN
                        });
                    }
                }
            }
        }
    }
    let found = appraised(&asked, volume_m3);
    let mut endless: Vec<_> = found.iter().filter(|(_, a)| a.is_endless()).collect();
    println!(
        "{} asked, {} drive all their current, {} endless",
        found.len(),
        found.iter().filter(|(_, a)| a.driven >= 1.0).count(),
        endless.len()
    );
    // Of each size and field, the one that gains most.
    endless.sort_by(|a, b| {
        let key = |e: &(Candidate, Appraisal)| (e.0.major_radius_m, e.0.field_t, -e.1.gain);
        key(a).partial_cmp(&key(b)).unwrap()
    });
    endless.dedup_by_key(|e| (e.0.major_radius_m, e.0.field_t));
    for (candidate, found) in endless {
        println!("{} m, {} T, q {}, {} of the density, {} MW\n    gain {:.2}, driven {:.2}, plates {:.2}, {:.0} MW, {:.1} MA, coils {:.1} T", candidate.major_radius_m, candidate.field_t, candidate.edge_q, candidate.crowded, candidate.heating_mw, found.gain, found.driven, found.plates, found.fusion_w * 1.0e-6, found.machine.current_a * 1.0e-6, found.leg.field_t);
    }
}

#[test]
fn the_blanket_of_a_power_plant_does_not_fit_unless_it_is_salt_or_the_coils_are_stronger() {
    let volume_m3 = volume_m3();
    let with = |coils: Coils, route: Route| {
        let asked = Candidate {
            coils: coils.behind(route.blanket_m.max(1.1)),
            route,
            ..CHOSEN
        };
        appraise(&asked, volume_m3).unwrap()
    };
    let salt = with(REACTOR_OWN_COILS, ROUTE_SALT);
    assert!(salt.is_endless());
    for route in [ROUTE_WATER, ROUTE_HELIUM] {
        // `14.4 T` at coils that are known at `11.8`.
        let ours = with(REACTOR_OWN_COILS, route);
        assert!(!ours.is_endless() && ours.leg.field_t > 14.0, "{ours:?}");
        let strong = with(REACTOR_STRONG_COILS, route);
        assert!(strong.is_endless(), "{strong:?}");
        assert!(strong.grid_w < salt.grid_w);
    }
    // And whichever it is, it takes more than it makes.
    assert!(salt.grid_w < 0.0);
}

#[test]
fn iters_plates_are_what_ours_are_held_against() {
    let iter = ReactorSettings::default().with_machine(ReactorMachine::Iter);
    let life = iter.lifecycle(volume_m3());
    let heating_w = iter.heating_mw * 1.0e6;
    let mut burn = Burn::new(&life, 1.0, 8.0).unwrap();
    burn.advance(&life, heating_w, 100.0);
    let asked = burn.discharge.neon_asked(burn.flow.crossing_w(heating_w));
    assert!((asked / REACTOR_ITER_NEON - 1.0).abs() < 0.1, "{asked}");
}

/// Which shapes could burn without end with each way of making electricity, and what they would give: `cargo test --release -- --ignored the_wider_search --nocapture`.
#[test]
#[ignore = "a survey, not a check"]
fn the_wider_search() {
    let volume_m3 = volume_m3();
    let mut plasmas = Vec::new();
    for major_radius_m in [6.0, 7.0, 8.0, 9.0, 10.0] {
        for girth in [0.85, 1.0] {
            for field_t in [5.0, 6.0, 7.0, 8.0, 9.0] {
                for edge_q in [3.5, 4.5, 5.5] {
                    for crowded in [0.5, 0.7, 0.85] {
                        for heating_mw in [60.0, 90.0, 120.0] {
                            plasmas.push(Candidate {
                                major_radius_m,
                                field_t,
                                edge_q,
                                crowded,
                                heating_mw,
                                girth,
                                ..CHOSEN
                            });
                        }
                    }
                }
            }
        }
    }
    for (name, route) in [
        ("salt", ROUTE_SALT),
        ("water", ROUTE_WATER),
        ("helium", ROUTE_HELIUM),
    ] {
        for (made_of, coils) in [
            ("ITER's", REACTOR_OWN_COILS),
            ("strong", REACTOR_STRONG_COILS),
        ] {
            let asked: Vec<_> = plasmas
                .iter()
                .map(|c| Candidate {
                    route,
                    coils: coils.behind(route.blanket_m.max(1.1)),
                    ..*c
                })
                .collect();
            let found = appraised(&asked, volume_m3);
            let endless: Vec<_> = found.iter().filter(|(_, a)| a.is_endless()).collect();
            // And with plates that bear as much again as half more.
            let bolder: Vec<_> = found
                .iter()
                .filter(|(_, a)| {
                    Appraisal {
                        plates: a.plates / 1.5,
                        ..*a
                    }
                    .is_endless()
                })
                .collect();
            println!(
                "{name}, {made_of} coils: {} of {}",
                endless.len(),
                plasmas.len()
            );
            let show = |what: &str, of: &[&(Candidate, Appraisal)], by: fn(&Appraisal) -> f64| {
                if let Some((c, a)) = of.iter().max_by(|x, y| by(&x.1).total_cmp(&by(&y.1))) {
                    println!(
                        "  {what}: {} m by {:.2}, {} T, {:.1} MA, {} of the density, {} MW in, {:.0} out, plates {:.2}, neon {:.1}, coils {:.1} T, grid {:.0} MW",
                        c.major_radius_m, a.machine.minor_radius_m, c.field_t, a.machine.current_a * 1.0e-6, c.crowded, c.heating_mw, a.fusion_w * 1.0e-6, a.plates, a.neon, a.leg.field_t, a.grid_w * 1.0e-6
                    );
                }
            };
            show("easiest to cool", &endless, |a| -a.neon);
            show("gives most", &endless, |a| a.grid_w);
            show("gives most, plates bearing half more", &bolder, |a| {
                a.grid_w
            });
        }
    }
}

#[test]
fn a_larger_one_with_salt_would_burn_without_end_and_feed_the_grid() {
    // What `the_wider_search` finds to give most within every margin.
    let larger = Candidate {
        major_radius_m: 10.0,
        girth: 0.85,
        field_t: 7.0,
        edge_q: 5.5,
        crowded: 0.85,
        ..CHOSEN
    };
    let found = appraise(&larger, volume_m3()).unwrap();
    assert!(found.is_endless(), "{found:?}");
    assert!((40.0e6..80.0e6).contains(&found.grid_w), "{found:?}");
    // With the blanket of the EU's DEMO it would not fit ITER's coils, nor give anything.
    let water = Candidate {
        coils: REACTOR_OWN_COILS.behind(ROUTE_WATER.blanket_m),
        route: ROUTE_WATER,
        ..larger
    };
    let found = appraise(&water, volume_m3()).unwrap();
    assert!(!found.is_endless() && found.grid_w < 0.0, "{found:?}");
}

/// The best for the grid of those round the second, a quarter of a minute's work: `cargo test --release -- --ignored the_finer_search --nocapture`.
#[test]
#[ignore = "a survey, not a check"]
fn the_finer_search() {
    let mut asked = Vec::new();
    for major_radius_m in [8.0, 8.5, 9.0, 9.5, 10.0] {
        for girth in [0.75, 0.8, 0.85, 0.9, 1.0] {
            for field_t in [6.0, 6.5, 7.0, 7.5] {
                for edge_q in [4.5, 5.0, 5.5, 6.0] {
                    for crowded in [0.7, 0.8, 0.85, 0.9] {
                        for heating_mw in [80.0, 90.0, 100.0, 110.0] {
                            asked.push(Candidate {
                                major_radius_m,
                                girth,
                                field_t,
                                edge_q,
                                crowded,
                                heating_mw,
                                ..CHOSEN
                            });
                        }
                    }
                }
            }
        }
    }
    let mut found = appraised(&asked, volume_m3());
    found.retain(|(_, a)| a.is_endless());
    found.sort_by(|x, y| y.1.grid_w.total_cmp(&x.1.grid_w));
    println!("{} of {} endless", found.len(), asked.len());
    for (c, a) in found.iter().take(10) {
        println!(
            "{} m, girth {}, {} T, q {}, {} of the density, {} MW: {:.0} MW out, plates {:.2}, neon {:.1}, coils {:.1} T, grid {:.0} MW",
            c.major_radius_m, c.girth, c.field_t, c.edge_q, c.crowded, c.heating_mw, a.fusion_w * 1.0e-6, a.plates, a.neon, a.leg.field_t, a.grid_w * 1.0e-6
        );
    }
    assert_eq!(found[0].0, LARGE);
}
