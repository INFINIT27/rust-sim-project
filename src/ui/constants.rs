//! Every constant the `ui` layer reads: the overlay's row budgets and the
//! crosshair's appearance.
//!
//! Per `.claude/steering/constants.md` this is the layer's only constants module. Two
//! groups, both about fitting an 800×600 window
//! ([`crate::constants::WINDOW_WIDTH_PX`]):
//!
//! - **Overlay** — [`MAX_PROP_ROWS`] and [`MAX_DISTANCE_ROWS`], where the panel stops
//!   listing and starts counting.
//! - **Crosshair** — the `CROSSHAIR_*` values behind `CrosshairConfig::default`.
//! - **Compass** — the `COMPASS_*` values behind `CompassConfig::default`, the top-right
//!   orientation gizmo.
//! - **Menu** — the `MENU_*` values behind the `Esc` panel's layout.
//! - **Placement picker** — the `PLACEMENT_PANEL_*` values behind the `B` panel.
//!
//! Everything here is in **logical screen pixels**, not world units — the only place
//! in the crate where a length is not in units.

use crate::projects::fluids::constants::REACTOR_HOTTEST_C;

/// Most props listed individually in the overlay before it starts summarising.
///
/// **Why this value.** The panel has to stay readable in an 800×600 window, and one
/// row per prop stops being useful long before it stops being possible. Eight rows
/// fits the panel without crowding the distance list below it. Anything beyond this
/// is reported as a count rather than dropped silently — a truncated list that looks
/// complete is worse than one that says so.
///
/// **Used by.** [`crate::ui::overlay::prop_lines`], which appends a summary row once
/// it is exceeded.
///
/// **If you change it.** The shipped scene has three props, so this only bites in
/// larger scenes. Raise it past what the window can show and the panel scrolls or
/// clips — which is worse than the summary line, because the summary tells the reader
/// something is missing.
pub const MAX_PROP_ROWS: usize = 8;

/// Most pairwise distances listed before the overlay starts summarising.
///
/// **Why this value.** Pair count grows as `n(n−1)/2`, so a scene reaches this at 6
/// props while [`MAX_PROP_ROWS`] is still comfortable. The two budgets are different
/// numbers because they are consumed at different rates, not by oversight.
///
/// **Used by.** [`crate::ui::overlay::distance_lines`].
///
/// **If you change it.** Same tradeoff as [`MAX_PROP_ROWS`], but the quadratic growth
/// means a small raise buys very little scene size: 12 rows covers 5 props, 20 covers
/// 6.
pub const MAX_DISTANCE_ROWS: usize = 12;

/// Default length of each crosshair stroke, in logical pixels.
///
/// **Why this value.** Long enough to locate the centre of the view at a glance,
/// short enough not to occlude what is being aimed at. Six pixels reads as a
/// crosshair rather than as a cross.
///
/// **Used by.** `CrosshairConfig::default`, consumed by
/// [`crate::ui::crosshair::crosshair_segments`].
///
/// **If you change it.** `0.0` draws nothing, which is the documented way to hide the
/// crosshair without removing the plugin. Large values start covering the scene, and
/// there is no upper clamp — `crosshair_segments` validates finiteness and sign only.
pub const CROSSHAIR_ARM_LENGTH_PX: f32 = 6.0;

/// Default gap between the exact centre of the view and the inner end of each
/// crosshair stroke, in logical pixels.
///
/// **Why this value.** The gap is the point of the design: it keeps the pixel the
/// crosshair points *at* visible. Three pixels is the smallest gap that stays legible
/// against a textured background.
///
/// **Used by.** `CrosshairConfig::default`, consumed by
/// [`crate::ui::crosshair::crosshair_segments`].
///
/// **If you change it.** `0.0` makes the four strokes meet, giving a solid cross that
/// hides its own target — legal, and tested, but it defeats the purpose. Beyond
/// roughly [`CROSSHAIR_ARM_LENGTH_PX`] the four strokes read as four separate marks
/// rather than one crosshair.
pub const CROSSHAIR_GAP_PX: f32 = 3.0;

/// Default crosshair stroke width, in logical pixels.
///
/// **Why this value.** One pixel is the thinnest line egui will draw crisply, and a
/// crosshair wants to be the thinnest thing that is still visible.
///
/// **Used by.** `CrosshairConfig::default`, consumed by
/// [`crate::ui::crosshair::crosshair_system`] when it strokes the segments.
///
/// **If you change it.** On a high-DPI display a logical pixel covers several
/// physical ones, so this stays visually consistent across scale factors. Thicker
/// strokes progressively occlude the centre of the view.
pub const CROSSHAIR_THICKNESS_PX: f32 = 1.0;

/// Default crosshair colour, as **sRGB** `[r, g, b, a]` with straight
/// (non-premultiplied) alpha.
///
/// **Why this value.** White at `200/255` ≈ 78% opacity reads against both the light
/// floor and the dark background without hiding either. A fully opaque crosshair
/// dominates a mostly-empty scene.
///
/// **Used by.** `CrosshairConfig::default`, converted to `egui::Color32` in
/// [`crate::ui::crosshair::crosshair_system`].
///
/// **If you change it.** Note the colour space: this is **sRGB**, because egui wants
/// sRGB, whereas [`crate::core::scene::Color`] is *linear* RGBA for PBR materials.
/// Copying a value between the two silently washes colours out, which is why this is
/// a plain byte array rather than either of the crate's colour types.
pub const CROSSHAIR_COLOR_SRGBA: [u8; 4] = [255, 255, 255, 200];

/// Length of each compass arm, in logical pixels — also the compass's radius.
///
/// **Why this value.** `28` px makes the three arms readable at a glance without the widget
/// competing with the scene: with labels it occupies roughly a 75 px square in the corner of
/// an 800×600 window, about 1.5% of the area. Small enough to ignore, large enough that a
/// 20° change in heading is visible.
///
/// **Used by.** `CompassConfig::default`, consumed by
/// [`crate::ui::compass::compass_axes`] and by the anchoring in
/// [`crate::ui::compass::compass_system`].
///
/// **If you change it.** The compass is inset by `margin + radius`, so it stays clear of the
/// window edge automatically. Very large values start to overlap the debug overlay, which is
/// anchored top-*left* — they would have to be enormous in an 800-px-wide window.
pub const COMPASS_RADIUS_PX: f32 = 28.0;

/// Gap between the compass's bounding box and the top-right corner, in logical pixels.
///
/// **Why this value.** `16` px reads as deliberate placement rather than as something that
/// fell against the edge, and leaves room for the labels of an arm pointing at the corner.
///
/// **Used by.** `CompassConfig::default`, consumed by `compass_system`'s anchoring.
///
/// **If you change it.** Zero puts the compass's bounding box flush with the corner, where
/// an outward-pointing label can be clipped. Nothing enforces an upper bound; a large
/// margin simply moves it toward the middle of the window.
pub const COMPASS_MARGIN_PX: f32 = 16.0;

/// Compass arm stroke width, in logical pixels.
///
/// **Why this value.** `2` px rather than the crosshair's `1`: the compass is read as three
/// distinct coloured directions, and a one-pixel line carries too little colour to identify
/// at a glance.
///
/// **Used by.** `CompassConfig::default`, consumed by `compass_system`.
///
/// **If you change it.** Cosmetic. Thick arms start to obscure their own labels, which sit
/// just beyond each tip.
pub const COMPASS_THICKNESS_PX: f32 = 2.0;

/// Compass label height, in logical pixels.
///
/// **Why this value.** `13` px is egui's comfortable body size — the labels are single
/// characters (`X`, `Y`, `Z`) and need to be legible against the 3D scene behind them, not
/// merely present.
///
/// **Used by.** `CompassConfig::default`. Also sets how far past each tip its label is
/// pushed, so the two scale together.
///
/// **If you change it.** Small values become unreadable against a busy background; large
/// ones make the labels dominate the arms they annotate.
pub const COMPASS_LABEL_SIZE_PX: f32 = 13.0;

/// Alpha multiplier for a compass axis that points **away** from the viewer.
/// Dimensionless.
///
/// **Why this value.** Load-bearing, not decorative: an axis pointing at your eye and one
/// pointing away both project to a short arm, so without a depth cue the compass is
/// ambiguous exactly when you most need it — looking along an axis. `0.35` is a large enough
/// drop to read instantly as "behind" while leaving the arm visible.
///
/// **Used by.** [`crate::ui::compass::compass_system`], applied to an axis whose
/// [`toward_viewer`](crate::ui::compass::CompassAxis::toward_viewer) is negative.
///
/// **If you change it.** `1.0` removes the cue and makes the compass ambiguous; `0.0` hides
/// receding axes entirely, which is a defensible alternative design but loses the "there is
/// an axis there, going away" information.
pub const COMPASS_DIM_ALPHA: f32 = 0.35;

/// Colour of the compass's **X** arm, as sRGB `[r, g, b, a]` with straight alpha.
///
/// **Why this value.** Red for X, matching
/// [`GRID_AXIS_X_COLOR`](crate::render::constants::GRID_AXIS_X_COLOR) so the compass and the
/// line on the floor agree about which axis is which. Brighter than the grid's version
/// because this is drawn over the scene rather than lit as part of it.
///
/// **Used by.** [`crate::ui::compass::compass_axes`].
///
/// **If you change it.** Note the colour space: **sRGB** here, because egui wants sRGB,
/// whereas the grid's axis colours are *linear* for PBR. The two cannot be copied between
/// each other — see [`CROSSHAIR_COLOR_SRGBA`]. Keep the three arms mutually
/// distinguishable, including for the most common colour-vision deficiencies: the
/// red/green pair is the risky one, which is part of why the arms are labelled at all.
pub const COMPASS_X_COLOR_SRGBA: [u8; 4] = [226, 96, 88, 255];

/// Colour of the compass's **Y** arm, as sRGB `[r, g, b, a]`.
///
/// **Why this value.** Green for Y, the usual convention. Y is the one axis with no line on
/// the floor to match — it points out of it — so this colour is the only place the vertical
/// axis is named by colour.
///
/// **Used by.** `compass_axes`.
///
/// **If you change it.** See [`COMPASS_X_COLOR_SRGBA`].
pub const COMPASS_Y_COLOR_SRGBA: [u8; 4] = [120, 210, 130, 255];

/// Colour of the compass's **Z** arm, as sRGB `[r, g, b, a]`.
///
/// **Why this value.** Blue for Z, matching
/// [`GRID_AXIS_Z_COLOR`](crate::render::constants::GRID_AXIS_Z_COLOR), so the compass arm and
/// the line on the floor name the same axis. No key moves along Z (see amendment A8), which
/// makes seeing where Z has gone the compass's job alone.
///
/// **Used by.** `compass_axes`.
///
/// **If you change it.** See [`COMPASS_X_COLOR_SRGBA`].
pub const COMPASS_Z_COLOR_SRGBA: [u8; 4] = [110, 150, 235, 255];

/// Width the menu panel opens at, in logical pixels.
///
/// **Why this value.** Set by its widest content: the key-bindings table, whose longest
/// action reads "Pause or resume the simulation (the camera keeps working)" — 57
/// characters, about `400` px at egui's default body size. `560` px fits that beside a
/// [`MENU_KEY_COLUMN_PX`]-wide key column with margin, and leaves the settings values room
/// to sit beside their labels rather than wrapping under them.
///
/// **Used by.** [`crate::ui::menu::menu_system`], as the `egui::Window`'s
/// `default_width`. The window is not resizable, so this is the width.
///
/// **If you change it.** Narrower and the long action strings wrap, which turns a scannable
/// two-column table into ragged prose. Much wider and the panel starts to cover the scene it
/// is drawn over — the menu is centred, so it grows into the middle of the view. Note the
/// window is full-screen (amendment A12), so there is plenty of room either way; the
/// constraint is legibility, not space.
pub const MENU_WIDTH_PX: f32 = 560.0;

/// Minimum width of the menu's left column — the key names and the setting labels — in
/// logical pixels.
///
/// **Why this value.** `140` px is enough for the longest key string (`Space / Left Ctrl`)
/// and the longest setting label (`Time scale`), so both grids line up on the same edge and
/// the panel reads as one table rather than two. Without a floor, egui sizes each grid to
/// its own content and the two columns land in different places.
///
/// **Used by.** [`crate::ui::menu::menu_system`], as `min_col_width` on both grids.
///
/// **If you change it.** Too small and the key column wraps mid-binding, which makes
/// `Space / Left Ctrl` look like two rows. Too large and the actions are pushed away from
/// the keys they describe, which is the thing a two-column table exists to avoid.
pub const MENU_KEY_COLUMN_PX: f32 = 140.0;

/// Vertical gap between the menu's sections, in logical pixels.
///
/// **Why this value.** `8` px reads as a deliberate break between "Settings", "Key
/// bindings", and the close button without the panel becoming airy. Group headings inside
/// the bindings list use **half** this, so the hierarchy is visible in the spacing itself:
/// sections are further apart than the groups within one.
///
/// **Used by.** [`crate::ui::menu::menu_system`], via `add_space`.
///
/// **If you change it.** Purely cosmetic. At `0.0` the separators still divide the sections,
/// so nothing becomes ambiguous — it just gets tight.
pub const MENU_SECTION_GAP_PX: f32 = 8.0;

/// How opaque a setting is drawn when the running experiment does not use it, from `0` (hidden)
/// to `1` (as any other).
///
/// **Why this value.** The menu keeps every setting in place and editable, whichever experiment
/// runs, and marks the ones it does not use by drawing them faint. At `0.4` they still read
/// clearly when looked at, yet the eye passes over them to the settings that matter now.
///
/// **Used by.** [`crate::ui::settings`], on the label and the control of a setting not in use.
///
/// **If you change it.** Purely cosmetic. Much below `0.3` the text is hard to read, which
/// defeats keeping it editable; much above `0.6` the mark stops being visible.
pub const MENU_UNUSED_OPACITY: f32 = 0.4;

/// Width of the buttons on the menu's first page (Settings, Configuration, Exit), in logical
/// pixels.
///
/// **Why this value.** `220` px is wide enough to read as the page's main choices and to give
/// all three the same width, which a button sized to its own label would not.
///
/// **Used by.** [`crate::ui::menu::menu_system`]'s first page.
///
/// **If you change it.** Cosmetic. Keep it under [`MENU_WIDTH_PX`].
pub const MENU_MAIN_BUTTON_WIDTH_PX: f32 = 220.0;

/// Tallest a menu page's contents grow before they scroll, in logical pixels.
///
/// **Why this value.** `420` px fits the window's shortest supported height (`600` px, see
/// `WINDOW_HEIGHT_PX`) with the title bar, the tab row, and the Reset and Save buttons, so they
/// stay on screen while the controls list scrolls.
///
/// **Used by.** [`crate::ui::menu::menu_system`], as the scroll area's `max_height`.
///
/// **If you change it.** Too tall and the Save button falls off a small window.
pub const MENU_SCROLL_HEIGHT_PX: f32 = 420.0;

/// Width the placement picker opens at, in logical pixels.
///
/// **Why this value.** Set by its widest row: a name, a mass in solar masses, and the object's
/// note — about 80 characters, or `560` px at egui's default body size. Masses above a
/// thousand solar masses are shown in scientific notation precisely so that row fits; see
/// `solar_mass_label`. Matches [`MENU_WIDTH_PX`] so the two panels read as parts of one
/// interface rather than two unrelated boxes.
///
/// **Used by.** [`crate::ui::placement::placement_panel_system`].
///
/// **If you change it.** Narrower and the notes wrap under the names, which turns a scannable
/// list into a paragraph. The rows are laid out with a monospace-padded name column, so the
/// alignment survives any width that does not wrap.
pub const PLACEMENT_PANEL_WIDTH_PX: f32 = 560.0;

/// Gap between the placement picker and the bottom edge of the window, in logical pixels.
///
/// **Why this value.** `48` px clears the bottom edge without pushing the list up into the
/// crosshair at the centre of the view — which is exactly where the object is about to
/// appear, and therefore the one place a HUD must not cover.
///
/// **Used by.** `placement_panel_system`, as the anchor offset.
///
/// **If you change it.** Zero puts the panel flush with the bottom edge, where a window
/// shadow can be clipped. Large values walk it up toward the crosshair.
pub const PLACEMENT_PANEL_MARGIN_PX: f32 = 48.0;

/// Width the arrival pop-up opens at, in logical pixels.
///
/// **Why this value.** `440` px fits its widest row, a label and an energy with its TNT equivalent
/// ("Energy used" and "8.31 TJ (1.99 kt of TNT)"), on one line at egui's default body size.
///
/// **Used by.** [`crate::ui::arrival::arrival_popup_system`].
///
/// **If you change it.** Narrower and the long values wrap; wider only leaves space.
pub const ARRIVAL_POPUP_WIDTH_PX: f32 = 440.0;

/// Width of the arrival pop-up's label column, in logical pixels.
///
/// **Why this value.** `190` px fits its longest label, "Engine time at full thrust", so every value
/// starts in one column.
///
/// **Used by.** [`crate::ui::arrival::arrival_popup_system`].
///
/// **If you change it.** Narrower and the values stagger; wider pushes them off the right edge.
pub const ARRIVAL_LABEL_COLUMN_PX: f32 = 190.0;

/// The energy of one tonne of TNT, in joules, for the arrival pop-up's comparison.
///
/// **Why this value.** `4.184 GJ`, the defined value of the "ton of TNT" energy unit (one gigacalorie
/// at `4.184 J` per thermochemical calorie). A familiar scale for energies that are otherwise just
/// powers of ten.
///
/// **Used by.** [`crate::ui::arrival::energy_label`].
///
/// **If you change it.** Every TNT comparison scales with it; it is a definition, so don't.
pub const JOULES_PER_TONNE_OF_TNT: f64 = 4.184e9;

/// The arrival pop-up's last line, telling the viewer how it goes away.
///
/// **Why this value.** It says every way the pop-up closes: `Esc` or its ✕ dismisses it, and the
/// next `R` starts a new route, which also closes it.
///
/// **Used by.** [`crate::ui::arrival::arrival_popup_system`].
///
/// **If you change it.** Keep it true to how the pop-up closes; it is the only place that says.
pub const ARRIVAL_HINT: &str = "Esc or ✕ closes this. R picks the next departure body.";

/// The share of the time scale below which the overlay says what the simulation is reaching.
///
/// The GPU physics steps a scene of particles only as fast as it can; asked for more, it runs in
/// slow motion and the clock shows the time simulated (`SimulationClock::reached_scale`). Without a
/// note the scale shown would go up with each `]` while nothing on screen sped up.
///
/// **Why this value.** `0.9`: the GPU's count of simulated time arrives a frame late and in whole
/// macro steps, so a simulation keeping up reads a little under its scale from frame to frame.
///
/// **Used by.** [`crate::ui::overlay::clock_lines`].
///
/// **If you change it.** Nearer `1` makes the note flicker on a simulation that keeps up; lower
/// hides a real shortfall.
pub const SCALE_REACHED_SHOWN_BELOW: f32 = 0.9;

/// The wormhole's geometry view: its width, in logical pixels.
///
/// **Why this value.** Large enough to follow a path through the throat, small enough to leave the
/// mouth, in the middle of the opening view, clear at `1920×1080`.
///
/// **Used by.** [`crate::ui::wormhole_map`].
///
/// **If you change it.** The diagram scales to fit.
pub const WORMHOLE_MAP_WIDTH_PX: f32 = 420.0;

/// The geometry view's height, in logical pixels.
///
/// **Why this value.** As [`WORMHOLE_MAP_WIDTH_PX`].
///
/// **Used by.** [`crate::ui::wormhole_map`].
///
/// **If you change it.** The diagram scales to fit.
pub const WORMHOLE_MAP_HEIGHT_PX: f32 = 380.0;

/// The geometry view's distance from the window's bottom-right corner, in logical pixels.
///
/// **Why this value.** The compass's margin, near enough.
///
/// **Used by.** [`crate::ui::wormhole_map`].
///
/// **If you change it.** It moves.
pub const WORMHOLE_MAP_MARGIN_PX: f32 = 16.0;

/// How far above the level the geometry view is seen from, in radians.
///
/// **Why this value.** About `23°`: the rings open into ellipses and the funnels still read as such.
///
/// **Used by.** [`crate::ui::wormhole_map`].
///
/// **If you change it.** Zero draws the rings as lines; larger hides the tunnel's length.
pub const WORMHOLE_MAP_TILT_RAD: f32 = 0.4;

/// The least and the most the geometry view shows beyond each mouth, in throat radii.
///
/// **Why this value.** The least keeps the throat large while the camera is near it; the most keeps
/// the throat visible when it is not.
///
/// **Used by.** [`crate::ui::wormhole_map::reach_for`].
///
/// **If you change it.** A larger most shrinks the throat when the camera is far away.
pub const WORMHOLE_MAP_REACH_THROATS: (f64, f64) = (2.5, 8.0);

/// Rings drawn on each side of the geometry view.
///
/// **Why this value.** Packed towards the mouth, they draw its turn smoothly without crowding.
///
/// **Used by.** [`crate::ui::wormhole_map`].
///
/// **If you change it.** More is denser and costs more lines.
pub const WORMHOLE_MAP_RINGS: usize = 14;

/// Lines down the geometry view's surface, round it.
///
/// **Why this value.** One every `15°`, as the test pattern's lines of longitude.
///
/// **Used by.** [`crate::ui::wormhole_map`].
///
/// **If you change it.** More is denser.
pub const WORMHOLE_MAP_MERIDIANS: usize = 24;

/// Straight pieces each ring of the geometry view is drawn with.
///
/// **Why this value.** Smooth at its size.
///
/// **Used by.** [`crate::ui::wormhole_map`].
///
/// **If you change it.** Fewer shows corners.
pub const WORMHOLE_MAP_RING_SEGMENTS: usize = 48;

/// The most points of the light's path the geometry view draws, `0.04` throat radii apart.
///
/// **Why this value.** Forty throat radii: in from the edge and out of the other one, with several
/// turns round the throat to spare.
///
/// **Used by.** [`crate::ui::wormhole_map`].
///
/// **If you change it.** Lower cuts the path short.
pub const WORMHOLE_MAP_PATH_STEPS: usize = 1000;

/// The near side's colour in the geometry view.
///
/// **Why this value.** The test pattern's orange for the same side.
///
/// **Used by.** [`crate::ui::wormhole_map`].
///
/// **If you change it.** Keep it unlike the far side's.
pub const WORMHOLE_MAP_NEAR_SRGBA: [u8; 4] = [255, 170, 80, 255];

/// The far side's colour in the geometry view.
///
/// **Why this value.** The test pattern's blue for the same side.
///
/// **Used by.** [`crate::ui::wormhole_map`].
///
/// **If you change it.** Keep it unlike the near side's.
pub const WORMHOLE_MAP_FAR_SRGBA: [u8; 4] = [100, 180, 255, 255];

/// The tunnel's colour in the geometry view.
///
/// **Why this value.** Neither side's.
///
/// **Used by.** [`crate::ui::wormhole_map`].
///
/// **If you change it.** Only the tunnel looks different.
pub const WORMHOLE_MAP_TUNNEL_SRGBA: [u8; 4] = [220, 220, 220, 255];

/// The camera's colour, and its light path's, in the geometry view.
///
/// **Why this value.** A green nothing else in it has.
///
/// **Used by.** [`crate::ui::wormhole_map`].
///
/// **If you change it.** Keep it unlike the surface's.
pub const WORMHOLE_MAP_CAMERA_SRGBA: [u8; 4] = [120, 255, 120, 255];

/// What the geometry view says of itself.
///
/// **Why this value.** The usual misreading of such a diagram is that the funnel is a hole *in*
/// space with an inside.
///
/// **Used by.** [`crate::ui::wormhole_map`].
///
/// **If you change it.** Keep it short enough for [`WORMHOLE_MAP_WIDTH_PX`].
pub const WORMHOLE_MAP_CAPTION: &str = "one slice: the sheet is space, the gaps are nowhere";

/// The chart of the reactor's plasma's mass: across and up, in logical pixels.
///
/// **Why this value.** As wide as the panel's text, and low enough to leave the plasma in view.
///
/// **Used by.** [`crate::ui::reactor_charts`].
///
/// **If you change it.** Wider widens the panel.
pub const REACTOR_CHART_PX: [f32; 2] = [420.0, 64.0];

/// The reactor's charts enlarged: the room for the figures up a chart's side and under it, what is left clear round them all, and between two, in logical pixels.
///
/// **Why this value.** "600 million °C" in the font of [`REACTOR_SCALE_TEXT`] fits up the side.
///
/// **Used by.** [`crate::ui::reactor_charts`].
///
/// **If you change it.** Less up the side, and the figures run out of the chart.
pub const REACTOR_BIG_CHARTS_PX: [f32; 4] = [112.0, 26.0, 16.0, 16.0];

/// How wide the reactor's banner is at most and at least, and what each panel beside it takes, in logical pixels.
///
/// **Why this value.** Two lines hold its longest cause. The controls' panel is some `445` across, `12` from the edge; the
/// banner is centred if as much is left clear on both sides, and else keeps to the right.
///
/// **Used by.** [`crate::ui::reactor_banner`].
///
/// **If you change it.** Wider, and it goes to the right in wider windows.
pub const REACTOR_BANNER_PX: (f32, f32, f32) = (640.0, 320.0, 470.0);

/// How long the banner stays once nothing is critical, in seconds.
///
/// **Why this value.** Chosen: a pellet a second moves the plasma to and fro across a limit, and the banner should not blink.
///
/// **Used by.** [`crate::ui::reactor_banner`].
///
/// **If you change it.** At `0` it goes at once.
pub const REACTOR_BANNER_STAYS_S: f64 = 1.5;

/// How high the cut through the reactor is drawn, in logical pixels.
///
/// **Why this value.** High enough to tell the vessel's two shells apart, and low enough to leave the scene in view.
///
/// **Used by.** [`crate::ui::reactor_cutaway`].
///
/// **If you change it.** Its width goes with it.
pub const REACTOR_CUT_HIGH_PX: f32 = 300.0;

/// A colour scale under it: across and up, in logical pixels.
///
/// **Why this value.** Two fit side by side under the picture.
///
/// **Used by.** [`crate::ui::reactor_cutaway`].
///
/// **If you change it.** Wider widens the panel.
pub const REACTOR_CUT_BAR_PX: [f32; 2] = [70.0, 9.0];

/// Each of the icons at its top that turn its pages: across and up, in logical pixels, with what is round it that can be pressed.
///
/// **Why this value.** **Chosen**: large enough to hit.
///
/// **Used by.** [`crate::ui::reactor_cutaway`].
///
/// **If you change it.** Only the look.
pub const REACTOR_CUT_TAB_PX: [f32; 2] = [38.0, 26.0];

/// The icon itself, across and up.
///
/// **Why this value.** **Chosen**: with room round it.
///
/// **Used by.** As [`REACTOR_CUT_TAB_PX`].
///
/// **If you change it.** Only the look.
pub const REACTOR_CUT_ICON_PX: f32 = 18.0;

/// How high each of its pages is, at least, in logical pixels.
///
/// **Why this value.** As high as the longest, that of the temperatures: the panel stands on the window's lower edge, and its icons would move from under the mouse if the pages were not all as high.
///
/// **Used by.** As [`REACTOR_CUT_TAB_PX`].
///
/// **If you change it.** Lower, and the icons move as a page is turned.
pub const REACTOR_CUT_PAGE_PX: f32 = 625.0;

/// How wide what is written under the picture may be, at least.
///
/// **Why this value.** **Chosen**: as wide as the picture, near enough.
///
/// **Used by.** As [`REACTOR_CUT_TAB_PX`].
///
/// **If you change it.** Wider, and the panel is wider than its picture.
pub const REACTOR_CUT_NOTE_PX: f32 = 420.0;

/// How often it is coloured again, in seconds.
///
/// **Why this value.** A pellet's dip is seen, and most frames do not pay for it.
///
/// **Used by.** [`crate::ui::reactor_cutaway`].
///
/// **If you change it.** Shorter costs more a second.
pub const REACTOR_CUT_REFRESH_S: f64 = 0.2;

/// The ends of the machine's temperature scale, in kelvin, by powers of ten.
///
/// **Why this value.** From ITER's coils, at `4.5 K`, to where tungsten melts, `3695 K`.
///
/// **Used by.** [`crate::ui::reactor_cutaway`].
///
/// **If you change it.** What is past an end has its colour.
pub const REACTOR_CUT_TEMPERATURES_K: (f64, f64) = (4.5, 3695.0);

/// The ends of the machine's pressure scale, in pascals, by powers of ten.
///
/// **Why this value.** From the gas under the divertor to a coil's own field.
///
/// **Used by.** [`crate::ui::reactor_cutaway`].
///
/// **If you change it.** As [`REACTOR_CUT_TEMPERATURES_K`].
pub const REACTOR_CUT_PRESSURES_PA: (f64, f64) = (1.0, 1.0e8);

/// The top of the plasma's temperature scale (`°C`) and of its pressure's (pascals): ITER's, then SPARC's.
///
/// **Why this value.** The temperature is the section's, [`REACTOR_HOTTEST_C`]. The pressures are chosen: a little over
/// what the middle of each comes to as shipped, and fixed, so that a change shows.
///
/// **Used by.** [`crate::ui::reactor_cutaway`].
///
/// **If you change it.** What is past it is white.
pub const REACTOR_CUT_PLASMA_MOST: [(f64, f64); 2] =
    [(REACTOR_HOTTEST_C, 1.0e6), (REACTOR_HOTTEST_C, 3.0e6)];

/// Where there is nothing, sRGB.
///
/// **Why this value.** Nearly black, as the scene is.
///
/// **Used by.** [`crate::ui::reactor_cutaway`].
///
/// **If you change it.** Only the look.
pub const REACTOR_CUT_BLANK_SRGB: [u8; 3] = [12, 13, 17];

/// The share of the screen's height the reactor's own panel may take before it scrolls.
///
/// **Why this value.** It is long with its controls open.
///
/// **Used by.** [`crate::ui::reactor_cutaway`].
///
/// **If you change it.** More reaches further down.
pub const REACTOR_PANEL_HIGH: f32 = 0.86;

/// Deuterium's, tritium's, helium's and the neutrons' colours in the reactor's panel, sRGB.
///
/// **Why this value.** Those they are drawn in (`render::constants::REACTOR_LOOKS`), as near as text can be.
///
/// **Used by.** [`crate::ui::reactor_hud`]: the key and the chart.
///
/// **If you change it.** Change the looks with it.
pub const REACTOR_KEY_SRGB: [[u8; 3]; 4] = [
    [90, 170, 255],
    [180, 130, 255],
    [255, 180, 60],
    [150, 255, 185],
];

/// The colours of the reactor's charts, in sRGB: fusion's power, the power put in, the ions, and what has no other (the
/// electrons, the gain, the current).
///
/// **Why this value.** The first three are told apart by colour-blind eyes on a dark ground: checked by the `dataviz` skill's
/// `validate_palette.js` on `#141414`, 2026-12-27. The last is a pale grey.
///
/// **Used by.** `ui::reactor_hud`.
///
/// **If you change it.** Check them again; the ions drawn have their own colours, [`REACTOR_KEY_SRGB`].
pub const REACTOR_LINE_SRGB: [[u8; 3]; 4] = [
    [0x39, 0x87, 0xe5],
    [0xd9, 0x59, 0x26],
    [0x19, 0x9e, 0x70],
    [0xc3, 0xc2, 0xb7],
];

/// The highest gain the chart shows.
///
/// **Why this value.** Chosen: twice ITER's aim. With its heating off a plasma still burning gains hundreds for a moment,
/// and the rest would be a flat line under that.
///
/// **Used by.** `ui::reactor_hud`.
///
/// **If you change it.** What is above runs along the top.
pub const REACTOR_GAIN_TOP: f64 = 20.0;

/// How much larger the scales of an enlarged chart are written than small text.
///
/// **Why this value.** Chosen: read from where the charts are.
///
/// **Used by.** [`crate::ui::reactor_charts`].
///
/// **If you change it.** Much larger, and `200 million °C` no longer fits in the margin of [`REACTOR_BIG_CHARTS_PX`].
pub const REACTOR_SCALE_TEXT: f32 = 1.25;

/// How much larger than drawn the front the gas meets must be for the panel to say so.
///
/// **Why this value.** Chosen: the area is counted to about `4%` on the coarsest shipped shape, so less than `5%` could be
/// the counting alone.
///
/// **Used by.** [`crate::ui::gas_hud::thickened_text`].
///
/// **If you change it.** Lower, and shapes with no thin parts are warned of; higher, and some that are thickened are not.
pub const GAS_FRONT_GROWN_SHOWN: f64 = 1.05;

/// How high each page of our stellarator's cuts is, at least, in logical pixels.
///
/// **Why this value.** As [`REACTOR_CUT_PAGE_PX`], for its shorter pages.
///
/// **Used by.** [`crate::ui::stellarator_hud`].
///
/// **If you change it.** Lower, and the icons move as a page is turned.
pub const REACTOR_STELLARATOR_PAGE_PX: f32 = 430.0;

/// How large a demo's caption is, in logical pixels.
///
/// **Why this value.** Chosen: read easily in a film shown at half its size.
///
/// **Used by.** [`crate::ui::demo`], which also sets the caption's height from the bottom by it.
///
/// **If you change it.** Only how demos look.
pub const DEMO_CAPTION_PX: f32 = 26.0;

/// How long a key a demo has pressed is shown, in seconds.
///
/// **Why this value.** Chosen: long enough to read a letter and look back at the view.
///
/// **Used by.** [`crate::ui::demo`].
///
/// **If you change it.** Only how demos look.
pub const DEMO_KEY_SHOWN_S: f32 = 1.4;

/// The picture of the hole from the side: its width and height, in logical pixels.
///
/// **Why this value.** Chosen: as wide as the panel's figures, and tall enough for the hole to be some `50` pixels across.
///
/// **Used by.** [`crate::ui::higher_hole_hud`].
///
/// **If you change it.** The panel grows with it.
pub const HIGHER_HOLE_SIDE_SIZE_PX: (f32, f32) = (380.0, 190.0);

/// The room kept to the right of the slider of `experiment_15`'s panel for its last word, in pixels.
///
/// **Why this value.** Chosen: as wide as "after" and the gaps beside it.
///
/// **Used by.** [`crate::ui::higher_hole_hud::pass_slider`].
///
/// **If you change it.** Less, and the panel grows wider.
pub const HIGHER_HOLE_AFTER_PX: f32 = 44.0;

/// How far up and down from the hole's middle it shows, in horizons.
///
/// **Why this value.** Chosen: a little past where our space goes ([`HIGHER_HOLE_SLIDE_RANGE`](crate::projects::interstellar::constants::HIGHER_HOLE_SLIDE_RANGE)), so that its name has room over it or under it. Across it shows twice as much.
///
/// **Used by.** [`crate::ui::higher_hole_hud`].
///
/// **If you change it.** The hole is drawn smaller or larger.
pub const HIGHER_HOLE_SIDE_REACH: f64 = 3.9;
