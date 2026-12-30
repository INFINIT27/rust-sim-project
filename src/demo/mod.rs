//! Demos: the app driven by a script instead of a person, and filmed.
//!
//! `RGA_DEMO=<name>` plays `demos/<name>/script.txt` in the running app, with the settings in the
//! same directory if `RGA_CONFIG` names it. The script's keys, pointer and wheel are sent as the
//! same events a keyboard and a mouse make, so what is seen is the app being used, not a mock of
//! it; only the camera is placed directly, because no hand flies it that smoothly. A person's own
//! input is ignored while it plays. With `RGA_DEMO_FRAMES=<directory>` every frame is also written
//! there as a picture, for `demos/record.sh` to make a film of.
//!
//! # Time
//!
//! While it plays, every frame is [`DEMO_FRAME_S`](constants::DEMO_FRAME_S) long whatever it took,
//! so that a film is smooth though writing its pictures slows the app. That would also hide an
//! experiment too slow for the screen, so `demos/README.md` lists what each runs at by itself.

pub mod constants;
pub mod player;
pub mod script;

pub use player::{Demo, DemoPlugin};
pub use script::{parse, Action, Script, ScriptError, Step};
