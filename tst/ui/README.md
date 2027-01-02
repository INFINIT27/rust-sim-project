# `tst/ui/` — tests for `src/ui/`

> **Purpose:** Tests for [`src/ui/`](../../src/ui/README.md): the overlay's SI readout, the
> crosshair and compass geometry, and the content of the menu, picker, and arrival pop-up.
> **Edit here to:** add or fix a test of an on-screen panel.
> **Not here:** the panels and how to read them, in `src/ui/`.

Tests for the egui overlay, the crosshair, the compass, and the `Esc` menu. See
`src/ui/README.md` for the overlay's invariants and its undeclared dependency on
`ScenePlugin`.

## What lives here

| File | Job |
| --- | --- |
| `overlay_tests.rs` | Three `fps_from_dt` branch tests, a `DebugUiPlugin: Plugin` compile check, and 10 covering the SI readout. |
| `crosshair_tests.rs` | Properties over `crosshair_segments` plus layout, config, and colour cases. |
| `hud_tests.rs` | The HUD starting shown; the run condition following the visibility (and showing with no resource); the debug panel starting hidden, and its run condition following its switch (and hiding with no resource); `H` hiding it, not flickering while held, and showing it again. |
| `wormhole_map_tests.rs` | The surface against the embedding and the proper distances, the projection, the light path on it, and the `G` key. |
| `higher_hole_hud_tests.rs` | The rows and the words against the formulas, bodies from the side, and the slider dragged. |
| `stream_hud_tests.rs` | The key line names the keys in force. The readout the panel shows is worked out, and tested, in `render::stream`. |
| `gas_hud_tests.rs` | A force reads in the unit that suits it (N, mN, µN); the layer as its height above the floor and its row. The rows need a running gas on a GPU; the figures they show are worked out, and tested, in `render::gas`. |
| `reactor_hud_tests.rs` | how long it holds its heat, with other fits only in their mode; only our later reactors are shown against the earlier ones; what holds it together; what is known of its cooling water; how strong its coils' field is; a pulse's rows, and what is said once it is over; a keV in degrees; a power's and a mass's unit; the mass rows; what goes in and what the pumps take; what the gain means; which way the temperature goes. |
| `reactor_charts_tests.rs` | A chart fills its square and gives the moment nearest the pointer; its scales are round; how many go side by side; the enlarged one says where the pointer is; every chart says what it is. |
| `reactor_banner_tests.rs` | It says why a pulse ended and what the protection did; it leads with the cause; it is never over the controls, however wide the window; it stays a little after the danger, then goes. |
| `reactor_cutaway_tests.rs` | A figure's unit; the machine's scale; stress is grey where it is not known and red past its limit, and so is a field where it is not known; an icon turns the page; the picture of ITER burning, with the plasma in both halves, the coils coldest, and the plate hottest where the leg strikes, and each page's table. `REACTOR_CUT_PPM` names a file to write it to. |
| `stellarator_hud_tests.rs` | The rows are the run's, and go with its plasma; its helium's heat is all counted; it is held against the slim tokamak as that was kept; steel is said as it is drawn; every page of the cuts has each part in its own colour; a guard that ends it says so. |
| `panel_focus_tests.rs` | Real clicks in an app without a window on the screen: on the panel of `experiment_15` they move its slider and leave the camera alone, elsewhere they are the camera's. |
| `settings_tests.rs` | Tests over the settings described as data, table by table: every field reads and writes its own setting, and every choice's options read back; every built-in value lies within its control's range; no page names two settings alike; the fluid pages check an edit as their files are checked, and apply when the experiment next starts; every tab has its own title, file (as `config` names it) and save target; a project's pages are in use only in its experiments, and with nothing running every setting is; a setting not in use says so; a field narrower than its page is marked by its own use; the gravity intervals offered; every anti-aliasing mode labelled; an experiment's own controls all drawn, and nothing written when none is touched; the reactor's sliders within what may be typed, and a number past one's end left alone. |
| `compass_tests.rs` | The pure `compass_axes` projection: screen mapping, the depth cue's sign, and the yaw/pitch derivations spelled out in comments. |
| `menu_tests.rs` | Tests over the panel's pure content: every settings row present, labelled, and tracking the live resource it reads; the menu listing `Esc`; save and relaunch requests taken once with their outcome reported, a fluid experiment relaunched as itself; every settings tab saving its own page; the running experiment read from the spec or the in-place app's state, and Restart starting it (nothing while the picker shows); a run the app can show started in place and any other relaunched; the start buttons' hover saying whether the app restarts; an unchanged edit not marking its resource changed; and one crude width check on `MENU_WIDTH_PX`. |
| `placement_tests.rs` | Tests over `placement_rows`: every object gets a row, exactly one is marked, the masses shown are the catalog's, and the longest row fits the panel. |
| `arrival_tests.rs` | Tests over the arrival pop-up's pure content: duration, energy and mass formatting, a crewed landing's rows, a rocket's tank rows, a return trip's route and closest pass, no engine rows for a coasting probe, and when the pop-up opens and closes (once per landing). |
| `proptest-regressions/` | Committed proptest failure seeds. Tool-owned; no `README.md` required. |

## Nothing here calls a system that paints

`EguiContexts::ctx_mut()` needs the primary window to already have an egui context, which
needs a real window. So every module in this layer keeps its *content* in pure functions and
the tests live there: `fps_from_dt`, `prop_lines`, `crosshair_segments`, `compass_axes`,
`settings_rows`, `binding_rows`. What that leaves uncovered is layout — whether two grids
line up, whether a panel fits its width — and `cargo run --release` is the only thing that
answers those.

## What is covered

**Overlay.** The pure `fps_from_dt` helper — normal frame time, zero and
sub-threshold `dt`, and non-finite `dt` — plus a compile-level check that
`DebugUiPlugin` satisfies `impl Plugin`, which is all `main.rs`'s `add_plugins`
call needs.

**The SI readout.** `units_to_metres`, `prop_lines`, and `distance_lines` are pure, so
they are fully covered with no egui context. What the tests actually guard is the
*unit conversion*: a forgotten multiply would print a 30-unit separation as `30 m`
instead of `3e10 m`, which looks plausible and would be easy to miss by eye. Hence
explicit pins — `units_to_metres(TWO_BODY_SEPARATION_UNITS) == 3.0e10`, a prop moving
at 1 unit/s reading `1e9 m/s`, and the sphere pair reading exactly
`#1-#2: 3.0000e10 m`. Also covered: each unordered pair appears once and never in
reverse, a lone prop has no pairs, both lists truncate *loudly* with a stated count,
and `the_readout_follows_the_simulation` steps the scene and asserts the numbers
changed — without it every other test would still pass on a readout frozen at the
starting state.

**Crosshair.** All of the crosshair's real logic is in `crosshair_segments`, which
takes and returns plain `f32` pairs, so it is fully covered with no egui context.
Properties: every stroke is exactly `arm_length_px` long (independent of the gap);
the shape is symmetric about both axes; the strokes are axis-aligned; nothing
intrudes into the gap, so the pixel being pointed at stays visible; every
coordinate is finite; and moving the centre translates the shape rigidly. Unit
tests pin the documented layout exactly, the zero-gap and zero-arm degenerate
cases, a gap larger than the arms staying well-formed, the left/right/up/down
return order, the default appearance field by field, and that `to_egui_color` uses
straight rather than premultiplied alpha.

### A note on tolerances in the crosshair properties

These are `f32` screen coordinates, and the properties measure offsets by
round-tripping through an absolute position — computing `centre − offset` and then
subtracting `centre` again. At a coordinate of 9000 px, `f32` spacing is already
~1e-3, so the recovered offset can differ from the original by that much even
though the implementation is symmetric by construction. Two properties failed on
first run for exactly this reason. The fix was `magnitude_epsilon`, which scales
the tolerance with the coordinate; do not replace it with a fixed epsilon, which is
either vacuous near the origin or impossible at the edge of a large window.

## Known gap, and the correction to the reason recorded in the file

`debug_overlay_system` is **never executed by any test**. The header comment in
`overlay_tests.rs` attributes this to `EguiPlugin` needing a render backend. That
diagnosis is wrong: `ExtractResourcePlugin`, `ExtractComponentPlugin`, and
`EguiPlugin::finish` all no-op cleanly without a `RenderApp`. The actual panic is
`load_internal_asset!` in `EguiPlugin::build` requiring an `Assets<Shader>`
resource that `MinimalPlugins` does not provide.

The overlay *is* headlessly testable. The full prerequisite list, verified by
running it:

- `init_resource::<Assets<Shader>>()` and `init_resource::<Assets<Image>>()`
- `add_event` for `CursorMoved`, `MouseButtonInput`, `MouseWheel`,
  `KeyboardInput`, `TouchInput` (read by `process_input_system`)
- `add_event::<RequestRedraw>()` and `add_event::<AssetEvent<Image>>()`
- a spawned `(Window, PrimaryWindow)` entity, so `setup_new_windows_system`
  attaches the `EguiContext` that `ctx_mut()` looks for

With those in place the observable assertions are: `EguiRenderOutput.paint_jobs`
is non-empty after a tick (Requirement 11.2 — exactly one window drew),
`Scene::bodies` and the camera `Transform` are unchanged (11.3), and
`wants_keyboard_input()` / `wants_pointer_input()` are both `false` (11.4 — the
non-consumption property the source currently asserts only in prose).

## Adding a test here

If you add the setup above, correct the header comment in the same change rather
than leaving a superseded explanation in place.
