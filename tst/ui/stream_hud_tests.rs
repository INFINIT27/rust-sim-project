//! Tests for [`crate::ui::stream_hud`], `#[path]`-included into it: the key line. The readout it
//! shows is tested with `render::stream`, which works it out.

use super::*;
use bevy::prelude::KeyCode;

#[test]
fn the_key_line_names_the_keys_in_force() {
    let mut keymap = KeyMap::default();
    keymap.set(Action::Pause, KeyCode::KeyK);
    let line = key_hint(&keymap);
    assert!(line.contains("K pauses"), "{line}");
    assert!(line.contains(&key_label(keymap.key(Action::TimeFaster))));
}
