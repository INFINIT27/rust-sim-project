//! Every constant the `render` layer reads.
//!
//! Per `.claude/steering/constants.md` this is the layer's only constants module.
//! Nothing about *time* is here: the frame-step cap and the clock scales belong to
//! [`crate::time::constants`], and the shipped scene's own scale is
//! [`crate::constants::TWO_BODY_TIME_SCALE`], because `core` builds the scene those
//! timings belong to.
//!
//! # Sections
//!
//! - **The background** — [`BACKGROUND_COLOR`], what the camera clears to.
//! - **Eclipse shadows** — [`MAX_ECLIPSE_OCCLUDERS`] and [`ECLIPSE_SHADER_PATH`], the analytic
//!   shadow a body casts on another.
//! - **Surfaces** — the `SURFACE_*` values, [`RING_SAMPLES`] and [`SATURN_RINGS_KM`], behind
//!   [`crate::render::surfaces`]: when a planet's model is loaded and how fast it may be seen to turn.
//! - **Starlight** — the `STAR_*` values: a luminous prop lights the scene from its own
//!   position, with inverse-square falloff, instead of everything being lit by a fixed
//!   directional light.
//! - **Lighting** — where
//!   [`spawn_scene_entities`](crate::render::plugin::spawn_scene_entities) puts the
//!   light. The *camera* pose is per experiment and arrives via
//!   [`crate::projects::interstellar::catalog::ExperimentSpec`].
//! - **Mesh proxies** — [`LINE_VISUAL_THICKNESS_UNITS`], the one place a rendered
//!   shape differs from the model.
//! - **Motion trails** — the `TRAIL_*` values behind [`crate::render::trail`]. Length is in
//!   *distance*, not time, so it means the same thing at any frame rate.
//! - **Object placement** — how far in front of the camera the `B` key drops an object.
//! - **The camera's far plane** — [`CAMERA_FAR_UNITS`]. The camera's *pose* is per
//!   experiment and arrives in the spec; how far it can see is a property of the renderer,
//!   so it lives here.
//! - **The floor grid** — the `GRID_*` values behind [`crate::render::grid`], the tracing
//!   aid drawn on the ground plane. Two spacings: a fine one out to
//!   [`GRID_CORE_EXTENT_UNITS`] and a coarse one over the whole floor. Visual only: no grid
//!   constant affects physics.
//! - **Light streams** — the `LIGHT_STREAM_*` values behind [`crate::render::light_streams`]: where
//!   the rays start, how many, how often, how they are stepped, and how they are drawn.
//! - **The accretion disc** — the `DISC_*` and `ERGOSPHERE_*` values behind
//!   [`crate::render::accretion_disc`]: its size, accretion rate, inflow, plunge, and drawing.

pub use bevy::math::Vec3;

use crate::core::scene::Color;

// The frame-step cap and the default clock scale used to live here. They are time
// policy, not render policy, so they moved to `crate::time::constants` as
// `MAX_REAL_STEP_SECONDS` and `DEFAULT_TIME_SCALE` when `SimulationClock` took over
// the timestep (amendment A3).

// The startup camera pose used to live here, as a single constant. Framing is *per
// experiment* — a three-body ring 12 units across wants a different viewpoint than a
// two-body pair 30 units apart — so it moved to `projects::interstellar::constants` and reaches
// `spawn_scene_entities` through the `ExperimentSpec` resource (amendment A4).

/// Where the directional light is placed, in world units.
///
/// **Why this value.** PBR materials need a light source or every non-emissive body
/// renders as a uniform silhouette. For a *directional* light only the rotation
/// matters, and `looking_at(ZERO)` from `(4, 8, 4)` gives a slanted angle across the
/// ground plane — enough to shade the spheres' curvature, which is what makes them
/// read as spheres rather than discs.
///
/// **Used by.** [`crate::render::plugin::spawn_scene_entities`], once at startup.
///
/// **If you change it.** Only the *direction* from here to the origin has any
/// effect; the distance is irrelevant for a directional light. Aim it near-vertically
/// and the spheres flatten out; aim it near-horizontally and half the scene goes dark.
pub const LIGHT_POSITION_UNITS: Vec3 = Vec3::new(4.0, 8.0, 4.0);

/// Cross-section of the rod that stands in for a `Body::Line`, in world units.
///
/// **Why this value.** A line has no thickness, and a mesh must. `0.01` units reads
/// as a line at the scene's typical viewing distances while still being a real
/// cuboid the renderer can shade.
///
/// **Used by.** [`crate::render::plugin::spawn_scene_entities`], for the `Body::Line`
/// mesh proxy. `transform_from` sets `scale.x` to the line's length, so this is the
/// `y` and `z` extent.
///
/// **If you change it.** Visual only — and note it is deliberately **not** the
/// collision thickness. A line's hull is built from its own `width` field (see
/// [`crate::collision::tessellate::collision_mesh`]), so a rendered rod at `0.01`
/// and a `width` of `0.5` will look thin and collide thick. That divergence is why
/// the value is named for what it is.
pub const LINE_VISUAL_THICKNESS_UNITS: f32 = 0.01;

/// Distance between adjacent minor grid lines, in world units.
///
/// **Why this value.** `5` units against a `100`-unit floor gives 21 lines per direction:
/// dense enough that a body's motion is visible against them frame to frame, sparse enough
/// that the floor does not read as a solid sheet from the starting camera 45 units out. It
/// is also comfortably larger than the shipped bodies (`1.0`–`1.5` units), so a body never
/// spans a cell and its position within one is readable.
///
/// **Used by.** [`crate::render::grid::spawn_floor_grid`], which passes it to
/// [`floor_grid_segments`](crate::render::grid::floor_grid_segments).
///
/// **If you change it.** Line count is `2 · (2 · ⌊half_size/spacing⌋ + 1)`, so halving
/// this quadruples the entities — 162 at `2.5` units, which is still trivial but starts to
/// look like graph paper. Larger than the floor's half-size produces no grid at all, which
/// `floor_grid_segments` returns as an empty list rather than one line through the middle.
pub const GRID_SPACING_UNITS: f32 = 5.0;

/// How many minor spacings make a major line.
///
/// **Why this value.** Every fifth line, so a major line every `25` units — four cells
/// across a `100`-unit floor, which is the coarse scale you count in when judging "how far
/// did it go". Five is also how graph paper does it, and matching a convention people
/// already read is worth more here than any other value.
///
/// **Used by.** [`crate::render::grid::floor_grid_segments`], which classifies a line as
/// major when its index is a multiple of this.
///
/// **If you change it.** `1` makes every line major, which defeats having two weights;
/// larger than the number of lines per side leaves no major lines at all, which is legal
/// and just means a uniform grid. The classification is integer arithmetic on the line
/// index, so no value here can produce an off-by-one at the edges.
pub const GRID_MAJOR_EVERY: u32 = 5;

/// Cross-section of a minor grid line, in world units.
///
/// **Why this value.** `0.05` units is thin enough to read as a line rather than a stripe
/// from the starting camera distance, and thick enough not to alias into a dotted mess as
/// the camera moves — a one-pixel line with no anti-aliasing shimmers, which is precisely
/// the distraction a tracing aid must not add.
///
/// **Used by.** [`GridLineKind::thickness_units`](crate::render::grid::GridLineKind::thickness_units).
///
/// **If you change it.** These are rendered as scaled cuboids, so thickness costs nothing
/// — it is the same vertex count either way. Keep the three weights distinguishable:
/// minor < major < axis is what lets the grid be read at a glance.
pub const GRID_MINOR_THICKNESS_UNITS: f32 = 0.05;

/// Cross-section of a major grid line, in world units.
///
/// **Why this value.** Roughly `2.5×` a minor line, which is the smallest ratio that reads
/// as deliberate rather than as inconsistent rendering.
///
/// **Used by.** `GridLineKind::thickness_units`.
///
/// **If you change it.** See [`GRID_MINOR_THICKNESS_UNITS`].
pub const GRID_MAJOR_THICKNESS_UNITS: f32 = 0.12;

/// Cross-section of an axis line, in world units.
///
/// **Why this value.** Thickest of the three, because the two axis lines are the grid's
/// origin marker: they answer "where is `(0, 0)`" without counting cells.
///
/// **Used by.** `GridLineKind::thickness_units`.
///
/// **If you change it.** See [`GRID_MINOR_THICKNESS_UNITS`].
pub const GRID_AXIS_THICKNESS_UNITS: f32 = 0.2;

/// How far above the floor's surface the grid is drawn, in world units.
///
/// **Why this value.** Not aesthetic — **required**. Drawing the lines exactly at the
/// surface puts two coplanar surfaces in the depth buffer, and the winner varies per pixel
/// and per frame: the grid flickers and tears as the camera moves. `0.02` units is the
/// classic decal offset — large enough to win the depth test at any viewing distance in
/// this scene, small enough that the lines still read as painted on the floor rather than
/// floating above it.
///
/// **Used by.** [`crate::render::grid::floor_grid_segments`], applied to every segment's
/// `y`.
///
/// **If you change it.** Zero brings the z-fighting back. Large values make the grid
/// visibly hover, and — since the floor's collision slab hangs *below* the surface — a
/// grid lifted more than a body's radius would appear to pass through bodies resting on
/// the floor. Note the lines are visual only, so this never affects contact.
pub const GRID_LIFT_UNITS: f32 = 0.02;

/// Colour of a minor grid line, in linear RGBA.
///
/// **Why this value.** A little lighter than
/// [`DEMO_FLOOR_COLOR`](crate::core::constants::DEMO_FLOOR_COLOR) (`0.35` grey), so the
/// lines are legible against the floor without competing with the bodies for attention.
/// The grid is a reference, not a subject.
///
/// **Used by.** `GridLineKind::color`.
///
/// **If you change it.** Linear space, not sRGB — the materials are built with
/// `linear_rgba`. Channels outside `[0.0, 1.0]` are not rejected here (this is not a
/// `Scene` colour, so `Color::is_valid` never sees it), so keep them in range by hand.
pub const GRID_MINOR_COLOR: Color = Color {
    r: 0.46,
    g: 0.46,
    b: 0.50,
    a: 1.0,
};

/// Colour of a major grid line, in linear RGBA.
///
/// **Why this value.** Lighter than a minor line by about as much as a minor line is
/// lighter than the floor, so the three tiers step evenly and the eye can order them.
///
/// **Used by.** `GridLineKind::color`.
///
/// **If you change it.** See [`GRID_MINOR_COLOR`].
pub const GRID_MAJOR_COLOR: Color = Color {
    r: 0.62,
    g: 0.62,
    b: 0.68,
    a: 1.0,
};

/// Colour of the line along the **X** axis, in linear RGBA.
///
/// **Why this value.** A desaturated red. Red for X follows the convention every 3D tool
/// uses, and desaturated so the axes mark the origin without looking like a body — the
/// two-body spheres are red and blue, and a saturated red axis line would compete with
/// one of them.
///
/// **Used by.** `GridLineKind::color`.
///
/// **If you change it.** Keep it distinguishable from
/// [`GRID_AXIS_Z_COLOR`] and from the body colours in
/// [`crate::core::constants`] and [`crate::projects::interstellar::constants`].
pub const GRID_AXIS_X_COLOR: Color = Color {
    r: 0.62,
    g: 0.30,
    b: 0.30,
    a: 1.0,
};

/// Colour of the line along the **Z** axis, in linear RGBA.
///
/// **Why this value.** A desaturated blue, by the same convention and for the same reason
/// as [`GRID_AXIS_X_COLOR`]. (Blue is conventionally Z; Y is up and has no floor line to
/// draw.)
///
/// **Used by.** `GridLineKind::color`.
///
/// **If you change it.** See [`GRID_AXIS_X_COLOR`].
pub const GRID_AXIS_Z_COLOR: Color = Color {
    r: 0.30,
    g: 0.38,
    b: 0.62,
    a: 1.0,
};

/// Furthest the **fine** grid extends from the origin, in world units.
///
/// Beyond this the grid continues at [`GRID_COARSE_SPACING_UNITS`] instead of stopping — see
/// [`crate::render::grid::GridLayout`] for the three tiers and why they exist.
///
/// **Why this value.** `60` units covers the scene's `±50` bounds with a margin, which is the
/// region bodies actually move through and therefore the only place a 5-unit rule is worth
/// reading. Extending it to the whole `2000`-unit floor would be 1,602 line entities whose
/// distant half resolves to a grey moiré — denser than the pixels available to draw it.
///
/// **Used by.** [`crate::render::grid::grid_core_extent_units`], which takes the smaller of
/// this and the floor's own half-size — so a *small* floor still gets a fine grid that matches
/// it exactly, and only a large one is capped.
///
/// **If you change it.** Fine-line count is `2 · (2 · ⌊extent/spacing⌋ + 1)`, so this trades
/// entities for fine coverage linearly. Below the bounds' extent the fine grid stops inside
/// the region bodies move through, which is the one place it must not.
pub const GRID_CORE_EXTENT_UNITS: f32 = 60.0;

/// Spacing of the **coarse** grid, which spans the whole floor, in world units.
///
/// **Why this value.** `100` units is the coarsest rule that still gives the eye something to
/// judge distance by at the far end of the plane, and it divides the floor's `2000`-unit
/// half-size exactly, so the outermost line lands *on* the edge rather than short of it. Over
/// the shipped floor it costs 80 entities, against the 1,602 a 5-unit rule would need for the
/// same coverage — a twentieth of the cost for the part of the view where a 5-unit rule would
/// be sub-pixel anyway.
///
/// It is also a whole multiple of [`GRID_SPACING_UNITS`], which matters: a coarse line always
/// falls where a fine line would, so the two tiers line up instead of interleaving into a
/// beat pattern.
///
/// **Used by.** [`crate::render::grid::GridLayout::for_floor`], and through it every coarse
/// line [`crate::render::grid::floor_grid_segments`] emits.
///
/// **If you change it.** Keep it a whole multiple of `GRID_SPACING_UNITS` and, ideally, a
/// divisor of the floor's half-size. Coarse-line count is `2 · (2 · ⌊half_size/this⌋ + 1)`, so
/// halving it quadruples the count over a floor this size.
pub const GRID_COARSE_SPACING_UNITS: f32 = 100.0;

/// How much **path** a motion trail keeps, in world units.
///
/// **Why this value.** `10` units is two fine grid cells, so a trail's length can be read
/// straight off the floor, and about seven of the two-body spheres' diameters — long enough to
/// show the *curvature* of a path, which is what distinguishes an orbit from a fall. It was `5`,
/// which was legible in principle and too short to follow in practice.
///
/// **Used by.** `TrailConfig::default`, and through it every
/// [`TrailPath::record`](crate::render::trail::TrailPath::record).
///
/// **If you change it.** Measured in **distance, not time**, so it means the same thing at any
/// frame rate or clock scale. Longer trails cost samples in proportion
/// (`length / min_spacing`, capped by [`TRAIL_MAX_SAMPLES`] — check that cap is still above the
/// ratio) and start to obscure the bodies they belong to; much shorter and the fade has too
/// little length to read as a gradient.
pub const TRAIL_LENGTH_UNITS: f32 = 10.0;

/// How far a body must move before a new trail sample is taken, in world units.
///
/// **Why this value.** `0.05` units gives up to 100 samples over a `5`-unit trail, which is
/// smooth enough that a curve reads as a curve rather than a chain of chords. It also stops a
/// nearly-stationary body from filling its buffer with coincident points, at which stage the
/// trail's *length* would stop meaning anything — the failure this constant exists to prevent.
///
/// **Used by.** `TrailConfig::default`, consumed by `TrailPath::record`.
///
/// **If you change it.** Sample count is `length / this`, so halving it doubles the work per
/// frame and the memory per body. Note the head is always moved to the body's exact position
/// even when no new sample is taken, so a large spacing makes the trail *chunkier* but never
/// makes it lag behind the body.
pub const TRAIL_MIN_SAMPLE_SPACING_UNITS: f32 = 0.05;

/// Hard cap on stored samples per trail.
///
/// **Why this value.** `512` is comfortably above the ~200 a `10`-unit trail at the shipped
/// spacing needs, so it never bites in normal operation — it exists so a mis-set
/// [`TRAIL_MIN_SAMPLE_SPACING_UNITS`] of zero cannot grow the buffer without bound. Doubling the
/// trail's length doubled the requirement, which is why this moved with it.
///
/// **Used by.** `TrailConfig::default`, consumed by `TrailPath::record`.
///
/// **If you change it.** A cap below `length / min_spacing` silently shortens trails, which
/// looks like a bug in the length rather than in the cap. Below `2` no trail can be drawn at
/// all, so `record` floors it there.
pub const TRAIL_MAX_SAMPLES: usize = 512;

/// How many segments a trail is aimed at when an experiment asks for its own length.
/// Dimensionless.
///
/// **Why this value.** [`TRAIL_MIN_SAMPLE_SPACING_UNITS`] is the right spacing for a
/// `10`-unit trail and hopeless for a `400`-unit one: at `0.05` units a solar-system trail
/// would want `8000` samples and be truncated to [`TRAIL_MAX_SAMPLES`] at a twentieth of
/// its stated length — the trail would silently stop being as long as it says.
/// [`apply_experiment_trail_length`](crate::render::trail::apply_experiment_trail_length)
/// therefore derives the spacing as `length / this`, so **cost per body is flat whatever
/// length an experiment asks for**.
///
/// `256` segments is smooth enough that a full circle reads as a circle (a `1.4°` chord),
/// and it sits at half of `TRAIL_MAX_SAMPLES`, leaving the cap as the backstop it is meant
/// to be rather than the thing that decides the answer.
///
/// **Used by.** `apply_experiment_trail_length`, when
/// [`ExperimentSpec::trail_length_units`](crate::projects::interstellar::catalog::ExperimentSpec::trail_length_units)
/// is `Some`. An experiment that does not ask keeps `TRAIL_MIN_SAMPLE_SPACING_UNITS`
/// exactly, so the shipped two- and three-body trails are unchanged by this.
///
/// **If you change it.** It must stay at or below `TRAIL_MAX_SAMPLES` or the cap starts
/// truncating trails again. Note the derived spacing is floored at
/// `TRAIL_MIN_SAMPLE_SPACING_UNITS`, so a short requested length cannot make the sampling
/// finer than the default.
pub const TRAIL_TARGET_SEGMENTS: usize = 256;

/// How far a trail's path may turn between two samples before a new one is taken, in radians.
///
/// **Why this value.** A sample spacing alone cuts across a sharp turn by up to half a
/// spacing. Europa's absolute path has near-cusps where it almost stops and turns back, and at
/// its spacing the trail missed them by `0.03` units. Committing a sample every `10°` of turn
/// bounds that error at about `length × angle / 8`, under `0.002` units for Europa, and costs
/// samples only where the path bends.
///
/// **Used by.** [`crate::render::trail::TrailPath::record`].
///
/// **If you change it.** Smaller angles add samples at every bend, and a moon's trail can then
/// reach [`TRAIL_MAX_SAMPLES`] and be cut short. Much larger and cusps get flattened again.
pub const TRAIL_MAX_TURN_RADIANS: f32 = 10.0 * std::f32::consts::PI / 180.0;

/// The shortest a segment can be when it is committed for turning rather than for distance, as
/// a fraction of the sample spacing. Dimensionless.
///
/// **Why this value.** Without a floor a body jittering in place would turn through large
/// angles over no distance and fill its buffer with coincident samples, which is the failure
/// [`TRAIL_MIN_SAMPLE_SPACING_UNITS`] exists to prevent. `1/16` of a spacing still lets a cusp
/// collect a dozen samples.
///
/// **Used by.** [`crate::render::trail::TrailPath::record`], with [`TRAIL_MAX_TURN_RADIANS`].
///
/// **If you change it.** At `1.0` turning never commits early and cusps are cut again. Near
/// `0.0` jitter can fill the buffer.
pub const TRAIL_MIN_SPACING_FRACTION: f32 = 1.0 / 16.0;

/// How many trail samples a moon gets per orbit around its primary. Dimensionless.
///
/// **Why this value.** A moon's absolute path is its planet's path plus a loop, or a wave
/// when the moon is slower than its planet, one orbit across. At the solar system's
/// `1.56`-unit spacing that loop falls between two samples and vanishes. `64` samples per
/// orbit is a `5.6°` chord, smooth enough for Io's loops to read as loops. The trail keeps the
/// usual [`TRAIL_TARGET_SEGMENTS`] budget, so it covers `4` orbits' worth of distance, about
/// `10.6` units for Io and `9.7` for Earth's Moon.
///
/// **Used by.** [`crate::render::trail::Trails::record_from`], for bodies that
/// [`crate::core::scene::moon_primary`] identifies as moons.
///
/// **If you change it.** Raising it shortens a moon's trail in proportion, because the
/// segment budget is fixed. Below about `16` a loop turns into a visible polygon.
pub const TRAIL_MOON_SAMPLES_PER_ORBIT: usize = 64;

/// The most bodies a scene may have and still get trails. Above it none are recorded or drawn.
///
/// **Why this value.** `1000`. Trails are for following a few bodies through space: a planet of
/// thousands of particles drawn with a trail each is a smear. They also cost: recording asks
/// [`crate::core::scene::moon_primary`] about every body, which looks at every other, so the
/// recording is O(n²), and at `2,000` particles it was most of the frame. Every experiment but
/// `experiment_1` at a high detail has under `30` bodies, far below it.
///
/// **Used by.** [`crate::render::trail::Trails::record_from`].
///
/// **If you change it.** Higher brings the trails back to bigger particle scenes and costs the
/// frame quadratically.
pub const TRAIL_MAX_BODIES: usize = 1000;

/// Near clip distance of the scene camera, in world units.
///
/// **Why this value.** Bodies are drawn at their true size, so inspecting one means getting very
/// close to it. Bevy's default `0.1` units is `100,000 km`, which is `55×` Io's radius and `16×`
/// Earth's: the camera lock could never get nearer than that, and Io stayed a small disc. `1e-4`
/// units is `100 km`, so the lock's closest orbit, `1.5` radii plus this, lets Io fill the view.
///
/// **The cost is nothing measurable.** Bevy 0.14 builds the projection with
/// `perspective_infinite_reverse_rh` into a 32-bit float depth buffer, so the stored depth is
/// `near / distance`. Floating point keeps its relative precision all the way down, so Neptune at
/// `4495` units stores `2.2e-8` with the same relative resolution as a body at `1` unit.
///
/// **Used by.** [`spawn_scene_entities`](crate::render::plugin::spawn_scene_entities), as the
/// camera's `PerspectiveProjection::near`, and through it the camera lock's closest orbit
/// ([`crate::input::camera::orbit_distance_bounds`]).
///
/// **If you change it.** Larger keeps the camera farther from small bodies and clips anything
/// nearer than it, which is what made the moons hard to inspect. Smaller than about `1e-6` starts to
/// clip the near side of geometry through precision loss in the view transform itself, which is
/// `f32`.
pub const CAMERA_NEAR_UNITS: f32 = 1.0e-4;

/// Far clip distance of the scene camera, in world units.
///
/// **Why this value.** Bevy's default perspective projection clips at `1000` units, which
/// was invisible while every scene was `30` units across and is fatal to the solar system:
/// Saturn starts `1433` units out and Neptune `4495`, so with the default they would
/// simply not be drawn — and neither would most of the `4000`-unit floor. `20,000` units
/// covers the whole system from anywhere a viewer can fly to, with room to spare.
///
/// The cost is normally depth precision, and here it is close to nothing: Bevy uses a
/// reversed-Z depth buffer, where resolution is set overwhelmingly by the **near** plane
/// ([`CAMERA_NEAR_UNITS`]) rather than by the far one.
///
/// **Used by.** [`spawn_scene_entities`](crate::render::plugin::spawn_scene_entities), as
/// the camera's `PerspectiveProjection::far`.
///
/// **If you change it.** Lowering it below an experiment's extent makes distant bodies
/// vanish rather than shrink, which reads as a physics bug and is not one — the props are
/// still there, and the overlay still lists them. Raising it far higher starts to cost
/// depth precision on near geometry even with reversed Z.
pub const CAMERA_FAR_UNITS: f32 = 20_000.0;

/// Alpha of a trail at the body end. Dimensionless.
///
/// **Why this value.** Fully opaque: the newest position should read as strongly as the body
/// itself, since the bright end is what says "this way is now".
///
/// **Used by.** `TrailConfig::default`, consumed by
/// [`TrailPath::segments`](crate::render::trail::TrailPath::segments).
///
/// **If you change it.** Lowering it makes the whole trail fainter; the *gradient* is what
/// carries the direction, so keep a clear gap between this and [`TRAIL_TAIL_ALPHA`].
pub const TRAIL_HEAD_ALPHA: f32 = 1.0;

/// Alpha of a trail at the far end. Dimensionless.
///
/// **Why this value.** Zero, so the trail ends by *disappearing* rather than by stopping. A
/// visible tail end reads as a fixed-length wire dragged behind the body — the eye latches onto
/// the endpoint and follows it instead of the body.
///
/// **Used by.** `TrailConfig::default`, consumed by `TrailPath::segments`.
///
/// **If you change it.** Values above zero give the trail a definite end. Nothing clamps the
/// relationship between the two ends, so setting this *above* the head alpha inverts the fade
/// and makes the oldest position the brightest — legal, and wrong.
pub const TRAIL_TAIL_ALPHA: f32 = 0.0;

/// Width of a trail's line, in **logical screen pixels**.
///
/// **Why this value.** `6` px is three times Bevy's `2`-px gizmo default. At `2` px a trail was
/// technically present and practically invisible: a one-or-two-pixel line against a lit 3D scene,
/// fading to transparent along its length, is below the threshold where the eye picks out a
/// direction. Three times that reads as a stroke.
///
/// This is the one trail dimension in **pixels rather than world units** — gizmo lines are
/// screen-space, so a trail is the same width whether the body is 10 units away or 200. That is
/// the right behaviour for an annotation (it stays legible at any distance) and the wrong one for
/// a physical object, which is part of why trails are drawn as gizmos and bodies as meshes.
///
/// **Used by.** [`crate::render::trail::TrailPlugin`], which writes it into the
/// [`TrailGizmos`](crate::render::trail::TrailGizmos) group's config at startup. The group is
/// separate from Bevy's default one so that trail thickness is a *trail* setting rather than a
/// global for every gizmo the app might later draw.
///
/// **If you change it.** Nothing clamps it. Much thicker and a trail obscures the body it belongs
/// to and swamps the grid lines it is measured against; much thinner and it disappears, which is
/// the failure this value exists to fix.
pub const TRAIL_LINE_WIDTH_PX: f32 = 6.0;

/// Minimum distance in front of the camera at which a placed object appears, in world units.
///
/// **Why this value.** `40` units puts an object far enough away to see whole — a `0.30`-unit
/// neutron star is still a visible dot, and a `12.7`-unit black hole fits in the view — while
/// staying close enough that it is unmistakably *the thing you just placed* rather than
/// something in the distance. It is also inside the two-body scene's own scale (`30` units
/// across), so placing an object into `experiment_1` puts it in play immediately rather than
/// on the far side of the world.
///
/// **Used by.** [`crate::render::placement::placement_position`], as a **floor**: the actual
/// distance is the larger of this and [`PLACEMENT_RADII_CLEARANCE`] times the object's own
/// drawn radius, because the catalog spans radii from `0.30` to `16.8` units and one fixed
/// distance cannot serve both.
///
/// **If you change it.** Smaller values put big objects around the camera's ears — hence the
/// radius-based floor, which is what actually protects against that. Much larger and a placed
/// object arrives outside the framing of the experiment you placed it in, which reads as
/// nothing having happened.
pub const PLACEMENT_DISTANCE_UNITS: f32 = 40.0;

/// How many of its own radii in front of the camera a placed object must be. Dimensionless.
///
/// **Why this value.** `3` radii means an object always subtends less than about `40°` of the
/// view, so you see a sphere rather than a wall. It is what makes placement work for the red
/// dwarf (`16.8` units drawn, so placed `50` out) using the same rule as the neutron star
/// (`0.30` units, so the `40`-unit floor applies instead).
///
/// **Used by.** `placement_position`.
///
/// **If you change it.** Below `1.0` the camera can end up inside the object it just placed,
/// which is disorienting and — since the camera does not collide — leaves you looking at the
/// inside of a sphere with no way to tell what happened.
pub const PLACEMENT_RADII_CLEARANCE: f32 = 3.0;

/// What the camera clears the frame to, in linear RGBA — the colour of empty space.
///
/// **Why this value.** Nearly black, with a trace of blue. Bevy's default clear colour is a mid
/// grey (`0.25` in each channel), which is fine for a lit demo scene and wrong for a simulation of
/// space: a `4.6`-px Sun against mid grey has almost no contrast, and since amendment A17 a `4.6`-px
/// Sun is what `experiment_3` opens with. Against this, a dim body is visible at the edge of what a
/// display can show.
///
/// Not pure black, deliberately. `0.004` is below the first step of an 8-bit sRGB ramp on most
/// displays, so it reads as black — but it is distinguishable from a window that has failed to
/// render at all, which is a diagnostic worth keeping for free. The faint blue is the same
/// convention every astronomy image uses.
///
/// **Used by.** [`crate::render::plugin::ScenePlugin`], as Bevy's `ClearColor` resource.
///
/// **If you change it.** It is the backdrop every other colour is judged against: the grid lines
/// ([`GRID_MINOR_COLOR`]), the trails, and the crosshair were all chosen to read against a dark
/// field. Lightening it materially costs the faintest bodies first, which are the ones hardest to
/// see already.
pub const BACKGROUND_COLOR: Color = Color {
    r: 0.004,
    g: 0.005,
    b: 0.012,
    a: 1.0,
};

/// Luminous power of a one-solar-luminosity star, in **lumens**.
///
/// **Why this value.** Derived, not chosen: the Sun delivers about `120,000 lux` at Earth's orbit,
/// and Bevy treats a point light's `intensity` as lumens with an illuminance of
/// `intensity / (4π · d²)` at distance `d`. Earth orbits at `149.6` units, so
///
/// ```text
/// intensity = 120_000 · 4π · 149.6² ≈ 3.375e10 lumens
/// ```
///
/// That makes the *illuminance* on every body physically right at its own orbital distance, which is
/// the point: Mercury is `6.6×` over-exposed and Neptune receives `1/900` of Earth's light, exactly
/// as they do. The camera adapts to it ([`crate::render::exposure`]). A star's light is scaled from here by its
/// [`luminosity_solar`](crate::core::scene::Prop::luminosity_solar), so a `0.0017 L☉` red dwarf is
/// `600×` dimmer than the Sun rather than merely a different colour.
///
/// **Used by.** `spawn_mirror` in [`crate::render::plugin`], for every prop with a positive luminosity.
///
/// **If you change it.** Nothing looks brighter or darker, since the camera adapts: for that, change
/// [`EXPOSURE_WHITE`].
pub const STAR_LUMENS_PER_SOLAR_LUMINOSITY: f32 = 3.375e10;

/// How bright white paper facing the star is drawn, where `1` is as bright as a surface can be
/// before the tone mapping.
///
/// **Why this value.** Chosen: `2`, a stop over a photographer's setting, so that the Moon and
/// Mercury, which send back an eighth of the light, are not dim; the clouds of Venus, the brightest
/// thing lit, come to `1.6`, which the tone mapping still holds below white.
///
/// **Used by.** [`crate::render::exposure::exposure_ev100`].
///
/// **If you change it.** Every body in a scene with a star is brighter or darker alike.
pub const EXPOSURE_WHITE: f32 = 2.0;

/// How bright what no star lights is drawn, over the same thing facing the star.
///
/// **Why this value.** Chosen: a night side is truly black, and a hundredth is just enough to see
/// that something is there. No planet lit by its star is taken for one that is not.
///
/// **Used by.** [`crate::render::exposure::fill_light`].
///
/// **If you change it.** Night sides, and shadows with them, are brighter or darker everywhere a
/// star lights the scene.
pub const EXPOSURE_FILL: f32 = 0.01;

/// The lowest exposure value the camera opens to in a scene with a star, far from every body.
///
/// **Why this value.** `9.7`, Bevy's own default (`EV100_BLENDER`), which every scene without a star
/// has: from out there the bodies are dots, and it shows how the light falls off round the star.
///
/// **Used by.** [`crate::render::exposure::exposure_at`].
///
/// **If you change it.** Lower, and the floor round the star glows wider.
pub const EXPOSURE_FAR_EV100: f32 = 9.7;

/// How large a body looks when the camera begins to adapt to the light on it, and when it has: its
/// radius over its distance.
///
/// **Why these values.** Chosen: `0.005`, some ten pixels across, a dot with a shape, to `0.05`, a
/// tenth of the view's height.
///
/// **Used by.** [`crate::render::exposure::exposure_at`].
///
/// **If you change it.** Closer together, and the light seems to jump as a body is approached.
pub const EXPOSURE_SUBJECT_RAD: [f32; 2] = [0.005, 0.05];

/// How far a star's light reaches, in world units.
///
/// **Why this value.** Bevy's `PointLight::range` is a hard cut-off used to cluster lights, not a
/// physical falloff — a fragment beyond it is unlit regardless of how bright the source is. So it
/// has to exceed the scene, and `20,000` units matches [`CAMERA_FAR_UNITS`]: anything the camera can
/// see, the Sun can light. Neptune is at `4495`.
///
/// **Used by.** `spawn_mirror`.
///
/// **If you change it.** Too small and the outer solar system goes abruptly black at a distance with
/// no physical meaning, which is the one lighting artefact that would look like a bug rather than
/// like space. There is no cost to it being generous: the falloff is inverse-square either way, so a
/// large range does not brighten anything.
pub const STAR_LIGHT_RANGE_UNITS: f32 = 20_000.0;

/// How bright a star's own surface is drawn, as a multiple of its colour. Dimensionless.
///
/// **Why this value.** A star is lit from *inside* — the point light sits at its centre — so with
/// only reflected light its surface would render **black**, which is the one thing a star must not
/// be. Its material is therefore emissive, at `4×` its base colour: above `1.0` so it saturates to a
/// bright disc under tonemapping, and not so far above that the whole frame blooms out.
///
/// **Used by.** `spawn_mirror`, as the emissive term on a luminous prop's material.
///
/// **If you change it.** Purely cosmetic, and independent of
/// [`STAR_LUMENS_PER_SOLAR_LUMINOSITY`]: this is how bright the star *looks*, that is how much it
/// *lights other things*. They are separate numbers because Bevy models them separately, and
/// keeping them in step is a judgement rather than a calculation.
pub const STAR_EMISSIVE_SCALE: f32 = 4.0;

/// How many occluding bodies the eclipse shader can test against.
///
/// **Why this value.** `16` covers every scene in the catalog: `experiment_3` is the largest at `14`
/// props, of which `13` can occlude — the floor cannot, being flat. It is also the natural size for a
/// WGSL uniform array, which cannot be dynamically sized, and `16 × 16` bytes is a `256`-byte
/// uniform, which is nothing.
///
/// **Used by.** [`crate::render::eclipse::EclipseUniform`] and the matching `array` in
/// `assets/shaders/eclipse.wgsl`. **Both must agree**: the shader hard-codes `16` because WGSL has no
/// way to import a Rust constant, and `eclipse_tests` pins the pair.
///
/// **If you change it.** The shader's `MAX_OCCLUDERS` and its array length must change with it.
/// Occluders past this count are **silently ignored** — the update system takes the nearest ones to
/// the star, so what is dropped is the least likely to be casting a shadow on anything, but it is
/// still a limit rather than a graceful degradation.
pub const MAX_ECLIPSE_OCCLUDERS: usize = 16;

/// Where the eclipse fragment shader lives, relative to `assets/`.
///
/// **Why this value.** Bevy's `AssetPlugin` resolves a `ShaderRef::Path` against the `assets/`
/// directory, and this is the crate's only shader — so it is the only reason `assets/` exists at all.
///
/// **Used by.** `MaterialExtension::fragment_shader` for
/// [`EclipseExtension`](crate::render::eclipse::EclipseExtension).
///
/// **If you change it.** The file must move with it, and note the failure mode: a missing shader is a
/// **runtime** error, not a compile error. The app logs an asset-not-found and draws the bodies
/// untextured or not at all, which is why `cargo run` is part of verifying a change here.
pub const ECLIPSE_SHADER_PATH: &str = "shaders/eclipse.wgsl";

/// How many places across Saturn's rings their shadow is worked out from.
///
/// **Why this value.** `64`: `971` km each, so the Cassini division, `4,833` km wide, is five of them.
/// A multiple of four, since they go to the shader four to a `vec4`.
///
/// **Used by.** [`crate::render::eclipse::EclipseUniform`] and [`crate::render::surfaces`].
///
/// **If you change it.** The shader's `RING_SAMPLES` and its array must change with it;
/// `eclipse_tests` holds them together.
pub const RING_SAMPLES: usize = 64;

/// Where Saturn's rings begin and end, and Saturn's mean radius, in km.
///
/// **Why these values.** The C ring's inner edge and the A ring's outer one, from NASA's Saturnian
/// Rings Fact Sheet (<https://nssdc.gsfc.nasa.gov/planetary/factsheet/satringfact.html>); the radius
/// is the one the scenes give Saturn, which its models are in units of.
///
/// **Used by.** [`crate::render::surfaces`], for the rings' shadow.
///
/// **If you change it.** The rings' model must change with it (`tools/blender/planets.py`);
/// `surfaces_tests` holds them together.
pub const SATURN_RINGS_KM: [f64; 3] = [74_658.0, 136_780.0, 58_232.0];

/// How large a body must look before its model and maps are loaded: its radius over its distance.
///
/// **Why this value.** `0.002`: about four pixels across in a view `1,080` high and `60°` tall, below
/// which there is nothing of a map to see. The largest map takes `45 MB` on the GPU.
///
/// **Used by.** [`crate::render::surfaces::worth_loading`].
///
/// **If you change it.** Larger and the change from ball to model can be seen; smaller and maps are
/// loaded for dots.
pub const SURFACE_LOAD_ANGLE_RAD: f32 = 0.002;

/// The most turns a second a body is drawn making.
///
/// **Why this value.** Chosen: a quarter of a turn a second can be followed by eye. A true turn is
/// faster only where the clock is: the Earth's at more than `21,500` times life.
///
/// **Used by.** [`crate::render::surfaces::held_back`].
///
/// **If you change it.** Past some ten turns a second a body flickers, and near the display's own
/// rate it may seem to stand still or turn backwards.
pub const SURFACE_MOST_TURNS_PER_S: f64 = 0.25;

/// How brightly a star with a map glows, as a multiple of it.
///
/// **Why this value.** Chosen: `1.5`, as through a filter, where a star without one has
/// [`STAR_EMISSIVE_SCALE`]. At that the spots and the darker edge would be lost in white.
///
/// **Used by.** [`crate::render::surfaces`].
///
/// **If you change it.** Only how the Sun looks: what it lights is another number.
pub const SURFACE_STAR_EMISSIVE: f32 = 1.5;

// ---------------------------------------------------------------------------------------------
// Rocket transfer — `crate::render::mission`
// ---------------------------------------------------------------------------------------------

/// Opacity of the part of a rocket's path that is still only predicted.
///
/// **Why this value.** `0.35`: the flown path is drawn opaque, so the plan reads as a fainter line
/// running on ahead of it, and the eye can tell where the rocket has been from where it is going.
///
/// **Used by.** [`crate::render::mission::draw_mission_system`].
///
/// **If you change it.** Near `1.0` the two halves are indistinguishable; near `0.0` the plan
/// disappears against the orbit trails.
pub const MISSION_PLANNED_PATH_ALPHA: f32 = 0.35;

/// Angular radius of the marker drawn where a rocket has landed, in radians.
///
/// **Why this value.** About `0.4°`. A lander on Mars is far below a pixel at any useful distance,
/// so the marker is a ring sized by its distance from the camera, which keeps it the same size on
/// screen at every zoom.
///
/// **Used by.** [`crate::render::mission::draw_mission_system`].
///
/// **If you change it.** Larger hides Mars behind the marker when zoomed out; smaller loses it.
pub const MISSION_MARKER_ANGULAR_RADIUS: f32 = 0.007;

/// The shortest a rocket's flight may take to watch, in real seconds.
///
/// **Why this value.** Twenty seconds. At the solar system's clock of `1e6`, Earth to the Moon is
/// `0.03 s`, under two frames, so it would be over before it was seen. Its integration would also
/// be too coarse to land, since the live scene steps a whole frame between correction checks. On
/// launch the clock is slowed until the flight lasts at least this long, and restored on arrival.
/// Earth to Mars takes `42 s` at the shipped clock and is left alone.
///
/// **Used by.** [`crate::render::mission::mission_system`].
///
/// **If you change it.** Shorter and short hops land less reliably. Longer and every flight under
/// it is slowed further.
pub const MISSION_MIN_WATCH_S: f64 = 20.0;

/// The radius of the sphere the light rays set off from, in horizon radii.
///
/// **Why this value.** Far enough out that a ray starts nearly straight (the bend accumulated beyond
/// `12 r_s` is a few degrees at most), and close enough that the whole sphere fits the experiment's
/// opening view: `152` units for Sgr A*, framed by
/// `projects::interstellar::constants::BLACK_HOLE_FRAMED_RADIUS_UNITS`, kept in step by hand.
///
/// **Used by.** [`crate::render::light_streams::LightStreams::emit`].
///
/// **If you change it.** Change that framing too, and keep it below [`LIGHT_STREAM_ESCAPE_RS`].
pub const LIGHT_STREAM_SOURCE_DISTANCE_RS: f32 = 12.0;

/// The widest a ray is aimed off the hole's centre, in horizon radii.
///
/// **Why this value.** The critical impact parameter is `3√3/2 = 2.6 r_s`: inside it light is
/// captured, just outside it light whirls round the photon sphere. Offsets are spread evenly over a
/// disc of radius `4 r_s`, so `(2.6/4)² = 42%` of the rays fall in and the rest bend round,
/// many of them hard.
///
/// **Used by.** [`crate::render::light_streams::LightStreams::emit`].
///
/// **If you change it.** Larger means more rays that only bend a little.
pub const LIGHT_STREAM_MAX_IMPACT_RS: f32 = 4.0;

/// How many rays set off each time the emitter fires.
///
/// **Why this value.** With [`LIGHT_STREAM_EMISSION_INTERVAL_S`] it sets the density: `48` every
/// `10 s` keeps about three thousand rays in flight, enough to fill every direction round the hole
/// while staying cheap to step and draw.
///
/// **Used by.** [`crate::render::light_streams::LightStreams::emit`].
///
/// **If you change it.** Cost is linear in it.
pub const LIGHT_STREAM_RAYS: u32 = 48;

/// Simulated seconds between bursts of rays.
///
/// **Why this value.** At the experiment's `100×` clock a burst sets off every tenth of a second,
/// a continuous stream. See [`LIGHT_STREAM_RAYS`].
///
/// **Used by.** [`crate::render::light_streams::LightStreams::advance`].
///
/// **If you change it.** Smaller means more rays in flight.
pub const LIGHT_STREAM_EMISSION_INTERVAL_S: f64 = 10.0;

/// The seed for where the rays set off from and how they are aimed.
///
/// **Why this value.** Arbitrary. Fixed so a run is the same every time and the tests can rely on
/// it.
///
/// **Used by.** [`crate::render::light_streams::LightStreams`].
///
/// **If you change it.** A different but equivalent pattern of rays.
pub const LIGHT_STREAM_SEED: u64 = 0x5167_A57A;

/// The radius, in horizon radii, at which a falling ray is counted as captured.
///
/// **Why this value.** The same as the experiment's capture radius: where light from the hole's
/// neighbourhood is redshifted tenfold. In the distant observer's time a ray never reaches the
/// horizon; it slows and creeps towards it, and this is where it is let go.
///
/// **Used by.** [`crate::render::light_streams`].
///
/// **If you change it.** Must be above `1`. Closer to `1` and captured rays linger longer.
pub const LIGHT_STREAM_CAPTURE_RS: f64 = 1.0101;

/// The radius, in horizon radii, beyond which an outbound ray is removed.
///
/// **Why this value.** A little past the source sphere, so a ray that bends round and leaves is
/// seen leaving.
///
/// **Used by.** [`crate::render::light_streams`].
///
/// **If you change it.** Keep it above [`LIGHT_STREAM_SOURCE_DISTANCE_RS`].
pub const LIGHT_STREAM_ESCAPE_RS: f64 = 13.5;

/// The longest a ray is kept, in simulated seconds, whatever it is doing.
///
/// **Why this value.** A crossing takes about `1000 s`; a ray whirling near the photon sphere can
/// take several times that. `5000` lets it finish and bounds the rare one that would circle for a
/// very long time.
///
/// **Used by.** [`crate::render::light_streams`].
///
/// **If you change it.** Visual only.
pub const LIGHT_STREAM_MAX_AGE_S: f64 = 5000.0;

/// Each ray's step, as a fraction of its light-travel time to the hole's centre, `r/c`.
///
/// **Why this value.** Steps shrink near the hole, where the path bends hardest. `0.02` is `1.3 s`
/// at the photon sphere, which keeps the classical fourth-order Runge–Kutta steps accurate through
/// a whirl round it (the tests check rays at `2.5`, `2.62`, and `6 r_s` against what they must do).
/// Scaling by `r` rather than by the distance to the horizon matters: the latter made rays creeping
/// towards the horizon take steps of a hundredth of a second, and cost ten times as much.
///
/// **Used by.** [`crate::render::light_streams`].
///
/// **If you change it.** Larger is cheaper and less accurate near the hole.
pub const LIGHT_STREAM_STEP_FRACTION: f64 = 0.02;

/// The longest step a ray takes, in simulated seconds.
///
/// **Why this value.** Far from the hole the fractional rule allows steps of tens of seconds; `2 s`
/// keeps the streak's samples and the bending smooth there too.
///
/// **Used by.** [`crate::render::light_streams`].
///
/// **If you change it.** Cost is inverse in it.
pub const LIGHT_STREAM_MAX_STEP_S: f64 = 2.0;

/// The most steps a ray takes in one frame.
///
/// **Why this value.** A bound on cost at a very fast clock: past it the steps grow rather than
/// multiply. At the experiment's clock a ray takes far fewer.
///
/// **Used by.** [`crate::render::light_streams`].
///
/// **If you change it.** Must be at least `1`.
pub const LIGHT_STREAM_MAX_STEPS_PER_FRAME: u32 = 2000;

/// Simulated seconds between the points of a ray's streak.
///
/// **Why this value.** With [`LIGHT_STREAM_TRAIL_SAMPLES`] it sets the streak's length: `16` points
/// `4 s` apart is `64 s` of travel, about `1.5 r_s` far out. Sampled by simulated time, so the
/// streak is the same length at any frame rate.
///
/// **Used by.** [`crate::render::light_streams`].
///
/// **If you change it.** Visual only.
pub const LIGHT_STREAM_SAMPLE_INTERVAL_S: f64 = 4.0;

/// How many earlier points each ray's streak keeps.
///
/// **Why this value.** See [`LIGHT_STREAM_SAMPLE_INTERVAL_S`]. Shorter than a lone beam's would be,
/// because with three thousand rays in flight long streaks would fill the view.
///
/// **Used by.** [`crate::render::light_streams`].
///
/// **If you change it.** Drawing cost is linear in it.
pub const LIGHT_STREAM_TRAIL_SAMPLES: u32 = 16;

/// The colour of the light streams at their heads, linear RGB with alpha.
///
/// **Why this value.** A warm white, bright against the black sky. Each streak fades from this to
/// transparent at its tail, and the slight transparency keeps a dense crowd of streaks from
/// saturating into a solid blob.
///
/// **Used by.** [`crate::render::light_streams`].
///
/// **If you change it.** Visual only.
pub const LIGHT_STREAM_COLOR: Color = Color {
    r: 1.0,
    g: 0.9,
    b: 0.65,
    a: 0.85,
};

/// The width of the light streams, in screen pixels.
///
/// **Why this value.** Thin enough that thousands of streaks stay separate; wide enough to read.
///
/// **Used by.** [`crate::render::light_streams::LightStreamsPlugin`], on its own gizmo group.
///
/// **If you change it.** Visual only.
pub const LIGHT_STREAM_LINE_WIDTH_PX: f32 = 2.0;

/// How many clumps of gas make up the accretion disc.
///
/// **Why this value.** Dense enough that the disc reads as a continuous sheet of gas rather than
/// separate streaks from the opening view, and that its lensed images, where fewer clumps land per
/// unit of screen, read as continuous too.
///
/// **Used by.** [`crate::render::accretion_disc`].
///
/// **If you change it.** Cost is linear in it.
pub const DISC_PARTICLES: u32 = 10_000;

/// The accretion disc's outer edge, in gravitational radii `r_g = GM/c²`.
///
/// **Why this value.** `20 r_g` (`127` units for Sgr A*) takes in the hot inner disc, where nearly
/// all the light is made (the flux falls as `r⁻³`), and stays inside the sphere the light streams
/// start from.
///
/// **Used by.** [`crate::render::accretion_disc::DiscProfile`].
///
/// **If you change it.** Larger reaches cooler, dimmer gas; it is kept at least `1.5` times the
/// ISCO.
pub const DISC_OUTER_RADIUS_RG: f32 = 20.0;

/// The disc's accretion rate, as a fraction of the Eddington rate.
///
/// **Why this value.** `0.1`, typical of a bright quasar and inside the range where a thin disc is
/// the right model (above about `0.3` the disc puffs up; below about `0.01` it becomes a hot, faint
/// flow). For Sgr A* at spin `0.9` the inner disc then reaches a few hundred thousand kelvin and
/// glows in the ultraviolet. The real Sgr A* is fed about a billion times more slowly.
///
/// **Used by.** [`crate::render::accretion_disc::DiscProfile`].
///
/// **If you change it.** The temperature goes as its fourth root.
pub const DISC_EDDINGTON_FRACTION: f64 = 0.1;

/// How many orbits it takes the gas to drift inward by a factor `e` in radius.
///
/// **Why this value.** Sped up, on purpose: a real thin disc's gas takes thousands of orbits to
/// cross the disc, which would make the drift invisible. At `3` a clump released at the outer edge
/// reaches the ISCO in about seven of its own orbits, slowly enough that the disc still reads as
/// orbiting and fast enough that the plunge can be seen to happen.
///
/// **Used by.** [`crate::render::accretion_disc`]. The one non-physical rate there.
///
/// **If you change it.** Smaller drifts faster.
pub const DISC_INFLOW_ORBITS_PER_EFOLD: f64 = 3.0;

/// The fraction of the circular speed a clump keeps as it crosses the ISCO and starts to fall.
///
/// **Why this value.** At the ISCO a circular orbit is marginally stable; a `0.5%` loss is the nudge
/// that tips it in, and keeps the start of the plunge a slow whirl, as it is in a real disc.
///
/// **Used by.** [`crate::render::accretion_disc`].
///
/// **If you change it.** Smaller drops the gas in more steeply.
pub const DISC_PLUNGE_SPEED_FACTOR: f64 = 0.995;

/// A plunging clump's step, as a fraction of its light-travel time to the hole's centre.
///
/// **Why this value.** The same rule and value as the light streams use.
///
/// **Used by.** [`crate::render::accretion_disc`].
///
/// **If you change it.** Larger is cheaper and less accurate.
pub const DISC_PLUNGE_STEP_FRACTION: f64 = 0.02;

/// Simulated seconds between the points of a plunging clump's streak.
///
/// **Why this value.** A plunge from the ISCO takes a few hundred seconds; `2 s` samples it finely.
///
/// **Used by.** [`crate::render::accretion_disc`].
///
/// **If you change it.** Visual only.
pub const DISC_PLUNGE_SAMPLE_INTERVAL_S: f64 = 2.0;

/// How many earlier points a plunging clump's streak keeps.
///
/// **Why this value.** `12` points `2 s` apart: a streak about as long as an orbiting clump's arc.
///
/// **Used by.** [`crate::render::accretion_disc`].
///
/// **If you change it.** Visual only.
pub const DISC_PLUNGE_TRAIL_SAMPLES: u32 = 12;

/// How many radii the disc's temperature and flux are tabulated at.
///
/// **Why this value.** The Page–Thorne flux needs an integral per radius, so it is computed once per
/// hole and interpolated. `256` samples, spaced closer near the ISCO where the profile is steep,
/// keep the interpolation far below anything visible.
///
/// **Used by.** [`crate::render::accretion_disc::DiscProfile`].
///
/// **If you change it.** Cost is paid once, when the disc is built.
pub const DISC_PROFILE_SAMPLES: u32 = 256;

/// The seed for where the disc's clumps start.
///
/// **Why this value.** Arbitrary; fixed so every run is the same.
///
/// **Used by.** [`crate::render::accretion_disc`].
///
/// **If you change it.** A different but equivalent disc.
pub const DISC_SEED: u64 = 0xD15C_0A11;

/// The length of an orbiting clump's streak, as an angle along its orbit, in radians.
///
/// **Why this value.** About `17°`: long enough to show which way the disc turns, short enough that
/// the disc reads as clumps rather than rings.
///
/// **Used by.** [`crate::render::accretion_disc`].
///
/// **If you change it.** Visual only.
pub const DISC_STREAK_ARC_RAD: f64 = 0.3;

/// How many points an orbiting clump's arc is drawn through.
///
/// **Why this value.** Enough for a smooth arc of [`DISC_STREAK_ARC_RAD`].
///
/// **Used by.** [`crate::render::accretion_disc`].
///
/// **If you change it.** Drawing cost is linear in it. At least `2`.
pub const DISC_STREAK_POINTS: u32 = 5;

/// The colour of the ergosphere's outline, linear RGB with alpha.
///
/// **Why this value.** A faint violet: present but behind everything else.
///
/// **Used by.** [`crate::render::accretion_disc`].
///
/// **If you change it.** Visual only.
pub const ERGOSPHERE_COLOR: Color = Color {
    r: 0.6,
    g: 0.45,
    b: 1.0,
    a: 0.35,
};

/// How many meridians of the ergosphere's outline are drawn, besides its equator.
///
/// **Why this value.** `6`, one every `60°`: enough to show its shape, flattened at the poles where
/// it meets the horizon.
///
/// **Used by.** [`crate::render::accretion_disc::ergosphere_outline`].
///
/// **If you change it.** Visual only.
pub const ERGOSPHERE_MERIDIANS: u32 = 6;

/// How many segments the ergosphere's equator is drawn with (its meridians use half as many).
///
/// **Why this value.** Smooth at the opening view's distance.
///
/// **Used by.** [`crate::render::accretion_disc::ergosphere_outline`].
///
/// **If you change it.** Visual only.
pub const ERGOSPHERE_SEGMENTS: u32 = 96;

/// Each step of the GPU ray-marcher (and its Rust twin), as a fraction of the light's distance from
/// the hole.
///
/// **Why this value.** Steps then shrink near the hole, where light bends hardest, and grow far out,
/// where it barely bends, so a ray from the camera to the disc and back out takes a few hundred
/// steps. At `3%` the twin's plane crossings agree with the `f64` tracer to well under a percent,
/// and the null condition holds to `10⁻⁴` even for light that swings round the photon orbit
/// (`kerr_ray_tests`). Every test also passes at `6%`, so there is room to trade accuracy for speed
/// in the performance settings.
///
/// **Used by.** [`crate::render::kerr_ray`].
///
/// **If you change it.** The cost per pixel is inversely proportional to it; the accuracy tests in
/// `kerr_ray_tests` say how far it can grow.
pub const KERR_RAY_STEP_FRACTION: f32 = 0.03;

/// The most steps one ray of the GPU ray-marcher (and its Rust twin) takes before it is abandoned.
///
/// **Why this value.** A ray that reaches the disc or the sky takes a few hundred steps
/// ([`KERR_RAY_STEP_FRACTION`]); only light skimming the photon orbit, circling many times before it
/// escapes or falls in, needs more, and those pixels are a hairline at the shadow's edge.
///
/// **Used by.** [`crate::render::kerr_ray`].
///
/// **If you change it.** Lower, and the hairline at the shadow's edge goes dark sooner; higher costs
/// only those pixels.
pub const KERR_RAY_MAX_STEPS: u32 = 2000;

/// How many crossings of the disc's plane a ray of the GPU ray-marcher (and its Rust twin) records:
/// image orders `0` to `2`.
///
/// **Why this value.** Order `0` is the disc arched over the hole, `1` its underside below the
/// hole, `2` a hairline ring at the shadow's edge; each is about `e^π ≈ 23` times thinner than the
/// one before, so a third is the last a pixel can show.
///
/// **Used by.** [`crate::render::kerr_ray`].
///
/// **If you change it.** Each further order adds a ring too thin to see; fewer drops the rings.
pub const KERR_RAY_MAX_CROSSINGS: usize = 3;

/// Where the black hole's ray-marching fragment shader lives, relative to `assets/`.
///
/// **Why this value.** Beside `eclipse.wgsl`, the only other shader.
///
/// **Used by.** [`BlackHoleMaterial`](crate::render::black_hole_view::BlackHoleMaterial).
///
/// **If you change it.** The file must move with it. A missing shader is a runtime error: the app
/// logs an asset-not-found and the hole is not drawn.
pub const BLACK_HOLE_SHADER_PATH: &str = "shaders/black_hole.wgsl";

/// The radius, in gravitational radii, of the sphere the black hole is ray-marched on.
///
/// **Why this value.** Light is followed only inside it; outside it, it is taken to go straight.
/// At `100 r_g` that ignores a bend of about `4/100` rad over a whole path, and it contains the disc
/// (`20 r_g`) and the opening camera (`53 r_g`) with room to spare. Steps grow with distance from
/// the hole, so a larger sphere costs only a few more steps per pixel.
///
/// **Used by.** [`crate::render::black_hole_view`].
///
/// **If you change it.** Smaller starts rays where the bending is not yet negligible; it must stay
/// well outside the disc's edge, [`DISC_OUTER_RADIUS_RG`].
pub const BLACK_HOLE_VIEW_SPHERE_RG: f32 = 100.0;

/// Where the two black holes' ray-marching fragment shader lives, relative to `assets/`.
///
/// **Why this value.** Beside `black_hole.wgsl`, the single hole's.
///
/// **Used by.** [`BinaryMaterial`](crate::render::binary_view::BinaryMaterial).
///
/// **If you change it.** The file must move with it. A missing shader is a runtime error: the app
/// logs an asset-not-found and the pair is not drawn.
pub const BINARY_SHADER_PATH: &str = "shaders/binary_black_hole.wgsl";

/// How far from the two holes' centre of mass, in total masses `M`, their light is followed: the
/// radius of the sphere they are ray-marched on, and where a ray leaving it is taken to come from
/// the sky.
///
/// **Why this value.** It must hold the circumbinary disc, out to [`BINARY_DISC_OUTER_M`], with room:
/// `1.5` times its edge, as the single hole's sphere is to its disc. Light leaving a radius `R` past
/// a mass `M` at impact `b` is bent by about `Mb/R²` more on its way out: at `105 M`, under `0.002`
/// rad for light that passed the holes within `20 M`, and `0.006` for light off the disc's edge.
///
/// **Used by.** [`crate::render::binary_ray`] and [`crate::render::binary_view`].
///
/// **If you change it.** Smaller ends rays while they are still bending, and cuts off the disc;
/// larger costs a few more steps per pixel, since steps grow with distance.
pub const BINARY_RAY_SKY_M: f32 = 105.0;

/// How many clumps of gas make up the circumbinary disc.
///
/// **Why this value.** As many as the single hole's disc ([`DISC_PARTICLES`]): with streaks
/// [`BINARY_DISC_STREAK_RAD`] long and [`BINARY_DISC_CLUMP_WIDTH_M`] wide they cover about three
/// quarters of the disc, leaving gaps the lensed images behind show through.
///
/// **Used by.** [`crate::render::binary_disc`].
///
/// **If you change it.** The disc's cost and its coverage scale with it.
pub const BINARY_DISC_PARTICLES: u32 = 10_000;

/// The circumbinary disc's outer edge, in total masses `M` from the centre of mass.
///
/// **Why this value.** About twice the inner edge at the start (Holman & Wiegert's `2.42a`, `34 M`
/// at `14 M` apart), so the disc is a broad ring round the cavity. Real discs reach far further; out
/// here their light is faint (`r⁻³`) and their orbits too slow to see turn.
///
/// **Used by.** [`crate::render::binary_disc`]; [`BINARY_RAY_SKY_M`] must stay well outside it.
///
/// **If you change it.** Keep [`BINARY_RAY_SKY_M`] at `1.5` times it.
pub const BINARY_DISC_OUTER_M: f64 = 70.0;

/// How many of its own orbits the circumbinary disc's gas takes to drift in by a factor `e` in
/// radius.
///
/// **Why this value.** The real inflow takes thousands of orbits. Sped up to one, gas reaches the
/// cavity's edge fast enough to keep streams falling across it all through the inspiral: at `35 M`
/// an orbit is about `1,300 M`, `100 s` at `500×`. Like [`DISC_INFLOW_ORBITS_PER_EFOLD`], the one
/// rate in the disc that is not physical.
///
/// **Used by.** [`crate::render::binary_disc`].
///
/// **If you change it.** Larger thins the streams; smaller empties the outer disc faster than it
/// fills.
pub const BINARY_DISC_INFLOW_ORBITS_PER_EFOLD: f64 = 1.0;

/// How long each clump's streak is, in radians of its orbit (round the centre of mass in the
/// disc, round the nearer hole in a stream): the clump drawn along the path it took in that time.
///
/// **Why this value.** As the single disc's [`DISC_STREAK_ARC_RAD`].
///
/// **Used by.** [`crate::render::binary_disc`].
///
/// **If you change it.** Longer smears the gas into rings and streams into lines; shorter breaks
/// them into dots.
pub const BINARY_DISC_STREAK_RAD: f64 = 0.3;

/// How wide a strip each clump's streak covers in the circumbinary disc, in total masses.
///
/// **Why this value.** At `50 M` there is about one clump per `M²`, each streak `15 M` long: at
/// `0.1 M` wide they cover each texel about `1.5` times over, so about three quarters of the disc
/// is gas (`1 − e^{−1.5}`).
///
/// **Used by.** [`crate::render::binary_disc::splat_binary_gas`].
///
/// **If you change it.** Wider makes a solid sheet; narrower, a sparse web.
pub const BINARY_DISC_CLUMP_WIDTH_M: f32 = 0.1;

/// How the gas falling across the cavity is drawn: its flux over the disc's peak flux. It is drawn
/// at the disc's peak temperature.
///
/// **Why this value.** The thin disc's model says nothing of gas inside its inner edge; real streams
/// are heated where they strike the gas round each hole, which is not modelled. Half the peak shows
/// them without outshining the disc.
///
/// **Used by.** [`crate::render::binary_ray::disc_profile`], and the shader's mirror of it.
///
/// **If you change it.** Visual only.
pub const BINARY_DISC_STREAM_FLUX: f32 = 0.5;

/// Each step of a clump falling freely through the cavity, as a fraction of the time to orbit the
/// nearer hole at its distance (`r^{3/2}/√m`).
///
/// **Why this value.** Leapfrog at `1%` of an orbit keeps a clump's energy round one hole to well
/// under a percent per orbit (`binary_disc_tests`), and clumps are taken out at the photon sphere,
/// so steps stay a fair size.
///
/// **Used by.** [`crate::render::binary_disc`].
///
/// **If you change it.** Larger lets clumps gain or lose energy near the holes.
pub const BINARY_DISC_STEP_FRACTION: f64 = 0.01;

/// The most steps one falling clump takes in a frame; past that it waits for the next frame.
///
/// **Why this value.** At [`BINARY_DISC_STEP_FRACTION`] a clump at the photon sphere of the lighter
/// hole needs about `40` steps for one frame (`0.2 M` at `500×`); more is only needed closer in,
/// where clumps are already taken out.
///
/// **Used by.** [`crate::render::binary_disc`].
///
/// **If you change it.** Lower lets clumps near the holes lag a frame behind.
pub const BINARY_DISC_MAX_SUBSTEPS: u32 = 64;

/// Seed for the circumbinary disc's random placement of clumps.
///
/// **Why this value.** Any fixed seed, so every run looks the same.
///
/// **Used by.** [`crate::render::binary_disc`].
///
/// **If you change it.** A different but equivalent disc.
pub const BINARY_DISC_SEED: u64 = 0xB1_DD15C;

/// Inside this many of its own masses from a hole, light falling in (backwards in time: moving
/// towards the hole) is taken never to come out: the photon sphere of a lone Schwarzschild hole,
/// `3m`.
///
/// **Why this value.** For a lone hole it is exact. Between two holes the photon orbits are not
/// spheres, but the other hole's pull at `3m` from one is small against the one's own until close
/// to the merger: at `6 M` apart, the lighter hole's tide is under a fifth of the heavier hole's
/// own pull there. Light that skims it is a hairline at the shadow's edge.
///
/// **Used by.** [`crate::render::binary_ray::march`], and `PHOTON_SPHERE` in
/// `assets/shaders/binary_black_hole.wgsl`, which must match (a test checks).
///
/// **If you change it.** Below `3` shadow rays creep round the hole until they run out of steps;
/// above, light that would have escaped is cut off.
pub const BINARY_RAY_PHOTON_SPHERE: f32 = 3.0;

/// How many samples of the disc's temperature and flux the GPU ray-marcher (and its Rust twin)
/// carries, from the ISCO to the outer edge.
///
/// **Why this value.** Spaced uniformly in `√(r − r_ISCO)`, as [`DISC_PROFILE_SAMPLES`] are, `64`
/// reproduce the profile to well under a percent (`kerr_ray_tests`), and at one `vec4` each they
/// are `1 KiB` of uniform, far inside the `16 KiB` every GPU allows.
///
/// **Used by.** [`crate::render::kerr_ray::DiscShading`], and `PROFILE_SAMPLES` in
/// `assets/shaders/black_hole.wgsl`, which must match (a test checks).
///
/// **If you change it.** Change the shader's `PROFILE_SAMPLES` and its array length with it.
pub const KERR_RAY_PROFILE_SAMPLES: usize = 64;

/// The gas texture's width: texels round the hole.
///
/// **Why this value.** `512` texels round the hole are `0.7°` each, `0.12 r_g` at `10 r_g`, finer
/// than a clump's streak ([`DISC_STREAK_ARC_RAD`] is `0.3` rad, `25` texels), so each streak stays a
/// streak. With [`DISC_GAS_TEXTURE_HEIGHT`] it is `64 KiB`, uploaded every frame.
///
/// **Used by.** [`crate::render::black_hole_view::splat_gas`].
///
/// **If you change it.** Coarser blurs the clumps into a smooth sheet; finer costs upload and
/// splatting time and shows each streak's edges.
pub const DISC_GAS_TEXTURE_WIDTH: usize = 512;

/// The gas texture's height: texels from the horizon to the disc's edge, uniformly in `√(r − r₊)`.
///
/// **Why this value.** `128` rows put about `40` inside `5 r_g`, where the gas plunges and the disc
/// is brightest, and rows `0.2 r_g` apart at `10 r_g`.
///
/// **Used by.** [`crate::render::black_hole_view::splat_gas`].
///
/// **If you change it.** As [`DISC_GAS_TEXTURE_WIDTH`].
pub const DISC_GAS_TEXTURE_HEIGHT: usize = 128;

/// How wide a strip of the plane each clump's streak covers in the ray-marched disc, in `r_g`.
///
/// **Why this value.** It sets how much of the disc the gas covers. The clumps are spread so that
/// at `10 r_g` there are about `9` per `r_g²`, each with a streak `3 r_g` long; at `0.05 r_g` wide
/// they cover a texel `1.3` times over on average, so about `70%` of the disc is gas
/// (`1 − e^{−1.3}`) and the rest is gaps through which the images behind show.
///
/// **Used by.** [`crate::render::black_hole_view::splat_gas`].
///
/// **If you change it.** Wider makes the disc a solid sheet; narrower, a sparse web of streaks.
pub const DISC_CLUMP_WIDTH_RG: f32 = 0.05;

/// How much bigger than the camera's distance from the hole the ray-marched sphere is made.
///
/// **Why this value.** The sphere must hold the camera, so that every pixel looks through it and the
/// whole sky, stars included, is lensed; `1.25` keeps its far side well clear of the camera's near
/// side as the camera moves within a frame.
///
/// **Used by.** [`crate::render::black_hole_view::sphere_radius_rg`].
///
/// **If you change it.** Below `1` the camera leaves the sphere and the sky outside it is the
/// scene's background, unlensed and starless.
pub const BLACK_HOLE_VIEW_CAMERA_MARGIN: f32 = 1.25;

/// The exposure the ray-marched black hole is shown at: what the light is multiplied by before
/// tone mapping, `1 − e^{−exposure · I}`, with `I = 1` the disc's peak flux seen without any shift.
///
/// **Why this value.** The disc's light spans more than a thousandfold: `g⁴` beaming makes the inner
/// edge coming towards the camera several times its peak flux, and the flux falls as `r⁻³` to the
/// outer edge. At `6`, the outer disc (`1%` of the peak) shows at about `6%` grey, the peak is near
/// white, and the beamed side saturates smoothly rather than clipping.
///
/// **Used by.** [`crate::render::kerr_ray::DiscShading`], and through the uniform the shader.
///
/// **If you change it.** Lower shows the inner disc's structure and loses the outer disc; higher
/// washes the inner disc out to white.
pub const BLACK_HOLE_EXPOSURE: f32 = 6.0;

/// The colour the black hole's event horizon is outlined in while the outline is on, linear RGB.
///
/// **Why this value.** A warm amber, bright enough to stand out against the black shadow it sits in, but distinct from the disc's white-hot inner edge and the stars' white points, so the line
/// reads as a marker, not as light from the scene.
///
/// **Used by.** [`crate::render::black_hole_view::BlackHoleOutline`]; the shader's
/// `OUTLINE_COLOUR` mirrors it.
///
/// **If you change it.** Change `OUTLINE_COLOUR` in `assets/shaders/black_hole.wgsl` to match; a
/// test checks the two agree.
pub const BLACK_HOLE_OUTLINE_COLOUR: [f32; 3] = [1.0, 0.45, 0.1];

/// How wide the outline of the black hole's event horizon is drawn, in pixels, measured across it.
///
/// **Why this value.** The edge is where [`crate::render::kerr_ray::horizon_measure`] is zero; the
/// shader draws the line where it is within this many pixels' worth of its own change of zero, so
/// the line is the same width all the way round however the horizon is squashed. `2` reads clearly
/// at a glance and stays a thin line on a horizon only a few dozen pixels across.
///
/// **Used by.** The shader (`OUTLINE_WIDTH_PX` mirrors it), through
/// [`crate::render::black_hole_view::BlackHoleOutline`].
///
/// **If you change it.** Change `OUTLINE_WIDTH_PX` in `assets/shaders/black_hole.wgsl` too; a test
/// checks they agree.
pub const BLACK_HOLE_OUTLINE_WIDTH_PX: f32 = 2.0;

/// How finely the shared mesh of a particle of a body built from particles is subdivided: an
/// icosahedron split this many times. Dimensionless.
///
/// **Why this value.** `2`: `320` triangles, round to the eye at the few dozen pixels a particle
/// covers even close up, against the `1,152` of the default sphere mesh. At `20,000` particles that
/// is `6` million triangles a frame instead of `23` million.
///
/// **Used by.** [`crate::render::plugin`], for the mesh every particle shares.
///
/// **If you change it.** Each step quadruples the triangles. `1` (`80`) looks faceted close up.
pub const PARTICLE_MESH_SUBDIVISIONS: usize = 2;

/// Where the shader that draws particles straight from the GPU physics buffer lives, relative to
/// `assets/`.
///
/// **Why this value.** Beside the other shaders.
///
/// **Used by.** [`crate::render::gpu_particles`].
///
/// **If you change it.** The file must move with it. A missing shader is a runtime error: the app
/// logs an asset-not-found and the particles are not drawn.
pub const GPU_PARTICLES_SHADER_PATH: &str = "shaders/gpu_particles.wgsl";

/// The fewest particles a body of a GPU-drawn particle scene needs for the camera to lock onto it
/// with `F`.
///
/// While the GPU draws a scene of particles there is no entity per particle to lock onto, so each
/// body (a contact cluster: a planet, the merged body, a clump of debris) gets one lock target.
///
/// **Why this value.** `2`: a lone particle of debris is not a body worth orbiting, and there can be
/// hundreds of them after an impact.
///
/// **Used by.** [`crate::render::gpu_particles`].
///
/// **If you change it.** `1` makes every stray particle a target; larger hides small moonlets.
pub const CLUSTER_TARGET_MIN_PARTICLES: usize = 2;

/// The most bodies of a GPU-drawn particle scene the camera can lock onto, the most massive first.
///
/// **Why this value.** `32`: the planets, the merged body and the larger clumps of an impact's
/// debris; each target is an entity re-placed every frame.
///
/// **Used by.** [`crate::render::gpu_particles`].
///
/// **If you change it.** Larger makes smaller clumps lockable at a little cost each frame.
pub const CLUSTER_TARGET_MAX: usize = 32;

// -----------------------------------------------------------------------
// The wormhole
// -----------------------------------------------------------------------

/// The wormhole's shader, under `assets/`.
///
/// **Why this value.** Where the file is.
///
/// **Used by.** [`crate::render::wormhole_view`].
///
/// **If you change it.** The file must move with it: a missing shader is a runtime error, logged,
/// and the wormhole is not drawn.
pub const WORMHOLE_SHADER_PATH: &str = "shaders/wormhole.wgsl";

/// Each step of the wormhole's ray-marcher, as a fraction of the length the geometry changes over
/// (the flare at the mouth, the distance from it further out).
///
/// **Why this value.** Measured against the `f64` paths by `wormhole_ray_tests`, over the paper's
/// shapes; see the figures there. The limit is the mouth's edge, where the bend is strongest.
///
/// **Used by.** [`crate::render::wormhole_ray`]; the Video quality setting doubles or halves it.
///
/// **If you change it.** The cost per pixel is inversely proportional to it; the accuracy tests say
/// how far it can grow.
pub const WORMHOLE_RAY_STEP_FRACTION: f32 = 0.2;

/// The most steps one ray of the wormhole's ray-marcher takes before it is abandoned (drawn black).
///
/// **Why this value.** Rays that reach a sky take under two hundred (`wormhole_ray_tests` prints the
/// most); only light all but circling the throat, a hairline at the mouth's edge, takes more.
///
/// **Used by.** [`crate::render::wormhole_ray`].
///
/// **If you change it.** Lower, and that hairline widens; higher costs only those pixels.
pub const WORMHOLE_RAY_MAX_STEPS: u32 = 600;

/// How far beyond the mouth, in throat radii, a departing ray is taken to have reached the sky.
///
/// **Why this value.** What is left of the bend beyond it is under `ℳ/100` of a radian, less than a
/// pixel for every shape in the menu's range, and steps grow with distance, so going further costs
/// little.
///
/// **Used by.** [`crate::render::wormhole_ray`].
///
/// **If you change it.** Smaller cuts the bend short: the sky shifts near the mouth.
pub const WORMHOLE_RAY_REACH: f32 = 300.0;

/// The wormhole's camera-centred sphere: its radius in world units.
///
/// **Why this value.** Only its direction from the camera matters, since the shader is given the
/// camera's place; well inside [`CAMERA_FAR_UNITS`] and far outside [`CAMERA_NEAR_UNITS`].
///
/// **Used by.** [`crate::render::wormhole_view`].
///
/// **If you change it.** Nothing looks different between the two planes; outside them it is clipped.
pub const WORMHOLE_VIEW_SPHERE_UNITS: f32 = 1000.0;

/// The exposure the wormhole's skies are tone-mapped at.
///
/// **Why this value.** The black hole's ([`BLACK_HOLE_EXPOSURE`]), so the same stars look the same.
///
/// **Used by.** [`crate::render::wormhole_view`].
///
/// **If you change it.** Brighter or darker stars and nebula.
pub const WORMHOLE_EXPOSURE: f32 = BLACK_HOLE_EXPOSURE;

/// Cells of noise per unit of direction in the far side's nebula: its largest features.
///
/// **Why this value.** Clouds about `25°` across, so several show at once through the mouth.
///
/// **Used by.** [`crate::render::wormhole_ray::nebula`] and the shader, which must match.
///
/// **If you change it.** Larger makes smaller clouds. Change the shader with it.
pub const WORMHOLE_NEBULA_CELLS: f32 = 2.5;

/// The noise levels at which the nebula begins and is full.
///
/// **Why this value.** About half the sky shows some nebula and the rest is clear, dark sky.
///
/// **Used by.** [`crate::render::wormhole_ray::nebula`] and the shader, which must match.
///
/// **If you change it.** Lower covers more of the sky. Change the shader with it.
pub const WORMHOLE_NEBULA_EDGES: (f32, f32) = (0.45, 0.85);

/// The nebula's first colour, linear light before exposure.
///
/// **Why this value.** A dim teal: clearly not the near side's black, and dim enough for the stars.
///
/// **Used by.** [`crate::render::wormhole_ray::nebula`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const WORMHOLE_NEBULA_COLOUR: Vec3 = Vec3::new(0.01, 0.05, 0.07);

/// The nebula's second colour, linear light before exposure.
///
/// **Why this value.** A dim magenta, so the clouds are not one flat tint.
///
/// **Used by.** [`crate::render::wormhole_ray::nebula`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const WORMHOLE_NEBULA_TINT: Vec3 = Vec3::new(0.08, 0.015, 0.06);

/// The spacing of the wormhole test pattern's lines of latitude and longitude, in radians.
///
/// **Why this value.** `15°`.
///
/// **Used by.** [`crate::render::wormhole_ray::pattern`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const WORMHOLE_PATTERN_SPACING_RAD: f32 = std::f32::consts::PI / 12.0;

/// Half the width of the test pattern's lines, in radians.
///
/// **Why this value.** About three pixels either side at `1080` lines and a `45°` view.
///
/// **Used by.** [`crate::render::wormhole_ray::pattern`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const WORMHOLE_PATTERN_LINE_RAD: f32 = 0.003;

/// The test pattern's colour on the near side.
///
/// **Why this value.** Orange, against the far side's blue.
///
/// **Used by.** [`crate::render::wormhole_ray::pattern`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const WORMHOLE_PATTERN_NEAR: Vec3 = Vec3::new(1.0, 0.45, 0.1);

/// The test pattern's colour on the far side.
///
/// **Why this value.** Blue, against the near side's orange.
///
/// **Used by.** [`crate::render::wormhole_ray::pattern`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const WORMHOLE_PATTERN_FAR: Vec3 = Vec3::new(0.15, 0.5, 1.0);

/// The longest piece of a ray in the tunnel, in throat radii, when there are bodies to find.
///
/// **Why this value.** The piece is tested against each body as a straight line; over `0.3` of a
/// radian round the throat the line and the path differ by about `1%` of the throat radius.
///
/// **Used by.** [`crate::render::wormhole_ray`] and the shader, which must match.
///
/// **If you change it.** Longer, and bodies in the tunnel look bent; shorter costs steps.
pub const WORMHOLE_RAY_TUNNEL_STEP: f32 = 0.3;

/// The most bodies the wormhole shader draws.
///
/// **Why this value.** Every step of every ray is tested against each, and bodies are placed by hand.
///
/// **Used by.** [`crate::render::wormhole_view`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it. With more bodies than this, the nearest to the
/// camera along the wormhole are drawn.
pub const WORMHOLE_MAX_BODIES: usize = 16;

/// How bright a glowing body is, times its colour, before exposure.
///
/// **Why this value.** Bright enough to saturate, as a star does in a photograph of its planets.
///
/// **Used by.** [`crate::render::wormhole_ray::body_light`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const WORMHOLE_BODY_GLOW: f32 = 0.6;

/// How bright a lit body is, facing its star, times its colour, before exposure.
///
/// **Why this value.** Most of the way to white at [`WORMHOLE_EXPOSURE`].
///
/// **Used by.** [`crate::render::wormhole_ray::body_light`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const WORMHOLE_BODY_BRIGHTNESS: f32 = 0.25;

/// What the dark side of a body keeps of that light.
///
/// **Why this value.** Enough to see where it is against the sky.
///
/// **Used by.** [`crate::render::wormhole_ray::body_light`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const WORMHOLE_BODY_AMBIENT: f32 = 0.06;

/// The longest a tracer floats before it starts again at the inlet, in simulated seconds.
///
/// **Why this value.** Long enough to cross the channel at the stream's `0.9 m/s` (about `70 s`).
/// Short enough that tracers caught in the still water behind a rock are renewed.
///
/// **Used by.** [`crate::render::stream`]'s tracers.
///
/// **If you change it.** Shorter and the downstream end empties of tracers. Longer and they pile
/// up in eddies.
pub const STREAM_TRACER_LIFETIME_S: f32 = 90.0;

/// How long a tracer's trail is, as the distance it covers in this many simulated seconds at its
/// present speed.
///
/// **Why this value.** Over half a metre at the stream's and the creek's normal speed (`0.5 m/s`), and
/// five down the stream's ledge: long enough to show the path bend round a rock
/// or a bend, so a trail reads as a curve rather than a stick, and still shows the speed by its
/// length. Longer, and a thousand of them hide the water.
///
/// **Used by.** [`crate::render::stream::TracerTrails::record`].
///
/// **If you change it.** Only the look changes, and the drawing's cost with the trails' points.
pub const STREAM_TRACER_TRAIL_S: f32 = 1.2;

/// How far a tracer travels along its path before its trail takes another point, in metres.
///
/// **Why this value.** Three centimetres: under the creek's `5 cm` cells, so a trail follows every
/// turn the flow can make, and `30` or so points to a metre of trail. A turn of
/// [`TRAIL_MAX_TURN_RADIANS`] takes a point sooner, as the bodies' trails do. At `1×` the water
/// moves about a centimetre a frame, so a point every three or four.
///
/// **Used by.** [`crate::render::stream::TracerTrails::record`].
///
/// **If you change it.** Smaller, and more points to draw; larger, and sharp turns are cut.
pub const STREAM_TRACER_TRAIL_SPACING_M: f32 = 0.03;

/// The most points a tracer's trail keeps.
///
/// **Why this value.** A trail of [`STREAM_TRACER_TRAIL_S`] at the fastest water the scenes have,
/// about `4.3 m/s`, is `5.2 m`: `172` points at [`STREAM_TRACER_TRAIL_SPACING_M`]. A cap, so a
/// tracer that turns in place cannot grow its trail without bound.
///
/// **Used by.** [`crate::render::stream::TracerTrails::record`].
///
/// **If you change it.** Below about `172`, the fastest trails are cut short.
pub const STREAM_TRACER_TRAIL_SAMPLES: usize = 192;

/// Where the sun stands over the fluid experiments: the direction towards it, in the view's world
/// (`+X` down the valley, `+Y` up, `+Z` across towards the solver's `y = 0`), any length.
///
/// **Why this value.** High (`60°` above the horizon) and off to the side, a little downstream, so
/// every surface the scenes hold faces it in part: level water and ground take `86%` of its light,
/// the creek's waterfall face (`63°`, looking downstream) `62%`, and even a face looking upstream
/// `16%`. The sun stood upstream before, and the waterfall's face, which looks downstream, got
/// none of it.
///
/// **Used by.** [`crate::render::stream`]'s light.
///
/// **If you change it.** A sun upstream leaves the waterfall in shadow; a low one casts long
/// shadows of the banks over the water.
pub const STREAM_SUN_TOWARDS: [f32; 3] = [0.3, 1.0, 0.5];

/// The sun's illuminance over the fluid experiments, in lux.
///
/// **Why this value.** Daylight, not direct sun: between Bevy's `AMBIENT_DAYLIGHT` (`10 000`) and
/// `FULL_DAYLIGHT` (`20 000`) in `bevy_pbr` 0.14's `light_consts::lux` (direct sun there is
/// `100 000`). The value the fluid view has always had; the scenes' colours were judged by eye
/// under it.
///
/// **Used by.** [`crate::render::stream`]'s light.
///
/// **If you change it.** The scenes get lighter or darker overall; look at the white water.
pub const STREAM_SUN_ILLUMINANCE_LUX: f32 = 12_000.0;

/// The ambient light over the fluid experiments, Bevy's `AmbientLight::brightness`.
///
/// **Why this value.** Bevy has no light bouncing off the ground, so the ambient light stands in
/// for it: the shadowed side of a rock or a bank is lit by the bright valley around it, not black.
/// At `150` the waterfall's shadowed face was dark grey; at `450`, judged by eye, the shadows read as
/// lit by daylight bounced off gravel and grass, and still show the shapes.
///
/// **Used by.** [`crate::render::stream::StreamViewPlugin`].
///
/// **If you change it.** Higher, and the shading that shows the shapes fades; lower, and the
/// shadows darken.
pub const STREAM_AMBIENT_BRIGHTNESS: f32 = 450.0;

/// The most shallow-water steps the GPU is given in one frame.
///
/// **Why this value.** The shipped stream at `16×` real time owes `1.6 s` a frame (a capped
/// `0.1 s` frame), in steps of about `0.012 s` at its `0.1 m` cells: `130` steps; at `0.05 m`
/// cells, `270`. `1000` leaves room for finer grids and faster water. Measured on an RTX 4070
/// SUPER, a step takes `9 µs` at `12,000` cells, `12 µs` at `48,000` and `20 µs` at `192,000`, so
/// `1000` steps are `10` to `20 ms`, far under the two seconds after which Windows resets a GPU
/// that is still working.
///
/// **Used by.** [`crate::render::stream_gpu::gpu_step_budget`].
///
/// **If you change it.** Lower, and a fast, fine stream falls behind real time (the panel's speed
/// is then more than it runs at). Higher only matters on a slow GPU, which may then stall a frame.
pub const STREAM_GPU_MAX_STEPS: u32 = 1000;

/// How many more steps the GPU is given than the time owed needs at the last step's length.
///
/// **Why this value.** The step shortens as the water speeds up; a quarter more covers any change
/// within a frame. Steps left over are planned at `0` and cost only their dispatches.
///
/// **Used by.** [`crate::render::stream_gpu::gpu_step_budget`].
///
/// **If you change it.** Lower, and a frame whose water quickens leaves time over for the next
/// (which is owed, not lost). Higher costs idle dispatches.
pub const STREAM_GPU_STEP_MARGIN: f64 = 1.25;

/// The water surface's shader, relative to `assets/`: places each vertex from the solver's cells.
///
/// **Why this value.** Beside the other render shaders.
///
/// **Used by.** [`crate::render::water_surface::WaterSurface`].
///
/// **If you change it.** Move the file with it.
pub const WATER_SURFACE_SHADER_PATH: &str = "shaders/water_surface.wgsl";

/// How far under the bed a dry cell's water vertex is sunk, in metres.
///
/// **Why this value.** Under the bed so the water's edge meets the bed at the shore rather than
/// lying flat over dry ground, and only just, so the triangles reaching from it to the wet cells
/// beside it barely dip. Half a cell at the stream's `0.1 m`.
///
/// **Used by.** [`crate::render::water_surface::surface_point`], and the shader's `SINK`, which must
/// equal it.
///
/// **If you change it.** Deeper and the shore's triangles show as dark wedges through the bed;
/// shallower and the water's edge floats over dry ground.
pub const WATER_SURFACE_SINK_M: f32 = 0.05;

/// The shallowest water the surface is drawn over, in metres: a cell with less is drawn as dry.
///
/// **Why this value.** The solver leaves films a millimetre deep where water ran up a bank and
/// fell back (measured: some `300` on the CPU's run of a `240 m` river, the creek's forerunner,
/// after `13 s`; `115` of them on its gorge's walls). Drawn, a film lies on its bed exactly, and
/// the two fight for each pixel: a row of spikes up the walls at a distance. A centimetre is too
/// thin to see as water anyway.
///
/// **Used by.** [`crate::render::water_surface::surface_point`], and the shader's `FILM`, which must
/// equal it.
///
/// **If you change it.** Lower, and the spikes come back; higher, and the shallows at the water's
/// edge vanish into the bed.
pub const WATER_SURFACE_FILM_M: f32 = 0.01;

/// How steep the water's surface must be to be drawn as white, aerated water: from where it starts
/// to whiten to where it is all white, as `1 − cos θ` of the surface's tilt `θ`.
///
/// **Why this value.** `0.15` is a tilt of `32°`, `0.4` of `53°`. Water falling down a steep face
/// draws in air and turns white and opaque; the shallow-water solver knows nothing of air, and the
/// thin sheet it runs down the waterfall's face (`63°` on average) is too slow, held back by the
/// bed's friction, for its Froude number alone to whiten it. The water elsewhere, in the pools, on
/// the riffles and at the jumps, tilts far less than `32°`, so it keeps its Froude colours.
///
/// **Used by.** [`crate::render::water_surface::water_colour`], and the shader's `AERATE_FROM` and
/// `AERATE_TO`, which must equal it.
///
/// **If you change it.** Only the look changes.
pub const WATER_SURFACE_AERATED: (f32, f32) = (0.15, 0.4);

/// How opaque all-white, aerated water is drawn.
///
/// **Why this value.** Nearly opaque: a sheet of white water hides the rock it runs down. Slow
/// water is drawn at `0.88`, so the bed shows through.
///
/// **Used by.** [`crate::render::water_surface::water_colour`], and the shader's `AERATED_ALPHA`,
/// which must equal it.
///
/// **If you change it.** Only the look changes.
pub const WATER_SURFACE_AERATED_ALPHA: f32 = 0.97;

/// The falling sheet's shader, relative to `assets/`: places and lights each parcel of a waterfall.
///
/// **Why this value.** Beside the other render shaders.
///
/// **Used by.** [`crate::render::water_jet::WaterJet`].
///
/// **If you change it.** Move the file with it.
pub const WATER_JET_SHADER_PATH: &str = "shaders/water_jet.wgsl";

// ---------------------------------------------------------------------------------------------
// The real sky (`render::sky`)
// ---------------------------------------------------------------------------------------------

/// The shared sky shader, relative to `assets/`: imported by the black hole, binary and wormhole
/// shaders by this path.
///
/// **Why this value.** Beside the shaders that import it.
///
/// **Used by.** [`crate::render::sky::SkyPlugin`], which loads it so the imports resolve.
///
/// **If you change it.** Move the file with it, and change the `#import` lines of those shaders.
pub const SKY_SHADER_PATH: &str = "shaders/sky.wgsl";

/// A star's image on the screen, the standard deviation of its Gaussian, pixels.
///
/// **Why this value.** DNGR (James et al. 2015, CQG 32 065001, App. A.3.1) collects a point
/// star into a beam whose radius is "twice the pixel separation" with "a truncated Gaussian
/// filter", so a star is drawn over a pixel or two and never flickers as it crosses from one to the
/// next. `0.6` px gives a full width at half maximum of 1.4 px: sharp, and still sampled at least
/// twice across.
///
/// **Used by.** [`crate::render::sky::point_star_light`], and the shader's `SIGMA_PX`, which
/// must equal it.
///
/// **If you change it.** Smaller stars shimmer as they move across pixels; larger ones are the
/// soft blobs the real sky was meant to replace.
pub const SKY_STAR_SIGMA_PX: f32 = 0.6;

/// How far round a pixel its stars are looked for, in [`SKY_STAR_SIGMA_PX`]s.
///
/// **Why this value.** Three standard deviations hold all but 1.1 % of a Gaussian image's light
/// (`e^{−4.5}`), and that is where DNGR's filter is truncated too.
///
/// **Used by.** [`crate::render::sky::footprint_reach`], and the shader's `REACH_SIGMAS`.
///
/// **If you change it.** Less cuts each star's image off sharply; more loops over more stars for
/// light no one sees.
pub const SKY_STAR_REACH_SIGMAS: f32 = 3.0;

/// The most a star's image is magnified by the lens, dimensionless.
///
/// **Why this value.** On a critical curve the magnification of a point is infinite; a real star
/// is not a point and a real pixel is not either, so it is bounded. DNGR bounds it by its beam's
/// finite width; 1000 lets the arcs by the shadow flare as bright as the disc without one pixel
/// taking all a star's light.
///
/// **Used by.** [`crate::render::sky::point_star_light`], and the shader's `MAX_MAGNIFICATION`.
///
/// **If you change it.** Lower dims the brightest images on the Einstein ring; higher lets single
/// pixels on the critical curves flash.
pub const SKY_MAX_MAGNIFICATION: f32 = 1000.0;

/// Where the points begin to hand over to the stars' glow, and where they are gone, as fractions
/// of the narrowest star cell's width.
///
/// **Why this value.** A pixel's stars are found in the cells its reach touches, looked up at nine
/// points of its footprint; that finds them all while the reach is under half a cell. From there
/// to a whole cell the two are blended, and beyond, the glow alone is drawn, averaged over the
/// footprint, as the lens shrinks the sky towards the shadow.
///
/// **Used by.** [`crate::render::sky::glow_weight`], and the shader's `HANDOVER_START` and
/// `HANDOVER_END`.
///
/// **If you change it.** Later hand-over misses stars across cell corners; earlier blurs the
/// stars where the lens barely shrinks the sky.
pub const SKY_HANDOVER: (f32, f32) = (0.5, 1.0);

/// The width, texels, of the textures the stars and their cells are stored in, rows of it.
///
/// **Why this value.** Every GPU takes 4096-texel textures; 1.5 million stars are then 362 rows.
///
/// **Used by.** [`crate::render::sky`]'s loader, and the shader's `TABLE_WIDTH`.
///
/// **If you change it.** Change the shader's copy with it.
pub const SKY_STAR_TEXTURE_WIDTH: u32 = 4096;

/// How the galactic plane of the wormhole's far sky is tilted against the near sky's, degrees.
///
/// **Why this value.** NASA's "Elsewhere Starfield" (SVS 4856), in its celestial version, has "the
/// galactic plane … tilted 63°"; the same tilt makes the far side's Milky Way cross its sky at
/// another angle, so the two skies cannot be taken for each other. An artistic choice.
///
/// **Used by.** [`crate::render::sky::SkyUniform::new`].
///
/// **If you change it.** Only the far sky's look.
pub const SKY_FAR_TILT_DEG: f32 = 63.0;

/// How far the wormhole's far sky is turned about the vertical against the near sky, degrees.
///
/// **Why this value.** Any angle well away from 0 and 180, so the far side's galactic centre is
/// not where the near side's is. An artistic choice.
///
/// **Used by.** [`crate::render::sky::SkyUniform::new`].
///
/// **If you change it.** Only the far sky's look.
pub const SKY_FAR_TURN_DEG: f32 = 137.0;

/// The anisotropy the sky's cube maps are sampled with, at most.
///
/// **Why this value.** The lens stretches a pixel's footprint into a long ellipse along the
/// Einstein ring; 16, the most every GPU offers, follows it rather than blurring across it.
///
/// **Used by.** [`crate::render::sky`]'s loader.
///
/// **If you change it.** Lower blurs the lensed arcs of the Milky Way.
pub const SKY_ANISOTROPY: u16 = 16;

/// The real sky's brightness, a multiplier on all its light (the Milky Way's and the stars').
///
/// **Why this value.** Chosen by eye on experiments 6, 9 and 10 at 1080p (2026-12-21): at `1`
/// (the map's own units, which the stars are calibrated to) the sky washes out the black hole's
/// semi-transparent disc, whose exposure is set for the disc; at `0.1` the Milky Way's dust lanes
/// still show but only the brightest stars do; `0.25` keeps both. The stars and the Milky Way
/// are scaled together, so their contrast stays the calibrated one.
///
/// **Used by.** [`crate::render::sky::SkyUniform::new`].
///
/// **If you change it.** Only the look: the sky against the discs and the bodies.
pub const SKY_BRIGHTNESS: f32 = 0.25;

/// How far the near sky is turned about the vertical, degrees.
///
/// **Why this value.** Unturned and untilted, the galactic centre is towards world `+x` and the
/// galactic plane level ([`crate::render::sky::sky_from_world`]).
///
/// **Used by.** [`crate::render::sky::SkyUniform::new`].
///
/// **If you change it.** Only where the Milky Way's bright centre appears.
pub const SKY_TURN_DEG: f32 = 0.0;

/// How far the near sky's galactic plane is tilted from level, degrees.
///
/// **Why this value.** Level: the Milky Way lies along the accretion discs' plane, so the lens
/// bends it into arcs above and below the shadow.
///
/// **Used by.** [`crate::render::sky::SkyUniform::new`].
///
/// **If you change it.** Only the look.
pub const SKY_TILT_DEG: f32 = 0.0;

// ---------------------------------------------------------------------------------------------
// The gas past a shape, experiment_13
// ---------------------------------------------------------------------------------------------

/// The coloured slice's shader, relative to `assets/`.
///
/// **Why this value.** Beside the other shaders.
///
/// **Used by.** [`crate::render::gas::GasSliceMaterial`].
///
/// **If you change it.** Move the file with it.
pub const GAS_SLICE_SHADER_PATH: &str = "shaders/gas_slice.wgsl";

/// The smoke's and the flow lines' shader, relative to `assets/`.
///
/// **Why this value.** Beside the other shaders.
///
/// **Used by.** [`crate::render::gas::GasSegmentsMaterial`].
///
/// **If you change it.** Move the file with it.
pub const GAS_SEGMENTS_SHADER_PATH: &str = "shaders/gas_segments.wgsl";

/// The background behind the gas, sRGB.
///
/// **Why this value.** A dark slate: white smoke and a coloured slice read against it, as smoke
/// in a wind tunnel is photographed against black.
///
/// **Used by.** [`crate::render::gas::spawn_gas_system`], which puts the water's sky back when the
/// gas ends.
///
/// **If you change it.** Keep it dark, or the smoke disappears into it.
pub const GAS_BACKGROUND: [f32; 3] = [0.035, 0.04, 0.055];

/// A smoke streak's width, in nodes.
///
/// **Why this value.** A third of a node: forty thousand streaks overlap into smoke without
/// smearing the street's vortices, which are a few nodes across.
///
/// **Used by.** [`crate::render::gas::spawn_gas_system`].
///
/// **If you change it.** Wider is denser smoke and less detail.
pub const GAS_SMOKE_WIDTH_CELLS: f32 = 0.35;

/// A flow line's width, in nodes.
///
/// **Why this value.** A quarter of a node: lines distinct from the smoke and from each other.
///
/// **Used by.** [`crate::render::gas::spawn_gas_system`].
///
/// **If you change it.** Only the look.
pub const GAS_LINE_WIDTH_CELLS: f32 = 0.25;

/// How many steps' forces the panel keeps.
///
/// **Why this value.** `65 536`: about thirty shedding periods of the shipped cylinder (`1790`
/// steps each), so the averages and the Strouhal number settle, in `1 MB`.
///
/// **Used by.** [`crate::render::gas::step_gas_system`].
///
/// **If you change it.** Shorter answers sooner and less steadily.
pub const GAS_FORCE_HISTORY_STEPS: usize = 65_536;

/// How sharply two faces of a shape's model may meet and still be shaded as one smooth surface,
/// degrees.
///
/// **Why this value.** `35`: the models' round parts turn a few degrees a face and their edges `60`
/// or more, the Ahmed body's slant (at most `40`) shown as an edge from `35` up.
///
/// **Used by.** [`crate::render::gas::shape_parts`].
///
/// **If you change it.** Smaller shows a coarse model's facets; larger rounds off its edges.
pub const GAS_SMOOTH_EDGE_DEG: f64 = 35.0;

// ---------------------------------------------------------------------------------------------
// The fusion reactor, experiment_14
// ---------------------------------------------------------------------------------------------

/// The ions' trails' and the field lines' shader, relative to `assets/`.
///
/// **Why this value.** Beside the other shaders.
///
/// **Used by.** [`crate::render::reactor::ReactorSegmentsMaterial`].
///
/// **If you change it.** Move the file with it.
pub const REACTOR_SEGMENTS_SHADER_PATH: &str = "shaders/reactor_segments.wgsl";

/// The plasma's glow's shader, relative to `assets/`.
///
/// **Why this value.** Beside the other shaders.
///
/// **Used by.** [`crate::render::reactor::ReactorGlowMaterial`].
///
/// **If you change it.** Move the file with it.
pub const REACTOR_GLOW_SHADER_PATH: &str = "shaders/reactor_glow.wgsl";

/// The background behind the reactor, sRGB.
///
/// **Why this value.** Near black: everything that glows is added to it.
///
/// **Used by.** [`crate::render::reactor::spawn_reactor_system`].
///
/// **If you change it.** Lighter washes the ions out.
pub const REACTOR_BACKGROUND: [f32; 3] = [0.010, 0.012, 0.020];

/// How the ions' trails and the field lines look: linear colour and brightness, then width in metres (in
/// ITER) and the least width in pixels. Deuterium, tritium, helium just made, neutrons, spent helium,
/// field lines.
///
/// **Why this value.** Colours to tell them apart: ions have none of their own. The fuel is fainter, as there
/// is much of it. Real sizes would be far too small to see.
///
/// **Used by.** [`crate::render::reactor::spawn_reactor_system`].
///
/// **If you change it.** Only the look.
pub const REACTOR_LOOKS: [([f32; 4], [f32; 2]); 6] = [
    ([0.15, 0.50, 1.00, 1.60], [0.012, 1.3]),
    ([0.60, 0.25, 1.00, 1.60], [0.012, 1.3]),
    ([1.00, 0.50, 0.06, 5.00], [0.024, 1.8]),
    ([0.30, 1.00, 0.50, 3.50], [0.018, 1.6]),
    ([1.00, 0.42, 0.05, 3.00], [0.014, 1.4]),
    ([0.30, 0.75, 1.00, 0.22], [0.018, 1.2]),
];

/// The fuel ions the brightness in [`REACTOR_LOOKS`] is for: more are each drawn fainter.
///
/// **Why this value.** As many as are shipped.
///
/// **Used by.** [`crate::render::reactor::spawn_reactor_system`].
///
/// **If you change it.** The fuel's brightness goes with it.
pub const REACTOR_LOOK_IONS: f32 = 60_000.0;

/// Room to draw deuterium, tritium and spent helium, each over the fuel ions asked for.
///
/// **Why this value.** Of the fuel as it is meant to be, half is each: this leaves room for half as dense
/// again, or for one to be three quarters of it. Helium is a few in a hundred of what the plasma holds unless
/// it chokes.
///
/// **Used by.** [`crate::render::reactor::ion_room`].
///
/// **If you change it.** More costs memory and time whether they are there or not. With less, each drawn stands
/// for more sooner.
pub const REACTOR_ION_ROOM: [f64; 3] = [0.75, 0.75, 0.25];

/// The least pressure the field is worked out for again, in pascals.
///
/// **Why this value.** Under a hundredth of ITER's as it burns: too little to bend its field.
///
/// **Used by.** [`crate::render::reactor::run_reactor_system`].
///
/// **If you change it.** At `0` a plasma dying away has its field worked out for ever.
pub const REACTOR_LEAST_PRESSURE_PA: f64 = 2.0e3;

/// The plasma's glow: surfaces (counted from the axis, of
/// [`REACTOR_SURFACES`](crate::projects::fluids::constants::REACTOR_SURFACES)), each with a linear colour
/// and a brightness.
///
/// **Why this value.** The edge is red, hydrogen's strongest visible line (H-alpha, `656 nm`:
/// <https://en.wikipedia.org/wiki/H-alpha>), as photographs of tokamaks show. The two within are not what
/// an eye would see: a faint false colour, so the plasma has a body.
///
/// **Used by.** [`crate::render::reactor::spawn_reactor_system`].
///
/// **If you change it.** Brighter hides the ions.
pub const REACTOR_GLOW: [(usize, [f32; 4]); 3] = [
    (24, [1.00, 0.16, 0.28, 0.060]),
    (16, [0.75, 0.25, 0.85, 0.022]),
    (8, [0.55, 0.45, 1.00, 0.030]),
];

/// How many pieces the glow is made of round the ring.
///
/// **Why this value.** One every `30 cm` in ITER.
///
/// **Used by.** [`crate::render::reactor::ring_mesh`].
///
/// **If you change it.** Fewer show corners.
pub const REACTOR_RING_PIECES: usize = 128;

/// How the fuelling and the exhaust look, as [`REACTOR_LOOKS`]: what leaves for the pumps, deuterium, tritium
/// and helium; gas let in; pellets.
///
/// **Why this value.** Chosen: the colours of [`REACTOR_LOOKS`], the gas paler, a pellet white-hot.
///
/// **Used by.** [`crate::render::reactor::spawn_reactor_system`].
///
/// **If you change it.** Only the look.
pub const REACTOR_STREAK_LOOKS: [([f32; 4], [f32; 2]); 5] = [
    ([0.15, 0.50, 1.00, 2.60], [0.030, 1.8]),
    ([0.60, 0.25, 1.00, 2.60], [0.030, 1.8]),
    ([1.00, 0.50, 0.06, 5.00], [0.034, 2.0]),
    ([0.45, 0.85, 1.00, 1.40], [0.030, 1.6]),
    ([1.00, 0.95, 0.85, 14.0], [0.060, 3.0]),
];

/// Room for as many streaks of each of those.
///
/// **Why this value.** Chosen: ITER's burn sends out about a hundred each of deuterium and tritium, and a
/// handful of helium.
///
/// **Used by.** As [`REACTOR_STREAK_LOOKS`].
///
/// **If you change it.** All are written every frame. With less, each stands for more sooner.
pub const REACTOR_STREAK_ROOM: [u32; 5] = [256, 256, 64, 96, 8];

/// A streak leaving the plasma stands for as many ions a second as this share of the fuel it is meant to hold.
///
/// **Why this value.** Chosen, for the numbers [`REACTOR_STREAK_ROOM`] gives.
///
/// **Used by.** [`crate::render::reactor::run_reactor_system`].
///
/// **If you change it.** Less draws more.
pub const REACTOR_STREAK_SHARE: f64 = 5.0e-4;

/// Streaks of gas for the machine's own flow of it.
///
/// **Why this value.** Chosen: each stands for far more than one leaving the plasma does, or it would hide
/// them.
///
/// **Used by.** As [`REACTOR_STREAK_SHARE`].
///
/// **If you change it.** Only the look.
pub const REACTOR_GAS_STREAKS: f64 = 40.0;

/// How wide the cloud is that a pellet's ions come out of, in metres in ITER.
///
/// **Why this value.** Chosen: some centimetres, soon lost as they run along the field.
///
/// **Used by.** As [`REACTOR_STREAK_SHARE`].
///
/// **If you change it.** Only the look.
pub const REACTOR_CLOUD_M: f64 = 0.05;

/// How hot fuel is as it comes off a pellet, in keV.
///
/// **Why this value.** Some `30 eV` for the cloud round a pellet of hydrogen: O. Vallhagen et al. (2023),
/// arXiv:2301.12911, which cites Matsuyama (2022) for it; read 2026-12-26.
///
/// **Used by.** As [`REACTOR_CLOUD_M`]. The plasma's average temperature takes the fuel's cold in at once, whatever this is.
///
/// **If you change it.** Hotter, and it is off along the field sooner.
pub const REACTOR_COLD_KEV: f64 = 0.03;

/// How much brighter the plasma's glow gets at most as a disruption takes its heat, over what it was.
///
/// **Why this value.** Chosen, to be seen: a real one's light goes up far more, as much of that heat can leave as light.
///
/// **Used by.** `render::reactor::flash`.
///
/// **If you change it.** Only the look.
pub const REACTOR_FLASH: f32 = 6.0;

/// How much brighter that fuel is drawn than the rest, over the rest's.
///
/// **Why this value.** Chosen: a pellet's cloud stands out against the plasma, and fades as it warms.
///
/// **Used by.** As [`REACTOR_CLOUD_M`].
///
/// **If you change it.** Only the look.
pub const REACTOR_COLD_SHINES: f32 = 8.0;

/// Steps of the ions' clock over which that fuel is drawn warming to the heat of the rest.
///
/// **Why this value.** Chosen, to be seen: two or three seconds of watching at `64` steps a frame, some `8 µs` of the
/// ions' own time. How long it really takes was not worked out.
///
/// **Used by.** As [`REACTOR_CLOUD_M`].
///
/// **If you change it.** Only the look.
pub const REACTOR_WARMS_STEPS: u32 = 10_000;

/// The glow of the plasma's two legs under the X-point: linear colour, and brightness.
///
/// **Why this value.** Chosen: the edge's red, brighter, as it is there that the plasma meets gas.
///
/// **Used by.** [`crate::render::reactor::spawn_reactor_system`].
///
/// **If you change it.** Only the look.
pub const REACTOR_LEG_GLOW: [f32; 4] = [1.00, 0.20, 0.32, 0.16];

/// The trails: steps between their points and points in each. The fuel's, the helium nuclei's, the
/// neutrons'.
///
/// **Why this value.** A frame is `64` steps. The fuel's reach two frames back. A helium nucleus turns
/// once in some thirty steps, so a point every two draws its spiral; its trail is five frames long. A
/// neutron flies straight, `4 cm` a step.
///
/// **Used by.** [`crate::render::reactor::ion_groups`].
///
/// **If you change it.** Each point more is a ribbon more an ion, every frame.
pub const REACTOR_TRAILS: [(u32, u32); 3] = [(32, 5), (2, 160), (4, 48)];

/// How much the plasma must warm, cool or change its pressure before the ions, and then the field,
/// follow: shares.
///
/// **Why this value.** Too little to see, and the field, most of a second's work off the frame, is worked
/// out some dozens of times as a plasma heats up rather than all the time.
///
/// **Used by.** [`crate::render::reactor::run_reactor_system`].
///
/// **If you change it.** Finer follows closer and works more.
pub const REACTOR_FOLLOWS: (f64, f64) = (0.01, 0.05);

/// The lights in the ring: how many, and each one's lumens in ITER.
///
/// **Why this value.** The plasma's red light on the walls round it.
///
/// **Used by.** [`crate::render::reactor::spawn_reactor_system`].
///
/// **If you change it.** Only the look.
pub const REACTOR_LIGHTS: (usize, f32) = (6, 6.0e5);

/// Where the camera starts, in metres in ITER, and what it looks at.
///
/// **Why this value.** Before the cut, which is about `+X`, above the middle and to one side.
///
/// **Used by.** [`crate::render::reactor::spawn_reactor_system`].
///
/// **If you change it.** The cut faces `+X`: from behind, only coils show.
pub const REACTOR_CAMERA: ([f32; 3], [f32; 3]) = ([19.5, 7.0, 10.5], [1.5, -0.4, 0.0]);

/// Where the camera is taken to see the coils and their braces from outside, and what it looks at, as [`REACTOR_CAMERA`].
///
/// **Why this value.** **Chosen**: clear of the opening, near enough to follow the braces.
///
/// **Used by.** [`reactor_look_system`](crate::render::reactor::reactor_look_system).
///
/// **If you change it.** Nearer than `16`, and it is among the rings.
pub const REACTOR_OUTSIDE_CAMERA: ([f32; 3], [f32; 3]) = ([-9.0, 5.5, 21.0], [-1.5, -0.6, 5.0]);

/// How many sides a pipe is drawn with.
///
/// **Why this value.** Round, from as near as the camera goes.
///
/// **Used by.** [`crate::render::reactor_water::pipe_mesh`].
///
/// **If you change it.** Fewer show corners.
pub const REACTOR_PIPE_SIDES: u32 = 20;

/// How the machine's cooling water looks: the coolest, as [`REACTOR_LOOKS`], and the linear colour of the warmest.
///
/// **Why this value.** **Chosen**: blue and red, as pipes are marked.
///
/// **Used by.** [`crate::render::reactor::spawn_reactor_system`].
///
/// **If you change it.** The panel's words for it too.
pub const REACTOR_WATER_LOOK: (([f32; 4], [f32; 2]), [f32; 3]) =
    (([0.05, 0.40, 1.00, 5.0], [0.050, 2.2]), [1.00, 0.10, 0.04]);

/// How the salt of our own machines' blanket looks, as [`REACTOR_WATER_LOOK`]: as it goes in, and as it comes out.
///
/// **Why this value.** **Chosen**: green and orange, unlike the water.
///
/// **Used by.** As that.
///
/// **If you change it.** The panel's words for it too.
pub const REACTOR_SALT_LOOK: (([f32; 4], [f32; 2]), [f32; 3]) =
    (([0.10, 0.85, 0.25, 4.0], [0.050, 2.2]), [1.00, 0.36, 0.03]);

/// The colours of a magnetic field from the weakest shown to the strongest, sRGB: in the scene and on the panel's map.
///
/// **Why this value.** **Chosen**: each lighter than the last, and unlike those of heat and of what flows.
///
/// **Used by.** [`crate::render::reactor_magnets::field_colour`].
///
/// **If you change it.** The panel's words for it too.
pub const REACTOR_FIELD_SRGB: [[u8; 3]; 5] = [
    [38, 22, 92],
    [92, 48, 200],
    [176, 58, 190],
    [240, 90, 110],
    [255, 176, 64],
];

/// How bright a surface of the coils' field shines, face on.
///
/// **Why this value.** **Chosen**: some layers of it, one behind another, still show what is behind them.
///
/// **Used by.** [`crate::render::reactor_magnets::DrawnMagnets`].
///
/// **If you change it.** Brighter hides the machine.
pub const REACTOR_FIELD_SHINES: f32 = 0.08;

/// How many degrees round the ring each flat piece of such a surface is.
///
/// **Why this value.** It is off a true circle by a centimetre at `10 m`. It goes into the opening and into what is left.
///
/// **Used by.** [`crate::render::reactor_magnets::field_meshes`].
///
/// **If you change it.** Coarser shows corners.
pub const REACTOR_FIELD_PIECE_DEG: f64 = 5.0;

/// How clear pipes are: how much of what is behind each hides.
///
/// **Why this value.** **Chosen**: what flows shows, and so does the pipe.
///
/// **Used by.** [`crate::render::reactor::spawn_reactor_system`].
///
/// **If you change it.** At `1` nothing is seen to flow.
pub const REACTOR_PIPE_HIDES: f32 = 0.28;

/// How much of the solenoid's flux is used before the forces are worked out again, in webers.
///
/// **Why this value.** **Chosen**: a fiftieth of ITER's; the solenoid's own forces change by about as much.
///
/// **Used by.** [`reactor_strain_system`](crate::render::reactor_strain::reactor_strain_system).
///
/// **If you change it.** It takes some ten milliseconds of another thread each time.
pub const REACTOR_FLUX_FOLLOWS: f64 = 5.0;

/// The machine's colours from the least to the most, sRGB.
///
/// **Why this value.** From blue through grey to orange. The water, at `100 °C`, is two thirds of the way up and dull, so a plate
/// that glows stands out from it.
///
/// **Used by.** [`crate::ui::reactor_cutaway`].
///
/// **If you change it.** Only the look.
pub const REACTOR_CUT_MACHINE_SRGB: [[u8; 3]; 7] = [
    [28, 60, 150],
    [50, 105, 190],
    [95, 150, 200],
    [135, 145, 155],
    [140, 115, 95],
    [230, 95, 40],
    [255, 235, 150],
];

/// What is strained by more than its steel may bear, in the reactor's cut.
///
/// **Why this value.** **Chosen**: a red that is on neither of the panel's scales.
///
/// **Used by.** [`crate::ui::reactor_cutaway`].
///
/// **If you change it.** Near the scale's own colours it would not be seen.
pub const REACTOR_CUT_OVER_SRGB: [u8; 3] = [255, 30, 60];

/// Our stellarator's steel in the scene, linear: the coils' cases, the shell between them, and the hub.
///
/// **Why this value.** Chosen: three greys that are told apart.
///
/// **Used by.** [`crate::render::stellarator`].
///
/// **If you change it.** Brighter, and the glow is lost against it.
pub const REACTOR_STELLARATOR_STEEL: [[f32; 3]; 3] = [
    [0.10, 0.115, 0.14],
    [0.04, 0.043, 0.05],
    [0.075, 0.055, 0.035],
];

/// The colour of what goes round our hybrid's axis, linear.
///
/// **Why this value.** The model's `winding`, as the other tokamaks' are drawn, a little darker, as it is not lit as metal.
///
/// **Used by.** [`hybrid`](crate::render::hybrid).
///
/// **If you change it.** Only how it looks.
pub const REACTOR_HYBRID_WOUND: [f32; 3] = [0.30, 0.145, 0.07];

/// Its blanket's colour, and its plates', linear.
///
/// **Why this value.** Chosen: a dull steel, and tungsten brighter on it, so that the stripes are seen.
///
/// **Used by.** As [`REACTOR_STELLARATOR_STEEL`].
///
/// **If you change it.** Only how it looks.
pub const REACTOR_STELLARATOR_WALL: [[f32; 3]; 2] = [[0.05, 0.05, 0.055], [0.30, 0.27, 0.23]];

/// How far before its wall its plates are drawn, in metres.
///
/// **Why this value.** Chosen: enough that they are not lost in the wall.
///
/// **Used by.** As [`REACTOR_STELLARATOR_STEEL`].
///
/// **If you change it.** More, and they stand out of it.
pub const REACTOR_STELLARATOR_PLATES_PROUD_M: f64 = 0.04;

/// The colour of the mouths in its wall, linear.
///
/// **Why this value.** Chosen: near black, as a hole is.
///
/// **Used by.** As [`REACTOR_STELLARATOR_STEEL`].
///
/// **If you change it.** Only how it looks.
pub const REACTOR_STELLARATOR_MOUTH: [f32; 3] = [0.004, 0.004, 0.005];

/// The colours of what goes through between its coils, linear: launchers, pellets' tubes and gas pipes, pumps' ducts.
///
/// **Why this value.** Chosen: told apart from the steel and from each other.
///
/// **Used by.** As [`REACTOR_STELLARATOR_STEEL`].
///
/// **If you change it.** Only how it looks.
pub const REACTOR_STELLARATOR_FITTED: [[f32; 3]; 3] =
    [[0.42, 0.24, 0.06], [0.45, 0.45, 0.48], [0.10, 0.20, 0.30]];

/// The pieces its surfaces are drawn in, the short way round and the long way.
///
/// **Why this value.** Chosen: some `20` and `30 cm` each, which looks smooth.
///
/// **Used by.** As [`REACTOR_STELLARATOR_STEEL`].
///
/// **If you change it.** Fewer, and it has corners.
pub const REACTOR_STELLARATOR_PIECES: [usize; 2] = [96, 288];

/// The surfaces its field is drawn on, by the share of the plasma within.
///
/// **Why this value.** Chosen: its edge, and one deep in.
///
/// **Used by.** As [`REACTOR_STELLARATOR_STEEL`].
///
/// **If you change it.** More hide each other.
pub const REACTOR_STELLARATOR_FIELD_ON: [f64; 2] = [0.2, 1.0];

/// The lights in our stellarator's plasma that stand for its shine on the wall: how many round the ring, each one's share of [`REACTOR_LIGHTS`]' brightness, and how far it reaches in metres.
///
/// **Why this value.** **Chosen**: they cast no shadow, so they reach the wall and hardly the coils behind it, which the wall hides from the plasma.
///
/// **Used by.** As [`REACTOR_STELLARATOR_STEEL`].
///
/// **If you change it.** Further, and coils shine red through the blanket.
pub const REACTOR_STELLARATOR_LIGHTS: (usize, f32, f32) = (24, 0.12, 5.0);

/// The column on the axis that the hub's spokes meet in, as drawn: how wide its half is, in metres.
///
/// **Why this value.** Chosen: about where twenty-four spokes as thick as they are touch each other.
///
/// **Used by.** As [`REACTOR_STELLARATOR_STEEL`].
///
/// **If you change it.** Narrower, and the spokes are seen to run through each other.
pub const REACTOR_STELLARATOR_COLUMN_M: f64 = 1.6;

/// A part whose figure is not known, sRGB.
///
/// **Why this value.** Darker than any of the scale's.
///
/// **Used by.** [`crate::ui::reactor_cutaway`].
///
/// **If you change it.** Only the look.
pub const REACTOR_CUT_UNKNOWN_SRGB: [u8; 3] = [62, 64, 68];

/// How much weather goes by between two states of the clouds that are drawn from.
///
/// **Why this value.** Chosen: an hour, in which a storm moves by its own cloud's thickness and not its
/// width, so that a straight line between the two is near enough its path.
///
/// **Used by.** [`crate::render::weather`].
///
/// **If you change it.** Longer and curling clouds cut their corners; shorter and more is worked out.
pub const WEATHER_FRAME_S: f64 = 3_600.0;

/// How many steps the winds take in one of those.
///
/// **Why this value.** `2`, of half an hour: the fastest wind seen here, some `130 m/s`, may go no
/// further in a step than `2.8` over the smallest wave's number (the fourth-order Runge–Kutta rule's
/// limit), which is `54` minutes.
///
/// **Used by.** [`crate::render::weather`].
///
/// **If you change it.** At `1` a strong jet can blow the winds up.
pub const WEATHER_AIR_STEPS: u32 = 2;

/// How many days the winds blow before they are shown.
///
/// **Why this value.** Chosen: `30`, by when storms have formed and the first, strongest ones have
/// passed.
///
/// **Used by.** [`crate::render::weather`].
///
/// **If you change it.** Longer and the clouds stand still for longer at the start.
pub const WEATHER_BREWED_DAYS: f64 = 30.0;

/// The finest harmonic the winds are kept in, and how many longitudes that takes.
///
/// **Why this value.** `T42`: waves down to `950 km` long, `480` from a crest to the trough, which holds
/// storms of a deformation radius of `700 km`. `128` longitudes make its products exact.
///
/// **Used by.** [`crate::render::weather`].
///
/// **If you change it.** The work goes with its cube, and [`WEATHER_AIR_STEPS`] with it.
pub const WEATHER_TRUNCATION: usize = 42;

/// See [`WEATHER_TRUNCATION`].
///
/// **Why this value.** The first power of two over three times that.
///
/// **Used by.** [`crate::render::weather`].
///
/// **If you change it.** Fewer and the products of two fields are wrong; `Sphere::new` refuses.
pub const WEATHER_LONGITUDES: usize = 128;

/// The least weather that goes by while the clock runs, in seconds of it for each second of watching.
///
/// **Why this value.** Chosen: three hours a second, so that a storm is seen to move at once and a day
/// goes by in eight seconds. A slowed clock would otherwise leave the clouds standing still.
///
/// **Used by.** [`crate::render::weather::paced`].
///
/// **If you change it.** Past six hours a second it is faster than the Earth is ever seen to turn, and
/// the hours may not be worked out in time.
pub const WEATHER_LEAST_PACE: f64 = 3.0 * 3_600.0;

/// The fragment shader that ray-marches the black hole of `experiment_15`, under `assets/`.
///
/// **Why this value.** Where the shaders are.
///
/// **Used by.** [`crate::render::higher_hole_view::HigherHoleMaterial`].
///
/// **If you change it.** Move the file with it.
pub const HIGHER_HOLE_SHADER_PATH: &str = "shaders/higher_hole.wgsl";

/// Each step of a ray past that hole, as a share of its distance from the middle, at medium quality.
///
/// **Why this value.** Half as long moves where a ray ends by under a pixel in every number of dimensions, but within a hair of the shadow (`higher_hole_ray_tests::steps_half_as_long_end_in_the_same_place`).
///
/// **Used by.** [`crate::render::higher_hole_view`].
///
/// **If you change it.** Larger is faster and shifts the sky by the shadow.
pub const HIGHER_HOLE_RAY_STEP_FRACTION: f32 = 0.1;

/// The most steps such a ray takes, at medium quality.
///
/// **Why this value.** A ray from the opening view to the sky takes about `70`; the rest is for those that go round the hole.
///
/// **Used by.** [`crate::render::higher_hole_view`].
///
/// **If you change it.** Lower, and a dark hairline round the shadow widens.
pub const HIGHER_HOLE_RAY_MAX_STEPS: u32 = 300;

/// How far out a departing ray is taken to have reached the sky, in horizons.
///
/// **Why this value.** What is left of the bend from there is under a thousandth of a radian for rays that passed within `100` horizons with four dimensions, and less with more. Steps grow with distance, so it costs little.
///
/// **Used by.** [`crate::render::higher_hole_ray`] and the shader, which must match.
///
/// **If you change it.** Smaller cuts the bend short.
pub const HIGHER_HOLE_RAY_REACH: f32 = 300.0;

/// The exposure its light is tone-mapped at.
///
/// **Why this value.** The other hole's, so the same stars look the same.
///
/// **Used by.** [`crate::render::higher_hole_view`].
///
/// **If you change it.** Brighter or darker stars, haze and bodies.
pub const HIGHER_HOLE_EXPOSURE: f32 = BLACK_HOLE_EXPOSURE;

/// The most bodies drawn round it.
///
/// **Why this value.** Chosen: more than are likely to be placed by hand, with `B`. No others are there. A ray looks for them only while it is within what they are within.
///
/// **Used by.** [`crate::render::higher_hole_ray`] and the shader, which must match.
///
/// **If you change it.** Change the shader's arrays with it.
pub const HIGHER_HOLE_MAX_BODIES: usize = 24;

/// How fast our space moves along the hidden direction, by itself or while its key is held, in horizons a real second.
///
/// **Why this value.** Chosen: with five dimensions the hole's shadow then takes eight seconds from nothing to nothing.
///
/// **Used by.** [`crate::render::higher_hole_view::slide_space_system`] and [`crate::render::higher_hole_view::higher_hole_keys_system`].
///
/// **If you change it.** Only how long it takes.
pub const HIGHER_HOLE_SLIDE_RATE: f64 = 0.5;

/// How far along the hidden direction the haze has the whole colour of their side, in horizons.
///
/// **Why this value.** Where our space turns back ([`HIGHER_HOLE_SLIDE_RANGE`](crate::projects::interstellar::constants::HIGHER_HOLE_SLIDE_RANGE)); a test holds them together.
///
/// **Used by.** [`crate::render::higher_hole_sky::slice_colour`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const HIGHER_HOLE_SLICE_FAR: f32 = 3.0;

/// The colour of the haze at the hole's middle along the hidden direction.
///
/// **Why this value.** Chosen: white, which is neither side's.
///
/// **Used by.** [`crate::render::higher_hole_sky::slice_colour`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const HIGHER_HOLE_SLICE_MIDDLE: Vec3 = Vec3::new(0.85, 0.85, 0.85);

/// Their colour to the side where the hidden direction's numbers are over nought.
///
/// **Why this value.** Chosen: orange, which the colour-blind can tell from blue as well.
///
/// **Used by.** [`crate::render::higher_hole_sky::slice_colour`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const HIGHER_HOLE_SLICE_OVER: Vec3 = Vec3::new(1.5, 0.5, 0.05);

/// Their colour to the other side.
///
/// **Why this value.** Chosen: blue. Brighter than it need be by its numbers, as blue looks dark.
///
/// **Used by.** [`crate::render::higher_hole_sky::slice_colour`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const HIGHER_HOLE_SLICE_UNDER: Vec3 = Vec3::new(0.1, 0.5, 2.0);

/// How far off the stars of `experiment_15` are, in three shells: for each its distance from the hole in our three directions of space, how many cells there are across a side of the cube round it, and its largest star, in horizons.
///
/// **Why this value.** Chosen. They are past [`HIGHER_HOLE_RAY_REACH`], where light goes straight, and near enough that they are some pixels wide and that one slice of space has others than the next. Real stars are millions of horizons off. A cell, at its narrowest, is wider than a star.
///
/// **Used by.** [`crate::render::higher_hole_sky`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it. More cells are more stars.
pub const HIGHER_HOLE_STAR_SHELLS: [Vec3; 3] = [
    Vec3::new(600.0, 28.0, 1.3),
    Vec3::new(900.0, 44.0, 1.0),
    Vec3::new(1400.0, 68.0, 1.0),
];

/// How far apart stars of the same cell of the sky are along the hidden direction, in horizons.
///
/// **Why this value.** Chosen: our space, which moves six horizons, then meets another star or two in each cell, and a third or so of them are in it at any time.
///
/// **Used by.** [`crate::render::higher_hole_sky`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it. It has to be over three of the largest star's radii, or a star would not fit its cell.
pub const HIGHER_HOLE_STAR_CELL: f32 = 4.0;

/// How many clouds of the haze of `experiment_15` there are across its sky: their number in a length of it as long as it is far off.
///
/// **Why this value.** Chosen: clouds some `25°` across, with two finer kinds in them, so that several are in view and none is all of it.
///
/// **Used by.** [`crate::render::higher_hole_sky::haze`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const HIGHER_HOLE_HAZE_ACROSS: f32 = 2.3;

/// How far our space moves along the hidden direction for a cloud of it to become another, in horizons.
///
/// **Why this value.** Chosen: a few seconds' way, so that the change is seen and none is sudden.
///
/// **Used by.** [`crate::render::higher_hole_sky::haze`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const HIGHER_HOLE_HAZE_ALONG: f32 = 1.2;

/// How much of the haze is in its clouds, as a share; the rest is even.
///
/// **Why this value.** Chosen: clouds that are seen, and no sky without haze, so that the hole always has something to be dark before.
///
/// **Used by.** [`crate::render::higher_hole_sky::haze`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const HIGHER_HOLE_HAZE_CLOUD: f32 = 0.85;

/// How bright the haze is where it is thickest, times its colour, before exposure.
///
/// **Why this value.** Chosen: fainter than the stars, and bright enough for its colour to be seen.
///
/// **Used by.** [`crate::render::higher_hole_sky::haze`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const HIGHER_HOLE_HAZE_GLOW: f32 = 0.024;

/// How bright a ball is in its middle, times its colour, before exposure.
///
/// **Why this value.** Chosen: near the most the picture can show, and still of its colour.
///
/// **Used by.** [`crate::render::higher_hole_ray`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const HIGHER_HOLE_BODY_GLOW: f32 = 0.35;

/// How bright its edge is, as a share of its middle.
///
/// **Why this value.** Chosen: so that it looks round.
///
/// **Used by.** [`crate::render::higher_hole_ray`] and the shader, which must match.
///
/// **If you change it.** Change the shader with it.
pub const HIGHER_HOLE_BODY_EDGE: f32 = 0.25;
