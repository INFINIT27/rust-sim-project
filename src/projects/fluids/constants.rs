//! The fluids project's constants: the stream's, the creek's and the gas's shipped shapes and
//! flows.
//!
//! Each is the default of a key in `config/stream.toml` ([`StreamSettings`]),
//! `config/creek.toml` or `config/gas.toml` ([`GasSettings`]), so the file can change it without a
//! rebuild. All SI.
//!
//! [`StreamSettings`]: crate::projects::fluids::stream::StreamSettings
//! [`GasSettings`]: crate::projects::fluids::gas::GasSettings
//!
//! # The flow these numbers make
//!
//! A gentle slope and a rough bed keep the stream **subcritical** (slow and deep, `Fr ≈ 0.4`):
//! - Manning's normal depth `h_n = (n q / √S₀)^{3/5}` is `0.55 m` at `q = 0.5 m²/s` per metre of
//!   width (`4 m³/s` over `8 m`);
//! - the critical depth `h_c = (q²/g)^{1/3}` (SWASHES eq. 6) is `0.29 m`.
//!
//! The sill across the channel is higher than the stream's spare energy can lift it over
//! (`E_n − 1.5 h_c ≈ 0.15 m`), so it **chokes** the flow:
//! - the water backs up behind the sill, turns critical on its crest, and runs down the far side
//!   **supercritical**, `0.12 m` deep at `Fr ≈ 4`;
//! - it then jumps back up to the normal depth downstream (a **hydraulic jump**). The conjugate
//!   depth of that fast sheet, `0.60 m`, is more than the tailwater's `0.55 m`, so the jump stands
//!   free below the sill rather than drowning on its face.
//!
//! Upstream, the sill holds the water back as a pool about `1 m` deep, all the way to the inlet
//! (the level of its `0.6 m` crest, plus the critical flow's specific energy there,
//! `1.5 h_c = 0.44 m`). The rocks stand above that pool, so the water parts round them and closes
//! behind.

/// The channel's length along the flow, in metres.
///
/// **Why this value.** Long enough for the flow to settle to normal depth between the inlet, the
/// rocks, the sill and the outlet, each about `10 m` apart. Short enough to cross with the camera
/// in a few seconds.
///
/// **Used by.** [`StreamSettings::default`](crate::projects::fluids::stream::StreamSettings).
///
/// **If you change it.** Move [`STREAM_SILL_X_M`] and [`STREAM_ROCKS`] with it, or they fall off
/// the end. The cell count grows with it, and so does each step's cost.
pub const STREAM_LENGTH_M: f64 = 60.0;

/// The channel's width between its banks, in metres.
///
/// **Why this value.** A small river: wide enough for rocks to stand in the flow with water
/// passing either side.
///
/// **Used by.** [`StreamSettings::default`](crate::projects::fluids::stream::StreamSettings).
///
/// **If you change it.** The discharge per metre of width changes for the same total
/// [`STREAM_DISCHARGE_M3_S`], and with it every depth in the module docs.
pub const STREAM_WIDTH_M: f64 = 8.0;

/// The side of a grid cell, in metres.
///
/// **Why this value.** `600 × 80` cells: a rock is fifteen cells across, and the first-order
/// scheme's jump, smeared over two or three cells, is `0.3 m` long. Measured on an RTX 4070 SUPER
/// and a Ryzen 7 7800X3D: a step takes `12 µs` on the GPU and `2.9 ms` on one CPU core, and real time
/// takes `85` steps a second, so the GPU barely notices it and the CPU, where there is no GPU,
/// still keeps up at a quarter of a core. At `0.05 m` the CPU would need two seconds a second.
///
/// **Used by.** [`StreamSettings::default`](crate::projects::fluids::stream::StreamSettings).
///
/// **If you change it.** Halving it is four times the cells and twice the steps: eight times the
/// cost on the CPU, under twice on the GPU at these sizes (`20 µs` a step at `0.05 m`).
pub const STREAM_CELL_M: f64 = 0.1;

/// The slope of the channel's bed, the drop per metre along it (dimensionless).
///
/// **Why this value.** `2 m` per kilometre: a lowland stream. Mild enough that the normal flow is
/// subcritical (see the module docs).
///
/// **Used by.** [`StreamSettings::default`](crate::projects::fluids::stream::StreamSettings).
///
/// **If you change it.** Past about `0.01` the normal flow turns supercritical, the sill no longer
/// makes a jump, and the whole stream runs shallow and fast.
pub const STREAM_SLOPE: f64 = 0.002;

/// The water poured in at the upstream end, in cubic metres per second over the whole width.
///
/// **Why this value.** `0.5 m²/s` per metre of width, the discharge the module docs work through.
///
/// **Used by.** [`StreamSettings::default`](crate::projects::fluids::stream::StreamSettings).
///
/// **If you change it.** The depths scale as `Q^{3/5}` (normal) and `Q^{2/3}` (critical); much
/// less and the rocks' tops and the sill's crest dry out.
pub const STREAM_DISCHARGE_M3_S: f64 = 4.0;

/// Manning's roughness coefficient of the bed, in `s/m^{1/3}`.
///
/// **Why this value.** `0.033`, the value SWASHES gives its long channels (Delestre et al. 2013,
/// arXiv:1110.0288 v7, §3.2.1, the 1000 m subcritical case: "n = 0.033 m^{-1/3}s for Manning's").
/// It is a natural channel's roughness.
///
/// **Used by.** [`StreamSettings::default`](crate::projects::fluids::stream::StreamSettings).
///
/// **If you change it.** The normal depth goes as `n^{3/5}`: a smoother bed runs shallower and
/// faster.
pub const STREAM_MANNING: f64 = 0.033;

/// How far down the channel the sill's crest stands, in metres from the inlet.
///
/// **Why this value.** Two thirds of the way down, below the rocks, leaving `20 m` for the jump and
/// the flow to settle before the outlet.
///
/// **Used by.** [`StreamSettings::default`](crate::projects::fluids::stream::StreamSettings).
///
/// **If you change it.** Keep it at least `10 m` from the outlet, or the jump reaches the outflow
/// boundary.
pub const STREAM_SILL_X_M: f64 = 40.0;

/// The sill's height above the bed, in metres.
///
/// **Why this value.** High enough to choke the flow and leave the jump standing free downstream:
/// that takes more than `0.5 m` at the shipped flow (module docs). `0.6 m` leaves some margin.
///
/// **Used by.** [`StreamSettings::default`](crate::projects::fluids::stream::StreamSettings).
///
/// **If you change it.** Below about `0.15 m` it no longer chokes the flow, and the water rises
/// smoothly over it. Between that and `0.5 m` the jump drowns on its downstream face. `0` removes
/// it.
pub const STREAM_SILL_HEIGHT_M: f64 = 0.6;

/// The sill's length along the flow, in metres, from where it rises to where it falls.
///
/// **Why this value.** A rounded weir, its faces about one in two: smooth enough that the
/// shallow-water assumption (a slowly varying bed) still roughly holds.
///
/// **Used by.** [`StreamSettings::default`](crate::projects::fluids::stream::StreamSettings).
///
/// **If you change it.** Shorter makes steeper faces, which the shallow-water equations describe
/// less well. Keep it several cells long.
pub const STREAM_SILL_LENGTH_M: f64 = 3.0;

/// The rocks: `(x, y, radius, height)`, in metres from the inlet and the right bank, and above the
/// bed.
///
/// **Why these values.** Three boulders tall enough to stand out of the pool the sill backs up, about
/// `1 m` deep over them (module docs), by half a metre or more. They are staggered so that none sits
/// in another's wake. An earlier set, `1.0` to `1.4 m` tall for the `0.55 m` normal depth, forgot
/// the pool, and two of the three drowned.
///
/// **Used by.** [`StreamSettings::default`](crate::projects::fluids::stream::StreamSettings).
///
/// **If you change it.** A rock lower than the water is drowned and the flow passes over it. Keep
/// rocks clear of the banks by a cell or two.
pub const STREAM_ROCKS: [(f64, f64, f64, f64); 3] = [
    (14.0, 2.5, 0.8, 1.6),
    (20.0, 5.5, 1.0, 1.8),
    (27.0, 3.5, 0.7, 1.5),
];

/// How many seconds of simulated flow pass per second of real time.
///
/// **Why this value.** Real time: the flow is metres per second, which reads well as it is.
///
/// **Used by.** [`StreamSettings::default`](crate::projects::fluids::stream::StreamSettings).
///
/// **If you change it.** Faster costs proportionally more steps per frame, and the frame rate
/// falls once the CPU cannot keep up.
pub const STREAM_TIME_SCALE: f64 = 1.0;

/// How many tracer particles float on the water to show the flow.
///
/// **Why this value.** About one per `1.2 m²` of water: enough to see the eddies behind the rocks,
/// few enough that each one stays visible.
///
/// **Used by.** [`StreamSettings::default`](crate::projects::fluids::stream::StreamSettings).
///
/// **If you change it.** Only the drawing changes; tracers do not affect the flow.
pub const STREAM_TRACERS: usize = 400;

/// The camera's speed in the stream, in metres per second.
///
/// **Why this value.** The space camera's `20` units per second would cross the channel in three
/// seconds. `6 m/s` lets you follow the water.
///
/// **Used by.** [`StreamSettings::default`](crate::projects::fluids::stream::StreamSettings).
///
/// **If you change it.** Only the flying speed changes; `C` still cycles fast and slow.
pub const STREAM_CAMERA_SPEED_M_S: f32 = 6.0;

/// The most real time one frame may simulate, in seconds.
///
/// **Why this value.** A frame that stalls, such as when the window is dragged, would otherwise
/// ask for thousands of steps at once, and the next frame would stall too. `0.1 s` caps a frame at
/// about `20` steps at the shipped flow.
///
/// **Used by.** `render::stream::step_stream_system`.
///
/// **If you change it.** Too small and the stream runs slower than its time scale at low frame
/// rates. Too large and a stall can snowball.
pub const STREAM_MAX_FRAME_S: f64 = 0.1;

/// The most cells `config/stream.toml` or `config/creek.toml` may ask for.
///
/// **Why this value.** Four million cells. An RTX 4070 SUPER steps `2400 × 640` cells (`1.5`
/// million) in `77 µs` (measured: `1000` steps of a `240 m` valley on `0.1 m` cells), and the
/// shipped creek's `2000 × 360` in `94 µs` (measured: `722` steps over `5 s` of creek, read back
/// every `256` steps as the app does). In proportion, four million take about `0.2 ms` a step; at
/// the `250` or so steps a simulated second that `0.1 m` cells take, `50 ms` of GPU a second, real
/// time with room to spare. And `64 MB` of cells in each of its two buffers. A file that asks for
/// more is far more likely a slip, such as a cell of `0.002` for `0.2`, than a wish to wait.
///
/// **Used by.** `config::files::StreamFile::into_runtime` and `CreekFile::into_runtime`.
///
/// **If you change it.** Mind the GPU's memory: `32` bytes a cell, and the water mesh's index
/// buffer `24` bytes a cell more.
pub const STREAM_MAX_CELLS: usize = 4_000_000;

/// The most cells the CPU steps: without a GPU, a finer experiment is run on a coarser grid.
///
/// **Why this value.** The shipped creek at that size has cells of `0.134 m` (`745 × 134`), which
/// one core of a Ryzen 7 7800X3D steps in `4.3 ms` (measured, release build: `147` steps over `3 s`
/// of creek), so `0.21 s` of a core for each second of creek. Real time, with room for the frame
/// and the tracers.
///
/// **Used by.** `render::stream::spawn_stream_system`, when there is no GPU.
///
/// **If you change it.** Higher, and the CPU falls behind real time (the panel's time then runs
/// slower than the clock); lower, and the CPU's creek loses its stones into single cells.
pub const STREAM_CPU_MAX_CELLS: usize = 100_000;

// The creek of `experiment_12`: `config/creek.toml` ([`CreekSettings`]).
//
// [`CreekSettings`]: crate::projects::fluids::creek::CreekSettings
//
// A shallow creek, ankle to knee deep, where every stone and bar shapes the water. Manning's normal
// depth for `0.8 m³/s` in a `6 m` channel (`q ≈ 0.13 m²/s`) on a slope of `0.01` with `n = 0.033`
// is `(n q / √S₀)^{3/5} ≈ 0.15 m`, so `u ≈ 0.87 m/s` against `√(g h) ≈ 1.2 m/s`: `Fr ≈ 0.7`,
// subcritical. Its critical depth `(q²/g)^{1/3}` (SWASHES eq. 6) is `0.12 m`, so the flow's spare
// energy, `E − 1.5 h_c = h + u²/2g − 1.5 h_c`, is under a centimetre: a rise in the bed of more
// than that chokes it. Each riffle does, by a few centimetres: the water backs up into the pool
// above, turns critical on the riffle's crest, runs supercritical down its face, and jumps back in
// the pool below. The step does the same, over `0.3 m`. Stones higher than the water part it;
// lower ones throw standing waves; the point bars dry out on the inside of the bends. In the
// narrows (`3 m`, `q ≈ 0.27 m²/s`) the water is `0.23 m` deep and quicker.

/// The valley's length along the creek, in metres.
///
/// **Why this value.** Two full bends and a half, a step and a narrows, each with room after it for
/// the water to settle; a minute and a half for the water to run, at `0.9 m/s`.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** Move [`CREEK_STEPS`] and [`CREEK_NARROWS`] with it, or they fall off the
/// end. The cells grow with it.
pub const CREEK_LENGTH_M: f64 = 100.0;

/// The valley's width across the creek, in metres.
///
/// **Why this value.** The bends swing [`CREEK_MEANDER_AMPLITUDE_M`] each way of the middle, and the
/// channel and its banks need about its width again beyond that: `2.5 + 6 ≤ 9`, half of it.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** `creek.toml` refuses a valley too narrow for its bends.
pub const CREEK_VALLEY_WIDTH_M: f64 = 18.0;

/// A grid cell's side in the creek, in metres.
///
/// **Why this value.** Five centimetres: a hand-sized stone is six cells across and the water over a
/// riffle a few cells deep in its run, so the small features the creek is for are resolved.
/// `2000 × 360` cells, `720,000`, are well within the GPU's real time.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** Halving it quadruples the cells and halves the step: eight times the work.
pub const CREEK_CELL_M: f64 = 0.05;

/// The water poured in at the top of the creek, in `m³/s`.
///
/// **Why this value.** A small creek at an ordinary flow: `0.13 m²/s` across its `6 m` channel,
/// `0.15 m` deep. Shallow enough that most boulders stand out of it and the bars dry out.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** Doubling it deepens the creek by `2^{3/5}`, to `0.23 m`: the low stones
/// drown and the bars shrink. It must stay under what the banks hold.
pub const CREEK_DISCHARGE_M3_S: f64 = 0.8;

/// Manning's roughness of the creek's bed, `s/m^{1/3}`.
///
/// **Why this value.** SWASHES's natural channel (Delestre et al. 2013, arXiv:1110.0288 v7,
/// §3.2.1), as the stream's. Not checked against a table of creek roughnesses: Chow's and USGS
/// WSP 2339 could not be fetched.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** Rougher, and the creek runs deeper and slower.
pub const CREEK_MANNING: f64 = 0.033;

/// The valley's fall per metre along the creek.
///
/// **Why this value.** One in a hundred, an upland creek: subcritical on average (`Fr ≈ 0.7`), so
/// it pools, but near enough to critical that every riffle chokes it.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** Past about `0.02` the whole creek runs supercritical, and the pools and
/// jumps go.
pub const CREEK_SLOPE: f64 = 0.01;

/// The creek's channel width, in metres.
///
/// **Why this value.** Forty normal depths: a broad, shallow creek, room for bars, stones and
/// threads of flow between them.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** Narrower, and it runs deeper for the same flow.
pub const CREEK_CHANNEL_WIDTH_M: f64 = 6.0;

/// The creek's banks' height above its bed, in metres.
///
/// **Why this value.** Four normal depths, so the creek stays in its banks round the bends and
/// above the riffles.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** Below about `0.3 m`, the pools overtop them.
pub const CREEK_BANK_HEIGHT_M: f64 = 0.6;

/// How far the creek's bends swing either way of the valley's middle, in metres.
///
/// **Why this value.** Bends gentle enough for the water to follow, sharp enough to build bars on
/// their insides.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** Keep it and the channel's width under half the valley.
pub const CREEK_MEANDER_AMPLITUDE_M: f64 = 2.5;

/// One full meander's length along the creek, in metres.
///
/// **Why this value.** Seven and a half channel widths: a bend every `22.5 m`, with a pool at each
/// and a riffle between, as natural creeks space them (by eye, not from a measured source).
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** The riffles and pools follow it.
pub const CREEK_MEANDER_WAVELENGTH_M: f64 = 45.0;

/// How far the riffles rise above, and the pools dip below, the creek's even bed, in metres.
///
/// **Why this value.** Half the normal depth: well past the centimetre that chokes the flow, so
/// each riffle stands a pool above it and a jump below; low enough that the riffle stays wet.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** `0` for an even bed; much higher and the riffles become dams.
pub const CREEK_RIFFLE_HEIGHT_M: f64 = 0.08;

/// How far a point bar rises at the inside of each bend, in metres.
///
/// **Why this value.** Twice the normal depth, so the inside of each bend dries out into a gravel
/// bar and the water crowds into a deeper run along the outside.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** `0` for a level cross-section.
pub const CREEK_BAR_HEIGHT_M: f64 = 0.3;

/// The pebbles: their relief either way, and their size, in metres.
///
/// **Why this value.** Two centimetres over `0.35 m`: a seventh of the depth, enough to ruffle the
/// surface and colour the bed, too little to block the flow.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** A relief of `0` makes the bed smooth.
pub const CREEK_PEBBLES: (f64, f64) = (0.02, 0.35);

/// The steps in the creek's bed: where each lip stands, and how far it drops, in metres.
///
/// **Why this value.** One rock step of `0.3 m` near the third bend's pool: twice the depth, so the
/// water spills over it, critical on the lip, and jumps in the pool below.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** Keep the steps inside the valley.
pub const CREEK_STEPS: [(f64, f64); 1] = [(58.0, 0.3)];

/// The waterfall: where its brink stands down the valley, and how far it drops, in metres.
///
/// **Why this value.** `1.5 m`, ten times the creek's depth and five times the step's: a real
/// fall, its water reaching `√(2 g H) ≈ 5.4 m/s` at the foot were it falling free, onto a plunge
/// pool `0.6 m` deep. At `45 m` it stands on the straight between the first two bends, where the
/// channel crosses the valley's middle (meeting the brink at `19°`, `atan(2π A/λ)`), `13 m` above
/// the step. The depth-averaged equations have no free-falling sheet, so on the GPU the water leaves
/// the grid at the brink and falls as parcels ([`crate::fluid::jet`]), landing at `5.7 m/s`: the
/// fall's `5.4`, and the `1.6` it left the brink at. Left on the grid, as the CPU leaves it, it is a
/// thin layer down the face held by friction to `3.0 m/s`. Measured on an RTX 4070 SUPER
/// (2026-12-19), the creek settles to carry `0.7996` of its `0.8 m³/s` by `300 s` either way, with
/// `0.43 m³` in the air; a step takes `61 µs` with the falling sheet and `46 µs` without, and is
/// longer (median `7.3 ms` against `6.6 ms`), as the fast layer on the face limited it.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** A drop of `0` makes none. A higher one lands faster; on the CPU it quickens
/// the face's water and shortens the step.
pub const CREEK_WATERFALL: (f64, f64) = (45.0, 1.5);

/// The narrows: where they start and end down the valley, and the channel's width in them, in
/// metres.
///
/// **Why this value.** Half the channel's width for `8 m`, through the fourth bend: the water
/// deepens and quickens through them.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** A width equal to the channel's makes no narrows.
pub const CREEK_NARROWS: (f64, f64, f64) = (76.0, 84.0, 3.0);

/// The narrows' rock walls' height above their bed, in metres.
///
/// **Why this value.** Higher than the banks, so the narrows read as bedrock the creek cut through.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** Keep it above the water there, `0.23 m`.
pub const CREEK_NARROWS_BANK_HEIGHT_M: f64 = 1.0;

/// The boulders in the creek: how many, and the seed that places them (and the pebbles).
///
/// **Why this value.** Eighty, from a hand across to a knee high, about half standing out of the
/// water: a rock every metre or so of channel.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** Another seed is another creek.
pub const CREEK_BOULDERS: (usize, u64) = (80, 7);

/// How much faster than real time the creek runs at the start.
///
/// **Why this value.** Real time: a creek is worth watching at its own pace.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** `]` and `[` change it while running.
pub const CREEK_TIME_SCALE: f64 = 1.0;

/// How many tracers ride the creek.
///
/// **Why this value.** Enough to show the threads of flow between the stones and the eddies behind
/// them.
///
/// **Used by.** [`CreekSettings::default`](crate::projects::fluids::creek::CreekSettings).
///
/// **If you change it.** Each is a line drawn every frame.
pub const CREEK_TRACERS: usize = 2500;

/// The free-fly camera's speed over the creek, in metres per second.
///
/// **Why this value.** A brisk walk along the bank.
///
/// **Used by.** `main.rs`'s `run_fluid` and the creek's setup.
///
/// **If you change it.** The shift key still multiplies it.
pub const CREEK_CAMERA_SPEED_M_S: f32 = 4.0;

// ---------------------------------------------------------------------------------------------
// The gas past a shape, experiment_13
// ---------------------------------------------------------------------------------------------
//
// The flow these numbers make: air at 15 °C and sea-level pressure (ν = 1.4607e-5 m²/s, the U.S.
// Standard Atmosphere 1976's Table 10) at 0.1 m/s past a cylinder 2 cm across: Re = 137, inside
// Roshko's stable range (40 < Re < 150, NACA Report 1191): a clean Kármán street, shedding at
// Roshko's S = 0.212 (1 − 21.2/Re) = 0.179, 0.90 vortex pairs a second. At 16 nodes across the
// cylinder a node is 1.25 mm, the lattice speed 0.05 makes a step 0.625 ms (1600 steps a
// simulated second) and the gas's own relaxation time 0.518. The box, 20 × 8 × 3 diameters, is
// 320 × 128 × 48 nodes (1.97 million): 0.9 ms a step on an RTX 4070 SUPER, so 16 steps a frame
// run at about 0.6 of real time at sixty frames a second. Measured in the app (2026-12-22), with
// the smoke and the slice drawn: about 35 frames a second, 0.35 of real time; C_D 1.54 and
// St 0.194, Smagorinsky's model raising St above Roshko's (see GAS_SMAGORINSKY).

/// The air's temperature, in degrees Celsius.
///
/// **Why this value.** The U.S. Standard Atmosphere's sea level, `288.15 K`.
///
/// **Used by.** [`GasSettings::default`](crate::projects::fluids::gas::GasSettings).
///
/// **If you change it.** Warmer air is thinner and more viscous: a lower Reynolds number at the
/// same wind.
pub const GAS_TEMPERATURE_C: f64 = 15.0;

/// The wind's speed, in metres per second.
///
/// **Why this value.** A draught you would hardly feel, slow enough round the `2 cm` cylinder for
/// `Re = 137`: Roshko's stable range, a clean vortex street the grid resolves.
///
/// **Used by.** [`GasSettings::default`](crate::projects::fluids::gas::GasSettings).
///
/// **If you change it.** Faster is a higher Reynolds number: the wake turns irregular above
/// `Re ≈ 150` and turbulent beyond, where Smagorinsky's model carries what the grid cannot
/// resolve. The step shortens with it, so the flow runs slower against real time.
pub const GAS_WIND_M_S: f64 = 0.1;

/// The shape's size, in metres: a cylinder's or a sphere's diameter, a block's side, a wing's
/// chord, the car's length.
///
/// **Why this value.** A pencil-thick pole, `2 cm`: see [`GAS_WIND_M_S`].
///
/// **Used by.** [`GasSettings::default`](crate::projects::fluids::gas::GasSettings).
///
/// **If you change it.** The Reynolds number grows with it; the grid keeps
/// [`GAS_CELLS_ACROSS`] nodes across it, so the box grows too.
pub const GAS_SHAPE_SIZE_M: f64 = 0.02;

/// How many nodes the shape's size spans.
///
/// **Why this value.** Sixteen: the 2D cylinder at `Re = 2000` stayed bounded at ten (with
/// Smagorinsky's model), and sixteen resolve the street at `Re = 137` in two million nodes.
///
/// **Used by.** [`GasSettings::default`](crate::projects::fluids::gas::GasSettings).
///
/// **If you change it.** The nodes grow as its cube, and the step's cost with them.
pub const GAS_CELLS_ACROSS: f64 = 16.0;

/// The box's length, width and height, in shape sizes.
///
/// **Why this value.** Five sizes upstream and fifteen of wake ([`GAS_UPSTREAM_SIZES`]), eight
/// across for the street to swing in, three high: the cylinder spans it, periodic top and bottom,
/// an endless pole.
///
/// **Used by.** [`GasSettings::default`](crate::projects::fluids::gas::GasSettings).
///
/// **If you change it.** A sphere, a block, a wing or the car wants a taller box: four or more.
pub const GAS_BOX_SIZES: [f64; 3] = [20.0, 8.0, 3.0];

/// How far the shape stands from the inlet, in shape sizes.
///
/// **Why this value.** Five: the inlet's held velocity barely feels the shape there.
///
/// **Used by.** [`GasSettings::default`](crate::projects::fluids::gas::GasSettings).
///
/// **If you change it.** Nearer, and the inlet holds the flow the shape would turn.
pub const GAS_UPSTREAM_SIZES: f64 = 5.0;

/// The wind's speed in lattice units, nodes per step.
///
/// **Why this value.** `0.05`, the speed every solver test runs at: a lattice Mach number of
/// `0.087`, where the scheme's compressibility error is `Ma² ≈ 0.8 %`.
///
/// **Used by.** [`GasSettings::default`](crate::projects::fluids::gas::GasSettings).
///
/// **If you change it.** Faster runs more simulated time a step, with a larger compressibility
/// error and less margin before the scheme fails; slower, the opposite.
pub const GAS_LATTICE_SPEED: f64 = 0.05;

/// How fast the rocket's engines blow, in winds.
///
/// **Why this value.** Three: with the wind at [`GAS_LATTICE_SPEED`], the fastest the lattice takes
/// (`0.15` nodes a step, the wind's own limit in `gas.toml`), so the jets outrun the air as much as
/// this solver can show. Not the real engines' `2,981 m/s` (supersonic and hot, which a
/// gas that stands in for an incompressible one at one temperature cannot be).
///
/// **Used by.** [`GasSettings::default`](crate::projects::fluids::gas::GasSettings).
///
/// **If you change it.** `0` turns the engines off. Faster needs a slower `lattice_speed`.
pub const GAS_EXHAUST_WINDS: f64 = 3.0;

/// Smagorinsky's constant `C` (the square of the usual `C_s`).
///
/// **Why this value.** `0.02`, which keeps the under-resolved wake at `Re = 2000` bounded and moves
/// a resolved flow's drag by under `1 %` (`lattice_boltzmann_tests.rs`).
///
/// **Used by.** [`GasSettings::default`](crate::projects::fluids::gas::GasSettings).
///
/// It has a cost where the flow is resolved: at `Re = 100`, `16` nodes across and a box `8` wide,
/// it raises the cylinder's Strouhal number from `0.182` to `0.195`
/// (`tst/projects/fluids/gas_tests.rs`), as it thickens the shear layers that shed.
///
/// **If you change it.** `0` is no model, the most faithful street at a low Reynolds number; a fast
/// wind then blows the scheme up.
pub const GAS_SMAGORINSKY: f64 = 0.02;

/// How many shape sizes before the outlet the gas is made more viscous.
///
/// **Why this value.** Two: the street's vortices die there instead of reflecting off the outlet.
///
/// **Used by.** [`GasSettings::default`](crate::projects::fluids::gas::GasSettings).
///
/// **If you change it.** Shorter, and vortices reach the outlet and send pressure waves back.
pub const GAS_SPONGE_SIZES: f64 = 2.0;

/// How many steps the gas takes a frame.
///
/// **Why this value.** Sixteen: `15 ms` of an RTX 4070 SUPER for the shipped box, `0.6×` real
/// time at sixty frames a second (`0.35×` measured in the app, drawing at about 35), and a
/// submission far under the two seconds Windows allows a GPU.
///
/// **Used by.** [`GasSettings::default`](crate::projects::fluids::gas::GasSettings).
///
/// **If you change it.** More runs faster against real time at fewer frames a second.
pub const GAS_STEPS_PER_FRAME: u32 = 16;

/// The most nodes the box may have.
///
/// **Why this value.** Sixteen million: `2.4 GB` of populations, `7 ms` a step on an RTX 4070
/// SUPER.
///
/// **Used by.** [`GasSettings::check`](crate::projects::fluids::gas::GasSettings::check).
///
/// **If you change it.** A device may hold fewer: the experiment says so rather than start.
pub const GAS_MAX_NODES: usize = 16_000_000;

/// The smoke particles the rake releases, and the flow lines drawn.
///
/// **Why this value.** Forty thousand particles fill the cylinder's layer with smoke; forty-eight flow
/// lines span the rake closely enough to show the wake.
///
/// **Used by.** [`GasSettings::default`](crate::projects::fluids::gas::GasSettings).
///
/// **If you change it.** Each particle is a streak drawn every frame; more are finer smoke, each fainter
/// ([`smoke_opacity`](crate::render::gas::smoke_opacity)).
pub const GAS_SMOKE: (u32, u32) = (40_000, 48);

/// The wing's section and angle of attack, in degrees, and its span in chords.
///
/// **Why this value.** A NACA 0012, the symmetric test section, at `6°`, four chords across: a
/// finite wing, with vortices off its tips.
///
/// **Used by.** [`GasSettings::default`](crate::projects::fluids::gas::GasSettings).
///
/// **If you change it.** A span as wide as the box, with its sides periodic, is an endless wing.
pub const GAS_WING: (&str, f64, f64) = ("0012", 6.0, 4.0);

/// The car's slant, in degrees.
///
/// **Why this value.** `25°`, one of the two slants ERCOFTAC's case AC1-05 measured the wake of
/// (Lienhart & Becker's `25°` and `35°`).
///
/// **Used by.** [`GasSettings::default`](crate::projects::fluids::gas::GasSettings).
///
/// **If you change it.** Ahmed's studies run `0°` to `40°`.
pub const GAS_CAR_SLANT_DEG: f64 = 25.0;

/// The free-fly camera's speed round the gas, in metres per second.
///
/// **Why this value.** About a quarter of the box's length a second.
///
/// **Used by.** [`GasSettings::default`](crate::projects::fluids::gas::GasSettings).
///
/// **If you change it.** The shift key still multiplies it.
pub const GAS_CAMERA_SPEED_M_S: f32 = 0.1;
