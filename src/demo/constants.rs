//! Every constant the `demo` layer reads.

/// The environment variable that names the demo to play.
///
/// **Why this name.** Beside the other `RGA_*` switches.
///
/// **Used by.** [`crate::demo::player::DemoPlugin::from_env`].
///
/// **If you change it.** `demos/record.sh` sets it.
pub const DEMO_VAR: &str = "RGA_DEMO";

/// The environment variable that names the directory a demo's frames are written to.
///
/// **Why this name.** Beside [`DEMO_VAR`]. Unset, the demo only plays.
///
/// **Used by.** [`crate::demo::player::DemoPlugin::from_env`].
///
/// **If you change it.** `demos/record.sh` sets it.
pub const DEMO_FRAMES_VAR: &str = "RGA_DEMO_FRAMES";

/// The environment variable that sets how many frames pass for each one written.
///
/// **Why this name.** Beside [`DEMO_FRAMES_VAR`]. Unset, every frame is written; at `60`, one a
/// second, to look a script over.
///
/// **Used by.** [`crate::demo::player::DemoPlugin::from_env`].
///
/// **If you change it.** `demos/record.sh` sets it.
pub const DEMO_EVERY_VAR: &str = "RGA_DEMO_EVERY";

/// How long each frame of a demo is taken to be, in seconds.
///
/// **Why this value.** Sixty frames a second: a common display's rate, and the film's.
///
/// **Used by.** [`crate::demo::player::DemoPlugin`].
///
/// **If you change it.** The film's rate in `demos/encode.py` must change with it.
pub const DEMO_FRAME_S: f64 = 1.0 / 60.0;

/// The most frames waiting to be written at once.
///
/// **Why this value.** A frame is `8 MB` before it is packed, so `24` are `200 MB`; enough to keep
/// every core packing.
///
/// **Used by.** [`crate::demo::player`]'s recorder, which holds the app until one is done.
///
/// **If you change it.** Only the memory it takes and how fast it records.
pub const DEMO_FRAMES_WAITING: usize = 24;
