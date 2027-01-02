# `src/ui/` — on-screen UI

> **Purpose:** Everything drawn in screen space with `bevy_egui`, its only importer: the debug
> overlay, crosshair, compass, `Esc` menu panel, the experiment picker, the `B` picker panel,
> and arrival pop-up.
> **Edit here to:** change what an on-screen panel shows, its layout, or how its numbers are
> formatted.
> **Not here:** the keys and input modes that open panels are in
> [`input/`](../input/README.md). World-space drawing (trails, grid, flight paths) is in
> [`render/`](../render/README.md).

The debug overlay, and the quarantine for the `bevy_egui` dependency.

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | Declares the layer. |
| `constants.rs` | Every constant the layer reads: the overlay row budgets (`MAX_PROP_ROWS`, `MAX_DISTANCE_ROWS`), the crosshair defaults (`CROSSHAIR_*`), the compass's size, placement, and colours (`COMPASS_*`), the menu's layout (`MENU_*`), the picker's (`PLACEMENT_PANEL_*`), and the arrival pop-up's (`ARRIVAL_*`, `JOULES_PER_TONNE_OF_TNT`). The only lengths in the crate that are in pixels rather than world units. |
| `overlay.rs` | `DebugUiPlugin`, `debug_overlay_system` (one egui window: FPS, prop count, both clocks, camera pose, and a per-prop SI readout; off at start, shown while the `Esc` menu's "Show the debug panel" box is ticked), plus the pure helpers `units_to_metres`, `prop_lines`, `distance_lines`, `clock_lines`, `human_duration`. |
| `crosshair.rs` | `CrosshairPlugin`, `crosshair_system`, `CrosshairConfig`, and the pure `crosshair_segments` geometry helper. Draws four short strokes with a gap at the centre of the view. |
| `hud.rs` | `HudPlugin`, `HudVisibility`, `toggle_hud_system`, and the run condition `hud_shown`; also `DebugPanel` and `debug_panel_shown`, the debug panel's own switch (off at start, set from the menu's first page for the session, never saved). `H` hides the whole HUD (the debug panel and mission readout, the crosshair, the compass, the `B` picker, and the panels of the gas, the water and the reactors) and shows it again; each of those panels' systems runs only while `hud_shown`. The `Esc` menu and the arrival pop-up are not HUD, and stay. |
| `wormhole_map.rs` | `WormholeMapPlugin`, `wormhole_map_system`, and the pure `WormholeMap` and `project`. The geometry view of the wormhole (`experiment_9`): its embedding diagram, bottom-right, with the camera and the crosshair's light path on it. `G` toggles it; part of the HUD. |
| `higher_hole_hud.rs` | `HigherHoleHudPlugin`: the panel of `experiment_15`. `higher_hole_rows` (where our space is, and what of the hole and its shadow is left in it), `higher_hole_says`, and `side_view`, the hole and whatever is placed by it from the side with our space as a line across it all, before the colours of the slices; `pass_slider` puts our space at any point of its way past the hole. |
| `stream_hud.rs` | `StreamHudPlugin`: the fluid experiment's panel, titled with its name (time, speed, inflow and outflow, volume, fastest water, highest Froude number, steps per frame, where the water steps, the keys from the key map), from the `Stream`'s `StreamReadout`, which `render::stream` works out on the GPU or the CPU. `stream_rows` (the same figures, for the panel and the menu's "This run") and `key_hint` are pure. `Esc` opens the menu every experiment shares. |
| `gas_hud.rs` | `GasHudPlugin`: `experiment_13`'s panel, from the `GasView` that `render::gas` runs (`gas_rows`: the shape and its size; the air, its density and viscosity; the wind, Re and Mach, and a caution past Mach `0.3` (`mach_warning`); simulated time and its pace, steps a frame and million node updates a second; drag and lift in newtons and as coefficients, with the lift's swing; the shedding's Strouhal number, beside Roshko's for a cylinder, or "not yet"; the grid; the GPU), or why it is not running (`GasProblem`). `newtons` writes a force in the unit that suits it. |
| `reactor_hud.rs` | `ReactorHudPlugin`: `experiment_14`'s panel, from `render::reactor`'s `ReactorView` (`plasma_rows`: the ions' temperature and the electrons', the fast helium, how fast it turns, density, fusion power, `Q`, heating, losses, limits; `mass_rows`: the deuterium, tritium and helium in it, what was shot, let in, fused and pumped away, and the mass turned to energy; `flow_rows`: pellets, the divertor's gas, the pumps, the tritium burned; `pulse_rows`: where its pulse is and the flux left, with a button to end it; `clock_rows`: the two clocks and what each ion drawn stands for; `plant_rows`: what a power plant round it would give and use, its waste heat, how long it would last and how hard its plates are to cool; `compared_rows`: our second and third reactors beside the earlier ones; `frame_rows`: what its steel bears; `water_rows`: how much water cools each part, and how warm it gets; `protection_rows`: what the guard does, and the nearest limit; `machine_rows`: how near the coils are to quenching, and what is harmed), its cautions, what became of a plasma that disrupted (`disruption_text`) with a button to start another, and the colours' key; or why it is not running. Its controls and views are the menu's own tables, drawn by `settings::draw_controls`, and apply at once. "What holds it together" has each part's strain and a view of the braces from outside. |
| `panel_focus.rs` | `PanelFocusPlugin`: tells the camera when a click or a key is a panel's (`panel_focus_system`), in `experiment_14` and `experiment_15`. Every panel with something to click adds it. |
| `reactor_charts.rs` | `experiment_14`'s charts (`CHARTS`): power, temperature, gain, current and mass since the start. Small in the panel (`small_chart`); a click on one, or "Enlarge the charts", opens them over the whole window (`reactor_charts_system`, `ReactorCharts`): all or one alone, with scales, one line at the same moment through all of them, a tooltip with every figure of that moment, and on each title what it means. Under the banner while there is one, and hidden while the menu is open. |
| `reactor_banner.rs` | `reactor_banner_system`: `experiment_14`'s banner at the top of the window, "Critical State:" and the cause, while `reactor_parts::criticals` finds any; otherwise what the protection does, or why the pulse ended (`notice`). |
| `reactor_cutaway.rs` | `reactor_cutaway_system`: `experiment_14`'s second panel, lower right. The machine cut through, on four pages that the icons at its top turn (`CutPage`; `cut_page` in `reactor.toml`): temperature and pressure (`cut_colours`), each on its own scales; stress (`stress_colours`), as a share of what each part's steel may bear; and the magnetic field (`field_colours`), the large coils' on the left and the others' on the right. Each has its scale, a table of what it is about (`cut_rows`), and what it leaves out. |
| `stellarator_hud.rs` | `experiment_14`'s panels when our stellarator runs: `stellarator_hud_system` (its figures, controls, steel, and it beside the tokamak of its size), `stellarator_cuts_system` (two cuts across it, on the same four pages) and `stellarator_banner_system`. |
| `demo.rs` | `DemoOverlayPlugin`: while a demo plays, its caption, the key it presses, and a pointer that shows its clicks. |
| `compass.rs` | `CompassPlugin`, `compass_system`, `CompassConfig`, `CompassAxis`, and the pure `compass_axes` projection. Draws the three world axes in the top-right corner, rotating with the camera. |
| `menu.rs` | `MenuPanelPlugin`, `menu_system`, `MenuRequests` and `SaveTarget` (how a page asks the `config` layer to save or relaunch), `settings_rows`, `start`, `running_entry`, `restart_launch`, `experiment_list`. **One menu for every experiment, in every app**: a first page (Restart, Restart with a new seed for the three-body ring, Experiments, Settings, Exit, the "Show the debug panel" box, a summary of the run: an interstellar run's settings rows, or a fluid experiment's figures), Experiments (every experiment of every project under its project's heading, from `projects::catalog`; clicking one starts it, in the same window when the app can show it, a fluid experiment in the in-place app, and otherwise by relaunching the app through `config/relaunch.rs` with the menu's settings carried over, saved or not), and Settings: one tab per file in `config/`, in rows by project (General: controls, video, camera; Interstellar: interface, trails, collisions, wormhole, spacecraft; Fluids: stream, creek), each with Reset and Save. Every tab and every setting is always there and editable; the ones the running experiment does not use are drawn faint in place, and say so. The controls (with rebinding) and the spacecraft fleet are drawn here; the other pages by `settings.rs`. |
| `settings.rs` | **Settings described as data**, and the one renderer that draws them: a `Field` is a setting's label, hint, control (`Kind`: a number with its range, a slider, a toggle, a choice, a colour), when a change applies (`Applies`: at once, the next impact, the next launch, or when the experiment next starts) and which experiments use it (`Uses`); a `Group` is some fields of one resource, with notes, an optional check (the stream's, the creek's and the gas's own `check`, which `config` reads their files through) and an optional `Warning`, a caution drawn under it while it holds that does not stop an edit (the gas's wind past Mach `0.3`, `GasSettings::mach_warning`). Choosing the gas's shape also sets its box, its distance from the inlet and its nodes across to the shape's `fit`. `draw_group` draws any group, edits a copy and applies it only if it changed and passes the check, and draws a setting not in use faint (`MENU_UNUSED_OPACITY`) rather than hiding or disabling it. The tables: `video_group`, `camera_group`, `crosshair_group`, `compass_group`, `arrival_group`, `trails_group`, `collision_group`, `solver_group`, `wormhole_group`, `stream_groups`, `creek_groups`, `gas_groups` (with `gas` and the NACA sections the menu offers); and each tab's project, title, file and use (`tab_project`, `tab_title`, `tab_file`, `tab_uses`). A new setting is a row in a table. |
| `picker.rs` | `PickerPlugin`, `picker_system`: the experiment picker the program opens on when the command line names no experiment. Every experiment of every project (`menu::experiment_list`); a fluid one starts in the same window, an interstellar one by a relaunch; Settings opens the menu's Settings page, Exit quits. Shown while the in-place app's state is `Showing::Picker` and the menu is shut. |
| `placement.rs` | `PlacementPanelPlugin`, `placement_panel_system`, `PlacementRow`, and the pure `placement_rows`. The `B` picker, bottom-centre: five interstellar objects with their masses. Non-interactive — the arrow keys drive it. |
| `arrival.rs` | `ArrivalPopupPlugin`, `arrival_popup_system`, `ArrivalPopupConfig` (its sizes, from `config/ui.toml`), and the pure `arrival_rows`, `duration_label`, `energy_label`. The pop-up when a spacecraft lands: route (there and back for a return trip, with how close it passed), time of travel, top speed (and fraction of light), Δv, engine time, peak g, energy (with its TNT equivalent), propellant, touchdown speed, corrections. Releases the cursor while open (`PopupState`); its title-bar ✕ or `Esc` dismisses it for that landing, and the next `R` also closes it. Drawn above the crosshair, which paints on egui's background layer. |

## Constants

Every tunable value this layer reads lives in `constants.rs` — none are declared in
an implementation file, per
[`.claude/steering/constants.md`](../../.claude/steering/constants.md). Each one
documents why it holds that value, who reads it, and what changes if it moves, so
this README does not restate them; open `constants.rs` to see the layer's whole
tuning surface at once.

Note these are the crate's only lengths measured in **pixels** rather than world
units, which is why the names say `_PX`.

## The compass: how a flat drawing shows a 3D orientation

`compass_axes(rotation, radius)` transforms each world axis into the camera's frame — `q⁻¹ ·
d` — and splits the result in two: the screen arm `(v.x, −v.y) · radius` (screen `y` grows
downward, hence the negation), and `toward_viewer = v.z`, which is **positive toward the
viewer** because Bevy's view space looks along `−Z`.

That third component is the whole trick. An axis pointing at your eye and one pointing away
project to the *same* zero-length arm, so without a depth cue the compass would be ambiguous
exactly when you are looking along an axis — the moment you most need it. `compass_system`
fades a receding arm to `COMPASS_DIM_ALPHA` and draws back-to-front, which is what makes the
three lines read as an orientation rather than as a shape.

Translation is deliberately absent from the signature: a compass shows **heading, not
position**, so it must look identical from anywhere in the scene at the same attitude. A test
pins that decision.

Colours match the floor grid — red X, blue Z — so the compass and the lines on the ground
agree. Y is green: it is the one axis with no line on the floor, because it points out of it.

## Rules and invariants

- **This is the only module in the crate that may import `bevy_egui`.** That is
  the layer's reason for existing: swapping the debug panel for a Bevy-native UI
  should be a one-directory change. If you find yourself importing egui
  elsewhere, move the code here instead.
- **The overlay is read-only.** Enforced at compile time by its parameter types:
  `Res<Scene>`, `Res<Time>`, `Query<&Transform, …>`, and `FreeFlyController` is
  not queried at all (Requirement 11.3). Keep it that way — a mutating overlay
  would make the debug UI part of the simulation.
- **The menu is the one interactive widget, and the state is what makes it safe.**
  `menu.rs` has a `Close` button, so it *does* claim pointer input — which the rule below
  otherwise forbids. The resolution is not a `wants_pointer_input` check but
  `MenuState`: while the menu is open the camera and the clock keys are inert anyway
  (amendment A13), so the two are never live at the same time and there is no contention to
  arbitrate. Any *other* module here adding a widget still needs the gate the rule
  describes.
- **The placement picker is driven by keys, not clicks, and that is what keeps it
  non-interactive.** It is open while you fly, so the cursor is captured for mouse-look and
  there is nothing to click with. `placement_rows` is pure and the panel is labels only, so the
  interactive-widget exception above applies to the menu and *only* the menu.
- **The menu shows settings; it does not own them.** Every row is read from the resource
  that holds it — the `ExperimentSpec`, the `SimulationClock`, the `TrailConfig` — so the
  panel cannot disagree with the app about what the app is doing. The bindings come from
  `crate::bindings::binding_rows`, the same rows `--help` prints.
- **Nothing else here may consume input the camera needs** (Requirement 11.4). The
  overlay holds because it uses `ui.label` exclusively — labels are
  non-interactive, so egui never claims focus. The crosshair holds more strongly:
  it paints onto the background layer (under every window, so centred panels cover it) via
  `Context::layer_painter` rather than registering a widget at all, so egui has nothing to
  give focus to. Adding any interactive widget to either breaks the guarantee. The two
  panels that do take clicks, the menu's Close button and the arrival pop-up's ✕, are
  safe because the camera stands down while `MenuState` or `PopupState` is open.
- **The panel's content is pure, because the painting cannot be tested.**
  `settings_rows` and `binding_rows` are plain functions over the resources, and they carry
  the tests; `menu_system` is kept thin enough to read. The same split the crosshair,
  compass, and grid use, and for the same reason — `EguiContexts::ctx_mut` needs a real
  window.
- **The readout is in SI units, and that conversion lives here.** Scene lengths and
  velocities are in world units (`1 unit = 1e9 m`); `units_to_metres` scales them for
  display. This is the crate's *second* conversion site after `core::integrator`, and
  it is a display concern only — the scene keeps working in units. The single most
  likely defect is a forgotten multiply, which prints a plausible-looking number nine
  orders of magnitude too small, so it has its own test.
- **Truncate loudly.** `prop_lines` and `distance_lines` cap at `MAX_PROP_ROWS` and
  `MAX_DISTANCE_ROWS` and append a `"... and N more"` row. Pair count grows as
  `n(n-1)/2`, so the distance list saturates first — six props already make 15 pairs.
  A truncated list that looks complete is worse than one that says so.
- **Scientific notation throughout, deliberately** — see *How to read the readout*
  below. The quantities span `1e-8 m/s` early in a free fall to `5.972e24 kg`;
  fixed-point would print either all zeros or an unreadable wall of digits.
- **Keep pure geometry and formatting out of the systems.** `fps_from_dt` and
  `crosshair_segments` both take and return plain numbers, so they are
  property-testable with no egui context. The systems are thin shells that convert
  those numbers into egui calls. Follow that split for anything new — it is the
  only reason this layer has meaningful test coverage at all.
- **Colour spaces are kept apart deliberately.** `CrosshairConfig::color` is an
  sRGB `[u8; 4]`, because that is what egui wants. `scene::Color` is *linear*
  RGBA for PBR materials. Passing one where the other is expected silently washes
  colours out, so neither type is reused for the other's job.
- **No explicit schedule ordering is needed.** `bevy_egui` 0.28 puts
  `InitContexts`/`ProcessInput`/`BeginFrame` in `PreUpdate` and `ProcessOutput`
  in `PostUpdate`, so anything on plain `Update` lands correctly between them.
- **`DebugUiPlugin` has a hard, undeclared dependency on `ScenePlugin`.**
  `Res<Scene>` is not `Option<Res<Scene>>`, so adding this plugin without a
  `Scene` in the world panics at system-param resolution.
- **`EguiContexts::ctx_mut()` needs a primary window with an egui context.**
  Under `MinimalPlugins` you must supply `Assets<Shader>`, `Assets<Image>`, the
  five input events, `RequestRedraw`, `AssetEvent<Image>`, and a
  `(Window, PrimaryWindow)` entity — see the note in the tests.

## How to read the readout

Every figure in the overlay is SI: **metres**, **kilograms**, **metres per second**.
Nothing is in world units, and nothing is in a scaled or "display" unit.

**The `e` is a decimal exponent, not Euler's number.** `7e2` means `7 × 10² = 700`,
not `7·e² ≈ 51.7`. Rust's `{:e}` also prints no `+` on positive exponents and no
padding, which is why zero shows as `0.000e0` rather than `0.000e+00`.

| Displayed | Means | Note |
| --- | --- | --- |
| `6.684e1 m/s` | 66.84 m/s | |
| `1.818e2 m/s` | 181.8 m/s | |
| `0.000e0 m/s` | 0 m/s | at rest |
| `5.972e24 kg` | 5.972 × 10²⁴ kg | one Earth mass |
| `3.0000e10 m` | 3 × 10¹⁰ m | ≈ 0.2 AU, the two-body starting separation |
| `1.5297e10 m` | 1.5297 × 10¹⁰ m | half that, plus the 3-unit height offset |

Row-by-row:

- `#0 Plane  m=0.000e0 kg  [immovable]` — id 0, a `Body::Plane`, zero mass, never
  integrated. Zero mass here means *gravitationally inert*, not "massless": see
  `core/README.md`.
- `#1 Sphere  m=5.972e24 kg  |v|=6.684e1 m/s  v=(6.68e1, 0.00e0, 0.00e0)` — id 1,
  one Earth mass, moving at 66.84 m/s along +X. `|v|` is the magnitude;
  `v` is the component vector, so the two agree when motion is on one axis.
- `#1-#2: 3.0000e10 m` — the distance between the *centres* of props 1 and 2. For a
  `Plane` that is its origin, not the nearest point on its surface.

The ids are `BodyId` values from `Scene::add`, so they are stable for a prop's
lifetime and are not row indices.

## Where the tests are

- `tst/ui/overlay_tests.rs` — `fps_from_dt`, a `DebugUiPlugin: Plugin`
  compile check, and the SI readout (unit conversion, per-prop rows, pairwise
  distances, loud truncation, and that the readout actually tracks the simulation
  rather than printing the starting state forever).
- `tst/ui/crosshair_tests.rs` — properties over
  `crosshair_segments` (stroke length, symmetry, axis alignment, nothing inside
  the gap, finiteness, rigid translation) plus hand-written layout, config, and
  colour cases.

Neither `debug_overlay_system` nor `crosshair_system` is **ever executed by the
suite** — all the crosshair coverage is of its pure geometry helper. The comment
in `overlay_tests.rs` blames the render backend; the real blocker is the missing
`Assets<Shader>` resource, and both systems *are* headlessly testable once that
and the items listed above are supplied.

## Adding a file here

- Keep pure display math (formatting, smoothing, unit conversion) in free
  functions like `fps_from_dt` so it is testable without an egui context.
- Read state, never write it. Anything that mutates simulation state from a UI
  control belongs behind an event that a `render/` system consumes.
