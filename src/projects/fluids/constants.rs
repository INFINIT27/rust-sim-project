//! The fluids project's constants: the stream's, the creek's and the gas's shipped shapes and
//! flows, and the fusion reactor's run.
//!
//! Each is the default of a key in `config/stream.toml` ([`StreamSettings`]),
//! `config/creek.toml`, `config/gas.toml` ([`GasSettings`]) or `config/reactor.toml`
//! ([`ReactorSettings`]), so the file can change it without a rebuild. All SI, but where a name says not.
//!
//! [`StreamSettings`]: crate::projects::fluids::stream::StreamSettings
//! [`GasSettings`]: crate::projects::fluids::gas::GasSettings
//! [`ReactorSettings`]: crate::projects::fluids::reactor::ReactorSettings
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

use crate::physics_utils::plasma::constants::{ALPHA, DEUTERON, ITER, TRITON};
use crate::physics_utils::plasma::particles::{Impurities, Torque};
use crate::physics_utils::plasma::power::{Discharge, Mode};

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

// ---------------------------------------------------------------------------------------------
// The fusion reactor, experiment_14
// ---------------------------------------------------------------------------------------------

/// ITER's density (`10²⁰` electrons per cubic metre) and heating (`MW`).
///
/// **Why this value.** `50 MW` is ITER's (<https://en.wikipedia.org/wiki/ITER>, infobox, read 2026-12-26). The
/// density is **chosen**: the one at which this model, settled, gives ITER's `500 MW`, averaged over the dip
/// each pellet makes (a test holds it to `3%`). ITER's own was not found in the open, so the `500 MW` here is no prediction.
///
/// **Used by.** [`ReactorMachine::operation`](crate::projects::fluids::reactor::ReactorMachine::operation).
///
/// **If you change it.** Denser fuses more, up to Greenwald's limit at about `1.07`.
pub const REACTOR_ITER_RUN: (f64, f64) = (0.69, 50.0);

/// SPARC's.
///
/// **Why this value.** Creely et al. (2020), doi:10.1017/S0022377820001257, Table 2, full-field H-mode.
/// Settled, this model gives `120 MW` with them for their `140`: `physics_utils::plasma::power` says why. They
/// take helium to be `6%` of the electrons' number; here `2.5%` gathers.
///
/// **Used by.** As [`REACTOR_ITER_RUN`].
///
/// **If you change it.** It is no longer theirs.
pub const REACTOR_SPARC_RUN: (f64, f64) = (3.1, 11.1);

/// The flux ITER's coils can give a pulse, in webers, and what is gone of it before there is a plasma to speak of.
///
/// **Why this value.** The coils' is the middle of the `240` to `265 Wb` in A. C. C. Sips et al. (2014), "Progress in preparing
/// scenarios for ITER operation", revised version of 10 February 2014, §V.A
/// (<https://pure.mpg.de/rest/items/item_2157577/component/file_2406550/content>, read 2026-12-27); T. C. Luce et al., "Inductive
/// flux usage and its optimization in tokamak operation", §4.2 (<https://www.osti.gov/servlets/purl/1353061>, read the same day),
/// say about `270`, and Creely et al. (2020), Table 1, `277`. That `20 Wb` make the plasma and bring it to `0.5 MA` is Sips et
/// al.'s.
///
/// **Used by.** [`ReactorMachine::flux_wb`](crate::projects::fluids::reactor::ReactorMachine::flux_wb).
///
/// **If you change it.** Ten webers more burn some two minutes longer.
pub const REACTOR_ITER_FLUX_WB: (f64, f64) = (252.0, 20.0);

/// SPARC's.
///
/// **Why this value.** `42 Wb`: Creely et al. (2020), doi:10.1017/S0022377820001257, §2 and Table 1. What makes the plasma is not
/// published there: **chosen**, the same share as ITER's.
///
/// **Used by.** As [`REACTOR_ITER_FLUX_WB`].
///
/// **If you change it.** A weber is some seconds of burning, of the ten it is designed for.
pub const REACTOR_SPARC_FLUX_WB: (f64, f64) = (42.0, 42.0 * 20.0 / 252.0);

/// How fast ITER's current is brought up, and down, in megaamperes a second.
///
/// **Why this value.** From `0.5` to `15 MA` in `80 s`, within the `50` to `100` expected, and all of it down in some `200`: Sips et
/// al. (2014), as [`REACTOR_ITER_FLUX_WB`], §III.B.
///
/// **Used by.** [`ReactorMachine::ramps_ma_s`](crate::projects::fluids::reactor::ReactorMachine::ramps_ma_s).
///
/// **If you change it.** Slower up, and more flux is burned on the way. Faster down, and the plasma is left too dense for its
/// current.
pub const REACTOR_ITER_RAMPS_MA_S: (f64, f64) = (14.5 / 80.0, 15.0 / 200.0);

/// SPARC's.
///
/// **Why this value.** **Chosen**: some nine seconds each way. Creely et al. (2020) draw theirs in Fig. 3, which was not seen, and
/// give no figure for it.
///
/// **Used by.** As [`REACTOR_ITER_RAMPS_MA_S`].
///
/// **If you change it.** As [`REACTOR_ITER_RAMPS_MA_S`].
pub const REACTOR_SPARC_RAMPS_MA_S: (f64, f64) = (1.0, 1.0);

/// All the heating ITER is built with, in megawatts.
///
/// **Why this value.** Creely et al. (2020), Table 1.
///
/// **Used by.** [`Pulse::run`](crate::projects::fluids::pulse::Pulse::run): put in at full current until the plasma is in H-mode.
///
/// **If you change it.** Too little, and it stays in L-mode.
pub const REACTOR_ITER_INSTALLED_MW: f64 = 73.0;

/// SPARC's.
///
/// **Why this value.** The same table.
///
/// **Used by.** As [`REACTOR_ITER_INSTALLED_MW`].
///
/// **If you change it.** As [`REACTOR_ITER_INSTALLED_MW`].
pub const REACTOR_SPARC_INSTALLED_MW: f64 = 25.0;

/// The share of the density asked for it must have before the rest of the heating is turned off.
///
/// **Why this value.** Chosen: H-mode takes more power the denser the plasma, so what keeps it when thin says little; a pellet or so
/// short of all of it.
///
/// **Used by.** [`Pulse::advance`](crate::projects::fluids::pulse::Pulse::advance).
///
/// **If you change it.** Lower, and SPARC falls out of H-mode as its fuel goes in.
pub const REACTOR_LIT_DENSITY: f64 = 0.9;

/// How much more than keeps it in H-mode must cross the plasma's edge, on the heating asked for alone, before the rest is turned off.
///
/// **Why this value.** Chosen: a pellet cools the plasma, and at `1` that would throw it out again.
///
/// **Used by.** [`Pulse::advance`](crate::projects::fluids::pulse::Pulse::advance).
///
/// **If you change it.** Too high, and all the heating stays on for the whole burn.
pub const REACTOR_LIT_MARGIN: f64 = 1.3;

/// The share of the full current a pulse is shown from.
///
/// **Why this value.** Where ITER's plasma gets its X-point, `4` of its `15 MA`: Sips et al. (2014), as [`REACTOR_ITER_FLUX_WB`],
/// §III.B. SPARC is taken to be alike.
///
/// **Used by.** [`Pulse::new`](crate::projects::fluids::pulse::Pulse::new).
///
/// **If you change it.** With much less, a single pellet is too much fuel for the current.
pub const REACTOR_PULSE_STARTS: f64 = 4.0 / 15.0;

/// The share of the current a pulse is brought down to before the plasma is let go.
///
/// **Why this value.** The middle of ITER's `10` to `15%`: Sips et al. (2014), as [`REACTOR_ITER_FLUX_WB`], §V.A.
///
/// **Used by.** [`Pulse::advance`](crate::projects::fluids::pulse::Pulse::advance).
///
/// **If you change it.** More, and more heat strikes the walls at the end.
pub const REACTOR_PULSE_ENDS: f64 = 0.125;

/// The share of the current left when the heating is turned off on the way down.
///
/// **Why this value.** H-mode can be kept down to two thirds or a half of the current, and is ended by turning the heating off:
/// Sips et al. (2014), as [`REACTOR_ITER_FLUX_WB`], §III.B.
///
/// **Used by.** [`Pulse::run`](crate::projects::fluids::pulse::Pulse::run).
///
/// **If you change it.** Lower heats longer.
pub const REACTOR_PULSE_HEATS: f64 = 0.5;

/// The share of the heating asked for that is on while the current rises.
///
/// **Why this value.** `10` of ITER's `50 MW`, as `5` to `20` are enough: Sips et al. (2014), as [`REACTOR_ITER_FLUX_WB`], §V.A.
///
/// **Used by.** [`Pulse::run`](crate::projects::fluids::pulse::Pulse::run).
///
/// **If you change it.** Less, and the plasma is colder, resists more and uses more flux.
pub const REACTOR_RAMP_HEATING: f64 = 0.2;

/// How long a ramp of the current takes to watch at a discharge pace of `1`, in real seconds, if it would take longer.
///
/// **Why this value.** Chosen: ITER's minute up and three down are long to sit through.
///
/// **Used by.** [`Pulse::quickened`](crate::projects::fluids::pulse::Pulse::quickened), and the panel, which says so.
///
/// **If you change it.** Much shorter, and the field drawn cannot keep up with the current.
pub const REACTOR_PULSE_WATCHED_S: f64 = 15.0;

/// What the plasma is made of and how it is spread: a [`Discharge`] whose machine, volume, density and
/// confinement are filled in from the settings.
///
/// **Why this value.** SPARC's, Creely et al. (2020), §4 and Table 2: `85%` fuel, `6%` helium and an
/// impurity of charge 8 for the rest of the electrons; an effective charge of `1.5`; the middle `2.5`
/// times as hot as the average, `1.33` as dense, the fuel `1.23`; `2.25` times the bremsstrahlung radiated.
///
/// **Used by.** [`ReactorSettings::discharge`](crate::projects::fluids::reactor::ReactorSettings::discharge).
///
/// **If you change it.** Less fuel or more radiation, and it burns less for the same heating.
pub const REACTOR_PLASMA: Discharge = Discharge {
    exchange_charge: 0.425 * (1.0 + DEUTERON.mass_kg / TRITON.mass_kg)
        + 0.06 * 4.0 * DEUTERON.mass_kg / ALPHA.mass_kg
        + 0.03,
    machine: ITER,
    volume_m3: 0.0,
    electron_density_m3: 0.0,
    fuel_fraction: 0.85,
    tritium_share: 0.5,
    ion_fraction: 0.85 + 0.06 + (1.0 - 0.85 - 2.0 * 0.06) / 8.0,
    effective_charge: 1.5,
    temperature_peaking: 2.5,
    density_peaking: 1.33,
    fuel_peaking: 1.23,
    radiation_factor: 2.25,
    confinement_factor: 1.0,
    mode: Mode::High,
};

/// The share of the heating from outside that goes to the reactor's ions, and not its electrons.
///
/// **Why this value.** **Chosen**: half. Radio waves and beams can be aimed at either, and what share ITER or SPARC
/// plans was not found. Vitela (2004), arXiv:physics/0410118, eq. (6), gives his ITER about as much for each: up to
/// `95 MW` for the electrons and `93 MW` for the ions.
///
/// **Used by.** [`ReactorSettings::lifecycle`](crate::projects::fluids::reactor::ReactorSettings::lifecycle).
///
/// **If you change it.** More, and the ions, which fuse, are the hotter for the same heating.
pub const REACTOR_HEATS_IONS: f64 = 0.5;

/// What turns the plasma's ring round: newton metres for each watt of heating, and for each watt leaking out.
///
/// **Why this value.** ITER's beams can push with some `33 N m`, taken with all of its `50 MW` though they are only
/// `33 MW` of it; and `20 N m` of its own is projected for it (C. Chrystal et al. (2017), Phys. Plasmas 24,
/// doi:10.1063/1.4979194, §§I and II; the beams' power is from their 2020 paper, Nucl. Fusion 60,
/// osti.gov/servlets/purl/1593134; both read 2026-12-26), here over the `120 MW` that leaks from it in this model. With them it
/// turns at `16 krad/s`, for their `10` at the edge and `17` to `22` in the middle. SPARC is heated by radio waves, not beams, so has
/// only the second; that it is as strong for each watt as ITER's is a guess.
///
/// **Used by.** [`ReactorMachine::torque`](crate::projects::fluids::reactor::ReactorMachine::torque).
///
/// **If you change it.** It turns as much faster.
pub const REACTOR_TORQUE: Torque = Torque {
    beams_nm_w: 33.0 / 50.0e6,
    own_nm_w: 20.0 / 120.0e6,
};

/// How long the plasma may be past a limit before it disrupts, in seconds of its own clock.
///
/// **Why this value.** Chosen: a slider dragged through a limit and back is let off, and so is the peak of one pellet.
///
/// **Used by.** [`Burn::watch`](crate::projects::fluids::reactor::Burn::watch).
///
/// **If you change it.** At `0` it ends the moment a limit is passed.
pub const REACTOR_LIMIT_GRACE_S: f64 = 1.0;

/// The top of the plasma's temperature scale, in `°C`: as hot as is drawn brightest.
///
/// **Why this value.** Chosen: about what the middle of either machine comes to as shipped, and fixed, so that a cold
/// plasma looks cold.
///
/// **Used by.** [`section_values`](crate::projects::fluids::reactor::section_values), for the heat and for how much
/// fuses at it, and the cut-through panel, so that the two agree.
///
/// **If you change it.** What is past it is white. Higher, and both are darker.
pub const REACTOR_HOTTEST_C: f64 = 3.0e8;

/// How much slower the plasma's clock runs while it disrupts.
///
/// **Why this value.** Chosen: ITER's two milliseconds of lost heat and thirty of dying current become a tenth of
/// a second and near two.
///
/// **Used by.** `render::reactor`, and the panel, which says so.
///
/// **If you change it.** At `1` it is over in two frames.
pub const REACTOR_DISRUPTION_SLOWED: f64 = 50.0;

/// The impurities in the plasma: the rest of what [`REACTOR_PLASMA`]'s shares leave.
///
/// **Why this value.** Creely et al. (2020), as [`REACTOR_PLASMA`]: an impurity of charge `8` brings the `3%` of the
/// electrons that `85%` fuel and `6%` helium, of two each, do not. Those make an effective charge of `1.33`;
/// the `0.17` left of their `1.5` is put down to traces of something heavier. A test holds the sum to theirs.
///
/// **Used by.** [`ReactorSettings::lifecycle`](crate::projects::fluids::reactor::ReactorSettings::lifecycle).
///
/// **If you change it.** More radiates more and leaves less room for fuel.
pub const REACTOR_IMPURITIES: Impurities = Impurities {
    electron_share: 0.03,
    charge: 8.0,
    traces_charge: 0.17,
};

/// The share of the density asked for that is there when a discharge starts.
///
/// **Why this value.** Chosen: thin enough to watch the fuel go in.
///
/// **Used by.** [`ReactorSettings::default`](crate::projects::fluids::reactor::ReactorSettings).
///
/// **If you change it.** At `1` it starts full.
pub const REACTOR_START_FILL: f64 = 0.2;

/// ITER's fuelling: a pellet's volume in cubic millimetres, the most a second, and the deuterium let in as gas,
/// in `Pa m³/s`.
///
/// **Why this value.** The pellets are US ITER's, who make the injector: up to `92 mm³`, usually `4` a second
/// (up to `16`), from the inner side ("Pellet Injection" fact sheet, September 2025,
/// <https://usiter.ornl.gov/wp-content/uploads/2025/09/2025_Pellet_Injection_Fact_Sheet_US_ITER_2025_September.pdf>,
/// read 2026-12-26). The gas is **chosen**: it brings the divertor to a few pascals, where Parisi et al. (2024),
/// arXiv:2410.05238, §IV, say one burns (`1` to `10 Pa`).
///
/// **Used by.** [`ReactorMachine::operation`](crate::projects::fluids::reactor::ReactorMachine::operation).
///
/// **If you change it.** Larger pellets come more seldom and shake the plasma more.
pub const REACTOR_ITER_FUEL: (f64, f64, f64) = (92.0, 4.0, 100.0);

/// SPARC's.
///
/// **Why this value.** **Chosen**, none having been found: pellets about as large against its plasma as ITER's
/// (`10%` of what is in it), as many as ITER's injector can shoot, and gas over the same area of wall.
///
/// **Used by.** As [`REACTOR_ITER_FUEL`].
///
/// **If you change it.** ITER's own pellet would double what is in it.
pub const REACTOR_SPARC_FUEL: (f64, f64, f64) = (10.0, 16.0, 9.0);

/// How fast ITER's pumps draw gas, in cubic metres a second, all together.
///
/// **Why this value.** Parisi et al. (2024), arXiv:2410.05238, §IV: `50 m³/s` for six pumps. ITER's own was
/// not found first-hand. SPARC is given as much for its wall's area: chosen.
///
/// **Used by.** [`ReactorSettings::lifecycle`](crate::projects::fluids::reactor::ReactorSettings::lifecycle).
///
/// **If you change it.** The divertor's pressure goes as its inverse.
pub const REACTOR_PUMP_M3_S: f64 = 50.0;

/// The room for gas under the divertor, over the plasma's volume.
///
/// **Why this value.** Chosen: some `60 m³` in ITER, a ring two metres wide and under one deep, as modelled.
///
/// **Used by.** As [`REACTOR_PUMP_M3_S`].
///
/// **If you change it.** Only how soon the pumps feel a change: about a second here.
pub const REACTOR_DIVERTOR_SHARE: f64 = 0.08;

/// The divertor's pressure past which the panel cautions, in pascals.
///
/// **Why this value.** The top of the range Parisi et al. (2024), arXiv:2410.05238, §IV, give.
///
/// **Used by.** [`choked`](crate::projects::fluids::reactor::choked).
///
/// **If you change it.** Only the words come sooner or later.
pub const REACTOR_PRESSURE_CAUTION_PA: f64 = 10.0;

/// The divertor's two plates, the inner first: each from its lower end up, `(R, Z)` in ITER's metres.
///
/// **Why this value.** Chosen, as the whole divertor is: its form is ITER's (two plates and a dome between
/// them), its place where the plasma's legs come down. `tools/blender/reactor.py` models the same, and a test
/// holds the two together.
///
/// **Used by.** [`reactor_flow`](crate::projects::fluids::reactor_flow).
///
/// **If you change it.** Change the model too.
pub const REACTOR_PLATES: [((f64, f64), (f64, f64)); 2] = [
    ((4.90, -4.97), (4.22, -4.22)),
    ((5.55, -4.97), (6.45, -4.15)),
];

/// The top of the dome between them.
///
/// **Why this value.** As [`REACTOR_PLATES`].
///
/// **Used by.** As [`REACTOR_PLATES`]: which side a leg came down.
///
/// **If you change it.** Change the model too.
pub const REACTOR_DOME_M: (f64, f64) = (5.22, -4.45);

/// The gaps between the dome's foot and the plates', inner and outer, where gas goes down.
///
/// **Why this value.** As [`REACTOR_PLATES`].
///
/// **Used by.** As [`REACTOR_PLATES`].
///
/// **If you change it.** Gas is drawn through what is there instead.
pub const REACTOR_GAPS_M: [(f64, f64); 2] = [(4.97, -5.04), (5.47, -5.04)];

/// Just over those gaps, inner and outer: where gas gathers between the plates and the dome.
///
/// **Why this value.** As [`REACTOR_PLATES`].
///
/// **Used by.** As [`REACTOR_PLATES`].
///
/// **If you change it.** As [`REACTOR_GAPS_M`].
pub const REACTOR_LIPS_M: [(f64, f64); 2] = [(4.98, -4.92), (5.48, -4.92)];

/// The room under the outer plates where gas goes round the ring to a duct, `(R, Z)` at its middle.
///
/// **Why this value.** As [`REACTOR_PLATES`]: some `30 cm` high there, between the plates' backs and the vessel's wall.
///
/// **Used by.** As [`REACTOR_PLATES`].
///
/// **If you change it.** As [`REACTOR_GAPS_M`].
pub const REACTOR_PLENUM_M: (f64, f64) = (5.95, -5.01);

/// Where it leaves that room for the duct, `(R, Z)` in ITER's metres: a little over the duct's mouth.
///
/// **Why this value.** Chosen: it comes at the mouth from above, and so does not turn sharply down into it.
///
/// **Used by.** As [`REACTOR_PLATES`].
///
/// **If you change it.** As [`REACTOR_GAPS_M`].
pub const REACTOR_THROAT_M: (f64, f64) = (6.2, -4.92);

/// How far off a plate gas is before it goes on, in metres in ITER.
///
/// **Why this value.** Chosen: clear of the plate, and close to it.
///
/// **Used by.** As [`REACTOR_PLATES`].
///
/// **If you change it.** Less, and it is drawn grazing through the plate.
pub const REACTOR_OFF_PLATE_M: f64 = 0.06;

/// The way from the vessel's wall under the divertor into a pump, down the middle of its duct.
///
/// **Why this value.** Chosen: square through both the vessel's shells, then out between the coils at the divertor's level, where ITER has its pumps
/// (*Design Requirements and Guidelines, Level 2*, 2001, §9.2.2,
/// <https://www.fusion.qst.go.jp/ITER/FDR/DRG2/DRG2_09_Vacuumpump&fuel.pdf>, read 2026-12-26).
///
/// **Used by.** As [`REACTOR_PLATES`].
///
/// **If you change it.** Change the model too.
pub const REACTOR_DUCT_M: [(f64, f64); 7] = [
    (6.36, -4.99),
    (6.52, -5.27),
    (6.72, -5.49),
    (7.0, -5.6),
    (8.3, -5.6),
    (12.3, -5.6),
    (13.6, -5.6),
];

/// Where round the ring the pumps are, in degrees.
///
/// **Why this value.** Six, as [`REACTOR_PUMP_M3_S`]'s, each between two coils, and two beside the opening.
///
/// **Used by.** As [`REACTOR_PLATES`].
///
/// **If you change it.** Change the model too. Its angles run the other way: keep them in pairs.
pub const REACTOR_PUMPS_DEG: [f64; 6] = [60.0, 100.0, 140.0, 220.0, 260.0, 300.0];

/// Half the opening the machine is cut open by, in degrees about where the camera looks in from.
///
/// **Why this value.** Chosen: wide enough to look in, and no wider. `CUT_DEG` in `tools/blender/reactor.py`, halved.
///
/// **Used by.** [`Path::is_seen`](crate::projects::fluids::reactor_flow::Path::is_seen) and the coloured cut
/// through the plasma.
///
/// **If you change it.** Change the model too.
pub const REACTOR_HALF_CUT_DEG: f64 = 50.0;

/// How far on round the ring a pump must be for what comes off a plate to go to it, in degrees.
///
/// **Why this value.** Chosen: room for a streak to bend out into the duct. A nearer pump is passed by.
///
/// **Used by.** As [`REACTOR_PLATES`].
///
/// **If you change it.** Less, and some turn sharply. Nothing is worked out from it but the picture.
pub const REACTOR_PUMP_AHEAD_DEG: f64 = 20.0;

/// Where the pellets' guide tube ends, `(R, Z)` in ITER's metres; the way they leave it (of length 1); and
/// where round the ring, in degrees.
///
/// **Why this value.** On the inner side, as ITER's (the same document, §9.2.4). The height and the angle are
/// chosen, and the place is beside the opening, to be seen.
///
/// **Used by.** [`pellet_track`](crate::projects::fluids::reactor_flow::pellet_track).
///
/// **If you change it.** Change the model too.
pub const REACTOR_TUBE_MOUTH_M: (f64, f64) = (4.06, 1.0);

/// The way pellets leave the tube. See [`REACTOR_TUBE_MOUTH_M`].
///
/// **Why this value.** Outwards and a little down, to the plasma's middle.
///
/// **Used by.** As [`REACTOR_TUBE_MOUTH_M`].
///
/// **If you change it.** Keep its length 1.
pub const REACTOR_TUBE_HEADING: (f64, f64) = (0.96, -0.28);

/// Where round the ring the tube is, in degrees. See [`REACTOR_TUBE_MOUTH_M`].
///
/// **Why this value.** Between the opening's face and the first of the wall's blocks.
///
/// **Used by.** As [`REACTOR_TUBE_MOUTH_M`].
///
/// **If you change it.** Change the model too, where it has the other sign.
pub const REACTOR_TUBE_DEG: f64 = -52.0;

/// How fast a pellet flies, in metres a second.
///
/// **Why this value.** US ITER's, as [`REACTOR_ITER_FUEL`]: faster, one breaks in the tube's bends.
///
/// **Used by.** As [`REACTOR_TUBE_MOUTH_M`].
///
/// **If you change it.** Faster gets further in.
pub const REACTOR_PELLET_M_S: f64 = 300.0;

/// The steps its boiling is worked out by, in metres in ITER.
///
/// **Why this value.** A hundred or so before it is gone.
///
/// **Used by.** As [`REACTOR_TUBE_MOUTH_M`].
///
/// **If you change it.** Finer costs more a pellet.
pub const REACTOR_PELLET_STEP_M: f64 = 2.0e-3;

/// How fast a pellet is drawn, in metres a second in ITER.
///
/// **Why this value.** Chosen: some two hundred times slower than it flies, or it would not be seen.
///
/// **Used by.** `render::reactor`.
///
/// **If you change it.** Only the look.
pub const REACTOR_PELLET_DRAWN_M_S: f64 = 1.5;

/// How fast what leaves the plasma is drawn, in metres a second in ITER.
///
/// **Why this value.** Chosen: down to the plates in some seconds. The real ions take under a thousandth.
///
/// **Used by.** `render::reactor`.
///
/// **If you change it.** Only the look.
pub const REACTOR_STREAK_M_S: f64 = 12.0;

/// How much slower gas is drawn than what is still plasma.
///
/// **Why this value.** Chosen, to be seen. Really it is some fifty times: gas at `0 °C` goes at about `1 km/s`, and plasma leaves at
/// its speed of sound, tens of kilometres a second.
///
/// **Used by.** [`Path`](crate::projects::fluids::reactor_flow::Path).
///
/// **If you change it.** Only the look: more, and the streaks crowd in the ducts.
pub const REACTOR_GAS_SLOWER: f64 = 4.0;

/// ITER's water in its blanket: `°C` as it goes in, and its pressure in pascals.
///
/// **Why this value.** ITER's *Design Requirements and Guidelines, Level 2* (2001), table 14-1, deuterium and tritium, during a pulse.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** The wall behind it follows.
pub const REACTOR_BLANKET_WATER: (f64, f64) = (100.0, 3.0e6);

/// The same in its divertor.
///
/// **Why this value.** As [`REACTOR_BLANKET_WATER`].
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** The plates over it follow.
pub const REACTOR_DIVERTOR_WATER: (f64, f64) = (100.0, 4.2e6);

/// The same in its vessel.
///
/// **Why this value.** As [`REACTOR_BLANKET_WATER`].
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Only what the panel says.
pub const REACTOR_VESSEL_WATER: (f64, f64) = (100.0, 1.1e6);

/// The heat the blanket's and the divertor's water was designed to take, in watts.
///
/// **Why this value.** As [`REACTOR_BLANKET_WATER`]: `690` and `202 MW`.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** More, and the water comes out cooler.
pub const REACTOR_WATER_LOADS_W: (f64, f64) = (690.0e6, 202.0e6);

/// How much that heat warms the water on its way through.
///
/// **Why this value.** The same table's second note: "~ 50 °C".
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** The water, and what is over it, is hotter by half of it.
pub const REACTOR_WATER_RISE_C: f64 = 50.0;

/// The temperature of ITER's coils, in kelvin.
///
/// **Why this value.** ITER's *Design Requirements and Guidelines, Level 2* (2001), §2.1: cooled with helium "at about 4.5K".
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Only what the panel says.
pub const REACTOR_ITER_COIL_K: f64 = 4.5;

/// The most field in ITER's poloidal coils and in its solenoid, in tesla.
///
/// **Why this value.** ITER's *Design Requirements and Guidelines, Level 2* (2001), §2.1: "about 6 T"; and the middle of the `12` to `13.5 T` it gives the solenoid and the
/// toroidal coils together.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** The pressure goes as its square.
pub const REACTOR_ITER_COILS_T: (f64, f64) = (6.0, 12.75);

/// The temperature of SPARC's coils, in kelvin.
///
/// **Why this value.** Its prototype's, which reached `20 T` at it in 2021 (<https://en.wikipedia.org/wiki/SPARC_(tokamak)>, read
/// 2026-12-26). Taken for all three kinds.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Only what the panel says.
pub const REACTOR_SPARC_COIL_K: f64 = 20.0;

/// Where the toroidal coils' inner leg ends towards the plasma, in metres in ITER: where its field is most.
///
/// **Why this value.** The modelled coil's.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Change the model too.
pub const REACTOR_COIL_FACE_M: f64 = 3.12;

/// The share of what crosses the plasma's edge that is radiated before it gets to the plates.
///
/// **Why this value.** SPARC's baseline (A. Q. Kuang et al. (2020), J. Plasma Phys. 86, 865860505, from a summary of its text).
/// Used for ITER too.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** More spares the plates.
pub const REACTOR_LEGS_RADIATE: f64 = 0.5;

/// How wide a strip of each plate the heat falls on in ITER, in metres.
///
/// **Why this value.** Chosen: at `500 MW` it brings the plates to some `10 MW/m²`, what they are designed for (ITER's *Design Requirements and Guidelines, Level 2* (2001), §6.2.1). So
/// that figure is no prediction, but how it moves with the power is.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Narrower is hotter.
pub const REACTOR_WETTED_M: f64 = 0.095;

/// How wide a strip SPARC sweeps its heat over, in metres.
///
/// **Why this value.** Between its `0.3 m` on the inner plate and `0.4 m` on the outer: as [`REACTOR_LEGS_RADIATE`].
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Narrower is hotter.
pub const REACTOR_SWEPT_M: f64 = 0.35;

/// How hot SPARC's tiles are when a shot begins, in `°C`.
///
/// **Why this value.** Chosen, none having been found.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** They are as much hotter throughout.
pub const REACTOR_TILES_START_C: f64 = 100.0;

/// The heat past which the banner warns for the divertor's plates, in watts a square metre.
///
/// **Why this value.** ITER's *Design Requirements and Guidelines, Level 2* (2001), §6.2.1: they are to bear it for under ten seconds.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Only the words come sooner or later.
pub const REACTOR_TARGET_MOST_W_M2: f64 = 20.0e6;

/// How much harder than as designed the toroidal coils may be pushed before their steel yields.
///
/// **Why this value.** ITER's: the steel of its coils' most stressed part is to yield at no less than `1000 MPa` (N. Mitchell, "Large
/// Magnet Structures for Fusion Technology: Lessons from ITER", arXiv:2608.27230, §3, by its figure 11; read 2026-12-27), and is under
/// about [`REACTOR_ITER_COIL_PA`] as run. SPARC's is not known, and is taken to be the same.
///
/// **Used by.** [`criticals`](crate::projects::fluids::reactor_parts::criticals).
///
/// **If you change it.** The coils are said to fail at a field its square root times the design's: at `1.5`, `6.5 T` in ITER.
pub const REACTOR_COIL_MARGIN: f64 = 1.5;

/// The most static stress in ITER's toroidal coils' steel at its design field, in pascals.
///
/// **Why this value.** Second-hand: "about 667 MPa", by a search engine's extract of "Cryogenic Structural Materials of the ITER
/// Toroidal Field Coil Structure" (Iguchi and others, OECD-NEA SMINS-4 workshop); the paper itself could not be opened.
///
/// **Used by.** As [`REACTOR_COIL_MARGIN`]: what the banner says it has come to, as the field's square.
///
/// **If you change it.** Only the words: when they come is the margin's.
pub const REACTOR_ITER_COIL_PA: f64 = 667.0e6;

/// Where tungsten melts, in `°C`.
///
/// **Why this value.** <https://en.wikipedia.org/wiki/Tungsten>, infobox, read 2026-12-26.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Only when the panel says so.
pub const REACTOR_TUNGSTEN_MELTS_C: f64 = 3422.0;

/// The cut drawn in the panel: how far out it goes and how far up and down, in metres in ITER.
///
/// **Why this value.** The machine, but for its pumps' far ends.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** A larger one is drawn smaller.
pub const REACTOR_CUT_M: (f64, f64) = (13.0, 8.8);

/// How large a square of it is, in metres in ITER.
///
/// **Why this value.** Smaller than the vessel's shells are thick (`6 cm`).
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Each is coloured several times a second: the work goes as its inverse square.
pub const REACTOR_CUT_CELL_M: f64 = 0.04;

/// Where the model is cut, in degrees round it, and what of it is kept from there: `coils`, one material, or all if
/// it is empty. Later ones cover earlier ones.
///
/// **Why this value.** A toroidal coil's middle; beside a pump's middle, off the gap between two cassettes; the pellets' tube; a
/// gas pipe.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Miss one and it is not in the panel.
pub const REACTOR_CUT_DEG: [(f64, &str); 4] = [
    (150.0, "coils"),
    (141.0, ""),
    (52.0, "guide_tube"),
    (55.0, "guide_tube"),
];

/// What of the model's tungsten is lower than this is the divertor, and higher the blanket, in metres in ITER.
///
/// **Why this value.** Between the two, as modelled.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Change the model too.
pub const REACTOR_DIVERTOR_TOP_M: f64 = -3.9;

/// How far out the solenoid and what holds it go, in metres in ITER.
///
/// **Why this value.** As modelled: the toroidal coils begin at `2.3`.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Change the model too.
pub const REACTOR_SOLENOID_OUT_M: f64 = 2.2;

/// A shell that goes further out than this is not a toroidal coil, in metres in ITER.
///
/// **Why this value.** They end at `11.2`, and the poloidal rings and the ports beyond.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Change the model too.
pub const REACTOR_RINGS_FROM_M: f64 = 11.5;

/// What the divertor's faces look on, `(R, Z)` in metres in ITER.
///
/// **Why this value.** Just over the X-point.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Other sides of it are taken for its face.
pub const REACTOR_FACED_M: (f64, f64) = (5.25, -3.4);

/// How deep a face is drawn, in the cut's squares.
///
/// **Why this value.** Chosen, to be seen: `12 cm`, where the armour is one.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Only the look.
pub const REACTOR_FACE_CELLS: usize = 3;

/// How wide a leg's heat is drawn on its plate, in metres in ITER.
///
/// **Why this value.** Chosen, to be seen.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Only the look.
pub const REACTOR_STRIKE_DRAWN_M: f64 = 0.18;

/// How long its streaks are, in metres in ITER; and a pellet's.
///
/// **Why this value.** Chosen, to be seen.
///
/// **Used by.** `render::reactor`.
///
/// **If you change it.** Only the look.
pub const REACTOR_STREAK_LONG_M: (f64, f64) = (0.9, 0.12);

/// Segments in a streak.
///
/// **Why this value.** Enough to bend round the ring.
///
/// **Used by.** [`reactor_flow`](crate::projects::fluids::reactor_flow).
///
/// **If you change it.** Each is written every frame.
pub const REACTOR_STREAK_PIECES: usize = 6;

/// Ways out of the plasma worked out for streaks to follow.
///
/// **Why this value.** Too many to see they are ways.
///
/// **Used by.** [`exhaust_paths`](crate::projects::fluids::reactor_flow::exhaust_paths).
///
/// **If you change it.** The time to work out a field goes with it.
pub const REACTOR_EXHAUST_WAYS: usize = 32;

/// How far past the plasma's edge they start: normalised flux, nearest and furthest.
///
/// **Why this value.** Chosen: within a few centimetres in ITER. The real layer is thinner.
///
/// **Used by.** As [`REACTOR_EXHAUST_WAYS`].
///
/// **If you change it.** Nearer `1` they wind on and on by the X-point; further out, they miss the plates.
pub const REACTOR_OPEN_LEVELS: (f64, f64) = (1.004, 1.03);

/// The step an open field line is followed by, over the machine's radius.
///
/// **Why this value.** `6 cm` in ITER.
///
/// **Used by.** As [`REACTOR_EXHAUST_WAYS`].
///
/// **If you change it.** Coarser overshoots the plates by as much.
pub const REACTOR_OPEN_LINE_STEP: f64 = 0.01;

/// The most of them.
///
/// **Why this value.** Twice what the longest takes.
///
/// **Used by.** As [`REACTOR_EXHAUST_WAYS`].
///
/// **If you change it.** Fewer lose the lines nearest the edge.
pub const REACTOR_OPEN_LINE_MOST: usize = 5000;

/// One point of an open field line in this many is kept.
///
/// **Why this value.** One every quarter of a metre in ITER.
///
/// **Used by.** As [`REACTOR_EXHAUST_WAYS`].
///
/// **If you change it.** Fewer show corners.
pub const REACTOR_OPEN_LINE_KEEP: usize = 4;

/// Points on the gas's way under the divertor round to a pump.
///
/// **Why this value.** Smooth over a third of the ring, the most there is between two pumps.
///
/// **Used by.** As [`REACTOR_EXHAUST_WAYS`].
///
/// **If you change it.** Fewer show corners.
pub const REACTOR_TURN_POINTS: usize = 48;

/// How many times the corners of that way are rounded, each point taking half its place from its neighbours.
///
/// **Why this value.** Chosen: no bend past `60°`, and still through the gaps beside the dome.
///
/// **Used by.** As [`REACTOR_EXHAUST_WAYS`].
///
/// **If you change it.** More, and it cuts across the plates' feet.
pub const REACTOR_TURN_ROUNDED: usize = 2;

/// Where the gas valves at the top open, `(R, Z)` in ITER's metres.
///
/// **Why this value.** Chosen, over the plasma: ITER lets gas in at the top, and under the divertor as well
/// (the document of [`REACTOR_DUCT_M`], §9.2.4). Only the first is drawn.
///
/// **Used by.** [`gas_paths`](crate::projects::fluids::reactor_flow::gas_paths).
///
/// **If you change it.** Change the model too.
pub const REACTOR_GAS_MOUTH_M: (f64, f64) = (5.35, 4.3);

/// Where round the ring they are, in degrees.
///
/// **Why this value.** Four, evenly but for the two beside the opening.
///
/// **Used by.** As [`REACTOR_GAS_MOUTH_M`].
///
/// **If you change it.** As [`REACTOR_PUMPS_DEG`].
pub const REACTOR_GAS_VALVES_DEG: [f64; 4] = [55.0, 135.0, 225.0, 305.0];

/// How far over the plasma's top the gas is stopped, over its half-width.
///
/// **Why this value.** Chosen: within the layer what leaves the plasma is in.
///
/// **Used by.** As [`REACTOR_GAS_MOUTH_M`].
///
/// **If you change it.** Further out, no field line there leads to a plate.
pub const REACTOR_GAS_STOPS: f64 = 0.04;

/// The share of the density asked for under which the panel says the plasma has gone.
///
/// **Why this value.** Chosen: little is left to see.
///
/// **Used by.** [`starved`](crate::projects::fluids::reactor::starved).
///
/// **If you change it.** Only the words come sooner or later.
pub const REACTOR_GONE: f64 = 0.02;

/// The most moments the plasma's mass is remembered at.
///
/// **Why this value.** More than the panel's chart is wide, halved.
///
/// **Used by.** [`History`](crate::projects::fluids::reactor::History).
///
/// **If you change it.** Even, so dropping every other halves it.
pub const REACTOR_HISTORY_POINTS: usize = 400;

/// How far apart they are at first, in seconds of the discharge.
///
/// **Why this value.** The first minute and a half before any is dropped, filling included.
///
/// **Used by.** [`History`](crate::projects::fluids::reactor::History).
///
/// **If you change it.** Longer steps show in the filling.
pub const REACTOR_HISTORY_EVERY_S: f64 = 0.25;

/// The average temperature a discharge starts at, in keV.
///
/// **Why this value.** Cold enough to watch it catch: that takes some six seconds in ITER, and its helium
/// most of a minute to gather.
///
/// **Used by.** [`ReactorSettings::default`](crate::projects::fluids::reactor::ReactorSettings).
///
/// **If you change it.** At `9` it starts burning.
pub const REACTOR_START_KEV: f64 = 2.0;

/// The coldest the plasma is let become, in keV.
///
/// **Why this value.** With the heating off a real plasma is still warmed by its own current, which is
/// what keeps it warmer than this. This is for one with next to nothing left in it.
///
/// **Used by.** [`Burn::advance`](crate::projects::fluids::reactor::Burn::advance).
///
/// **If you change it.** Below about `0.01` the ions drawn barely move.
pub const REACTOR_COLDEST_KEV: f64 = 0.1;

/// The longest step the discharge's temperature is moved by, in seconds.
///
/// **Why this value.** A thirtieth of the time SPARC's heat is held, the shortest of the two.
///
/// **Used by.** [`Burn::advance`](crate::projects::fluids::reactor::Burn::advance).
///
/// **If you change it.** Shorter costs more each frame.
pub const REACTOR_DISCHARGE_STEP_S: f64 = 0.02;

/// The fusion power at which every reaction asked for is drawn, in watts.
///
/// **Why this value.** Twice ITER's aim, so its burn draws half of them and there is room above.
///
/// **Used by.** `render::reactor`, which draws a share of
/// [`ReactorSettings::reactions`](crate::projects::fluids::reactor::ReactorSettings::reactions).
///
/// **If you change it.** Lower draws more at the same power.
pub const REACTOR_FULL_POWER_W: f64 = 1.0e9;

/// How long a helium nucleus or a neutron is followed, in seconds.
///
/// **Why this value.** Three or so turns round ITER. A real one takes most of a second to give its energy
/// to the plasma, a hundred thousand times longer: too long to watch.
///
/// **Used by.** `render::reactor`.
///
/// **If you change it.** Longer, and new ones come more seldom for as many drawn.
pub const REACTOR_PRODUCT_LIFE_S: f64 = 1.0e-5;

/// Fuel ions followed.
///
/// **Why this value.** Enough to fill the ring evenly. At the speed measured on an RTX 4070 SUPER (`compute`'s
/// README), `64` steps of them take about `1.5 ms`.
///
/// **Used by.** [`ReactorSettings::default`](crate::projects::fluids::reactor::ReactorSettings).
///
/// **If you change it.** Each is drawn fainter the more there are.
pub const REACTOR_FUEL_IONS: u32 = 60_000;

/// Reactions followed at once at [`REACTOR_FULL_POWER_W`].
///
/// **Why this value.** At ITER's burn some `250` helium nuclei, few enough to follow one by eye.
///
/// **Used by.** As [`REACTOR_FUEL_IONS`].
///
/// **If you change it.** More hide each other.
pub const REACTOR_REACTIONS: u32 = 500;

/// The ions' steps a frame.
///
/// **Why this value.** `50 ns` a frame in ITER: a helium nucleus goes round in a second or two.
///
/// **Used by.** As [`REACTOR_FUEL_IONS`].
///
/// **If you change it.** The ions' slow motion goes with it.
pub const REACTOR_STEPS_PER_FRAME: u32 = 64;

/// How far the field is worked out beyond the plasma, over its half-width.
///
/// **Why this value.** Half a metre in ITER, inside its blanket: where its neutrons should stop.
///
/// **Used by.** [`hold`](crate::projects::fluids::reactor::hold).
///
/// **If you change it.** Neutrons are drawn as far.
pub const REACTOR_MARGIN: f64 = 0.25;

/// Places the ions may be born at.
///
/// **Why this value.** Too many to see one twice.
///
/// **Used by.** [`hold`](crate::projects::fluids::reactor::hold).
///
/// **If you change it.** Little.
pub const REACTOR_BIRTHS: usize = 8192;

/// The surfaces field lines are drawn on (the share of the flux inside), and how many on each.
///
/// **Why this value.** One near the edge and one deep in, for the difference in their twist.
///
/// **Used by.** [`hold`](crate::projects::fluids::reactor::hold).
///
/// **If you change it.** More lines hide what is inside.
pub const REACTOR_FIELD_LINES: [(f64, usize); 2] = [(0.25, 4), (0.97, 12)];

/// Points along a field line.
///
/// **Why this value.** One every `13 cm` in ITER: smooth.
///
/// **Used by.** As [`REACTOR_FIELD_LINES`].
///
/// **If you change it.** Fewer show corners.
pub const REACTOR_LINE_POINTS: usize = 400;

/// Surfaces of the plasma worked out for drawing, from the axis to the edge.
///
/// **Why this value.** The coloured cut is smooth with them.
///
/// **Used by.** [`hold`](crate::projects::fluids::reactor::hold).
///
/// **If you change it.** `REACTOR_GLOW` in `render::constants` counts them.
pub const REACTOR_SURFACES: usize = 24;

/// Points round each.
///
/// **Why this value.** One every `15 cm` round ITER's edge.
///
/// **Used by.** As [`REACTOR_SURFACES`].
///
/// **If you change it.** Fewer show corners.
pub const REACTOR_SURFACE_POINTS: usize = 128;

/// How far a field line is followed, in times round the ring at its middle.
///
/// **Why this value.** Some way past once, for its climb round the cross-section to show.
///
/// **Used by.** As [`REACTOR_FIELD_LINES`].
///
/// **If you change it.** Longer lines fill the surface.
pub const REACTOR_LINE_TURNS: f64 = 1.35;

/// The normalised beta past which the banner warns.
///
/// **Why this value.** Troyon's limit, about `3`: see
/// [`Tokamak::normalised_beta`](crate::physics_utils::plasma::machine::Tokamak::normalised_beta).
///
/// **Used by.** [`limits_passed`](crate::projects::fluids::reactor::limits_passed).
///
/// **If you change it.** The warning moves, and with it where the plasma disrupts.
pub const REACTOR_BETA_CAUTION: f64 = 3.0;

/// The edge's safety factor under which it warns.
///
/// **Why this value.** The rule that a plasma's edge must wind at least twice round the ring for once
/// round the cross-section. No source was read for it; it is common to every account of tokamaks.
///
/// **Used by.** [`limits_passed`](crate::projects::fluids::reactor::limits_passed).
///
/// **If you change it.** As [`REACTOR_BETA_CAUTION`].
pub const REACTOR_Q_CAUTION: f64 = 2.0;

/// The free-fly camera's speed round the reactor, in metres per second.
///
/// **Why this value.** Across the machine in about three seconds.
///
/// **Used by.** [`ReactorSettings::default`](crate::projects::fluids::reactor::ReactorSettings).
///
/// **If you change it.** The shift key still multiplies it.
pub const REACTOR_CAMERA_SPEED_M_S: f32 = 6.0;
