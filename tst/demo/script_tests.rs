//! Unit tests for the [`crate::demo::script`] module.

use super::*;

#[test]
fn a_script_is_read_line_by_line() {
    let script = parse(
        "# A comment.\nwarm 4\n0 say The solar system\n0 view Saturn 30 -10 6 0\n\
         5 view 0,1.5,0 30 -10 20 3\n8 key KeyH\n8 hold KeyW 2\n9.5 move 960 540 1\n10 click\n\
         10 drag 1200 540 2\n12 wheel -3\n12 drift 4\n12 camera free\n12 say\n40 end\n50 nonsense",
    )
    .unwrap();
    assert_eq!((script.warm_s, script.end_s), (4.0, 40.0));
    let actions: Vec<&Action> = script.steps.iter().map(|s| &s.action).collect();
    assert_eq!(actions.len(), 12);
    assert_eq!(*actions[0], Action::Say("The solar system".into()));
    assert_eq!(
        *actions[1],
        Action::View {
            body: Some("Saturn".into()),
            point: [0.0; 3],
            yaw_deg: 30.0,
            pitch_deg: -10.0,
            distance: 6.0,
            seconds: 0.0,
        }
    );
    assert!(
        matches!(actions[2], Action::View { body: None, point, .. } if *point == [0.0, 1.5, 0.0])
    );
    assert_eq!(
        *actions[7],
        Action::Drag {
            to: [1200.0, 540.0],
            seconds: 2.0
        }
    );
    assert_eq!(*actions[11], Action::Say(String::new()));
    assert_eq!(script.steps[5].at_s, 9.5);
}

#[test]
fn a_line_that_cannot_be_read_is_named() {
    for (text, line, says) in [
        ("0 say a\n1 dance\n2 end", 2, "`dance`"),
        ("3 say a\n1 say b\n4 end", 2, "before"),
        ("0 say a", 1, "no `end`"),
        ("0 move 5 x 1\n1 end", 1, "y is not a number"),
        ("0 move 5\n1 end", 1, "y is missing"),
        ("0 view Mars 0 0 0 1\n1 end", 1, "more than nothing"),
        ("soon say a\n1 end", 1, "the time"),
    ] {
        let error = parse(text).unwrap_err();
        assert_eq!(error.line, line, "{text}");
        assert!(error.why.contains(says), "{text}: {error}");
    }
}
