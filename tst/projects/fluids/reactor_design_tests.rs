//! Tests for [`crate::projects::fluids::reactor_design`], `#[path]`-included into it: that our own reactor is what the search for it came to.

use super::*;
use crate::physics_utils::plasma::constants::{
    LONG_LEG, ROUTE_HELIUM, ROUTE_SALT, ROUTE_WATER, SHORT_LEG,
};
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
    leg: SHORT_LEG,
    confinement: 1.0,
    waves_most_a_w_m2: f64::INFINITY,
    held_by: (18, 0.0),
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
    leg: LONG_LEG,
    ..CHOSEN
};

#[test]
fn the_second_could_burn_without_end_and_feed_the_grid() {
    let found = appraise(&LARGE, volume_m3()).unwrap();
    assert!(found.is_endless(), "{found:?}");
    assert!((3.0e7..5.0e7).contains(&found.grid_w), "{found:?}");
    let large = REACTOR_LARGE;
    assert!((found.machine.current_a / large.current_a - 1.0).abs() < 0.01);
    assert!((found.machine.minor_radius_m / large.minor_radius_m - 1.0).abs() < 1.0e-9);
    assert_eq!(found.machine.field_t, large.field_t);
    assert!((found.density_m3 / (1.0e20 * REACTOR_LARGE_RUN.0) - 1.0).abs() < 0.02);
    assert_eq!(LARGE.heating_mw, REACTOR_LARGE_RUN.1);
}

/// The third, as it was asked about.
const LARGEST: Candidate = Candidate {
    major_radius_m: 12.0,
    girth: 0.65,
    field_t: 8.0,
    edge_q: 5.0,
    heating_mw: 130.0,
    ..LARGE
};

#[test]
fn the_third_could_even_on_waves_as_measured() {
    let measured = Candidate {
        waves_most_a_w_m2: REACTOR_WAVES_MEASURED_A_W_M2,
        ..LARGEST
    };
    let [reckoned, found] = [LARGEST, measured].map(|c| appraise(&c, volume_m3()).unwrap());
    println!("{reckoned:?}\n{found:?}");
    assert!(reckoned.is_endless() && found.is_endless(), "{found:?}");
    assert!((2.0e7..4.0e7).contains(&found.grid_w), "{found:?}");
    let ours = REACTOR_LARGEST;
    let current = found.machine.current_a / ours.current_a;
    assert!((current - 1.0).abs() < 0.01, "{current}");
    assert!((found.machine.minor_radius_m / ours.minor_radius_m - 1.0).abs() < 1.0e-9);
    assert_eq!(found.machine.field_t, ours.field_t);
    let density = found.density_m3 / (1.0e20 * REACTOR_LARGEST_RUN.0);
    assert!((density - 1.0).abs() < 0.02, "{density}");
    assert_eq!(LARGEST.heating_mw, REACTOR_LARGEST_RUN.1);
    // Holding its heat a fifth worse as well, it still needs no flux, but no longer pays.
    let worse = Candidate {
        confinement: 0.8,
        ..measured
    };
    let worse = appraise(&worse, volume_m3()).unwrap();
    assert!(worse.driven > 1.0 && worse.grid_w < 0.0, "{worse:?}");
    // The second would not burn without end on such waves.
    let second = Candidate {
        waves_most_a_w_m2: REACTOR_WAVES_MEASURED_A_W_M2,
        ..LARGE
    };
    let second = appraise(&second, volume_m3()).unwrap();
    assert!(second.driven < 1.0, "{second:?}");
}

/// The fourth, as it was asked about.
const SLIM: Candidate = Candidate {
    major_radius_m: 13.0,
    girth: 0.55,
    field_t: 7.65,
    edge_q: 3.895,
    heating_mw: 135.0,
    waves_most_a_w_m2: REACTOR_WAVES_MEASURED_A_W_M2,
    held_by: (24, 0.05),
    ..LARGE
};

#[test]
fn the_fourth_could_too_and_its_steel_bears_it() {
    let found = appraise(&SLIM, volume_m3()).unwrap();
    assert!(found.is_endless(), "{found:?}");
    assert!((6.0e7..9.0e7).contains(&found.grid_w), "{found:?}");
    let ours = REACTOR_SLIM;
    let current = found.machine.current_a / ours.current_a;
    assert!((current - 1.0).abs() < 0.01, "{current}");
    assert!((found.machine.minor_radius_m / ours.minor_radius_m - 1.0).abs() < 1.0e-9);
    assert_eq!(found.machine.field_t, ours.field_t);
    let density = found.density_m3 / (1.0e20 * REACTOR_SLIM_RUN.0);
    assert!((density - 1.0).abs() < 0.02, "{density}");
    assert_eq!(SLIM.heating_mw, REACTOR_SLIM_RUN.1);
    let (used, part) = hardest(ours, found.beta);
    assert!(used < 0.9, "{part}: {used}");
    // With more field it would give more, but its coils' inner legs would be within a fiftieth of what they may bear: past the nine tenths kept to.
    let stronger = Tokamak {
        field_t: 8.25,
        ..ours
    };
    let (used, part) = hardest(stronger, found.beta);
    assert!(used > 0.98, "{part}: {used}");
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
    assert!((10.0e6..25.0e6).contains(&found.grid_w), "{found:?}");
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
    assert_eq!(
        found[0].0,
        Candidate {
            leg: SHORT_LEG,
            ..LARGE
        }
    );
}

/// What a long leg would allow, in larger and slimmer machines than were looked at for our second: `cargo test --release -- --ignored the_search_past_the_edge --nocapture`.
#[test]
#[ignore = "a survey, not a check"]
fn the_search_past_the_edge() {
    let volume_m3 = volume_m3();
    let sizes = [9.0, 10.0, 11.0, 12.0, 14.0];
    let mut asked = Vec::new();
    for major_radius_m in sizes {
        for girth in [0.5, 0.65, 0.75, 0.85] {
            for field_t in [6.5, 7.0, 7.5, 8.0, 8.5] {
                for edge_q in [4.0, 4.5, 5.0] {
                    for crowded in [0.7, 0.75, 0.8, 0.85] {
                        for heating_mw in [90.0, 100.0, 110.0, 120.0] {
                            asked.push(Candidate {
                                major_radius_m,
                                girth,
                                field_t,
                                edge_q,
                                crowded,
                                heating_mw,
                                leg: LONG_LEG,
                                ..LARGE
                            });
                        }
                    }
                }
            }
        }
    }
    let mut found = appraised(&asked, volume_m3);
    found.retain(|(_, a)| a.is_endless());
    println!("{} of {}", found.len(), asked.len());
    for size in sizes {
        for most_neon in [2.0, f64::INFINITY] {
            let best = found
                .iter()
                .filter(|(c, a)| c.major_radius_m == size && a.neon <= most_neon)
                .max_by(|x, y| x.1.grid_w.total_cmp(&y.1.grid_w));
            if let Some((c, a)) = best {
                println!(
                    "{size} m by {:.2}, {} T, q {}, {:.1} MA, {} of the density, {} MW in, {:.0} out, plates {:.2}, neon {:.1}, coils {:.1} T, grid {:.0} MW",
                    a.machine.minor_radius_m, c.field_t, c.edge_q, a.machine.current_a * 1.0e-6, c.crowded, c.heating_mw, a.fusion_w * 1.0e-6, a.plates, a.neon, a.leg.field_t, a.grid_w * 1.0e-6
                );
                // And if it holds its heat worse.
                for confinement in [0.9, 0.8] {
                    if let Some(a) = appraise(&Candidate { confinement, ..*c }, volume_m3) {
                        println!(
                            "    at {confinement}: grid {:.0} MW, driven {:.2}, endless {}",
                            a.grid_w * 1.0e-6,
                            a.driven,
                            a.is_endless()
                        );
                    }
                }
            }
        }
    }
    println!("ours: {:?}", appraise(&LARGE, volume_m3));
}

/// Our third, of `12 m`: the one that gives the grid most though its plasma hold its heat a fifth worse than the fit has it, and is still without end:
/// `cargo test --release -- --ignored the_search_at_twelve_metres --nocapture`.
#[test]
#[ignore = "a survey, not a check"]
fn the_search_at_twelve_metres() {
    let volume_m3 = volume_m3();
    let mut asked = Vec::new();
    for girth in [0.6, 0.65, 0.7, 0.75, 0.8] {
        for field_t in [7.5, 8.0, 8.5] {
            for edge_q in [4.0, 4.5, 5.0, 5.5] {
                for crowded in [0.75, 0.8, 0.85] {
                    for heating_mw in [100.0, 110.0, 120.0, 130.0, 140.0] {
                        asked.push(Candidate {
                            major_radius_m: 12.0,
                            girth,
                            field_t,
                            edge_q,
                            crowded,
                            heating_mw,
                            ..LARGE
                        });
                    }
                }
            }
        }
    }
    let mut found = appraised(&asked, volume_m3);
    found.retain(|(_, a)| a.is_endless());
    println!("{} of {} endless", found.len(), asked.len());
    let worse = |confinement: f64, c: &Candidate| Candidate { confinement, ..*c };
    let asked: Vec<_> = found.iter().map(|(c, _)| worse(0.8, c)).collect();
    let mut still = appraised(&asked, volume_m3);
    still.sort_by(|x, y| y.1.grid_w.total_cmp(&x.1.grid_w));
    println!("best at 0.8, whatever its margins:");
    let told = |c: &Candidate, a: &Appraisal| {
        println!(
            "at {}: by {:.2}, {} T, q {}, {:.1} MA, {} of the density, {} MW in, {:.0} out, driven {:.2}, plates {:.2}, neon {:.1}, coils {:.1} T, bore {:.1} m, grid {:.0} MW, endless {}",
            c.confinement, a.machine.minor_radius_m, c.field_t, c.edge_q, a.machine.current_a * 1.0e-6, c.crowded, c.heating_mw, a.fusion_w * 1.0e-6, a.driven, a.plates, a.neon, a.leg.field_t, a.bore_m, a.grid_w * 1.0e-6, a.is_endless()
        );
    };
    let both = |c: &Candidate| {
        for confinement in [1.0, 0.9, 0.8] {
            let c = worse(confinement, c);
            if let Some(a) = appraise(&c, volume_m3) {
                told(&c, &a);
            }
        }
    };
    still.iter().take(3).for_each(|(c, _)| both(c));
    still.retain(|(_, a)| a.is_endless());
    println!("{} endless at 0.8 too, the best of them:", still.len());
    still.iter().take(4).for_each(|(c, _)| both(c));
}

#[test]
fn what_a_plant_needs_grows_with_it_but_not_all_of_it() {
    let [cold, buildings, rest] = REACTOR_NEEDS_W;
    // ITER's own, less its cooling water.
    assert!((own_needs_w(&ITER) - (88.2e6 - 46.1e6)).abs() < 1.0);
    let [first, second] = [REACTOR_OWN, REACTOR_LARGE].map(|m| own_needs_w(&m));
    assert!((first - 50.9e6).abs() < 0.5e6, "{first}");
    assert!((second - 76.3e6).abs() < 0.5e6, "{second}");
    // As much larger every way: its surface is as the square.
    let twice = Tokamak {
        major_radius_m: 2.0 * ITER.major_radius_m,
        minor_radius_m: 2.0 * ITER.minor_radius_m,
        ..ITER
    };
    assert!((own_needs_w(&twice) - 4.0 * (cold + buildings) - rest).abs() < 1.0);
    crate::physics_utils::plasma::proved::holds("needs", own_needs_w(&twice) * 1.0e-6);
}

/// What could burn without end if waves drive no better than has been measured: of each size and girth, the one that gives the grid most.
/// `cargo test --release -- --ignored the_search_with_waves_as_measured --nocapture`, a quarter of a minute.
#[test]
#[ignore = "a survey, not a check"]
fn the_search_with_waves_as_measured() {
    let (sizes, girths) = ([12.0, 13.0], [0.55, 0.65, 0.75, 0.85]);
    let mut asked = Vec::new();
    for major_radius_m in sizes {
        for girth in girths {
            for field_t in [7.0, 7.5, 8.0, 8.5, 9.0] {
                for edge_q in [4.0, 4.5, 5.0, 5.5, 6.0, 6.5] {
                    for crowded in [0.65, 0.7, 0.75, 0.8, 0.85] {
                        for heating_mw in [110.0, 120.0, 130.0, 140.0, 150.0, 160.0] {
                            asked.push(Candidate {
                                major_radius_m,
                                girth,
                                field_t,
                                edge_q,
                                crowded,
                                heating_mw,
                                waves_most_a_w_m2: REACTOR_WAVES_MEASURED_A_W_M2,
                                ..LARGE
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
    for size in sizes {
        for girth in girths {
            let these = found
                .iter()
                .filter(|(c, _)| c.major_radius_m == size && c.girth == girth);
            for (c, a) in these.take(3) {
                println!(
                    "{size} m by {:.2}, {} T, q {}, {:.1} MA, {} of the density, {} MW in, {:.0} out, driven {:.2}, plates {:.2}, neon {:.1}, coils {:.1} T, grid {:.0} MW",
                    a.machine.minor_radius_m, c.field_t, c.edge_q, a.machine.current_a * 1.0e-6, c.crowded, c.heating_mw, a.fusion_w * 1.0e-6, a.driven, a.plates, a.neon, a.leg.field_t, a.grid_w * 1.0e-6
                );
            }
        }
    }
    // At its field and girth, ours is the best.
    let ours = found
        .iter()
        .find(|(c, _)| c.major_radius_m == 12.0 && c.girth == LARGEST.girth && c.field_t == 8.0);
    assert_eq!(
        ours.unwrap().0,
        Candidate {
            waves_most_a_w_m2: REACTOR_WAVES_MEASURED_A_W_M2,
            ..LARGEST
        }
    );
}

/// How hard `machine`'s most strained part is strained in the middle of its burn, over what it may bear, pushed sideways and all; and which it is.
fn hardest(machine: Tokamak, beta: f64) -> (f64, &'static str) {
    use crate::projects::fluids::reactor_frame::{checks, sway};
    let magnetic = machine.field_t.powi(2) / (2.0 * VACUUM_PERMEABILITY);
    let pressure = beta / machine.normalised_beta(1.0) * magnetic;
    let plasma = Equilibrium::with_mean_pressure(machine, pressure).unwrap();
    let sway = sway(&plasma, 0.0).unwrap();
    checks(&machine, Some(&sway))
        .iter()
        .map(|c| (c.used(), c.member.label()))
        .fold((0.0, ""), |a, b| if b.0 > a.0 { b } else { a })
}

/// Our fourth, of `13 m` and slim: the one that gives the grid most should its plasma hold its heat a tenth worse than the fit has it, on waves no better than measured,
/// within every margin as reckoned, and with its steel under nine tenths of what it may bear. `cargo test --release -- --ignored the_search_at_thirteen_metres --nocapture`.
#[test]
#[ignore = "a survey, not a check"]
fn the_search_at_thirteen_metres() {
    let volume_m3 = volume_m3();
    let mut asked = Vec::new();
    for girth in [0.5, 0.525, 0.55, 0.575, 0.6, 0.65] {
        for field_t in [7.5, 7.6, 7.65, 7.7, 7.75, 8.0, 8.25] {
            for edge_q in [3.75, 3.895, 4.0, 4.25, 4.5, 5.0] {
                for crowded in [0.8, 0.85] {
                    for heating_mw in [120.0, 130.0, 135.0, 140.0] {
                        asked.push(Candidate {
                            major_radius_m: 13.0,
                            girth,
                            field_t,
                            edge_q,
                            crowded,
                            heating_mw,
                            waves_most_a_w_m2: REACTOR_WAVES_MEASURED_A_W_M2,
                            held_by: SLIM.held_by,
                            ..LARGE
                        });
                    }
                }
            }
        }
    }
    let mut found = appraised(&asked, volume_m3);
    found.retain(|(_, a)| a.is_endless());
    println!("{} of {} endless", found.len(), asked.len());
    let worse = |confinement: f64, c: &Candidate| Candidate { confinement, ..*c };
    let asked: Vec<_> = found.iter().map(|(c, _)| worse(0.9, c)).collect();
    let mut still = appraised(&asked, volume_m3);
    still.retain(|(_, a)| a.driven >= 1.0 && a.plates <= 1.0);
    still.sort_by(|x, y| y.1.grid_w.total_cmp(&x.1.grid_w));
    let (mut shown, mut first) = (0, None);
    for (c, _) in &still {
        let c = worse(1.0, c);
        let a = appraise(&c, volume_m3).unwrap();
        let (used, part) = hardest(a.machine, a.beta);
        if used > 0.9 {
            continue;
        }
        first = first.or(Some(c));
        println!("{part} {used:.2}");
        for confinement in [1.0, 0.9, 0.8] {
            let c = worse(confinement, &c);
            if let Some(a) = appraise(&c, volume_m3) {
                println!(
                    "  at {confinement}: by {:.2}, {} T, q {}, {:.2} MA, {} of the density ({:.3}), {} MW in, {:.0} out, driven {:.2}, beta {:.2}, edge {:.2}, plates {:.2}, neon {:.1}, coils {:.1} T, bore {:.1} m, grid {:.0} MW",
                    a.machine.minor_radius_m, c.field_t, c.edge_q, a.machine.current_a * 1.0e-6, c.crowded, a.density_m3 * 1.0e-20, c.heating_mw, a.fusion_w * 1.0e-6, a.driven, a.beta, a.edge, a.plates, a.neon, a.leg.field_t, a.bore_m, a.grid_w * 1.0e-6
                );
            }
        }
        shown += 1;
        if shown == 8 {
            break;
        }
    }
    assert!(shown > 0);
    // Ours is not the first: it was kept as it was before it had more coils, and what is best gives little more, with its inner legs nearer their limit.
    let at_worse = |c: &Candidate| appraise(&worse(0.9, c), volume_m3).unwrap().grid_w;
    let gives_more_w = at_worse(&first.unwrap()) - at_worse(&SLIM);
    println!("the best gives {gives_more_w:e} W more");
    assert!(still.iter().any(|(c, _)| worse(1.0, c) == SLIM));
    assert!(gives_more_w < 1.0e7);
}
