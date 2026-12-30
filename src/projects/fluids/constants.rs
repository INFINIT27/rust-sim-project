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

use crate::physics_utils::plasma::cage::{Holding, Ports};
use crate::physics_utils::plasma::coils::CoilDesign;
use crate::physics_utils::plasma::constants::{
    ALPHA, DEUTERON, ITER, LONG_LEG, ROUTE_SALT, SHORT_LEG, TRITON,
};
use crate::physics_utils::plasma::instabilities::Core;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::particles::{Impurities, Torque};
use crate::physics_utils::plasma::plant::Plant;
use crate::physics_utils::plasma::power::{Discharge, Mode};
use crate::physics_utils::plasma::superconductor::Cable;
use crate::physics_utils::plasma::twisters::Mains;
use crate::projects::fluids::reactor::{Cooling, Drives};
use crate::projects::fluids::reactor_compare::Figures;
use crate::projects::fluids::reactor_design::{Coils, Margins};
use crate::projects::fluids::reactor_flow::Divertor;
use crate::projects::fluids::reactor_frame::{Held, Strut};
use crate::projects::fluids::stellarator_parts::Fitting;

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

/// What heats ITER from outside, in the order it is turned on: megawatts, and how well it drives current, in `10²⁰ A/(W m²)`.
///
/// **Why this value.** Beams, electron cyclotron waves and ion cyclotron waves of `33`, `20` and `20 MW`: V. Parail et al.,
/// "Self-consistent simulation of plasma scenarios for ITER using a combination of 1.5D transport codes and free boundary equilibrium
/// codes", arXiv:1310.8437, §6 (read 2026-12-27); together the `73 MW` of Creely et al. (2020), Table 1. The beams' `0.3` is from C. E. Kessel, R. V. Budny and
/// K. Indireshkumar, "Simulation and Analysis of the Hybrid Operating Mode in ITER", PPPL-4101 (2005), §I
/// (<https://bp-pub.pppl.gov/pub_report//2005/PPPL-4101.pdf>, read the same day); Parail et al.'s drive about half as much again. The
/// electron cyclotron waves' is worked back from the `0.74 MA` they drive in Parail et al.'s hybrid scenario, at `0.8` of Greenwald's
/// density, taken to be along a line. The ion cyclotron waves are taken to drive none.
///
/// **Used by.** [`ReactorMachine::drivers`](crate::projects::fluids::reactor::ReactorMachine::drivers). All of it is put in at full current until the plasma is
/// in H-mode.
///
/// **If you change it.** Better at driving, and the coils' flux lasts longer. Too little power, and it stays in L-mode.
pub const REACTOR_ITER_DRIVERS: &[(f64, Drives)] = &[
    (33.0, Drives::Known(0.3)),
    (20.0, Drives::Known(0.175)),
    (20.0, Drives::Known(0.0)),
];

/// The same with lower hybrid waves added, which ITER is not built with.
///
/// **Why this value.** `15 MW`: what Parail et al., as [`REACTOR_ITER_DRIVERS`], add for a steady state. How well they drive is worked back from the
/// `0.7 MA` they drive there, at `0.8` of Greenwald's density for `10 MA`.
///
/// **Used by.** As [`REACTOR_ITER_DRIVERS`].
///
/// **If you change it.** As [`REACTOR_ITER_DRIVERS`].
pub const REACTOR_ITER_MORE_DRIVERS: &[(f64, Drives)] = &[
    (33.0, Drives::Known(0.3)),
    (20.0, Drives::Known(0.175)),
    (15.0, Drives::Known(0.18)),
    (20.0, Drives::Known(0.0)),
];

/// SPARC's: ion cyclotron waves, and nothing that drives current.
///
/// **Why this value.** Creely et al. (2020), doi:10.1017/S0022377820001257, Table 1.
///
/// **Used by.** As [`REACTOR_ITER_DRIVERS`].
///
/// **If you change it.** As [`REACTOR_ITER_DRIVERS`].
pub const REACTOR_SPARC_DRIVERS: &[(f64, Drives)] = &[(25.0, Drives::Known(0.0))];

/// The same with lower hybrid waves added, which SPARC is not built with.
///
/// **Why this value.** ARC's, the power plant designed after it: `25 MW` at `0.4`, as its current drive code has them: Sorbom et al. (2015),
/// arXiv:1409.3540, abstract and §3.3. That they would do as well in SPARC is **assumed**.
///
/// **Used by.** As [`REACTOR_ITER_DRIVERS`].
///
/// **If you change it.** As [`REACTOR_ITER_DRIVERS`].
pub const REACTOR_SPARC_MORE_DRIVERS: &[(f64, Drives)] =
    &[(25.0, Drives::Known(0.4)), (25.0, Drives::Known(0.0))];

/// ITER run for a long pulse, and for as long as it can be: current (`MA`), how well its plasma holds its heat, over the usual, density (`10²⁰`
/// electrons per cubic metre) and heating (`MW`).
///
/// **Why this value.** Parail et al., as [`REACTOR_ITER_DRIVERS`], Table 3 and §6: their hybrid scenario (`12 MA`, `1.3`, `73 MW`) and their steady state
/// without a barrier inside (`10 MA`, `1.35`, `88 MW`). That a plasma holds its heat so much better at less current is seen in today's
/// machines and **assumed** of ITER, by them too. The densities are **chosen**, under their `0.8` of Greenwald's: at that density this model gives the first its `Q` of
/// `7.6` to their `7.8`, and thinner keeps the pressure clear of where the protection acts, drives more current and asks less of the cooling.
///
/// **Used by.** [`ReactorMachine::run_in`](crate::projects::fluids::reactor::ReactorMachine::run_in).
///
/// **If you change it.** At the usual confinement they fuse far less, and their pulses are shorter.
pub const REACTOR_ITER_LONG_RUNS: [[f64; 4]; 2] =
    [[12.0, 1.3, 0.55, 73.0], [10.0, 1.35, 0.5, 88.0]];

/// SPARC's.
///
/// **Why this value.** **Chosen**, none being published: about the shares of its full current that ITER's are of its own, held as well, at the
/// power its added waves have.
///
/// **Used by.** As [`REACTOR_ITER_LONG_RUNS`].
///
/// **If you change it.** As [`REACTOR_ITER_LONG_RUNS`].
pub const REACTOR_SPARC_LONG_RUNS: [[f64; 4]; 2] = [[7.0, 1.3, 2.0, 25.0], [5.5, 1.3, 1.8, 25.0]];

/// The plant that carries ITER's heat away.
///
/// **Why this value.** G. Dell'Orco et al. (2008), "The Heat Rejection System of the ITER Reactor", AIChE Annual Meeting, paper P138182
/// (<https://skoge.folk.ntnu.no/prost/proceedings/aiche-2008/data/papers/P138182.pdf>, read 2026-12-27), text and Table I. Its towers release up to
/// `450 MW`; what comes over that warms a basin of `20 000 m³`. The heat to be carried away is `1270 MW` in the reference pulse, taken to be the one
/// of `500 MW` of fusion, and `900 MW` at `350 MW`: a line through the two. How much the basin takes is **worked out**: what is over in `3000 s` at
/// `900 MW`, which the plant was checked for, and which warms that water by `16 °C`. So it is the least it takes. The design has changed since. SPARC's was not found.
///
/// **Used by.** [`ReactorSettings::cooling_plant`](crate::projects::fluids::reactor::ReactorSettings::cooling_plant).
///
/// **If you change it.** Bigger towers, and a long pulse can be at more power; at `1112 MW` ITER's long run never fills the basin.
pub const REACTOR_ITER_COOLING: Cooling = Cooling {
    towers_w: 450.0e6,
    holds_j: (900.0e6 - 450.0e6) * 3000.0,
    idle_w: 1270.0e6 - 500.0e6 * (1270.0 - 900.0) / (500.0 - 350.0),
    each_w: (1270.0 - 900.0) / (500.0 - 350.0),
};

/// How much bigger ITER's cooling towers are for its long runs, over those it is built with.
///
/// **Why this value.** **Chosen**: the least, to a half, that carries all the heat of each as it comes, by [`REACTOR_ITER_COOLING`]: some `1110 MW` and `870 MW`.
///
/// **Used by.** [`ReactorMachine::run_in`](crate::projects::fluids::reactor::ReactorMachine::run_in).
///
/// **If you change it.** At `1` the basin is full in some half an hour of the first and an hour of the second, and the protection turns them down.
pub const REACTOR_ITER_LONG_COOLING: [f64; 2] = [2.5, 2.0];

/// The share of the power that can be cooled for ever, or of a pressure's own limit, that the protection turns the plasma down to.
///
/// **Why this value.** Chosen: enough under each that the basin empties again, and that the pressure stays short of [`REACTOR_HOLDS_AT`].
///
/// **Used by.** [`Protection::ease`](crate::projects::fluids::protection::Protection::ease).
///
/// **If you change it.** Lower, and it loses more power to be safe.
pub const REACTOR_TURNS_DOWN_TO: f64 = 0.85;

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
    pushed_a_m2: 0.0,
    temperature_peaking: 2.5,
    density_peaking: 1.33,
    fuel_peaking: 1.23,
    radiation_factor: 2.25,
    confinement_factor: 1.0,
    mode: Mode::High,
    core: Core {
        mixed: 0.0,
        flattened: 0.0,
    },
};

/// Seconds between two crashes of the core, and how far out over the edge's radius one cools the plasma and does not warm it, in
/// ITER as it is run.
///
/// **Why this value.** `40 s` and `0.48`: what I. T. Chapman et al. (2013), "Power requirements for electron cyclotron current drive and ion
/// cyclotron resonance heating for sawtooth control in ITER", arXiv:1306.4569, take for one left to itself (§§4 and 5; read
/// 2026-12-27). Transport codes give `20` to `50 s` (their §2), and their model without its adjusted number `200`; for the place
/// they have `0.33` to `0.45` elsewhere, and "mid-radius". Theirs is where the safety factor is one, taken here for where a crash
/// neither cools nor warms.
///
/// **Used by.** [`ReactorMachine::sawteeth`](crate::projects::fluids::reactor::ReactorMachine::sawteeth).
///
/// **If you change it.** Farther out, and each crash costs more fusion.
pub const REACTOR_ITER_SAWTEETH: (f64, f64) = (40.0, 0.48);

/// The same of SPARC.
///
/// **Why this value.** About `1 s` and `0.5`: P. Rodriguez-Fernandez et al. (2020), J. Plasma Phys. 86, 865860503, §3, by a model whose
/// timing they call "highly uncertain" (read 2026-12-27).
///
/// **Used by.** As [`REACTOR_ITER_SAWTEETH`].
///
/// **If you change it.** As [`REACTOR_ITER_SAWTEETH`].
pub const REACTOR_SPARC_SAWTEETH: (f64, f64) = (1.0, 0.5);

/// The heat a burst of the edge may take from ITER's plasma, in joules, and how much of it then falls on a square metre of the
/// divertor.
///
/// **Why this value.** `0.66 MJ` and `0.5 MJ/m²`: over that, repeated, the tungsten does not last. P. T. Lang et al. (2013), "ELM control strategies
/// and tools: status and potential for ITER", §1, <https://pure.mpg.de/rest/items/item_2144947/component/file_2144946/content>;
/// two or three times as much melts it in places (read 2026-12-27). One left to itself would take some `20 MJ` by theirs.
///
/// **Used by.** [`burst_j_m2`](crate::projects::fluids::reactor_parts::burst_j_m2), and
/// [`ReactorMachine::controlled_j`](crate::projects::fluids::reactor::ReactorMachine::controlled_j).
///
/// **If you change it.** Controlled bursts are as much bigger, and rarer.
pub const REACTOR_BURST_BEARS: (f64, f64) = (0.66e6, 0.5e6);

/// How long a burst's heat takes to fall on the divertor, in seconds.
///
/// **Why this value.** About `500 µs` for ITER: A. Kirk (2015), arXiv:1503.08981, §3 (read 2026-12-27). SPARC's is taken to be as long.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Quicker, and the plates get hotter, as one over its root.
pub const REACTOR_BURST_LASTS_S: f64 = 5.0e-4;

/// How much the core's temperature may change its shape before the cut and the ions follow it: of the way from usual to flat.
///
/// **Why this value.** Chosen: ten steps from one crash to the next.
///
/// **Used by.** `render::reactor`'s `run_reactor_system`.
///
/// **If you change it.** Finer is smoother, and draws the ions' places anew as much oftener.
pub const REACTOR_CORE_FOLLOWS: f64 = 0.1;

/// How long the panel and the banner tell of a burst, in seconds of the plasma's clock.
///
/// **Why this value.** Chosen: longer than ITER's own are apart, so the banner does not blink.
///
/// **Used by.** [`criticals`](crate::projects::fluids::reactor_parts::criticals).
///
/// **If you change it.** Under a second and a half it blinks.
pub const REACTOR_BURST_TOLD_S: f64 = 3.0;

/// How much brighter the plasma's legs shine as a burst comes down them, for one as large as ITER's own, and the seconds that
/// takes to fade to a third.
///
/// **Why this value.** Chosen: a real one is over in a millisecond, too quick to see.
///
/// **Used by.** [`reactor_glow_system`](crate::render::reactor::reactor_glow_system).
///
/// **If you change it.** Only the look.
pub const REACTOR_BURST_FLASH: (f64, f64) = (4.0, 0.25);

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

/// The share of a limit past which the protection holds fuel or heating back.
///
/// **Why this value.** Chosen: over what either machine comes to as shipped, and short of [`REACTOR_SHUTS_AT`] by more than half a
/// pellet. A. M. Wang et al. (2024), arXiv:2402.09387, Table 1, have a SPARC plasma's current brought down within `0.5` to `0.8` of the density
/// limit (read 2026-12-27), which is stricter.
///
/// **Used by.** [`Protection`](crate::projects::fluids::protection::Protection).
///
/// **If you change it.** Lower, and it gets in the way of an ordinary pulse.
pub const REACTOR_HOLDS_AT: f64 = 0.9;

/// The share of a limit under which the heating held back is let on again.
///
/// **Why this value.** Chosen: enough under [`REACTOR_HOLDS_AT`] that it is not switched to and fro.
///
/// **Used by.** As [`REACTOR_HOLDS_AT`].
///
/// **If you change it.** Nearer to that, and the heating flickers.
pub const REACTOR_EASES_AT: f64 = 0.8;

/// The share of a limit past which the protection shuts the reactor down.
///
/// **Why this value.** Chosen. The one share T. Vu et al. (2020), arXiv:2010.16145, §IV, give is as much, for the energy left to TCV's
/// heating beams, not for a limit of the plasma (read 2026-12-27).
///
/// **Used by.** As [`REACTOR_HOLDS_AT`].
///
/// **If you change it.** Nearer `1`, and the limit may be passed before the current is down.
pub const REACTOR_SHUTS_AT: f64 = 0.95;

/// How long the plasma may be too near a limit, or past it, before the protection acts, in seconds of its own clock.
///
/// **Why this value.** Chosen: half of [`REACTOR_LIMIT_GRACE_S`], so that it is there first, and a slider dragged through a limit and
/// back is still let off.
///
/// **Used by.** As [`REACTOR_HOLDS_AT`].
///
/// **If you change it.** As long as that one or longer, and the plasma is lost before it is mitigated.
pub const REACTOR_ACTS_AFTER_S: f64 = 0.5;

/// How long ITER's current takes to die when its plasma is ended on purpose, in seconds.
///
/// **Why this value.** The middle of the `50` to `150 ms` it is to be kept within: O. Vallhagen et al. (2024), arXiv:2401.14167, §1, who
/// aim at `50` and at `100` (§3.1; read 2026-12-27). Their time is that from `80` to `20%` over `0.6`: for a straight line, all of it.
///
/// **Used by.** [`ReactorMachine::mitigated_s`](crate::projects::fluids::reactor::ReactorMachine::mitigated_s).
///
/// **If you change it.** Shorter, and the vessel is pulled at harder; longer, and the plasma has time to drift into the wall.
pub const REACTOR_ITER_MITIGATED_S: f64 = 0.1;

/// SPARC's.
///
/// **Why this value.** **Chosen** within the `3.2` to `40 ms` it is to be kept within: I. Ekmark et al. (2025), arXiv:2502.19891, §2.3
/// (read 2026-12-27).
///
/// **Used by.** As [`REACTOR_ITER_MITIGATED_S`].
///
/// **If you change it.** As [`REACTOR_ITER_MITIGATED_S`].
pub const REACTOR_SPARC_MITIGATED_S: f64 = 0.01;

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

/// The divertor of ITER, SPARC and our first: ITER's.
///
/// **Why this value.** As [`REACTOR_PLATES`]. The room under the outer plates is gone round for long, as most of the way to a pump is.
///
/// **Used by.** [`Divertor::of`](crate::projects::fluids::reactor_flow::Divertor::of).
///
/// **If you change it.** Change the model too.
pub const REACTOR_SHORT_DIVERTOR: Divertor = Divertor {
    models: ["reactor.obj", "reactor_lid.obj"],
    port_m: 12.85,
    plates: REACTOR_PLATES,
    led_from_m: None,
    ways: [
        &[
            (6, REACTOR_LIPS_M[0]),
            (9, REACTOR_GAPS_M[0]),
            (15, REACTOR_PLENUM_M),
            (32, REACTOR_PLENUM_M),
            (44, REACTOR_THROAT_M),
        ],
        &[
            (6, REACTOR_LIPS_M[1]),
            (9, REACTOR_GAPS_M[1]),
            (15, REACTOR_PLENUM_M),
            (32, REACTOR_PLENUM_M),
            (44, REACTOR_THROAT_M),
        ],
    ],
    duct_m: REACTOR_DUCT_M,
    pumps_deg: REACTOR_PUMPS_DEG,
    valves_deg: REACTOR_GAS_VALVES_DEG,
    tube_deg: REACTOR_TUBE_DEG,
    cassettes: REACTOR_CASSETTES,
};

/// The divertor with a long outer leg, our second and third reactors'.
///
/// **Why this value.** The leg is [`LONG_LEG`], after ARC's; where its plate, its walls and its ducts are is chosen, round that. It does not fit in ITER's shape: the vessel and the coils are drawn `1.6 m` deeper there and `1.1 m` further out, in ITER's
/// metres. `LONG_*` in `tools/blender/reactor.py` models the same, and tests hold the two together. What comes off the inner plate goes under the outer leg's to get to a pump.
///
/// **Used by.** As [`REACTOR_SHORT_DIVERTOR`].
///
/// **If you change it.** Change the model too.
pub const REACTOR_LONG_DIVERTOR: Divertor = Divertor {
    models: ["reactor_long.obj", "reactor_long_lid.obj"],
    port_m: 14.45,
    plates: [REACTOR_PLATES[0], ((6.27, -6.104), (7.12, -5.75))],
    led_from_m: Some(-4.3),
    ways: [
        &[
            (6, (5.03, -4.90)),
            (9, (5.06, -5.06)),
            (14, (5.42, -5.95)),
            (20, (6.50, -6.50)),
            (26, (7.22, -6.14)),
            (32, (7.45, -5.90)),
            (44, (7.38, -5.92)),
        ],
        &[
            (6, (7.16, -5.60)),
            (9, (7.34, -5.62)),
            (15, (7.50, -5.80)),
            (32, (7.50, -5.80)),
            (44, (7.38, -5.92)),
        ],
    ],
    duct_m: [
        (7.42, -6.06),
        (7.58, -6.34),
        (7.78, -6.56),
        (8.06, -6.67),
        (9.36, -6.67),
        (12.3, -6.67),
        (13.6, -6.67),
    ],
    pumps_deg: REACTOR_PUMPS_DEG,
    valves_deg: REACTOR_GAS_VALVES_DEG,
    tube_deg: REACTOR_TUBE_DEG,
    cassettes: REACTOR_CASSETTES,
};

/// The same between twenty-four coils and not eighteen: our fourth's.
///
/// **Why this value.** What goes in and out stands in other gaps, as there are more and narrower ones: every angle but the tube's is a multiple of `15°`, the middle of one. The first coil beside the opening is at `52.5°`, so that the tube goes by on its other side, between it and the opening's face. Two cassettes to a coil, where ITER has three: with its `54` a duct half-way round would go through what carries one. `MORE_*` in `tools/blender/reactor.py` models the same.
///
/// **Used by.** As [`REACTOR_SHORT_DIVERTOR`].
///
/// **If you change it.** Change the model too. A test sees to it that nothing here goes through a coil.
pub const REACTOR_SLIM_DIVERTOR: Divertor = Divertor {
    models: ["reactor_long_24.obj", "reactor_long_24_lid.obj"],
    pumps_deg: [60.0, 105.0, 150.0, 210.0, 255.0, 300.0],
    valves_deg: [60.0, 135.0, 225.0, 300.0],
    tube_deg: -50.2,
    cassettes: 48,
    ..REACTOR_LONG_DIVERTOR
};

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

/// How far along the long leg the bend in it stands, over its length, and the pieces it is drawn in.
///
/// **Why this value.** Chosen: it leaves the plasma as that's own field has it, and bends out a little.
///
/// **Used by.** [`legs_m`](crate::projects::fluids::reactor_flow::legs_m).
///
/// **If you change it.** Its length and its end stay; the walls beside it are modelled for this.
pub const REACTOR_LEG_BENDS: f64 = 0.35;

/// See [`REACTOR_LEG_BENDS`].
///
/// **Why this value.** One every `8 cm`.
///
/// **Used by.** As [`REACTOR_LEG_BENDS`].
///
/// **If you change it.** Fewer show corners.
pub const REACTOR_LEG_POINTS: usize = 40;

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

/// The cable of ITER's toroidal coils.
///
/// **Why this value.** `900` strands, `68 kA`, `11.8 T` and `5 K`: P. Védrine (2014), "Large Superconducting Magnet Systems", CERN,
/// arXiv:1501.07169, its table of ITER's coils and Table 8 (read 2026-12-27). The strain is what makes its margin the `0.8 K` that
/// table gives. It lies within what was measured of such cables, up to `0.97%`: M. Breschi et al. (2021), "Impact of mechanical and thermal
/// cycles…", doi:10.1088/1361-6668/ac0f8d, §4.1 (accepted manuscript, read the same day).
///
/// **Used by.** [`loads`](crate::projects::fluids::reactor_parts::loads). SPARC's is of another superconductor, and its margin was not found.
///
/// **If you change it.** Squeezed more, and the coils quench at less field: at this, about `1.06` times ITER's.
pub const REACTOR_ITER_CABLE: Cable = Cable {
    strands: 900.0,
    current_a: 68.0e3,
    field_t: 11.8,
    kelvin: 5.0,
    strain: -0.0068,
};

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
/// **Why this value.** The machine with its rings, but for its pumps' far ends.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** A larger one is drawn smaller.
pub const REACTOR_CUT_M: (f64, f64) = (14.2, 9.8);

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
/// **Why this value.** A toroidal coil's middle; the middle of a cassette, where what carries it stands clear of the ducts; beside a pump's middle, off the gap between two cassettes; the pellets' tube; a
/// gas pipe.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Miss one and it is not in the panel.
pub const REACTOR_CUT_DEG: [(f64, &str); 6] = [
    (150.0, "coils"),
    (143.33, "carrier"),
    (143.33, "strut"),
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
/// **Why this value.** As modelled: the toroidal coils begin at `2.3`. Those with a long leg do at `2.05`, but like the others go out far beyond this, and are told from the solenoid by that.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Change the model too.
pub const REACTOR_SOLENOID_OUT_M: f64 = 2.2;

/// A shell that goes further out than this is not a toroidal coil, in metres in ITER.
///
/// **Why this value.** They end at `11.2`, or at `13.68` round a long leg; the poloidal rings further out are told from those by having fewer corners.
///
/// **Used by.** [`reactor_parts`](crate::projects::fluids::reactor_parts).
///
/// **If you change it.** Change the model too.
pub const REACTOR_RINGS_FROM_M: f64 = 14.0;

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

/// The longest step the discharge is moved by, over the time its heat is held or the time it would double in, whichever is less.
///
/// **Why this value.** SPARC's `0.02 s` over its `0.8 s`: at twice that its mean power is `1%` off, at eight times `11%` (measured
/// 2026-12-27 against steps of `2.5 ms`).
///
/// **Used by.** [`Burn::advance`](crate::projects::fluids::reactor::Burn::advance).
///
/// **If you change it.** Less costs more each frame.
pub const REACTOR_DISCHARGE_STEP: f64 = 0.025;

/// The shortest and the longest that step may be, in seconds.
///
/// **Why this value.** The first is what every machine was once moved by. The second is a quarter of the time between two of ITER's
/// pellets, so that they still come when they are due; its mean power is within `1%` at that.
///
/// **Used by.** As [`REACTOR_DISCHARGE_STEP`].
///
/// **If you change it.** A longer one delays pellets and bursts.
pub const REACTOR_DISCHARGE_STEPS_S: (f64, f64) = (0.02, 0.0625);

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

/// The plant ITER would be, if it had a turbine and a blanket that breeds. It has neither: it is built to show the plasma works.
///
/// **Why this value.**
/// - The turbine's `0.31` is of a plant cooled by water, its divertor's heat used too: M. Kovari et al. (2016), "PROCESS … Part 2:
///   Engineering", arXiv:1601.06147, Table 3. ITER's own water, at some `100 °C`, is too cold for one.
/// - Its heating takes about `210 MW` of electricity to give the plasma `73 MW`, and all but that and its coils `88.2 MW` as it burns, cooling
///   water `46.1` and the cryoplant `26.7` of it: "ITER Plant Description Document", G A0 FDR 1 01-07-13 R1.0 (2001), ch. 3.4, §3.4.3 and Table 3.4.4-1
///   (<https://www.fusion.qst.go.jp/ITER/FDR/PDD/PDD_3_4_Power.pdf>). An older design's, and without the allowance for growth that makes it `112`.
/// - `1.1` tritium a neutron is what designs aim for: Segal et al. (2020), arXiv:2008.10485, §4. No more than about `1.15` is thought within reach:
///   Sawan and Abdou (2005), UWFDM-1273, §3.3.
///
/// All read 2026-12-27.
///
/// **Used by.** [`ReactorMachine::plant`](crate::projects::fluids::reactor::ReactorMachine::plant).
///
/// **If you change it.** As it is, it takes a little more than it makes at `500 MW`.
pub const REACTOR_ITER_PLANT: Plant = Plant {
    turbine: 0.31,
    pumps: 0.0,
    heating: 73.0 / 210.0,
    own_w: Some(88.2e6),
    breeding: 1.1,
};

/// The plant SPARC would be. It has no turbine and breeds nothing; ARC, the power plant designed at the same field, is to.
///
/// **Why this value.** ARC's: a turbine's `0.40`, `1.1` tritium a neutron, and heating by radio waves that takes `19 MW` to give the plasma
/// `13.6`: B. N. Sorbom et al. (2015), "ARC: A compact, high-field, fusion nuclear science facility and demonstration power plant with
/// demountable magnets", arXiv:1409.3540, Table 1 and §3.6 (read 2026-12-27). What the rest of it takes that paper leaves to a full design, and
/// SPARC's was not found.
///
/// **Used by.** [`ReactorMachine::plant`](crate::projects::fluids::reactor::ReactorMachine::plant).
///
/// **If you change it.** ARC's bolder versions, with a hotter blanket, have a turbine's `0.46` and `0.50`.
pub const REACTOR_SPARC_PLANT: Plant = Plant {
    turbine: 0.40,
    pumps: 0.0,
    heating: 13.6 / 19.0,
    own_w: None,
    breeding: 1.1,
};

/// How often the lower hybrid waves that drive our own reactor's current swing, in hertz.
///
/// **Why this value.** ARC's: B. N. Sorbom et al. (2015), arXiv:1409.3540, §3.4 (read 2026-12-27), "to avoid parasitic damping on alpha particles", which at `5 GHz` take a
/// fifth of them. How well they drive follows, by [`Discharge::waves_drive_a_w_m2`](crate::physics_utils::plasma::power::Discharge::waves_drive_a_w_m2): `0.41e20 A/(W m²)`. That
/// four times ARC's power of them can be let in, from the inner side as ARC's are, is **assumed**.
///
/// **Used by.** [`appraise`](crate::projects::fluids::reactor_design::appraise), [`ReactorSettings::discharge`](crate::projects::fluids::reactor::ReactorSettings::discharge).
///
/// **If you change it.** Next to nothing here: slower, the helium's loss that is not reckoned grows.
pub const REACTOR_WAVES_HZ: f64 = 8.0e9;

/// What our own reactor's toroidal coils are made of, and the room before them.
///
/// **Why this value.** ITER's: `1.1 m`, `35 MA/m²` outside the steel and `660 MPa`, as T. Auclair et al. (2026), arXiv:2606.07201, Table 2 has them (read
/// 2026-12-27). Coils like these have been built.
///
/// **Used by.** [`appraise`](crate::projects::fluids::reactor_design::appraise).
///
/// **If you change it.** A thicker blanket pushes the coils in, where the field is stronger for the same plasma.
pub const REACTOR_OWN_COILS: Coils = Coils {
    design: CoilDesign {
        gap_m: 1.1,
        winding_a_m2: 35.0e6,
        allowed_pa: 660.0e6,
    },
    most_t: 11.85,
};

/// Toroidal coils of a superconductor that bears more field, and steel that bears more stress.
///
/// **Why this value.** ARC's current density and stress: Auclair et al. (2026), as [`REACTOR_OWN_COILS`], Table 2. `20 T` is what SPARC's prototype reached ([`REACTOR_SPARC_COIL_K`]), though it was far smaller than these.
///
/// **Used by.** [`reactor_design`](crate::projects::fluids::reactor_design)'s wider search.
///
/// **If you change it.** As [`REACTOR_OWN_COILS`].
pub const REACTOR_STRONG_COILS: Coils = Coils {
    design: CoilDesign {
        gap_m: 1.1,
        winding_a_m2: 120.0e6,
        allowed_pa: 1.0e9,
    },
    most_t: 20.0,
};

/// The neon ITER is asked for by [`Discharge::neon_asked`](crate::physics_utils::plasma::power::Discharge::neon_asked) at its `500 MW`, for each electron.
///
/// **Why this value.** This sandbox's own ITER: a test holds it. More than one is of course nonsense: that formula is only for comparing.
///
/// **Used by.** [`reactor_design`](crate::projects::fluids::reactor_design), `ui::reactor_hud`.
///
/// **If you change it.** The others' go as one over it.
pub const REACTOR_ITER_NEON: f64 = 13.5;

/// How much thicker real coils are than [`CoilDesign::inner_leg`] reckons.
///
/// **Why this value.** ITER's are published as `0.90 m` and come out at `0.64`: Auclair et al. (2026), as [`REACTOR_OWN_COILS`], Table 2. It is the worst of the
/// four machines there that the tests go through.
///
/// **Used by.** As [`REACTOR_OWN_COILS`].
///
/// **If you change it.** Less, and machines pass whose solenoid would not fit.
pub const REACTOR_COILS_THICKER: f64 = 0.90 / 0.637;

/// The length of ITER's two strikes on the divertor's plates, round the ring, in metres.
///
/// **Why this value.** Worked back from this sandbox's own field of ITER: a test holds it.
///
/// **Used by.** As [`REACTOR_OWN_COILS`].
///
/// **If you change it.** Longer, and more power may leave the plasma.
pub const REACTOR_ITER_PLATES_M: f64 = 65.5;

/// The heat the divertor's plates can be under for ever, in watts per square metre.
///
/// **Why this value.** ITER's plates are designed for `10 MW/m²` in steady state: its *Design Requirements and Guidelines, Level 2* (2001), §6.2.1, as
/// [`REACTOR_TARGET_MOST_W_M2`].
///
/// **Used by.** As [`REACTOR_OWN_COILS`].
///
/// **If you change it.** More, and a smaller machine would do.
pub const REACTOR_PLATES_BEAR_W_M2: f64 = 10.0e6;

/// What a machine that is to burn without end has to keep to.
///
/// **Why this value.** **Chosen**: a tenth more current than is needed, as nothing can be made up from the solenoid; the plates a tenth under what they bear; a normalised beta
/// under `2`, two thirds of where plasmas break up; H-mode with half as much again as it takes; two and a half times as
/// much fused as is put in, so that the helium's fifth of it heats the plasma half as much as we do.
///
/// **Used by.** [`Appraisal::is_endless`](crate::projects::fluids::reactor_design::Appraisal::is_endless).
///
/// **If you change it.** Plates that bear more, and machines pass that make more than they take.
pub const REACTOR_ENDLESS: Margins = Margins {
    driven: 1.1,
    plates: 0.9,
    beta: 2.0,
    edge: 1.5,
    gain: 2.5,
};

/// Our own first reactor: a tokamak that is to burn without end.
///
/// **Why this value.** **Chosen**, 2026-12-27, of the `4500` machines [`appraise`](crate::projects::fluids::reactor_design::appraise) was asked about: `60` pass
/// [`REACTOR_ENDLESS`], one size of them smaller (`6.5 m`), with nothing to spare; of those of `7 m` none gains more by over a hundredth, and this fuses most. `7 m`, `6 T` and `11 MA` are a safety factor of `5` at its edge; its shape is ITER's.
///
/// **Used by.** [`ReactorMachine::tokamak`](crate::projects::fluids::reactor::ReactorMachine::tokamak).
///
/// **If you change it.** A test holds it to those margins. More current needs more power to drive, which the divertor has to bear.
pub const REACTOR_OWN: Tokamak = Tokamak {
    major_radius_m: 7.0,
    minor_radius_m: 7.0 * 2.0 / 6.2,
    elongation: 1.85,
    triangularity: 0.48,
    gap_m: REACTOR_OWN_COILS.design.gap_m,
    leg: SHORT_LEG,
    field_t: 6.0,
    coils: REACTOR_COILS,
    current_a: 11.0e6,
    coils_twist: 0.0,
    needs_current: true,
    loses_helium: 0.0,
};

/// Its density (`10²⁰` electrons per cubic metre) and heating (`MW`).
///
/// **Why this value.** As [`REACTOR_OWN`]: `0.7` of Greenwald's limit, and the least power, by tens, that drives a tenth more current than it needs.
///
/// **Used by.** [`ReactorMachine::operation`](crate::projects::fluids::reactor::ReactorMachine::operation).
///
/// **If you change it.** Denser, it fuses more, and the waves drive less.
pub const REACTOR_OWN_RUN: (f64, f64) = (0.43, 90.0);

/// Its pellets' volume (`mm³`), the most of them a second, and the gas let in (`Pa m³/s`).
///
/// **Why this value.** [`REACTOR_ITER_FUEL`], for as many more ions as it holds and as much more surface.
///
/// **Used by.** As [`REACTOR_OWN_RUN`].
///
/// **If you change it.** As [`REACTOR_ITER_FUEL`].
pub const REACTOR_OWN_FUEL: (f64, f64, f64) = (82.0, 4.0, 127.0);

/// What heats it: four launchers of lower hybrid waves, each like ARC's `25 MW`.
///
/// **Why this value.** As [`REACTOR_WAVES_HZ`]. The hundredth megawatt is for getting into H-mode.
///
/// **Used by.** [`ReactorMachine::drivers`](crate::projects::fluids::reactor::ReactorMachine::drivers).
///
/// **If you change it.** Under some `80 MW` its current is no longer all driven, and the solenoid's flux runs out.
pub const REACTOR_OWN_DRIVERS: &[(f64, Drives)] = &[(100.0, Drives::LowerHybrid)];

/// Its cooling towers, over ITER's.
///
/// **Why this value.** **Chosen**: enough, with a tenth over, for all its heat for ever, by [`REACTOR_ITER_COOLING`].
///
/// **Used by.** As [`REACTOR_OWN_RUN`].
///
/// **If you change it.** Under about `1.45` its basin fills, and the protection turns it down.
pub const REACTOR_OWN_COOLING: f64 = 1.6;

/// The plant it would be.
///
/// **Why this value.** Its heat goes out by molten salt ([`ROUTE_SALT`]): the one blanket that fits in the `1.1 m` its coils leave. Its pumps are that route's, so ITER's `46.1 MW` for cooling water come off the rest ([`REACTOR_ITER_PLANT`]); half of the electricity its waves take reaches them, as ARC's source does: Sorbom et al. (2015),
/// arXiv:1409.3540, §3.6 (read 2026-12-27). What is lost on the way to the plasma is left out.
///
/// **Used by.** [`ReactorMachine::plant`](crate::projects::fluids::reactor::ReactorMachine::plant).
///
/// **If you change it.** Its turbine's share is not here, but reckoned by [`ReactorMachine::plant`](crate::projects::fluids::reactor::ReactorMachine::plant). It takes more from the grid than it gives: it is to burn long first.
pub const REACTOR_OWN_PLANT: Plant = Plant {
    pumps: ROUTE_SALT.pumps,
    heating: 0.5,
    own_w: Some(88.2e6 - 46.1e6),
    ..REACTOR_ITER_PLANT
};

/// What a machine as large as ITER takes itself, in watts, but for cooling water: for the cold of its coils; for its buildings; for all else.
///
/// **Why this value.** ITER's *Plant Description Document*, chapter 3.4 (2001), table 3.4.4-1 (read 2026-12-27): `26.7 MW` for the cryoplant and `5.5` for the buildings, of `88.2`; `46.1` is cooling water, and the `9.9` left are everything else.
///
/// **Used by.** [`own_needs_w`](crate::projects::fluids::reactor_design::own_needs_w), which says how they grow with a machine.
///
/// **If you change it.** What each of our designs gives the grid changes, and with it which is best.
pub const REACTOR_NEEDS_W: [f64; 3] = [26.7e6, 5.5e6, 9.9e6];

/// The salt as it goes into the blanket and as it comes out, `°C`.
///
/// **Why this value.** ARC's, `800` and `900 K`: B. N. Sorbom et al. (2015), arXiv:1409.3540, §5.4.2 (read 2026-12-27).
///
/// **Used by.** [`salt_kg_s`](crate::projects::fluids::reactor_water::salt_kg_s), and the cut-through panel.
///
/// **If you change it.** The way out is what [`ROUTE_SALT`]'s turbine is reckoned for: change that too. The salt freezes at `459 °C`.
pub const REACTOR_SALT_C: (f64, f64) = (526.85, 626.85);

/// The heat a kilogram of the salt takes to warm by a degree, in joules.
///
/// **Why this value.** `2.4 kJ/kg/K`, of the lithium and beryllium fluoride of ARC: Sorbom et al. (2015), as [`REACTOR_SALT_C`], Table 5.
///
/// **Used by.** [`salt_kg_s`](crate::projects::fluids::reactor_water::salt_kg_s).
///
/// **If you change it.** Less takes more salt for the same heat.
pub const REACTOR_SALT_J_KG_K: f64 = 2400.0;

/// The most salt there is room to draw, in kilograms a second.
///
/// **Why this value.** Over what our largest takes: some `4400 kg/s` for the `1060 MW` its plasma and its blanket give at `760 MW` of fusion.
///
/// **Used by.** [`Circuit::kg_s`](crate::projects::fluids::reactor_water::Circuit::kg_s).
///
/// **If you change it.** All are written every frame. With less, a stronger plasma's would show no more.
pub const REACTOR_SALT_MOST_KG_S: f64 = 6000.0;

/// The flange at the end of each of the salt's mains: how wide, and how long, in metres in ITER.
///
/// **Why this value.** **Chosen**: wider than the main, and clear of the other main beside it.
///
/// **Used by.** [`water_pipes`](crate::projects::fluids::reactor_water::water_pipes).
///
/// **If you change it.** Only the look.
pub const REACTOR_FLANGE_M: (f64, f64) = (0.58, 0.25);

/// How the blanket's modules stand round the ring: how far one is from the next, and where the first beside the opening begins, in degrees.
///
/// **Why this value.** As modelled: `40` round, of which that at `54°`, with its gap, is the first clear of the opening.
///
/// **Used by.** [`courses`](crate::projects::fluids::reactor_water::courses).
///
/// **If you change it.** Change `BLANKET_MODULES` in `tools/blender/reactor.py` too, or its water is in the open.
pub const REACTOR_MODULES_DEG: (f64, f64) = (9.0, 54.27);

/// How far from where its share of the ring begins a cassette of the divertor does, over that share.
///
/// **Why this value.** As modelled: `reactor()` in `tools/blender/reactor.py`.
///
/// **Used by.** [`Divertor::cassettes_deg`](crate::projects::fluids::reactor_flow::Divertor::cassettes_deg).
///
/// **If you change it.** Change it there too.
pub const REACTOR_CASSETTES_APART: f64 = 0.04;

/// How wide what the blanket's and the divertor's water goes in is drawn, in metres in ITER.
///
/// **Why this value.** **Chosen**: the blanket's way in and its way out, side by side behind the modules, do not run together.
///
/// **Used by.** [`channels`](crate::projects::fluids::reactor_water::channels).
///
/// **If you change it.** Only the look.
pub const REACTOR_CHANNEL_WIDE_M: f64 = 0.035;

/// What our first reactor, [`REACTOR_OWN`], came to: what later ones are held against.
///
/// **Why this value.** This sandbox's own, on 2026-12-27, as shipped and settled: the mean of a minute after four. What it takes from the grid was reckoned again that day, when what a plant needs itself came to go by its size ([`REACTOR_NEEDS_W`]): `48 MW` before.
///
/// **Used by.** `ui::reactor_hud`, beside [`REACTOR_LARGE`]'s as it burns.
///
/// **If you change it.** Do not, unless the machine itself is changed: a test says when what is reckoned of it has parted from this by three in a hundred, and then the change in the physics is what to look at.
pub const REACTOR_FIRST: Figures = Figures {
    fusion_w: 2.486e8,
    gain: 2.762,
    driven: 1.178,
    grid_w: -5.72e7,
    plates_w_m2: 8.98e6,
    neon: 2.476,
    wall_years: 7.29,
    plates_years: 3.5,
};

/// What our second, [`REACTOR_LARGE`], came to.
///
/// **Why this value.** As [`REACTOR_FIRST`], the same day.
///
/// **Used by.** As [`REACTOR_FIRST`], beside [`REACTOR_LARGEST`].
///
/// **If you change it.** As [`REACTOR_FIRST`].
pub const REACTOR_SECOND: Figures = Figures {
    fusion_w: 4.89e8,
    gain: 4.89,
    driven: 1.18,
    grid_w: 3.3e7,
    plates_w_m2: 8.15e6,
    neon: 2.2,
    wall_years: 5.7,
    plates_years: 3.5,
};

/// What our third, [`REACTOR_LARGEST`], came to.
///
/// **Why this value.** As [`REACTOR_FIRST`], on 2026-12-29, when the helium it loses was first counted.
///
/// **Used by.** As [`REACTOR_FIRST`], beside [`REACTOR_SLIM`].
///
/// **If you change it.** As [`REACTOR_FIRST`].
pub const REACTOR_THIRD: Figures = Figures {
    fusion_w: 5.691e8,
    gain: 4.377,
    driven: 1.570,
    grid_w: 9.99e6,
    plates_w_m2: 8.05e6,
    neon: 3.156,
    wall_years: 6.19,
    plates_years: 3.5,
};

/// What our fourth, [`REACTOR_SLIM`], came to.
///
/// **Why this value.** As [`REACTOR_THIRD`].
///
/// **Used by.** As [`REACTOR_FIRST`], beside [`REACTOR_STELLARATOR`].
///
/// **If you change it.** As [`REACTOR_FIRST`].
pub const REACTOR_FOURTH: Figures = Figures {
    fusion_w: 7.195e8,
    gain: 5.330,
    driven: 1.426,
    grid_w: 6.89e7,
    plates_w_m2: 8.82e6,
    neon: 2.606,
    wall_years: 4.89,
    plates_years: 3.5,
};

/// Our second reactor: one that is to burn without end and feed the grid.
///
/// **Why this value.** **Chosen**, 2026-12-27, of the `6400` machines `the_finer_search` in `reactor_design`'s tests asks about, of which `1075` pass [`REACTOR_ENDLESS`]: the one that gives the grid most. `10 m`, `7.5 T` and
/// `10.5 MA` are a safety factor of `5` at its edge. It is a quarter slimmer than ITER for its size, which leaves its coils further from the axis, in less field. It is as large and as slim as was asked about,
/// so there may be better beyond. Its `R/a` of `4.1` is over ITER's `3.1`: how well the fits used here hold there was not checked.
///
/// **Used by.** As [`REACTOR_OWN`].
///
/// **If you change it.** As [`REACTOR_OWN`].
pub const REACTOR_LARGE: Tokamak = Tokamak {
    major_radius_m: 10.0,
    minor_radius_m: 0.75 * 10.0 * 2.0 / 6.2,
    elongation: 1.85,
    triangularity: 0.48,
    gap_m: REACTOR_OWN_COILS.design.gap_m,
    leg: LONG_LEG,
    field_t: 7.5,
    coils: REACTOR_COILS,
    current_a: 10.5e6,
    coils_twist: 0.0,
    needs_current: true,
    loses_helium: 0.0,
};

/// Its density (`10²⁰` electrons per cubic metre) and heating (`MW`).
///
/// **Why this value.** As [`REACTOR_LARGE`]: `0.85` of Greenwald's limit.
///
/// **Used by.** As [`REACTOR_OWN_RUN`].
///
/// **If you change it.** As [`REACTOR_OWN_RUN`].
pub const REACTOR_LARGE_RUN: (f64, f64) = (0.435, 100.0);

/// Its pellets' volume (`mm³`), the most of them a second, and the gas let in (`Pa m³/s`).
///
/// **Why this value.** [`REACTOR_OWN_FUEL`], for `1.66` times the ions and `1.53` times the surface.
///
/// **Used by.** As [`REACTOR_OWN_RUN`].
///
/// **If you change it.** As [`REACTOR_ITER_FUEL`].
pub const REACTOR_LARGE_FUEL: (f64, f64, f64) = (136.0, 4.0, 194.0);

/// Its cooling towers, over ITER's.
///
/// **Why this value.** As [`REACTOR_OWN_COOLING`], for twice the power.
///
/// **Used by.** As [`REACTOR_OWN_RUN`].
///
/// **If you change it.** Under about `2.9` its basin fills, and the protection turns it down.
pub const REACTOR_LARGE_COOLING: f64 = 3.2;

/// Our third reactor: larger again, and further past what it needs to feed the grid.
///
/// **Why this value.** **Chosen**, by `reactor_design`. Its size, shape and field, 2026-12-27: of the `900` machines of `12 m` `the_search_at_twelve_metres` asks about, the one that gives the grid most should its plasma hold its heat a fifth worse than is
/// reckoned. `8 T`; a third slimmer than ITER for its size. So slim, its `R/a` is `4.8`: further from the machines the fits used here were made from than our second is.
///
/// Its current, 2026-12-28: `10 MA`, a safety factor of `5`, so that it keeps every margin of [`REACTOR_ENDLESS`] with waves that drive no better than the best measured ([`REACTOR_WAVES_MEASURED_A_W_M2`]; `the_search_with_waves_as_measured`). At the `11.1 MA`
/// it had before it gives the grid some `119 MW`, not `10`, but would then run its solenoid out in under a day.
///
/// `0.12` of the helium's energy: as [`REACTOR_SLIM`], whose coils ripple more. `0.03` of it was out in `30 ms` and `0.083` in `300`, still rising. Our first and second let `0.031` and `0.012` out in as long, and are left as they were, at none; so are ITER, whose iron evens its field, and SPARC, whose coils are not ours.
///
/// **Used by.** As [`REACTOR_OWN`].
///
/// **If you change it.** As [`REACTOR_OWN`]; and see [`REACTOR_COIL_FOR`].
pub const REACTOR_LARGEST: Tokamak = Tokamak {
    major_radius_m: 12.0,
    minor_radius_m: 0.65 * 12.0 * 2.0 / 6.2,
    elongation: 1.85,
    triangularity: 0.48,
    gap_m: REACTOR_OWN_COILS.design.gap_m,
    leg: LONG_LEG,
    field_t: 8.0,
    coils: REACTOR_COILS,
    current_a: 10.0e6,
    coils_twist: 0.0,
    needs_current: true,
    loses_helium: 0.12,
};

/// Its density (`10²⁰` electrons per cubic metre) and heating (`MW`).
///
/// **Why this value.** As [`REACTOR_LARGEST`]: `0.85` of Greenwald's limit.
///
/// **Used by.** As [`REACTOR_OWN_RUN`].
///
/// **If you change it.** As [`REACTOR_OWN_RUN`].
pub const REACTOR_LARGEST_RUN: (f64, f64) = (0.383, 130.0);

/// Its pellets' volume (`mm³`), the most of them a second, and the gas let in (`Pa m³/s`).
///
/// **Why this value.** [`REACTOR_LARGE_FUEL`], for `1.14` times the ions and `1.25` times the surface.
///
/// **Used by.** As [`REACTOR_OWN_RUN`].
///
/// **If you change it.** As [`REACTOR_ITER_FUEL`].
pub const REACTOR_LARGEST_FUEL: (f64, f64, f64) = (155.0, 4.0, 242.0);

/// What heats it: six launchers like [`REACTOR_OWN_DRIVERS`]'.
///
/// **Why this value.** **Chosen**: two more than ours have, as it runs on more than five give; what is over is there if they drive worse, or its plasma holds its heat worse.
///
/// **Used by.** As [`REACTOR_OWN_DRIVERS`].
///
/// **If you change it.** Under its [`REACTOR_LARGEST_RUN`] it cannot be run as it is.
pub const REACTOR_LARGEST_DRIVERS: &[(f64, Drives)] = &[(150.0, Drives::LowerHybrid)];

/// The best that lower hybrid waves have been measured to drive a current, in `A/(W m²)`.
///
/// **Why this value.** JT-60U's: K. Ushigusa (1999), "Lower Hybrid Current Drive in Tokamak Plasmas", JAERI 1339, abstract and §3.3
/// (<https://www.osti.gov/etdeweb/servlets/purl/10149275>), read 2026-12-28. Its plasmas were far colder than ours, and waves were measured to drive better in hotter ones.
///
/// **Used by.** [`Candidate::waves_most_a_w_m2`](crate::projects::fluids::reactor_design::Candidate::waves_most_a_w_m2), in the search [`REACTOR_LARGEST`] is from.
///
/// **If you change it.** Better waves, and it could carry more current and fuse more.
pub const REACTOR_WAVES_MEASURED_A_W_M2: f64 = 0.35e20;

/// The flux our second reactor's solenoid gives a pulse, and what of it is gone before there is a plasma to speak of, in webers.
///
/// **Why this value.** **Chosen**, 2026-12-28: with ITER's `252 Wb` some `9` were left once its current was up, and it was lost if its waves were off for `20 s`. This leaves enough for a minute and more. As drawn, `5.0 m` in radius and
/// `0.67 m` thick, it gives this swung from `2.9 T` to as much the other way ([`solenoid_wb`](crate::physics_utils::plasma::coils::solenoid_wb); a test holds the two together), where ITER's is swung from `13`. What is gone at first is **taken** to be ITER's.
///
/// **Used by.** [`ReactorMachine::flux_wb`](crate::projects::fluids::reactor::ReactorMachine::flux_wb).
///
/// **If you change it.** Less, and it gets over a shorter time without its waves. Its burn takes none.
pub const REACTOR_LARGE_FLUX_WB: (f64, f64) = (400.0, REACTOR_ITER_FLUX_WB.1);

/// The flux its solenoid gives a pulse, and what of it is gone before there is a plasma to speak of, in webers.
///
/// **Why this value.** Its current takes more than ITER's solenoid has to be brought up: a ring twice as large round holds twice the flux for each ampere. Its coils stand far enough from the axis for a wider one: as drawn, `6.8 m` in radius and
/// `0.7 m` thick, it gives this swung from `2.26 T` to as much the other way, a sixth of the field of ITER's ([`solenoid_wb`](crate::physics_utils::plasma::coils::solenoid_wb); a test holds the two together). What is gone at first is **taken** to be ITER's.
///
/// **Used by.** [`ReactorMachine::flux_wb`](crate::projects::fluids::reactor::ReactorMachine::flux_wb).
///
/// **If you change it.** With ITER's its pulse ends before it is up. Once it is up, it uses none.
pub const REACTOR_LARGEST_FLUX_WB: (f64, f64) = (600.0, REACTOR_ITER_FLUX_WB.1);

/// Its cooling towers, over ITER's.
///
/// **Why this value.** As [`REACTOR_OWN_COOLING`], for half as much power again as [`REACTOR_LARGE_COOLING`]'s.
///
/// **Used by.** As [`REACTOR_OWN_RUN`].
///
/// **If you change it.** Too little, and its basin fills and the protection turns it down.
pub const REACTOR_LARGEST_COOLING: f64 = 5.0;

/// Our fourth reactor: larger round and slimmer, to feed the grid more on waves no better than measured.
///
/// **Why this value.** **Chosen**, 2026-12-28, with eighteen coils and as if it lost no helium, of the `1008` machines `the_search_at_thirteen_metres` in `reactor_design`'s tests asks about, of which `157` pass [`REACTOR_ENDLESS`] on waves held to [`REACTOR_WAVES_MEASURED_A_W_M2`]: the one that gives the
/// grid most should its plasma hold its heat a tenth worse, with no part of its steel over nine tenths of what it may bear. Its size, shape and field are kept from then. Its coils and its current are of 2026-12-30: asked again with those, of a wider choice, the best would give some `4 MW` more, slimmer yet and with its inner legs at `0.9` of what they may bear.
/// `9.5 MA` at `7.65 T` are a safety factor of `3.9` at its edge, less than our others' `5`. More field would fuse more, but strains coils of [`REACTOR_COIL_FOR`]'s shape past that. Its `R/a` is `5.6`, further yet from the machines the fits used here were made from (some `3`).
///
/// Twenty-four coils, where our others and ITER have eighteen: those are far apart on a ring this long, and let `0.28` of the helium's energy out, for a field that rippled by `0.5%` at its plasma's outer edge and `1.8%` at its top. With these it is `0.08%` and `0.4%`,
/// and `0.05` of the energy: `4096` nuclei followed on the GPU let `0.010` of theirs out in `30 ms` and `0.033` in `300` ([`uneven`](crate::projects::fluids::uneven)), of the second they take to slow down; the rest is **taken** to follow on.
///
/// **Used by.** As [`REACTOR_OWN`].
///
/// **If you change it.** As [`REACTOR_OWN`].
pub const REACTOR_SLIM: Tokamak = Tokamak {
    major_radius_m: 13.0,
    minor_radius_m: 0.55 * 13.0 * 2.0 / 6.2,
    field_t: 7.65,
    coils: 24,
    current_a: 9.5e6,
    loses_helium: 0.05,
    ..REACTOR_LARGEST
};

/// Its density (`10²⁰` electrons per cubic metre) and heating (`MW`).
///
/// **Why this value.** `0.85` of Greenwald's limit, and the run that gives the grid most should its plasma hold its heat a tenth worse, within every margin of [`REACTOR_ENDLESS`]: `each_run_as_suits_it` in `reactor_compare`'s tests. At `140 MW` its plates are at the most they are kept to.
///
/// **Used by.** As [`REACTOR_OWN_RUN`].
///
/// **If you change it.** As [`REACTOR_OWN_RUN`].
pub const REACTOR_SLIM_RUN: (f64, f64) = (0.431, 135.0);

/// The flux its solenoid gives a pulse, and what of it is gone before there is a plasma to speak of, in webers.
///
/// **Why this value.** **Chosen**: a tenth over [`REACTOR_LARGEST_FLUX_WB`]'s, as its ring is longer round and thinner and so holds more flux for each ampere. The room for its solenoid is wider too, so it is swung
/// from less field ([`solenoid_wb`](crate::physics_utils::plasma::coils::solenoid_wb); a test holds the two together). What is gone at first is **taken** to be ITER's.
///
/// **Used by.** [`ReactorMachine::flux_wb`](crate::projects::fluids::reactor::ReactorMachine::flux_wb).
///
/// **If you change it.** As [`REACTOR_LARGEST_FLUX_WB`].
pub const REACTOR_SLIM_FLUX_WB: (f64, f64) = (660.0, REACTOR_ITER_FLUX_WB.1);

/// Our hybrid, Perenna 13-H: [`REACTOR_SLIM`] with main coils bent along the ring, so that they twist its field beside its current.
///
/// **Why this value.** The same plasma and field, so that the two can be held side by side, and the current that one had until 2026-12-30. `0.036`: the twist [`REACTOR_HYBRID_MAINS`] adds where `20` of the plasma's `28 m²` are inside, as field lines followed have it. It is about a ninth of all the twist there is, and a third of the `0.1` or more that is said to
/// keep a plasma from being lost at a stroke. So nothing here is reckoned to be safer for it, nor to hold its heat better.
///
/// `0.40` of the helium's energy: `2048` nuclei followed on the GPU through the coils' own field, which is up to `17%` uneven at the plasma's edge, let `0.25` of theirs out in `8 ms`, `0.28` in `50` and `0.37` in `400`, of the second they take to slow down. The rest is **taken** to follow on. In the same plasma held evenly none gets out.
///
/// **Used by.** [`ReactorMachine::tokamak`](crate::projects::fluids::reactor::ReactorMachine::tokamak) and [`hybrid`](crate::projects::fluids::hybrid).
///
/// **If you change it.** Its coils are searched for round this plasma, and are to be sought again.
pub const REACTOR_HYBRID: Tokamak = Tokamak {
    coils: REACTOR_HYBRID_MAINS.alike * REACTOR_HYBRID_MAINS.each,
    current_a: 9.25e6,
    coils_twist: 0.036,
    loses_helium: 0.40,
    ..REACTOR_SLIM
};

/// Its density (`10²⁰` electrons per cubic metre) and heating (`MW`).
///
/// **Why this value.** What [`REACTOR_SLIM`] was run at until 2026-12-30, when it was given more coils: `0.85` of Greenwald's limit.
///
/// **Used by.** As [`REACTOR_OWN_RUN`].
///
/// **If you change it.** At `10.5 MA`, `0.477` and `170 MW` it would feed the grid.
pub const REACTOR_HYBRID_RUN: (f64, f64) = (0.420, 130.0);

/// How the main coils of the hybrid are held.
///
/// **Why this value.** **Chosen**, 2026-12-29: the cases are strained by `0.80` of what they may be and the shell by `0.60`, with the plasma's and the ring coils' push on them. There is no hub, as the solenoid stands where one would: the inner legs lean on each other instead, as a tokamak's do, through a shell thick enough for it. `0.9 m` of
/// it is not (`1.2` of what it may bear). Eight of the sixteen gaps have an opening `2.8 m` high, where ITER's are some `2 m`; one all along the outer side, as the stellarator has, strains the cases twice what they may be. The low ones let the divertor's ducts through, and are taken to be in every gap, over the plasma as well as under it: they cost next to nothing.
///
/// **Used by.** [`hybrid::cage_of`](crate::projects::fluids::hybrid::cage_of).
///
/// **If you change it.** Higher openings, or one in every gap, and the cases beside them bend too far.
pub const REACTOR_HYBRID_HOLDING: Holding = Holding {
    walls_m: (0.45, 0.22),
    shell_m: 1.5,
    open: 0.0,
    ports: &[
        Ports {
            up_m: 0.0,
            high_m: 2.8,
            every: 2,
            from: 1,
        },
        Ports {
            up_m: 7.6,
            high_m: 1.6,
            every: 1,
            from: 0,
        },
    ],
    hub: (0.0, 0.0),
};

/// Where what goes in or out of the vessel passes its main coils, `(R, Z)` in ITER's metres: a port at the middle, a duct to a pump, a gas pipe, the pellets' tube, as [`Fitting`](crate::projects::fluids::reactor_flow::Fitting) has them.
///
/// **Why this value.** As modelled: where the way of each meets the coils' middle, from where it comes to their cases to where it leaves them, to some tenths of a metre.
///
/// **Used by.** [`reactor_flow`](crate::projects::fluids::reactor_flow), to find the gap there is most room in there.
///
/// **If you change it.** They may go through a coil's case.
pub const REACTOR_HYBRID_THROUGH_M: [[(f64, f64); 2]; 4] = [
    [(10.0, 0.0), (13.0, 0.0)],
    [(9.0, -6.67), (11.4, -6.67)],
    [(5.8, 6.0), (5.8, 8.5)],
    [(9.0, -6.3), (11.4, -6.3)],
];

/// Where the water's and the salt's pipes pass its main coils, the same way: under the plasma, and over it.
///
/// **Why this value.** As [`REACTOR_HYBRID_THROUGH_M`].
///
/// **Used by.** [`reactor_water`](crate::projects::fluids::reactor_water).
///
/// **If you change it.** As [`REACTOR_HYBRID_THROUGH_M`].
pub const REACTOR_HYBRID_PIPES_THROUGH_M: [[(f64, f64); 2]; 2] =
    [[(8.6, -6.8), (11.4, -6.8)], [(8.0, 4.8), (11.0, 7.8)]];

/// How far the middle of a gap must be from the cases to either side for pipes to go through it, in metres.
///
/// **Why this value.** **Chosen**: they stand up to `1 m` to either side of its middle.
///
/// **Used by.** As [`REACTOR_HYBRID_PIPES_THROUGH_M`].
///
/// **If you change it.** Less, and more gaps have pipes, some of them through a case.
pub const REACTOR_HYBRID_PIPE_M: f64 = 1.4;

/// Which of the slim tokamak's ports at the middle it keeps, by where they stand there, in degrees.
///
/// **Why this value.** One for each of the eight gaps in which its shell is open there ([`REACTOR_HYBRID_HOLDING`]), the nearest to it.
///
/// **Used by.** [`refit`](crate::projects::fluids::hybrid::refit), which puts each in that gap.
///
/// **If you change it.** Two may land in one gap, or a gap be left open with none.
pub const REACTOR_HYBRID_PORTS_DEG: [f64; 8] =
    [20.0, 60.0, 100.0, 140.0, 220.0, 260.0, 300.0, 340.0];

/// How much higher the manifolds over it are than over a machine with flat coils, in metres in ITER.
///
/// **Why this value.** **Chosen**: its thicker cases reach higher, and at the others' height one lay on them with a centimetre to spare. So it is some `0.35 m` clear.
///
/// **Used by.** As [`REACTOR_HYBRID_PIPES_THROUGH_M`].
///
/// **If you change it.** Lower, and they lie on the cases.
pub const REACTOR_HYBRID_MANIFOLDS_UP_M: f64 = 0.3;

/// The field its ions fly in: how many nodes across and up, and in how many layers round a quarter of the ring, which the others are like.
///
/// **Why this value.** Half as many each way as the flat machines' tables ([`FIELD_TABLE_COLUMNS`](crate::physics_utils::plasma::constants::FIELD_TABLE_COLUMNS)), as there are many layers of them, twelve to a coil. A test holds it to the coils' own field.
///
/// **Used by.** [`hold`](crate::projects::fluids::reactor::hold).
///
/// **If you change it.** Finer, and it takes longer to start and to follow a change.
pub const REACTOR_HYBRID_TABLE: [usize; 3] = [128, 256, 48];

/// How many nodes across and up what its coils make uneven is reckoned at; between them it is taken in straight lines.
///
/// **Why this value.** Some `0.1 m` apart, where what is uneven changes over a metre or more.
///
/// **Used by.** [`hybrid::table`](crate::projects::fluids::hybrid::table).
///
/// **If you change it.** Finer, and it starts later.
pub const REACTOR_HYBRID_UNEVEN: [usize; 2] = [60, 108];

/// How far within its main coils' middle what they make uneven is still reckoned, in metres.
///
/// **Why this value.** Behind the wall the plasma faces, which nothing charged passes. Nearer a coil its field is so strong that the ions' steps would have to be shorter for nothing.
///
/// **Used by.** As [`REACTOR_HYBRID_UNEVEN`].
///
/// **If you change it.** Less, and the steps are shorter; more, and it is left out where ions are.
pub const REACTOR_HYBRID_WALL_M: f64 = 1.6;

/// How much twist from coils is said to guard a plasma from a sudden end, in turns the short way for one the long way.
///
/// **Why this value.** The least that S. A. Henneberg and G. G. Plunk, "Compact stellarator-tokamak hybrid", [arXiv:2406.02353](https://arxiv.org/abs/2406.02353), aim at (read 2026-12-28): `0.10` to `0.15`. The experiments it rests on were not read.
///
/// **Used by.** [`bent_rows`](crate::ui::reactor_hud::bent_rows).
///
/// **If you change it.** Only what the panel says.
pub const REACTOR_HYBRID_GUARDS: f64 = 0.10;

/// How much of its plasma's cross-section, in square metres, is within field lines that close, and how much there is.
///
/// **Why this value.** Lines followed through the field of its coils and its plasma; a test follows them again.
///
/// **Used by.** [`bent_rows`](crate::ui::reactor_hud::bent_rows).
///
/// **If you change it.** The test fails.
pub const REACTOR_HYBRID_CLOSED_M2: (f64, f64) = (22.3, 28.0);

/// How many pieces each of its main coils is cut into for how its steel is strained.
///
/// **Why this value.** With `2.5` times as many the cases are strained a twentieth less, so this errs to the safe side; and it takes under a second.
///
/// **Used by.** [`hybrid::cage_of`](crate::projects::fluids::hybrid::cage_of).
///
/// **If you change it.** The work goes about as its cube.
pub const REACTOR_HYBRID_CORNERS: usize = 144;

/// The room left between its solenoid or its ring coils and its main coils' cases, in metres.
///
/// **Why this value.** **Chosen**: the cases move by `0.03 m` under load.
///
/// **Used by.** [`hybrid::windings`](crate::projects::fluids::hybrid::windings).
///
/// **If you change it.** Less, and the rings push the main coils harder.
pub const REACTOR_HYBRID_CLEAR_M: f64 = 0.1;

/// How many layers of the field there are from one flat coil to the next.
///
/// **Why this value.** The ripple is nearly a sine from coil to coil, which sixteen straight lines follow to a fiftieth.
///
/// **Used by.** [`uneven`](crate::projects::fluids::uneven).
///
/// **If you change it.** Fewer flatten the ripple.
pub const REACTOR_RIPPLE_LAYERS: usize = 16;

/// How long the pieces a flat coil's inner leg is cut into are, in metres.
///
/// **Why this value.** A straight piece's field is exact however long it is: this only keeps corners near enough each other to tell what is close to the coil.
///
/// **Used by.** [`uneven::flat_coils`](crate::projects::fluids::uneven::flat_coils).
///
/// **If you change it.** Nothing but how near a place may be to the leg.
pub const REACTOR_RIPPLE_PIECE_M: f64 = 0.5;

/// How many times as hard as if it were spread evenly over the plasma's surface the helium a tokamak loses heats its wall where most of it lands: from and to.
///
/// **Why this value.** ITER's: `10 kW/m²` at most, of `0.5%` of `81 MW` in its short run and `0.3%` of `67` in its steady one (G. J. Kramer et al. (2009), "Fusion-born alpha particle ripple loss studies in ITER", PPPL-4363, §IV, read 2026-12-29), over the `683 m²` its plasma's
/// surface has here. That ours lands as unevenly is **taken**: ITER's ripple is evened by iron, and ours is not, so that it may well be worse.
///
/// **Used by.** [`helium_on_wall_w_m2`](crate::projects::fluids::reactor_design::helium_on_wall_w_m2).
///
/// **If you change it.** The panel tells a reactor's wall is in danger sooner or later.
pub const REACTOR_HELIUM_LANDS: (f64, f64) = (17.0, 34.0);

/// The heat a reactor's wall is to bear for ever, in watts a square metre.
///
/// **Why this value.** What ITER's is designed for: Kramer et al. (2009), as [`REACTOR_HELIUM_LANDS`]. They have some `0.2 MW/m²` of it taken up by light and neutrons.
///
/// **Used by.** The panel, beside what the lost helium brings.
///
/// **If you change it.** Nothing but that text.
pub const REACTOR_WALL_BEARS_W_M2: f64 = 0.5e6;

/// The main coils of Perenna 13-H, our hybrid of the slim tokamak.
///
/// **Why this value.** **Chosen**, 2026-12-28, of some fourteen thousand searched over: four alike parts of four coils, which twist [`REACTOR_SLIM`]'s field most of those that can be built. They stand `1.70 m` from middle to middle where they are nearest, and their cases are `1.63` wide; none is bent tighter than `2.7 m`; the
/// surfaces stay closed over `22` of the plasma's `28 m²`. Nearer each other they give `0.05`, with no room for their cases. The current is what makes the slim one's field, `2π B₀R₀/μ₀` over sixteen. The winding carries `22 A/mm²`, near the stellarator's `20`, and stands in `17 T` at most. The surface leaves the vessel, its long leg too, `0.1 m` off the cases.
///
/// **Used by.** [`hybrid`](crate::projects::fluids::hybrid).
///
/// **If you change it.** Bent more they twist it more, and come nearer each other.
pub const REACTOR_HYBRID_MAINS: Mains = Mains {
    alike: 4,
    each: 4,
    leans: [
        -0.041, 0.004, 0.03, 0.001, 0.115, -0.009, 0.018, -0.083, -0.006,
    ],
    amps: 31.078e6,
    pack_m: (1.19, 1.19),
    about_m: (13.0, 0.08),
    surface_m: &[
        6.17, 6.22, 6.39, 6.67, 7.08, 7.60, 8.22, 9.19, 9.51, 9.54, 9.50, 9.28, 8.21, 6.78, 5.79,
        5.17, 4.79, 4.54, 4.45, 4.54, 4.79, 5.17, 5.79, 6.78, 8.21, 9.28, 9.50, 9.54, 9.51, 9.19,
        8.22, 7.60, 7.08, 6.67, 6.39, 6.22,
    ],
};

/// How many steps a field line is followed in once round the ring, to find whether surfaces stay closed.
///
/// **Why this value.** Half as many again give the same twist to a hundredth.
///
/// **Used by.** [`hybrid::closed`](crate::projects::fluids::hybrid::closed).
///
/// **If you change it.** Fewer, and lines near the edge drift.
pub const REACTOR_TWISTED_STEPS: usize = 192;

/// Through how many of the parts that are alike.
///
/// **Why this value.** **Chosen**: sixty times round, some twenty round the plasma.
///
/// **Used by.** As [`REACTOR_TWISTED_STEPS`].
///
/// **If you change it.** More, and lines that wander slowly are found out further in.
pub const REACTOR_TWISTED_ROUNDS: usize = 240;

/// How many surfaces are looked for, and how far apart they are on the outer side, in metres.
///
/// **Why this value.** They reach past the plasma's edge, `2.35 m` from its middle.
///
/// **Used by.** As [`REACTOR_TWISTED_STEPS`].
///
/// **If you change it.** Closer, and the last that is closed is known better.
pub const REACTOR_TWISTED_SURFACES: (usize, f64) = (24, 0.1);

/// How far a line's marks may be off a closed curve, over its size, for it to count as one.
///
/// **Why this value.** **Chosen**, as in the search: `0.02`.
///
/// **Used by.** As [`REACTOR_TWISTED_STEPS`].
///
/// **If you change it.** Less, and chains of islands end the surfaces sooner.
pub const REACTOR_TWISTED_ROUGH: f64 = 0.02;

/// Our stellarator: a ring of plasma whose bent coils twist its field by themselves, so that no current has to be kept going in it.
///
/// **Why this value.** `13 m`, to be held against [`REACTOR_SLIM`]. Its shape is a published one ([`STELLARATOR_EDGE`](crate::physics_utils::plasma::constants::STELLARATOR_EDGE)): `2.2 m` is the half width of a round plasma that holds as much, and `0.418` its twist two thirds of the
/// way out, as followed from our coils. `8.28 T` is **chosen**, 2026-12-28: with less it gives the grid nothing if it holds its heat a fifth worse than is reckoned, and with more its coils' steel is strained by over nine tenths of what it may be. `0.10`: followed on the GPU for `0.3 s` through its coils' field, helium nuclei that give their energy up in `0.25 s` took `9.3%` of it out in a table of the field of `144` layers and `9.6%` in one of `192` (`bent_coils_let_some_of_the_helium_out` has the first `0.15 s`, by when most of that is gone).
///
/// **Used by.** [`stellarator`](crate::projects::fluids::stellarator).
///
/// **If you change it.** What its coils are pushed with goes as the square of its field, and what it fuses as about the fourth power.
pub const REACTOR_STELLARATOR: Tokamak = Tokamak {
    major_radius_m: 13.0,
    minor_radius_m: 2.199,
    elongation: 1.0,
    triangularity: 0.0,
    gap_m: REACTOR_OWN_COILS.design.gap_m,
    leg: SHORT_LEG,
    field_t: 8.28,
    coils: 16,
    current_a: 0.0,
    coils_twist: 0.418,
    needs_current: false,
    loses_helium: 0.10,
};

/// How far outside its plasma its wall stands, across it, in metres.
///
/// **Why this value.** **Chosen**: what leaks out lands on the same stripes at `0.1 m` and at `0.2`, and the further off the narrower; but the blanket needs the room.
///
/// **Used by.** [`stellarator_parts`](crate::projects::fluids::stellarator_parts), and the scene.
///
/// **If you change it.** Further off, and its plates are fewer but its blanket is thinner.
pub const REACTOR_STELLARATOR_WALL_M: f64 = 0.15;

/// How far what leaks out wanders across the field as it goes along it: `d = χ/v`, in square metres a metre.
///
/// **Why this value.** `1 m²/s`, as K. A. Garcia et al. (2023), arXiv:2307.10971, §3, take it, over the `88 km/s` of an ion of deuterium and tritium at `100 eV`. How it would be in a machine like this is not known. They have `4.4e-7`, for electrons of `15 eV` in a machine a hundredth as large round.
///
/// **Used by.** As [`REACTOR_STELLARATOR_WALL_M`].
///
/// **If you change it.** A quarter of it halves the plates, and four times as much doubles them, in the same places.
pub const REACTOR_STELLARATOR_WANDERS_M: f64 = 1.1e-5;

/// How many field lines are followed to find where that lands.
///
/// **Why this value.** **Chosen**: with their likenesses some ten on each cell of a stripe, in some seconds.
///
/// **Used by.** As [`REACTOR_STELLARATOR_WALL_M`].
///
/// **If you change it.** More, and the plates' edges are smoother but it takes longer to start.
pub const REACTOR_STELLARATOR_STRIKES: usize = 12_000;

/// The share of what leaks out that lands on its plates.
///
/// **Why this value.** **Chosen**: what lands beside them is spread so thinly that the bare wall bears it.
///
/// **Used by.** As [`REACTOR_STELLARATOR_WALL_M`].
///
/// **If you change it.** More, and there are more plates, which breed no tritium.
pub const REACTOR_STELLARATOR_CAUGHT: f64 = 0.8;

/// The heat on its plates where it is most, over all that is given to them, in square metres to the minus one.
///
/// **Why this value.** `14.2 MW/m²` of `160 MW`: a stellarator four times as large as Wendelstein 7-X, simulated by K. A. Garcia et al. (2026), arXiv:2610.23107, §3 (read 2026-12-28), at the lower of its densities, where little is lost on the way. Its divertor is of another kind, of islands. The field lines followed here
/// spread it some ten times as widely, which is **not** relied on.
///
/// **Used by.** [`plates_w_m2`](crate::projects::fluids::stellarator_parts::plates_w_m2).
///
/// **If you change it.** More, and more has to be radiated before it gets there.
pub const REACTOR_STELLARATOR_PLATES_M2: f64 = 14.2 / 160.0;

/// What goes in and out between its coils: what for, how far round and which way about the plasma's middle (degrees), and how wide from its middle, in metres. Each has three likenesses.
///
/// **Why this value.** **Chosen**, where a scan of all ways out finds most room between the coils' cases and beside the shell. The launchers are `2.5 m²` each for the `38 MW` each gives while it is lit; the salt goes through its pipes at some `2 m/s`.
///
/// **Used by.** [`fittings`](crate::projects::fluids::stellarator_parts::fittings).
///
/// **If you change it.** A test holds them clear of the steel and of each other.
pub const REACTOR_STELLARATOR_FITTINGS: [(Fitting, f64, f64, f64); 7] = [
    (Fitting::Launcher, 57.0, 0.0, 0.9),
    (Fitting::Pump, 75.0, -24.0, 0.6),
    (Fitting::Pump, 45.0, -40.0, 0.6),
    (Fitting::Pellets, 75.0, 0.0, 0.15),
    (Fitting::Gas, 27.0, -10.0, 0.1),
    (Fitting::SaltIn, 27.0, -30.0, 0.3),
    (Fitting::SaltOut, 69.0, 20.0, 0.3),
];

/// How far out those go, in metres from the wall.
///
/// **Why this value.** **Chosen**: past the coils' cases. What they are joined to is not drawn.
///
/// **Used by.** As [`REACTOR_STELLARATOR_FITTINGS`].
///
/// **If you change it.** Only how it looks.
pub const REACTOR_STELLARATOR_PIPE_M: f64 = 5.5;

/// How far outside the plasma its salt goes up through the blanket, and along behind it, in metres.
///
/// **Why this value.** **Chosen**: the middle of the blanket, and just inside its back.
///
/// **Used by.** [`salt_courses`](crate::projects::fluids::stellarator_parts::salt_courses).
///
/// **If you change it.** Only how it looks: that it takes the heat up evenly is taken, not reckoned.
pub const REACTOR_STELLARATOR_SALT_M: [f64; 2] = [0.6, 1.0];

/// How many ways of it are drawn from each pipe in to each pipe out, on each side of the plasma.
///
/// **Why this value.** **Chosen**: enough to see it go all round.
///
/// **Used by.** As [`REACTOR_STELLARATOR_SALT_M`].
///
/// **If you change it.** Each carries less.
pub const REACTOR_STELLARATOR_SALT_WAYS: usize = 5;

/// How far round from a pump what leaks out is drawn to go to it, in degrees, and twice as far about the plasma.
///
/// **Why this value.** **Chosen**: half way to the next, about.
///
/// **Used by.** [`exhaust_paths`](crate::projects::fluids::stellarator_parts::exhaust_paths).
///
/// **If you change it.** Only how it looks.
pub const REACTOR_STELLARATOR_PUMP_REACH_DEG: f64 = 15.0;

/// How many ways of it are drawn to each pump at most.
///
/// **Why this value.** **Chosen**, as [`REACTOR_EXHAUST_WAYS`].
///
/// **Used by.** As [`REACTOR_STELLARATOR_PUMP_REACH_DEG`].
///
/// **If you change it.** Only how it looks.
pub const REACTOR_STELLARATOR_EXHAUST_WAYS: usize = 8;

/// How heavy the salt is, in kilograms a cubic metre.
///
/// **Why this value.** `1940 kg/m³` at `950 K`, of the lithium and beryllium fluoride of ARC: Sorbom et al. (2015), as [`REACTOR_SALT_C`], Table 5 (read 2026-12-28).
///
/// **Used by.** [`salt_m_s`](crate::projects::fluids::stellarator_parts::salt_m_s).
///
/// **If you change it.** Lighter, and it goes faster through the same pipes.
pub const REACTOR_SALT_KG_M3: f64 = 1940.0;

/// The current through each square metre of its coils' winding, in amperes.
///
/// **Why this value.** **Chosen**: `20 MA/m²`, as thick as leaves room for their cases and the blanket. The most field in them is `14.3 T`, over what ITER's bear and well under what high-temperature superconductors do.
///
/// **Used by.** As [`REACTOR_STELLARATOR`].
///
/// **If you change it.** Less, and the winding takes the room of its case.
pub const REACTOR_STELLARATOR_WINDING_A_M2: f64 = 20.0e6;

/// How its coils are held.
///
/// **Why this value.** **Chosen**, 2026-12-28: none of it is strained by over nine tenths of what it may be, however finely it is cut: the cases by `0.89`, the shell by `0.69`, the hub by `0.31`, which still rises by a tenth each time it is cut twice as fine. It is `56,000 t`. The cases leave `0.09 m` before the blanket, and all but touch where two coils are nearest. With no hub, and a shell
/// as thin as the cases' walls, the shell bears well over what it may.
///
/// **Used by.** As [`REACTOR_STELLARATOR`].
///
/// **If you change it.** A thinner shell or no hub, and the inner sides are bent.
pub const REACTOR_STELLARATOR_HOLDING: Holding = Holding {
    walls_m: (0.82, 0.35),
    shell_m: 1.2,
    open: 0.2,
    ports: &[],
    hub: (0.3, 0.2),
};

/// Its density (`10²⁰` electrons per cubic metre) and heating (`MW`).
///
/// **Why this value.** **Chosen**: a seventh under the density it could hold and a tenth under the heat its divertor bears, and it gives the grid about `220 MW`. If it holds its heat a tenth worse, `1.2` and `110 MW` still give some `148 MW`; a fifth worse, `1.3` and `143 MW` some `12 MW`.
///
/// **Used by.** As [`REACTOR_STELLARATOR`].
///
/// **If you change it.** Denser, and it nears the density at which its edge would radiate all there is.
pub const REACTOR_STELLARATOR_RUN: (f64, f64) = (1.1, 80.0);

/// Its pellets' volume (`mm³`), the most of them a second, and the gas let in (`Pa m³/s`).
///
/// **Why this value.** [`REACTOR_LARGEST_FUEL`]'s, which has a tenth fewer ions, but up to twice as many a second: **chosen**, as it holds its heat, and with it its ions, for less time.
///
/// **Used by.** As [`REACTOR_STELLARATOR`].
///
/// **If you change it.** As [`REACTOR_ITER_FUEL`].
pub const REACTOR_STELLARATOR_FUEL: (f64, f64, f64) = (155.0, 8.0, 242.0);

/// The most field in its coils' winding, at the field it is run at, in teslas.
///
/// **Why this value.** As reckoned: a test of [`stellarator`](crate::projects::fluids::stellarator) holds it to [`most_t`](crate::physics_utils::plasma::bent::most_t).
///
/// **Used by.** [`stellarator_run`](crate::projects::fluids::stellarator_run).
///
/// **If you change it.** Only what the panel says of the coils changes.
pub const REACTOR_STELLARATOR_COIL_T: f64 = 14.26;

/// How big its cooling towers are, over ITER's.
///
/// **Why this value.** **Chosen**: they cool `1.08 GW` of fusion for ever, over what it is run at by an eighth.
///
/// **Used by.** As [`REACTOR_STELLARATOR`].
///
/// **If you change it.** As [`REACTOR_LARGEST_COOLING`].
pub const REACTOR_STELLARATOR_COOLING: f64 = 6.0;

/// The longest it is heated with all it has to light it, in seconds.
///
/// **Why this value.** **Chosen**: over twice what it takes as shipped, so that one that will not burn is not heated so for ever.
///
/// **Used by.** [`stellarator_run`](crate::projects::fluids::stellarator_run).
///
/// **If you change it.** Too short, and it goes on at the heating asked for before it burns by itself.
pub const REACTOR_STELLARATOR_LIT_S: f64 = 60.0;

/// The share of its density under which one being shut down is let go.
///
/// **Why this value.** **Chosen**: so few ions fuse next to nothing, and hold little heat.
///
/// **Used by.** As [`REACTOR_STELLARATOR_LIT_S`].
///
/// **If you change it.** More, and more heat is left to be lost at once.
pub const REACTOR_STELLARATOR_LET_GO: f64 = 0.2;

/// The table its ions fly by: how many nodes across, both ways, and in how many layers round the half of the ring that the other is like.
///
/// **Why this value.** **Chosen**: with it the field is off by `4` parts in ten thousand at most, and it takes some seconds to make.
///
/// **Used by.** [`Shape`](crate::projects::fluids::stellarator_shape::Shape).
///
/// **If you change it.** Finer, and it takes longer to start.
pub const REACTOR_STELLARATOR_TABLE: [usize; 2] = [97, 96];

/// How many times as finely as they are drawn its coils are cut to reckon how hard its steel is strained.
///
/// **Why this value.** **Chosen**: so cut, the cases come out strained within a hundredth of what they do cut finer still; cut as they are drawn, by eight hundredths too little.
///
/// **Used by.** [`Shape`](crate::projects::fluids::stellarator_shape::Shape).
///
/// **If you change it.** One, and the panel has the steel strained less than it is. More, and it takes longer to start.
pub const REACTOR_STELLARATOR_STRAIN_FINER: usize = 4;

/// The plasma's average temperature its fusion is spread by, in keV.
///
/// **Why this value.** What it comes to as it is run. Where in the plasma it fuses hardly changes with it.
///
/// **Used by.** [`crate::render::stellarator`].
///
/// **If you change it.** Hotter, and helium is made a little further out.
pub const REACTOR_STELLARATOR_KEV: f64 = 6.8;

/// How far out the strongest field is looked for that its ions' step is set by, as a share of the plasma's volume.
///
/// **Why this value.** **Chosen**: past the edge by a fifth of its width. A corner of the table is beside a coil, where the field is many times stronger and no ion that is held gets.
///
/// **Used by.** As [`REACTOR_STELLARATOR_KEV`].
///
/// **If you change it.** Much more, and the ions hardly move.
pub const REACTOR_STELLARATOR_STEP_WITHIN: f32 = 1.4;

/// How much further than the plasma that table goes, in metres.
///
/// **Why this value.** **Chosen**: a helium nucleus's turn is `4 cm`. What gets further is lost.
///
/// **Used by.** As [`REACTOR_STELLARATOR_TABLE`].
///
/// **If you change it.** Much more, and its corners are inside a coil.
pub const REACTOR_STELLARATOR_MARGIN_M: f64 = 0.3;

/// The steps a field line that is drawn is followed in, through half the ring.
///
/// **Why this value.** **Chosen**: one every `30 cm`, which looks smooth.
///
/// **Used by.** As [`REACTOR_STELLARATOR_TABLE`].
///
/// **If you change it.** Fewer, and the lines have corners.
pub const REACTOR_STELLARATOR_LINE_STEPS: usize = 128;

/// How far a cut across it goes from the middle of its ring, in metres, up, down, in and out.
///
/// **Why this value.** The coils are within it.
///
/// **Used by.** As [`REACTOR_STELLARATOR_TABLE`].
///
/// **If you change it.** Less, and the outermost steel is cut off.
pub const REACTOR_STELLARATOR_CUT_M: f64 = 9.6;

/// How many squares such a cut is, each way.
///
/// **Why this value.** **Chosen**: `10 cm` each, about a pixel of the panel.
///
/// **Used by.** As [`REACTOR_STELLARATOR_TABLE`].
///
/// **If you change it.** More, and it takes longer to start. A multiple of eight.
pub const REACTOR_STELLARATOR_CUT_SQUARES: usize = 160;

/// How long its plasma takes to cool once past what it can hold, in seconds, and how long what is left then takes to go.
///
/// **Why this value.** **Chosen**, as no source for a reactor of this size was found: it has no current whose loss would throw the heat out in a thousandth of a second, so it is radiated away over a good part of the time it is held for.
///
/// **Used by.** As [`REACTOR_STELLARATOR_LIT_S`].
///
/// **If you change it.** Shorter, and its wall is warmed by more.
pub const REACTOR_STELLARATOR_COLLAPSE_S: (f64, f64) = (0.5, 0.5);

/// The heat that may go into each metre of its ring, in watts: of its helium and from outside.
///
/// **Why this value.** `21 MW/m`, what our third reactor's divertor takes. By how its plates' heat is reckoned ([`REACTOR_STELLARATOR_PLATES_M2`]) they bear a little more than that, so this is what is met first.
///
/// **Used by.** As [`REACTOR_STELLARATOR`].
///
/// **If you change it.** With `44 MW/m`, about what the Stellaris study allows, it could fuse over twice as much.
pub const REACTOR_STELLARATOR_HEAT_W_M: f64 = 21.0e6;

/// The most its plasma may press, over its field.
///
/// **Why this value.** **Chosen**: `3.5%`. What such a shape bears was not reckoned.
///
/// **Used by.** As [`REACTOR_STELLARATOR`].
///
/// **If you change it.** Nothing: it runs at a third of it.
pub const REACTOR_STELLARATOR_BETA: f64 = 0.035;

/// How many toroidal coils the models have, but for our fourth's, which has what [`REACTOR_SLIM`] says.
///
/// **Why this value.** ITER's; `TF_COILS` in `tools/blender/reactor.py`.
///
/// **Used by.** [`water_pipes`](crate::projects::fluids::reactor_water::water_pipes), for how wide a gap its places were chosen in.
///
/// **If you change it.** Change the model too.
pub const REACTOR_COILS: usize = 18;

/// How wide a coil's case is, round the ring, in metres in ITER.
///
/// **Why this value.** As modelled: `reactor()` in `tools/blender/reactor.py`.
///
/// **Used by.** [`coil`](crate::projects::fluids::reactor_frame::coil).
///
/// **If you change it.** Change the model too.
pub const REACTOR_COIL_WIDE_M: f64 = 0.72;

/// How wide the case of one of our fourth's twenty-four is, at its inner leg and elsewhere, in metres in ITER.
///
/// **Why this value.** At the leg three quarters of [`REACTOR_COIL_WIDE_M`], so that as many more fit side by side there. Elsewhere there is room for more, and it is **chosen**: as narrow all round as at the leg, a case bore `0.95` of what it may, and so was over the nine tenths our design keeps to
/// (`cases_as_narrow_all_round_as_at_the_leg_would_have_too_little_to_spare`).
///
/// **Used by.** [`coil_wide_m`](crate::projects::fluids::reactor_frame::coil_wide_m).
///
/// **If you change it.** Change the model too: `MORE_WIDE` in `tools/blender/reactor.py`. Wider ones are colder to keep, and leave less room between them for the ports.
pub const REACTOR_SLIM_COIL_WIDE_M: (f64, f64) = (0.54, 0.62);

/// ITER's coils' outer and inner outlines: how far in and out each goes, how high, and how far its top leans in, as `d_shape` in `tools/blender/reactor.py` has them; in metres.
///
/// **Why this value.** As modelled.
///
/// **Used by.** As [`REACTOR_COIL_WIDE_M`].
///
/// **If you change it.** Change the model too.
pub const REACTOR_COIL_SHORT: [(f64, f64, f64, f64); 2] =
    [(2.3, 11.2, 6.9, 0.45), (3.12, 10.3, 6.0, 0.45)];

/// How high over its middle the inner leg of those leans on its neighbours, in metres in ITER.
///
/// **Why this value.** **Chosen**: as far as the outline is still within a fifth of a metre of straight.
///
/// **Used by.** As [`REACTOR_COIL_WIDE_M`].
///
/// **If you change it.** Lower, and more of the leg is left to bend.
pub const REACTOR_COIL_STRAIGHT_M: f64 = 3.6;

/// The machine the long-legged ones' coils are shaped for: one its own pull does not bend, in that machine.
///
/// **Why this value.** Between our second and our third in size, slimness and all, as both have the one model: each bears `0.6` of what it may. Shaped for either of them, the other's bore over `0.8`.
///
/// **Used by.** [`coil`](crate::projects::fluids::reactor_frame::coil).
///
/// **If you change it.** `COIL_FOR` in `tools/blender/reactor.py` too, and make the model again.
pub const REACTOR_COIL_FOR: Tokamak = Tokamak {
    major_radius_m: 11.0,
    minor_radius_m: 0.7 * 11.0 * 2.0 / 6.2,
    ..REACTOR_LARGEST
};

/// The long-legged machines' coils: how far out the middle of their inner leg is, in metres in ITER.
///
/// **Why this value.** With [`REACTOR_COIL_DEEP_M`], its face towards the plasma is where ITER's is: `COIL_LEG` in `tools/blender/reactor.py`.
///
/// **Used by.** As [`REACTOR_COIL_WIDE_M`].
///
/// **If you change it.** Change the model too.
pub const REACTOR_COIL_LEG_M: f64 = 2.585;

/// How high they are over their middle, along the winding's, in metres in ITER.
///
/// **Why this value.** With [`REACTOR_COIL_LOW_M`], `2 m` deeper than ITER's for the leg, and as much higher as keeps their case, which goes in further at its shoulder than ITER's, off the vessel: `COIL_HALF` in `tools/blender/reactor.py`.
///
/// **Used by.** As [`REACTOR_COIL_WIDE_M`].
///
/// **If you change it.** Higher ones go further out: that is what keeps them from being bent.
pub const REACTOR_COIL_HALF_M: f64 = 7.6;

/// How far under the plasma's that middle is, in metres in ITER.
///
/// **Why this value.** As [`REACTOR_COIL_HALF_M`]: `COIL_LOW`.
///
/// **Used by.** As [`REACTOR_COIL_WIDE_M`].
///
/// **If you change it.** Change the model too.
pub const REACTOR_COIL_LOW_M: f64 = 0.8;

/// How deep their case is at the inner leg, and elsewhere, in metres in ITER.
///
/// **Why this value.** **Chosen**: at the leg `0.25 m` over ITER's `0.82`, with which it bore a fifth more than its steel may in the largest ([`inner_leg_pa`](crate::projects::fluids::reactor_frame::inner_leg_pa)); elsewhere a tenth over ITER's. `COIL_DEEP` in `tools/blender/reactor.py`.
///
/// **Used by.** As [`REACTOR_COIL_WIDE_M`].
///
/// **If you change it.** Thinner bears more. Deeper at the leg leaves less room for the solenoid: [`REACTOR_MODULES_LONG_M`].
pub const REACTOR_COIL_DEEP_M: (f64, f64) = (1.07, 1.0);

/// How much further out than the leg it has become as deep as it is elsewhere, in metres in ITER.
///
/// **Why this value.** **Chosen**, so that it is deep already where the leg ends and it begins to bend: over `1.5 m` more of it was thin where it is bent most.
///
/// **Used by.** As [`REACTOR_COIL_WIDE_M`].
///
/// **If you change it.** Change the model too: `long_coil` and what follows it in `tools/blender/reactor.py`.
pub const REACTOR_COIL_DEEPENS_M: f64 = 0.6;

/// How many points a coil's middle is reckoned at.
///
/// **Why this value.** Twice as many change no strain by a hundredth.
///
/// **Used by.** As [`REACTOR_COIL_WIDE_M`].
///
/// **If you change it.** Few make corners of its bends, and bend it there.
pub const REACTOR_COIL_POINTS: usize = 200;

/// How many cassettes the divertor has.
///
/// **Why this value.** ITER's, three to a coil: *Plant Description Document* (2001), ch. 2.4, §2.4.3; `CASSETTES` in `tools/blender/reactor.py`.
///
/// **Used by.** [`checks`](crate::projects::fluids::reactor_frame::checks).
///
/// **If you change it.** Change the model too. Fewer bear more each.
pub const REACTOR_CASSETTES: usize = 54;

/// The middle of what carries a cassette, from its inner rail to its outer, `(R, Z)` in ITER's metres.
///
/// **Why this value.** **Chosen**: along the vessel's wall, some `7 cm` off it as ITER's cassettes are, and under all the ways the gas goes: `CARRIER` in `tools/blender/reactor.py`.
///
/// **Used by.** [`carrier`](crate::projects::fluids::reactor_frame::carrier).
///
/// **If you change it.** Change the model too.
pub const REACTOR_CARRIER_M: [(f64, f64); 17] = [
    (4.24, -4.85),
    (4.33, -5.25),
    (4.45, -5.70),
    (4.60, -6.02),
    (4.82, -6.25),
    (5.15, -6.42),
    (5.55, -6.54),
    (5.95, -6.61),
    (6.35, -6.66),
    (6.70, -6.65),
    (7.02, -6.54),
    (7.30, -6.39),
    (7.56, -6.16),
    (7.76, -5.88),
    (7.92, -5.55),
    (8.04, -5.20),
    (8.12, -4.90),
];

/// The first of those from which it is narrow, for the ducts to go by.
///
/// **Why this value.** `CARRIER_NARROWS` in `tools/blender/reactor.py`.
///
/// **Used by.** As [`REACTOR_CARRIER_M`].
///
/// **If you change it.** Change the model too.
pub const REACTOR_CARRIER_NARROWS: usize = 9;

/// How deep it is, in metres in ITER, and how much of its cassette's share of the ring it takes up: before that and after.
///
/// **Why this value.** **Chosen**, deeper where it is narrow, until it bore half of what it may: `CARRIER_DEEP` and `CARRIER_SPAN` in `tools/blender/reactor.py`.
///
/// **Used by.** As [`REACTOR_CARRIER_M`].
///
/// **If you change it.** Change the model too.
pub const REACTOR_CARRIER_SECTIONS: [(f64, f64); 2] = [(0.24, 0.92), (0.30, 0.22)];

/// How much of it is steel, the rest being water.
///
/// **Why this value.** ITER's cassettes': `21%` is channels. *Plant Description Document* (2001), ch. 2.4, §2.4.6 (read 2026-12-27).
///
/// **Used by.** As [`REACTOR_CARRIER_M`].
///
/// **If you change it.** Less steel bears more.
pub const REACTOR_CARRIER_SOLID: f64 = 0.79;

/// The parts of a long-legged divertor, and what each stands on: the inner plate, what is between the legs, what is outside them, and the plate at the leg's end.
///
/// **Why this value.** As modelled: `STRUTS` in `tools/blender/reactor.py`. How wide the first two's are is what they need: as narrow as the others', those under what is between the legs bore half as much again as they may.
///
/// **Used by.** [`struts_pa`](crate::projects::fluids::reactor_frame::struts_pa).
///
/// **If you change it.** Change the model too.
pub const REACTOR_HELD: [Held; 4] = [
    Held {
        from_to: [(4.12, -3.95), (4.90, -4.97)],
        struts: &[Strut {
            foot: [(4.47, -5.35), (4.80, -6.08)],
            top: [(4.60, -4.98), (4.86, -4.96)],
            share: 0.44,
        }],
    },
    Held {
        from_to: [(5.22, -4.45), (5.98, -6.20)],
        struts: &[Strut {
            foot: [(5.42, -6.40), (6.02, -6.53)],
            top: [(5.70, -5.82), (5.98, -6.17)],
            share: 0.44,
        }],
    },
    Held {
        from_to: [(7.10, -4.00), (6.90, -5.50)],
        struts: &[Strut {
            foot: [(7.86, -5.45), (7.95, -4.95)],
            top: [(7.14, -5.40), (7.29, -5.05)],
            share: 0.22,
        }],
    },
    Held {
        from_to: [(6.27, -6.104), (7.12, -5.75)],
        struts: &[
            Strut {
                foot: [(6.36, -6.58), (6.66, -6.56)],
                top: [(6.38, -6.23), (6.62, -6.14)],
                share: 0.44,
            },
            Strut {
                foot: [(6.92, -6.50), (7.14, -6.42)],
                top: [(6.86, -6.03), (7.08, -5.93)],
                share: 0.22,
            },
        ],
    },
];

/// The vessel's inner wall at the middle: how far out it begins, how thick each of its two shells is, and how thick it is in all; in metres in ITER.
///
/// **Why this value.** As modelled; the shells are ITER's `60 mm`: *Plant Description Document* (2001), ch. 2.2, Table 2.2-1 (read 2026-12-27).
///
/// **Used by.** [`checks`](crate::projects::fluids::reactor_frame::checks).
///
/// **If you change it.** Change the model too.
pub const REACTOR_INNER_WALL_M: (f64, f64, f64) = (3.25, 0.06, 0.35);

/// The tritium bred for each burned, with a long leg carved into the blanket.
///
/// **Why this value.** ARC's: `1.08` with it (Kuang et al. (2018), arXiv:1809.10555, §4.3, read 2026-12-27), `1.1` without.
///
/// **Used by.** [`ReactorMachine::plant`](crate::projects::fluids::reactor::ReactorMachine::plant).
///
/// **If you change it.** At `1` none is made for the next reactor, and what decays is not made up.
pub const REACTOR_LEG_BREEDS: f64 = 1.08;

/// The most of the discharge's time that passes before its limits are looked at again, in seconds.
///
/// **Why this value.** Chosen: a frame's at a pace of `20`, the most there once was; a third of the second a plasma may be past a limit.
///
/// **Used by.** `render::reactor`.
///
/// **If you change it.** Longer, and the protection acts too late at a quick pace.
pub const REACTOR_LOOKED_AT_S: f64 = 1.0 / 3.0;

/// The step a reactor is run by with no window, in seconds of the discharge.
///
/// **Why this value.** Chosen: three frames' at a pace of `1`, so nearly as fine as it is watched. A third of it gives the same powers within two hundredths (`a_finer_step_gives_the_same`).
///
/// **Used by.** [`reactor_run`](crate::projects::fluids::reactor_run) and [`reactor_record`](crate::projects::fluids::reactor_record).
///
/// **If you change it.** At [`REACTOR_LOOKED_AT_S`], which is only the most the view ever takes, the guard sees a plasma go too late: one it would have turned down is lost.
pub const REACTOR_RUN_STEP_S: f64 = 0.05;

/// The most times they are looked at in one frame.
///
/// **Why this value.** Chosen: some `5 ms` of a frame for a large machine, and enough for a pace of `200` at `30` frames a second.
///
/// **Used by.** As [`REACTOR_LOOKED_AT_S`].
///
/// **If you change it.** Less, and a ramp or a slow frame falls behind the pace sooner.
pub const REACTOR_LOOKS_MOST: usize = 20;

/// The rings round the outside of a machine with ITER's divertor: each one's middle, `(R, Z)`, and how wide and how high it is; in metres in ITER, from the top down.
///
/// **Why this value.** As modelled: `reactor()` in `tools/blender/reactor.py`. About where ITER's six are drawn, in generic sizes.
///
/// **Used by.** [`windings`](crate::projects::fluids::reactor_frame::windings).
///
/// **If you change it.** Change the model too. Nearer the plasma, they need less current.
pub const REACTOR_RINGS_SHORT_M: [[f64; 4]; 6] = [
    [4.0, 7.75, 0.95, 0.9],
    [8.7, 6.9, 0.7, 0.65],
    [12.0, 3.3, 0.7, 0.95],
    [12.0, -2.4, 0.65, 0.95],
    [8.7, -6.9, 0.8, 0.8],
    [4.2, -7.75, 1.3, 0.9],
];

/// Those of a long-legged one.
///
/// **Why this value.** As [`REACTOR_RINGS_SHORT_M`], moved out past its coils.
///
/// **Used by.** As that.
///
/// **If you change it.** As that.
pub const REACTOR_RINGS_LONG_M: [[f64; 4]; 6] = [
    [4.0, 7.75, 0.95, 0.9],
    [8.7, 7.6, 0.7, 0.65],
    [13.65, 3.2, 0.7, 0.95],
    [13.75, -4.6, 0.65, 0.95],
    [9.3, -9.1, 0.8, 0.8],
    [4.35, -9.2, 1.3, 0.9],
];

/// The solenoid: how many modules it has, where the first begins and how high each is with its gap, that gap, and from how far out to how far; in metres in ITER.
///
/// **Why this value.** As modelled; ITER has six.
///
/// **Used by.** [`windings`](crate::projects::fluids::reactor_frame::windings).
///
/// **If you change it.** Change the model too.
pub const REACTOR_MODULES_M: (usize, f64, f64, f64, [f64; 2]) =
    (6, -6.45, 2.15, 0.08, [1.35, 2.15]);

/// From how far out to how far the long-legged machines' solenoid goes instead, in metres in ITER.
///
/// **Why this value.** As far off the toroidal coils' inner leg as ITER's is, that leg being deeper: `LONG_SOLENOID` in `tools/blender/reactor.py`.
///
/// **Used by.** As [`REACTOR_MODULES_M`].
///
/// **If you change it.** Change the model too. A slimmer one needs more field for the same flux.
pub const REACTOR_MODULES_LONG_M: [f64; 2] = [1.35, 1.90];

/// From where to where along the coils' middle a brace goes, how thick it is, and whether the cases lean on it all along.
pub type Plate = ([(f64, f64); 2], f64, bool);

/// What braces the toroidal coils of a machine with ITER's divertor against one another, from the top of the inner leg round the outside to its bottom: from where to where along the coils' middle, `(R, Z)`, how thick it is, and whether the cases lean on it all along; in metres in ITER.
///
/// **Why this value.** After ITER's (*Plant Description Document*, G A0 FDR 1 01-07-13 R1.0 (2001), ch. 2.1, §2.1.2.1, read 2026-12-27): keys where the coils leave the inner leg, above and below, and four *outer intercoil structures*, "located respectively above the upper ports", above and below the ports at the middle, and
/// "below the divertor ports", of plates "with a thickness of about 130 mm". How far each goes is **chosen**, between the ports, ducts and pipes as they are drawn; and how thick the keys are together.
///
/// **Used by.** [`braced`](crate::projects::fluids::reactor_frame::braced).
///
/// **If you change it.** Change the model too: `BRACES` in `tools/blender/reactor.py`.
pub const REACTOR_BRACES_SHORT_M: [Plate; 6] = [
    ([(2.71, 3.7), (3.9, 6.2)], 0.5, true),
    ([(6.2, 6.4), (8.0, 5.6)], 0.13, false),
    ([(9.75, 3.9), (10.6, 1.5)], 0.13, false),
    ([(10.6, -1.5), (9.75, -3.9)], 0.13, false),
    ([(6.9, -6.1), (5.0, -6.45)], 0.13, false),
    ([(3.9, -6.2), (2.71, -3.7)], 0.5, true),
];

/// Those of a long-legged one.
///
/// **Why this value.** As [`REACTOR_BRACES_SHORT_M`]; the plates half as thick again, for coils that are pushed four times as hard.
///
/// **Used by.** As that.
///
/// **If you change it.** As that.
pub const REACTOR_BRACES_LONG_M: [Plate; 6] = [
    ([(2.585, 3.7), (3.9, 6.0)], 0.5, true),
    ([(6.3, 6.8), (8.8, 6.1)], 0.2, false),
    ([(11.0, 4.7), (13.05, 1.2)], 0.2, false),
    ([(13.25, -1.2), (11.3, -5.9)], 0.2, false),
    ([(9.9, -7.2), (6.0, -8.4)], 0.2, false),
    ([(3.9, -7.6), (2.585, -5.3)], 0.5, true),
];

/// How many stretches a coil's inner leg is cut into, when it is pushed sideways.
///
/// **Why this value.** About as long as those of the rest of it. It is held by its neighbours all along.
///
/// **Used by.** [`braced`](crate::projects::fluids::reactor_frame::braced).
///
/// **If you change it.** More take longer, as their cube.
pub const REACTOR_COIL_LEG_PIECES: usize = 48;

/// How much water goes through ITER's vessel, its divertor and its blanket, in kilograms a second.
///
/// **Why this value.** "ITER Plant Description Document", G A0 FDR 1 01-07-13 R1.0 (2001), read 2026-12-28: table 2.2-3 (two loops together), table 2.4-2 and table 2.3.2-3 (three loops together). The divertor's loop has `1000`, as it cools two limiters too (table 3.3.3-2).
///
/// **Used by.** [`Circuit::kg_s`](crate::projects::fluids::reactor_water::Circuit::kg_s).
///
/// **If you change it.** More streaks. What warms the water is reckoned from the heat it was designed for: [`REACTOR_WATER_LOADS_W`].
pub const REACTOR_WATER_KG_S: [f64; 3] = [950.0, 734.0, 3378.0];

/// How much the vessel's water warms on its way.
///
/// **Why this value.** As [`REACTOR_WATER_KG_S`], table 2.2-3: `10 MW` in it. It is not reckoned from what a plasma does.
///
/// **Used by.** [`Circuit::from_to_c`](crate::projects::fluids::reactor_water::Circuit::from_to_c).
///
/// **If you change it.** Only its colour and what the panel says.
pub const REACTOR_VESSEL_RISE_C: f64 = 2.5;

/// The vessel's outside: how far in and out it goes, half its height and how far its D leans, in metres in ITER.
///
/// **Why this value.** `VESSEL` in `tools/blender/reactor.py`.
///
/// **Used by.** [`reactor_water`](crate::projects::fluids::reactor_water).
///
/// **If you change it.** Change the model too.
pub const REACTOR_VESSEL_D: [f64; 4] = [3.25, 9.7, 5.65, 0.35];

/// How much further down and out that goes with a long leg, in metres in ITER.
///
/// **Why this value.** `LONG_DOWN` and `LONG_OUT` in `tools/blender/reactor.py`.
///
/// **Used by.** As [`REACTOR_VESSEL_D`].
///
/// **If you change it.** As [`REACTOR_VESSEL_D`].
pub const REACTOR_VESSEL_DEEPER_M: [f64; 2] = [1.6, 1.1];

/// How thick each of the vessel's shells is, in metres in ITER.
///
/// **Why this value.** `SHELL_M` in `tools/blender/reactor.py`.
///
/// **Used by.** As [`REACTOR_VESSEL_D`].
///
/// **If you change it.** As [`REACTOR_VESSEL_D`].
pub const REACTOR_VESSEL_SHELL_M: f64 = 0.06;

/// How far apart they are.
///
/// **Why this value.** `GAP_M` in `tools/blender/reactor.py`.
///
/// **Used by.** As [`REACTOR_VESSEL_D`].
///
/// **If you change it.** As [`REACTOR_VESSEL_D`].
pub const REACTOR_VESSEL_GAP_M: f64 = 0.23;

/// The D of the back of the blanket's modules and that of their front, as [`REACTOR_VESSEL_D`].
///
/// **Why this value.** `back` and `front` of `tools/blender/reactor.py`, which made the model.
///
/// **Used by.** As [`REACTOR_VESSEL_D`].
///
/// **If you change it.** Change the model too.
pub const REACTOR_MODULE_D: [[f64; 4]; 2] = [[3.68, 9.27, 5.2, 0.35], [4.06, 8.42, 4.05, 0.45]];

/// The rows of the blanket's modules: how many, and from which angle to which, in degrees from the outside up.
///
/// **Why this value.** `BLANKET_MODULES`, `low` and `high` in `tools/blender/reactor.py`.
///
/// **Used by.** As [`REACTOR_VESSEL_D`].
///
/// **If you change it.** As [`REACTOR_VESSEL_D`].
pub const REACTOR_BLANKET_ROWS: (usize, f64, f64) = (11, -48.0, 226.0);

/// How far off the vessel's wall the blanket's water comes and goes, in metres in ITER.
///
/// **Why this value.** **Chosen**, side by side in the `8 cm` there are behind the modules.
///
/// **Used by.** As [`REACTOR_VESSEL_D`].
///
/// **If you change it.** Further, and it goes through the modules.
pub const REACTOR_MANIFOLDS_M: [f64; 2] = [0.02, 0.06];

/// How far from a module's back to its front the water is that cools its front.
///
/// **Why this value.** **Chosen**: just behind it.
///
/// **Used by.** As [`REACTOR_VESSEL_D`].
///
/// **If you change it.** At `1` it is on the face the plasma sees; more, and it is in the plasma's chamber.
pub const REACTOR_MODULE_WATER_DEEP: f64 = 0.86;

/// The way of the water through a cassette, `(R, Z)` in ITER's metres, and how much of its heat it has there.
///
/// **Why this value.** The order of the parts and the heat are ITER's: fig. 2.4-8 of the document of [`REACTOR_WATER_KG_S`] has it at `100 °C` as it comes, `126` after the outer plate, `141` after the inner, `150` after what is between them and `151` as it goes. Which way it goes along each, and where, is **chosen**: within the
/// plates of `tools/blender/reactor.py`, what they stand on and, between those, against the wall.
///
/// **Used by.** [`courses`](crate::projects::fluids::reactor_water::courses).
///
/// **If you change it.** Off those, and it is in the open: the tests say so.
pub const REACTOR_SHORT_CASSETTE_WATER: [((f64, f64), f64); 23] = [
    ((6.87, -4.60), 0.0),
    ((6.82, -4.40), 0.0),
    ((6.80, -4.20), 0.0),
    ((6.52, -4.27), 0.05),
    ((6.10, -4.65), 0.27),
    ((5.68, -4.94), 0.51),
    ((5.81, -4.96), 0.52),
    ((5.90, -5.16), 0.52),
    ((5.50, -5.13), 0.53),
    ((5.22, -5.13), 0.53),
    ((4.88, -5.10), 0.53),
    ((4.79, -4.92), 0.54),
    ((4.29, -4.35), 0.80),
    ((4.62, -4.93), 0.82),
    ((4.82, -5.16), 0.84),
    ((5.13, -5.18), 0.84),
    ((5.13, -4.75), 0.84),
    ((5.22, -4.53), 0.91),
    ((5.31, -4.75), 0.98),
    ((5.31, -5.18), 0.98),
    ((5.60, -5.17), 0.99),
    ((6.00, -5.10), 1.0),
    ((6.30, -5.02), 1.0),
];

/// The same through one of the long-legged machines', whose carrier it goes through between the parts.
///
/// **Why this value.** As [`REACTOR_SHORT_CASSETTE_WATER`].
///
/// **Used by.** As that.
///
/// **If you change it.** As that.
pub const REACTOR_LONG_CASSETTE_WATER: [((f64, f64), f64); 37] = [
    ((7.90, -5.68), 0.0),
    ((7.74, -5.88), 0.0),
    ((7.54, -6.14), 0.0),
    ((7.28, -6.36), 0.0),
    ((7.03, -6.49), 0.0),
    ((6.98, -6.10), 0.0),
    ((7.03, -5.87), 0.0),
    ((6.75, -5.98), 0.25),
    ((6.43, -6.12), 0.51),
    ((6.50, -6.30), 0.52),
    ((6.45, -6.60), 0.52),
    ((5.95, -6.58), 0.52),
    ((5.55, -6.51), 0.52),
    ((5.15, -6.39), 0.52),
    ((4.84, -6.22), 0.52),
    ((4.79, -6.00), 0.53),
    ((4.74, -5.50), 0.53),
    ((4.79, -4.92), 0.53),
    ((4.29, -4.35), 0.80),
    ((4.63, -4.94), 0.82),
    ((4.62, -5.45), 0.83),
    ((4.785, -5.98), 0.83),
    ((4.81, -6.29), 0.83),
    ((5.15, -6.45), 0.84),
    ((5.65, -6.52), 0.84),
    ((5.76, -6.20), 0.84),
    ((5.76, -5.86), 0.85),
    ((5.43, -5.23), 0.88),
    ((5.22, -4.72), 0.91),
    ((5.32, -4.62), 0.92),
    ((5.55, -5.12), 0.94),
    ((5.92, -5.80), 0.97),
    ((5.96, -6.08), 0.98),
    ((5.95, -6.58), 0.98),
    ((6.35, -6.69), 0.99),
    ((6.70, -6.68), 0.99),
    ((7.04, -6.57), 1.0),
];

/// Where round the vessel's D the lower pipes come through its wall, in radians from the outside up.
///
/// **Why this value.** **Chosen**: beside the pumps' ducts.
///
/// **Used by.** As [`REACTOR_VESSEL_D`].
///
/// **If you change it.** They must be clear of the coils: a test sees to it.
pub const REACTOR_WATER_IN_RAD: f64 = -1.1;

/// How far out they are level with the duct, in metres in ITER.
///
/// **Why this value.** **Chosen**, just off the wall.
///
/// **Used by.** As [`REACTOR_VESSEL_D`].
///
/// **If you change it.** As [`REACTOR_WATER_IN_RAD`].
pub const REACTOR_WATER_LOW_M: f64 = 7.3;

/// The manifolds, for what comes to the vessel and what goes from it, the divertor's two and the blanket's two: where each is, `(R, Z)` in ITER's metres; how far beside the middle of a gap between two coils its pipes are, in degrees; and how much higher than the
/// duct they run, in metres.
///
/// **Why this value.** Above or below as ITER's are ("Plant Description Document", ch. 3.3, §3.3.3.1); where is **chosen**, clear of the coils, what braces them, the rings, the ducts and the pumps.
///
/// **Used by.** As [`REACTOR_VESSEL_D`].
///
/// **If you change it.** As [`REACTOR_WATER_IN_RAD`].
pub const REACTOR_MANIFOLDS: [((f64, f64), f64, f64); 6] = [
    ((11.7, -8.0), -5.0, 0.0),
    ((10.4, 7.4), 0.0, 0.0),
    ((11.1, -8.0), 5.0, 0.2),
    ((10.5, -8.0), 5.0, -0.2),
    ((11.0, 7.4), -3.5, 0.0),
    ((11.6, 7.4), 3.5, 0.0),
];

/// How wide inside the vessel's, the divertor's and the blanket's manifolds and mains are, in metres in ITER.
///
/// **Why this value.** Their loops' pipes: "Plant Description Document", ch. 3.3, tables 3.3.3-3, 3.3.3-2 and 3.3.3-1. ITER has two of the first and three of the last.
///
/// **Used by.** [`water_pipes`](crate::projects::fluids::reactor_water::water_pipes).
///
/// **If you change it.** Only the look.
pub const REACTOR_MANIFOLD_WIDE_M: [f64; 3] = [0.33, 0.514, 0.514];

/// How wide a pipe from there into the machine is, in metres in ITER.
///
/// **Why this value.** As much room as the eight pipes of `60 mm` that feed the blanket's manifolds at a port have together: "Plant Description Document", ch. 2.3, §2.3.6. The others are **taken** to be as wide.
///
/// **Used by.** As [`REACTOR_MANIFOLD_WIDE_M`].
///
/// **If you change it.** Only the look.
pub const REACTOR_WATER_BRANCH_M: f64 = 0.17;

/// Where the mains go off: how far out a manifold would be from which one went off without a rise, and how far out they end, in metres in ITER.
///
/// **Why this value.** **Chosen**, so that they pass each other. What they come from, ITER's heat exchangers in a building of their own, is not drawn.
///
/// **Used by.** As [`REACTOR_VESSEL_D`].
///
/// **If you change it.** Only the look.
pub const REACTOR_MAIN_M: (f64, f64) = (13.0, 17.0);

/// How far round a bend the water's way goes from one point to the next, in radians.
///
/// **Why this value.** Three degrees: under `2 cm` off the arc in the largest.
///
/// **Used by.** As [`REACTOR_VESSEL_D`].
///
/// **If you change it.** More shows corners.
pub const REACTOR_WATER_BEND_RAD: f64 = 0.052;

/// How far inside the opening the water beside it is drawn, in radians.
///
/// **Why this value.** **Chosen**: some `4 cm`, just off the cut face.
///
/// **Used by.** As [`REACTOR_VESSEL_D`].
///
/// **If you change it.** At `0` it is half hidden in what is cut.
pub const REACTOR_WATER_SHOWN_RAD: f64 = 0.005;

/// How much water one streak stands for: kilograms a second, times how many metres apart streaks are.
///
/// **Why this value.** **Chosen**: they are some `2 m` apart in the vessel beside the opening, and too many to count in the mains.
///
/// **Used by.** [`Course::streaks`](crate::projects::fluids::reactor_water::Course::streaks).
///
/// **If you change it.** Less draws more: all are worked out every frame.
pub const REACTOR_WATER_STREAK_KG_M_S: f64 = 50.0;

/// How fast they go, in metres a second.
///
/// **Why this value.** **Chosen**. In ITER's mains and manifolds it is `6 m/s` ("Plant Description Document", table 3.3.3-1 and §2.3.6), and far slower between the vessel's shells.
///
/// **Used by.** [`water_streaks`](crate::projects::fluids::reactor_water::water_streaks).
///
/// **If you change it.** Only the look.
pub const REACTOR_WATER_M_S: f64 = 3.0;

/// How long one is, in metres.
///
/// **Why this value.** **Chosen**, short enough for the bends in a cassette.
///
/// **Used by.** As [`REACTOR_WATER_M_S`].
///
/// **If you change it.** Only the look.
pub const REACTOR_WATER_STREAK_M: f64 = 0.45;

/// Of how many pieces.
///
/// **Why this value.** The fewest that go round those bends.
///
/// **Used by.** As [`REACTOR_WATER_M_S`].
///
/// **If you change it.** More take longer, every frame.
pub const REACTOR_WATER_PIECES: usize = 3;

/// The temperatures at which it is drawn coolest and warmest, in `°C`.
///
/// **Why this value.** As ITER's comes in, and as its divertor's goes out: [`REACTOR_SHORT_CASSETTE_WATER`].
///
/// **Used by.** [`warmth`](crate::projects::fluids::reactor_water::warmth).
///
/// **If you change it.** The panel's words for it too.
pub const REACTOR_WATER_SHOWN_C: (f64, f64) = (100.0, 150.0);

/// Where the lines of the solenoid's, the ring coils' and the plasma's field start in each plane, `(R, Z)` in metres in ITER.
///
/// **Why this value.** **Chosen**: one just outside the plasma, three further out.
///
/// **Used by.** [`loops`](crate::projects::fluids::reactor_magnets::loops).
///
/// **If you change it.** Only which lines are drawn. In a winding, or in the plasma, whose current is taken as so many rings here, one goes wrong.
pub const REACTOR_MAGNET_SEEDS_M: [(f64, f64); 4] =
    [(9.0, 0.5), (10.4, 0.5), (12.6, 0.5), (14.2, 0.5)];

/// Where the tubes of the toroidal coils' field are drawn, `(R, Z)` in metres in ITER.
///
/// **Why this value.** **Chosen**: through the plasma's chamber, from its inner side, where it is strongest, to its outer.
///
/// **Used by.** [`tubes`](crate::projects::fluids::reactor_magnets::tubes).
///
/// **If you change it.** Outside the coils there is no such field.
pub const REACTOR_MAGNET_ROUNDS_M: [(f64, f64); 7] = [
    (4.6, 2.2),
    (4.6, -1.4),
    (6.2, 0.5),
    (6.2, 3.4),
    (6.2, -2.6),
    (7.8, 1.6),
    (7.8, -0.8),
];

/// How thick those tubes are at the plasma's middle, from their own middle out, in metres in ITER. Elsewhere they are as thick as holds the same flux.
///
/// **Why this value.** **Chosen**: a body to each, and room between them.
///
/// **Used by.** [`tubes`](crate::projects::fluids::reactor_magnets::tubes).
///
/// **If you change it.** Thicker, and they run into one another.
pub const REACTOR_MAGNET_TUBE_M: f64 = 0.32;

/// How many sides they have.
///
/// **Why this value.** Round to the eye.
///
/// **Used by.** As [`REACTOR_MAGNET_TUBE_M`].
///
/// **If you change it.** Fewer show corners.
pub const REACTOR_MAGNET_TUBE_SIDES: usize = 24;

/// How many squares of the machine's cut lie between two places the field of the solenoid, the rings and the plasma is worked out at for its map.
///
/// **Why this value.** `16 cm` in ITER, a fifth of the solenoid's winding; between, it is taken evenly. At every square it would take sixteen times as long, some seconds.
///
/// **Used by.** [`field_squares`](crate::projects::fluids::reactor_magnets::field_squares).
///
/// **If you change it.** More, and the map blurs at the windings.
pub const REACTOR_MAGNET_MAP_EVERY: usize = 4;

/// How far apart the points of a line are, in metres in ITER.
///
/// **Why this value.** Halving it moves no line by as much as it is wide: the flux along each keeps to a two hundredth of the plasma's (tested).
///
/// **Used by.** [`loops`](crate::projects::fluids::reactor_magnets::loops).
///
/// **If you change it.** Longer cuts corners round the coils; shorter takes more points, up to [`REACTOR_MAGNET_POINTS`].
pub const REACTOR_MAGNET_STEP_M: f64 = 0.2;

/// The most points on a line.
///
/// **Why this value.** Enough for twice the height of what is drawn, there and back, at that step.
///
/// **Used by.** As [`REACTOR_MAGNET_STEP_M`].
///
/// **If you change it.** Fewer, and the longest end in the open.
pub const REACTOR_MAGNET_POINTS: usize = 400;

/// How far from the axis, and how far up and down, the field is drawn, in metres in ITER.
///
/// **Why this value.** **Chosen**: round the coils, whose rings are within `12 m` and `8 m`, with room for a line to turn.
///
/// **Used by.** As [`REACTOR_MAGNET_STEP_M`].
///
/// **If you change it.** The field goes on for ever, ever weaker.
pub const REACTOR_MAGNET_BOX_M: (f64, f64) = (17.0, 13.0);

/// The weakest and the strongest field told apart by colour, in teslas.
///
/// **Why this value.** **Chosen**: from a few thousand times the Earth's, outside the coils, to over what is at their inner legs.
///
/// **Used by.** [`shade`](crate::projects::fluids::reactor_magnets::shade).
///
/// **If you change it.** The panel's words for it too.
pub const REACTOR_MAGNET_SHOWN_T: (f64, f64) = (0.1, 15.0);

/// Where those up the solenoid's bore start, over how far its winding is from the axis.
///
/// **Why this value.** **Chosen**: spread over the bore.
///
/// **Used by.** As [`REACTOR_MAGNET_SEEDS_M`].
///
/// **If you change it.** At `1` one starts in the winding.
pub const REACTOR_MAGNET_BORE: [f64; 3] = [0.25, 0.55, 0.85];

/// How much of a toroidal coil's case, through, its winding is; it lies in its middle.
///
/// **Why this value.** As modelled: `winding` in `reactor()` of `tools/blender/reactor.py`, from `0.28` to `0.72` of the way through.
///
/// **Used by.** [`field_squares`](crate::projects::fluids::reactor_magnets::field_squares), [`winding_face_m`](crate::projects::fluids::reactor_magnets::winding_face_m).
///
/// **If you change it.** Change the model too.
pub const REACTOR_COIL_WOUND: f64 = 0.44;
