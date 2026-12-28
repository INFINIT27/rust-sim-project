//! Tests for [`crate::ui::reactor_banner`], `#[path]`-included into it: its words, its place, and how long it stays.
//! What is critical is tested with `reactor_parts`; the banner itself needs a running reactor, on a GPU.

use super::*;
use crate::physics_utils::plasma::disruption::Limit;
use crate::projects::fluids::reactor::{ReactorMachine, ReactorSettings};

fn hot() -> Critical {
    Critical {
        cause: "temperature melts the inner wall".into(),
        detail: "3500 °C".into(),
    }
}

#[test]
fn it_leads_with_the_cause() {
    assert_eq!(
        banner_title(&hot().cause),
        "Critical State: temperature melts the inner wall"
    );
}

#[test]
fn it_is_never_over_the_controls() {
    let (_, _, beside) = REACTOR_BANNER_PX;
    for across in [900.0, 1024.0, 1280.0, 1600.0, 1920.0, 3840.0] {
        let (wide, align) = banner_place(across);
        let left = if align == egui::Align2::CENTER_TOP {
            0.5 * (across - wide)
        } else {
            across - 12.0 - wide
        };
        assert!(left >= beside, "{across}: from {left}");
    }
    assert_eq!(banner_place(1920.0).1, egui::Align2::CENTER_TOP);
    assert_eq!(banner_place(1024.0).1, egui::Align2::RIGHT_TOP);
}

#[test]
fn it_stays_a_little_after_the_danger_and_then_goes() {
    let mut said = Said::default();
    assert!(said.follow(Vec::new()).is_empty());
    assert_eq!(said.follow(vec![hot()]), [hot()]);
    assert_eq!(said.follow(Vec::new()), [hot()]);
    let long_ago = std::time::Duration::from_secs_f64(REACTOR_BANNER_STAYS_S + 0.1);
    said.at = Instant::now().checked_sub(long_ago);
    assert!(said.at.is_some());
    assert!(said.follow(Vec::new()).is_empty());
}

#[test]
fn it_says_why_a_pulse_ended_and_what_the_protection_did() {
    let settings = ReactorSettings::default().with_machine(ReactorMachine::Iter);
    let whole = Burn::new(&settings.lifecycle(840.0), 1.0, 8.0).unwrap();
    let mut guard = Protection::default();
    assert_eq!(notice(None, &guard, &whole), None);

    // As long as it can be: nothing wrong.
    let mut pulse = Pulse::new(&settings);
    assert_eq!(notice(Some(&pulse), &guard, &whole), None);
    pulse.end(Ending::FluxUsed);
    let ending = notice(Some(&pulse), &guard, &whole).unwrap();
    assert_eq!(ending.title, "The pulse is ending");
    pulse.stage = Stage::Over;
    let mut over = whole;
    over.let_go();
    let done = notice(Some(&pulse), &guard, &over).unwrap();
    assert_eq!(done.title, "Pulse complete");
    assert!(!done.is_protection && done.detail.contains("Nothing has failed"));

    // The three steps of the protection.
    guard.holds_fuel = true;
    let told = notice(None, &guard, &whole).unwrap();
    assert!(told.is_protection && told.title.contains("fuel is held back"));
    let mut shut = Pulse::of_held(&settings, 9.0);
    shut.end(Ending::Protected(Limit::Kink));
    let told = notice(Some(&shut), &guard, &whole).unwrap();
    assert!(told.is_protection && told.detail.contains("being shut down"));
    let mut ended = whole;
    ended.mitigate(Limit::Kink, 0.1);
    let told = notice(Some(&shut), &guard, &ended).unwrap();
    assert!(
        told.title.contains("ended the plasma") && told.detail.contains("100 ms"),
        "{told:?}"
    );

    // One that is lost is the red banner's to tell of.
    let mut lost = whole;
    lost.watch(Some(Limit::Kink), 9.0);
    assert_eq!(notice(Some(&pulse), &guard, &lost), None);
}
