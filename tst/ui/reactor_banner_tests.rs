//! Tests for [`crate::ui::reactor_banner`], `#[path]`-included into it: its words, its place, and how long it stays.
//! What is critical is tested with `reactor_parts`; the banner itself needs a running reactor, on a GPU.

use super::*;

fn hot() -> Critical {
    Critical {
        cause: "temperature melts the inner wall".into(),
        detail: "3500 °C".into(),
    }
}

#[test]
fn it_leads_with_the_cause() {
    assert_eq!(
        banner_title(&hot()),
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
