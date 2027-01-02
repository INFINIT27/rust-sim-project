//! `physics-sandbox` library crate.
//!
//! The crate is split into layers, one per module directory:
//!
//! - [`core`] — the pure-Rust world model. May reference `bevy::math` and
//!   nothing else from Bevy (Requirements 4.2, 15.3).
//! - [`collision`] — body physics: the triangle hull that bounds each prop, the
//!   contact test over those hulls, and the elastic response. Bevy-free like
//!   [`core`].
//! - [`render`] — the boundary that mirrors the model onto Bevy's ECS
//!   ([`render::bridge`]) and mounts it into an `App` ([`render::plugin`]).
//! - [`input`] — the free-fly camera controller ([`input::camera`]).
//! - [`ui`] — the `bevy_egui` debug overlay ([`ui::overlay`]), the only
//!   module that imports egui.
//! - [`physics_utils`] — physical constants and closed-form formulas. Like
//!   [`core`], it is Bevy-free; unlike [`core`], it works in `f64`.
//! - [`time`] — the two clocks and the [`TimeStep`] every physics entry point
//!   takes. No Bevy import at all, not even `bevy::math`.
//! - [`fluid`] — fluids on a grid, in `f64`: the shallow-water solver ([`ShallowWater`]) and the
//!   exact solutions it is held to, and gas past a shape on a lattice ([`GasFlow2d`]). No Bevy
//!   import at all.
//! - [`projects`] — the simulations, one module per kind; [`projects::interstellar`] holds
//!   every experiment so far, the catalog of simulations, each one's settings, and the
//!   command-line selection that picks one. Bevy-free like [`core`].
//! - [`spacecraft`] — what a craft is (the [`Fleet`] the menu chooses from), how it plans a flight
//!   between two bodies, how it flies it, and what it cost. Above [`core`], and like it
//!   Bevy-free but for `bevy::math`.
//! - [`sky`] — the real sky's data: NASA's Milky Way maps and the Hipparcos and Tycho-2 stars,
//!   turned into the cube maps and star tables [`render::sky`] draws, by the `fetch-sky` tool.
//!   Bevy-free but for `bevy::math`.
//!
//! Every public item is re-exported at the crate root below, so consumers
//! never name a layer: the module tree can be reshaped without breaking them.
//!
//! # Constants
//!
//! No constant is declared in an implementation file. Each layer keeps its own in
//! `constants.rs` ([`core::constants`], [`collision::constants`],
//! [`render::constants`], [`input::constants`], [`ui::constants`], [`config::constants`],
//! and [`physics_utils::physics_constants`]), and values read by more than one layer —
//! or by `main.rs`, which has no layer of its own — live in [`constants`]. Every
//! one documents why it holds that value, who reads it, and what changes if it
//! moves; the rule is `.claude/steering/constants.md`.

pub mod bindings;
pub mod collision;
pub mod compute;
pub mod config;
pub mod constants;
pub mod core;
pub mod demo;
pub mod fluid;
pub mod icon;
pub mod input;
pub mod performance;
pub mod physics_utils;
pub mod projects;
pub mod render;
pub mod sky;
pub mod spacecraft;
pub mod time;
pub mod ui;

// Fluids: water over a bed on a grid, and the exact solutions it is held to; gas past a shape.
pub use crate::fluid::air::{
    density_kg_m3 as air_density_kg_m3, kinematic_viscosity_m2_s as air_kinematic_viscosity_m2_s,
    sound_speed_m_s as air_sound_speed_m_s, viscosity_pa_s as air_viscosity_pa_s,
};
pub use crate::fluid::analytic::{
    bernoulli_depth, critical_depth, hydraulic_jump_residual, ritter, stoker,
    stoker_middle_celerity, Branch,
};
pub use crate::fluid::atmosphere::{AirSetup, Atmosphere, Wind};
pub use crate::fluid::clouds::{CloudFrame, Clouds, Picture};
pub use crate::fluid::constants::{DRY_DEPTH_M, SHALLOW_WATER_COURANT, TWIN_DRY_DEPTH_M};
pub use crate::fluid::gas_mesh::{
    closest_on_triangle, is_closed, parse_mtl, parse_obj, parse_stl, read_model, MeshField, Model,
    ModelMaterial, Triangle as MeshTriangle, BAND_SPACINGS, MESH_FIELD_NODES, THINNEST_HALF_NODES,
};
pub use crate::fluid::gas_shapes::{naca_mean_line, naca_thickness};
pub use crate::fluid::gas_twin::{GasLink, GasParams, GasTwin};
pub use crate::fluid::lattice_boltzmann::{
    equilibrium as gas_equilibrium, relaxation_time as smagorinsky_relaxation_time,
    relaxation_time_of, sponge_relaxation_time, Banks, Ends, GasFlow2d, GasSetup,
    Shape as GasShape,
};
pub use crate::fluid::lattice_boltzmann_3d::{
    equilibrium as gas_equilibrium_3d, Ends3d, GasFlow3d, GasLayout, GasSetup3d,
    Shape3d as GasShape3d,
};
pub use crate::fluid::shallow_water::{face_flux, Boundaries, Boundary, Physics, ShallowWater};
pub use crate::fluid::sphere::Sphere;
pub use crate::fluid::twin::{
    advect_tracer, cells_of, write_cells, Advanced as ShallowWaterAdvance,
    Params as ShallowWaterParams, ShallowWaterTwin, Stats as ShallowWaterStats,
    Tracer as WaterTracer,
};

// Time: the validated step every physics entry point takes, the clock that
// produces it, and the wall clock the camera and overlay run on instead.
pub use crate::time::constants::{
    DEFAULT_TIME_SCALE, MAX_REAL_STEP_SECONDS, MAX_TIME_SCALE, MIN_TIME_SCALE, SECONDS_PER_DAY,
    SECONDS_PER_HOUR, SECONDS_PER_JULIAN_YEAR, SECONDS_PER_MINUTE,
};
pub use crate::time::observer::ObserverClock;
pub use crate::time::simulation::{clamp_real_step, SimulationClock, TimeStep};

// Experiments: the catalog, the per-experiment settings, the selection that picks
// one, and the seeded generator that randomises initial conditions.
pub use crate::projects::interstellar::catalog::{
    catalog_lines, ring_circular_speed_units_s, three_body_ring, BodyNames, Experiment,
    ExperimentId, ExperimentSpec,
};
pub use crate::projects::interstellar::random::Rng;

// The wormhole: its settings and its scene.
pub use crate::projects::interstellar::wormhole::{
    is_wormhole, wormhole, WormholeForm, WormholeSettings,
};

// The black hole with more dimensions: its settings, its scene, where its bodies go, how it is drawn, and its panel.
pub use crate::core::higher_hole::{free_fall, free_fall_aside, HigherHole, Shown};
pub use crate::projects::interstellar::higher_black_hole::{
    higher_black_hole, horizon_units, is_higher_hole, set_hole, HigherHoleSettings,
};
pub use crate::render::higher_hole_ray::{LightEnd, RayBall, RayBand, RayHigherHole};
pub use crate::render::higher_hole_sky::{haze, star_light, star_near, star_spot, Star};
pub use crate::render::higher_hole_view::{
    higher_hole_keys_system, ray_higher_hole, restart_higher_hole_system, slide_space_system,
    sync_higher_hole_bodies_system, sync_higher_hole_view_system, HigherHoleBall,
    HigherHoleMaterial, HigherHoleSphere, HigherHoleUniform, HigherHoleViewPlugin,
};
pub use crate::ui::higher_hole_hud::{
    higher_hole_hud_system, higher_hole_rows, higher_hole_says, side_view, HigherHoleHudPlugin,
};

// The interstellar objects the `B` key can place, and the catalog they come from.
pub use crate::projects::interstellar::objects::{stellar_object, StellarObject};

// `experiment_5`: the static size-comparison row.
pub use crate::projects::interstellar::scale_check::{
    scale_check, scale_check_layout, scale_rows, ScaleRow,
};
// `experiment_6`: Sgr A* above the ground plane.
pub use crate::projects::interstellar::black_hole::{
    black_hole, black_hole_centre_units, black_hole_radii, s_star_state, spinning_horizon_units,
    BlackHoleRadii, SStar, SGR_A_STAR_NAME,
};

// `experiment_4`: Jupiter and the Galilean moons.
pub use crate::projects::interstellar::constants::{
    BLACK_HOLE_BOUNDS_EXTENT_UNITS, BLACK_HOLE_CAMERA_OFFSET_UNITS, BLACK_HOLE_FRAMED_RADIUS_UNITS,
    BLACK_HOLE_SOFTENING_UNITS, BLACK_HOLE_TIME_SCALE, BLACK_HOLE_TRAIL_LENGTH_UNITS,
    DEFAULT_RANDOM_SEED, EARTH_MOONS, EARTH_MOON_BOUNDS_MARGIN_UNITS,
    EARTH_MOON_CAMERA_POSITION_UNITS, EARTH_MOON_FRAMED_RADIUS_UNITS, EARTH_MOON_SOFTENING_UNITS,
    EARTH_MOON_TIME_SCALE, EARTH_MOON_TRAIL_LENGTH_UNITS, EARTH_RADIUS_M,
    GIANT_IMPACT_BOUNDS_MARGIN_UNITS, GIANT_IMPACT_CAMERA_POSITION_UNITS,
    GIANT_IMPACT_FRAMED_RADIUS_UNITS, GIANT_IMPACT_SOFTENING_UNITS, GIANT_IMPACT_START_CONTACTS,
    GIANT_IMPACT_TIME_SCALE, GIANT_IMPACT_TRAIL_LENGTH_UNITS, JOVIAN_BOUNDS_MARGIN_UNITS,
    JOVIAN_CAMERA_POSITION_UNITS, JOVIAN_FRAMED_RADIUS_UNITS, JOVIAN_MOONS, JOVIAN_SOFTENING_UNITS,
    JOVIAN_TIME_SCALE, JOVIAN_TRAIL_LENGTH_UNITS, MOON_SYSTEMS, PLANETARY_MATERIAL,
    PLANETARY_PARTICLE_MATERIAL, SCALE_CHECK_CAMERA_OFFSET_UNITS, SCALE_CHECK_FRAMED_RADIUS_UNITS,
    SCALE_CHECK_GAP_UNITS, SCALE_CHECK_TIME_SCALE, SGR_A_STAR_COLOR, SGR_A_STAR_MASS_KG,
    SGR_A_STAR_SPIN, SOLAR_SYSTEM_CAMERA_POSITION_UNITS, SOLAR_SYSTEM_ECLIPTIC_HEIGHT_UNITS,
    SOLAR_SYSTEM_FRAMED_RADIUS_UNITS, SOLAR_SYSTEM_PLANETS, SOLAR_SYSTEM_SOFTENING_UNITS,
    SOLAR_SYSTEM_SUN_COLOR, SOLAR_SYSTEM_SUN_MASS_KG, SOLAR_SYSTEM_SUN_RADIUS_M,
    SOLAR_SYSTEM_TIME_SCALE, SOLAR_SYSTEM_TRAIL_LENGTH_UNITS, STELLAR_OBJECTS,
    THREE_BODY_CAMERA_POSITION_UNITS, THREE_BODY_FRAMED_RADIUS_UNITS, THREE_BODY_HEIGHT_UNITS,
    THREE_BODY_MASS_KG, THREE_BODY_MAX_SPEED_FACTOR, THREE_BODY_MIN_SPEED_FACTOR,
    THREE_BODY_RING_RADIUS_UNITS, THREE_BODY_TIME_SCALE, THREE_BODY_VISUAL_RADIUS_UNITS,
};
// `experiment_1`: the giant impact.
pub use crate::projects::interstellar::giant_impact::{
    giant_impact, giant_impact_at_speed, giant_impact_contact_m, giant_impact_impactor,
    giant_impact_seconds, giant_impact_speed_m_s, giant_impact_target, giant_impact_with,
};
pub use crate::projects::interstellar::moon_forming::{
    moon_forming_angular_momentum, moon_forming_impact, moon_forming_impact_seconds,
    moon_forming_impact_speed_m_s, moon_forming_impact_with,
    moon_forming_specific_angular_momentum,
};
// `experiment_7`: the Earth and the Moon alone.
pub use crate::projects::interstellar::earth_moon::{
    earth_moon_mass_fraction, earth_moon_orbit_period_seconds, earth_moon_orbit_speed_units_s,
    earth_moon_primary, earth_moon_satellite, earth_moon_system,
};
pub use crate::projects::interstellar::jovian::{
    jovian_orbit_period_seconds, jovian_orbit_speed_units_s, jovian_primary, jovian_system,
};
pub use crate::projects::interstellar::selection::{
    help_text, parse_args, Command, ParseError, Selection,
};
pub use crate::projects::interstellar::solar_system::{
    circular_orbit_period_seconds, circular_orbit_speed_units_s, radius_units, solar_system,
    MoonSystem, Planet,
};
// The fluids project, and the launch that picks an experiment of either project.
pub use crate::projects::catalog::{CatalogEntry, Project};
pub use crate::projects::fluids::catalog::FluidExperimentId;
pub use crate::projects::fluids::channel::Asked;
pub use crate::projects::fluids::creek::{build_creek, creek_brink, creek_setup, CreekSettings};
pub use crate::projects::fluids::gas::{
    build_gas, mach_warning, models_dir, naca_digits, roshko_strouhal, shedding_frequency,
    stagnation_density_rise, try_build_gas, Air, GasRun, GasSettings, GasShapeKind, LatticeUnits,
    ShapeFit, SliceQuantity, BARC_LENGTH, CAARC_BREADTH, CAARC_DEPTH, COMPRESSIBLE_MACH,
    CRM_REFERENCE_AREA_IN2, CRM_SPAN_IN, NREL_ROTOR_M,
};
pub use crate::projects::fluids::ground::Ground;
pub use crate::projects::fluids::setup::{cell_within, FluidSetup, Skin};
pub use crate::projects::fluids::stream::{build_stream, stream_setup, StreamSettings};
pub use crate::projects::launch::{
    all_catalog_lines, launch_help_text, parse_launch, Launch, LaunchCommand,
};

// Re-export the public scene API at the crate root so consumers can write
// `physics_sandbox::{Body, Scene, ...}` per the design's `Example Usage`.
pub use crate::core::scene::{
    moon_primary, Aabb, Body, BodyId, CollisionSettings, Color, DVec3, Material, PlanetModel, Pose,
    Prop, Quat, Scene, Tillotson, Vec3,
};

// Cross-layer constants: the unit scale, the shipped scene's configuration, and
// the window `main.rs` asks for.
pub use crate::constants::{
    ACTIONS, BINDABLE_KEYS, EARTH_MASS_KG, FIXED_BINDINGS, METRES_PER_UNIT, TWO_BODY_HEIGHT_UNITS,
    TWO_BODY_SEPARATION_UNITS, TWO_BODY_TIME_SCALE, TWO_BODY_VISUAL_RADIUS_UNITS, WINDOW_HEIGHT_PX,
    WINDOW_MODE, WINDOW_TITLE, WINDOW_WIDTH_PX,
};

// The `core` layer's own constants.
pub use crate::core::constants::{
    DEFAULT_DEBRIS_FRAGMENTS, DEFAULT_FRICTION, DEFAULT_PARTICLES_PER_BODY, DEFAULT_RESTITUTION,
    DEMO_BOUNDS_MAX_UNITS, DEMO_BOUNDS_MIN_UNITS, DEMO_FLOOR_COLOR, DEMO_FLOOR_HALF_SIZE_UNITS,
    GRAVITY_SOFTENING_UNITS, MAX_DEBRIS_FRAGMENTS, MAX_PARTICLES_PER_BODY, MIN_PARTICLES_PER_BODY,
    MOON_MAX_MASS_RATIO, ROTATION_UNIT_TOLERANCE, TRANSFER_AIM_TOLERANCE_M,
    TRANSFER_AZIMUTH_SAMPLES, TRANSFER_CANDIDATES, TRANSFER_CORRECTION_FRACTIONS,
    TRANSFER_EPHEMERIS_ORBIT_FRACTION, TRANSFER_EPHEMERIS_SAMPLES,
    TRANSFER_FIRST_CORRECTION_FRACTION, TRANSFER_FIRST_CORRECTION_S, TRANSFER_HORIZON_FACTOR,
    TRANSFER_LINE_SEARCH_HALVINGS, TRANSFER_MAX_ITERATIONS, TRANSFER_MIN_EPHEMERIS_STEP_S,
    TRANSFER_MIN_HORIZON_S, TRANSFER_MIN_STEP_S, TRANSFER_PATH_POINTS, TRANSFER_REACH_MARGIN,
    TRANSFER_SPEED_FRACTIONS, TRANSFER_SPEED_REFINE_FRACTION, TRANSFER_SPEED_REFINE_ROUNDS,
    TRANSFER_STEP_FRACTION, TWO_BODY_LEFT_COLOR, TWO_BODY_RIGHT_COLOR,
};

// The gravitation integrator that now fills the `Scene::step` seam.
pub use crate::core::integrator::{
    gravitational_acceleration, integrate_gravity, integrate_gravity_with, kerr_schild_to_world,
    world_to_kerr_schild, GravityModel,
};

// Planning a craft's path between two bodies under the scene's gravity, and flying it.
pub use crate::core::transfer::{
    coasting_reach, physical_radius_m, plan_correction, plan_departure, solve_coast,
    solve_coast_with, Coast, Flyby, Forecast, NoTransfer, PlanProgress, Reach, TransferPlan,
    Voyage,
};

// Spacecraft: what a craft is, the fleet the menu chooses from, planning and flying a flight, and its report.
pub use crate::input::mission::{launch_input_system, LaunchInputPlugin, LaunchRequest};
pub use crate::render::mission::{
    draw_mission_system, mission_system, pick_route_system, Mission, MissionPhase, MissionPlugin,
};
pub use crate::spacecraft::constants::{
    AEROJET_260_EXHAUST_SPEED_M_S, AEROJET_260_THRUST_N, BURN_DONE_M_S, CRAFT_COLOR,
    CRAFT_MAX_TOUCHDOWN_SPEED_M_S, CRAFT_RADIUS_M, CREWED_CRAFT_MASS_KG, CREW_MAX_ACCELERATION_G,
    CRUISE_STEP_FRACTION, DEPARTURE_BURN_STEPS, LANDING_LOOKAHEAD_FACTOR,
    LANDING_START_BRAKING_DISTANCES, LANDING_START_RADII, LAUNCH_ALTITUDE_M,
    ORBIT_SEARCH_CANDIDATES, ORBIT_SEARCH_DIRECTIONS, ORBIT_SEARCH_MAX_FRACTION,
    ORBIT_SEARCH_MIN_FRACTION, ORBIT_SEARCH_REFINE_STEPS, ORBIT_SEARCH_SAMPLES,
    ORBIT_SOLVE_WINDOW_FRACTION, POWERED_AIM_CLEARANCE_RADII, POWERED_BRAKE_FRACTION,
    POWERED_CANCEL_CHECK_STEPS, POWERED_CLEARANCE_RADII, POWERED_HORIZON_FACTOR,
    POWERED_MAX_SUBSTEP_S, POWERED_MIN_SUBSTEP_S, POWERED_SUBSTEP_FRACTION,
    POWERED_TOUCHDOWN_SPEED_M_S, PROBE_MASS_KG, PROBE_MAX_DEPARTURE_SPEED_M_S,
    SWING_BY_PERIAPSIS_RADII,
};
pub use crate::spacecraft::guidance::{
    blocking, braking_m_s2, match_velocity, steer, swing_by, Law, Sighting, Steering,
};
pub use crate::spacecraft::lambert::lambert;
// GPU physics: stepping scenes made of particles on the GPU.
pub use crate::compute::constants::{
    DEFAULT_OPENING_ANGLE, GAS_WORKGROUP, GPU_FRAME_TIME_TARGET_SECONDS, GPU_LEAF_SIZE,
    GPU_MAX_TIME_BINS, GPU_MIN_SUBSTEP_BUDGET, GPU_NEIGHBOUR_STEP_RATIO, GPU_PHYSICS_ENV,
    GPU_PROFILE_ENV, GPU_PROFILE_WINDOW_FRAMES, GPU_READBACK_INTERVAL_FRAMES,
    GPU_TIME_BIN_HEADROOM, GPU_WORKGROUP_SIZE, MAX_OPENING_ANGLE, MIN_OPENING_ANGLE,
    SHALLOW_WATER_WORKGROUP,
};
pub use crate::compute::device::{gpu_physics_enabled, gpu_physics_enabled_by, GpuDevice};
pub use crate::compute::particles::{
    can_step_on_gpu, morton_order, GpuParticles, GpuSolver, GravitySolver, NeighbourSearch,
    PARTICLES_SHADER,
};
pub use crate::compute::profiler::{
    gpu_profile_enabled, gpu_profile_enabled_by, GpuPhase, GpuProfile, GPU_PHASES,
};
pub use crate::compute::shallow_water::{even_budget, GpuShallowWater, SHALLOW_WATER_SHADER};
// Configuration files: `config/*.toml`, read once at startup into the resources above.
pub use crate::config::constants::{
    CAMERA_FILE, COLLISION_FILE, CONFIG_DIR_NAME, CONFIG_DIR_VAR, CONTROLS_FILE, GAS_FILE,
    PERFORMANCE_FILE, RELAUNCH_CONFIG_VAR, RELAUNCH_DIR_PREFIX, SAVED_DIR_NAME, SAVED_FILE_HEADER,
    SPACECRAFT_FILE, TRAILS_FILE, UI_FILE, WORMHOLE_FILE,
};
// Starting another run from the menu: the program is started again with the new selection.
pub use crate::config::relaunch::{
    discard_relaunch_dir, is_relaunch_dir, relaunch_requested_system, take_relaunch_dir,
};
pub use crate::config::{
    config_dir, save_requested_system, saved_dir, write_file, Config, ConfigDir, ConfigError,
    ConfigPlugin,
};

pub use crate::spacecraft::{
    central_body, departure_burn, departure_burn_with, plan_correction_for, plan_flight,
    plan_return, plan_transfer_correction, plan_trip, rocket_delta_v_m_s, rocket_mass_after_kg,
    surface_gravity_m_s2, Burn, Engine, Fleet, Flight, FlightPlan, FlightReport, Leg, NoFlight,
    Phase, Propulsion, Push, Rocket, Spacecraft, Stage, Trip,
};

// Body physics: the triangle hull that bounds a prop, the contact test over
// those hulls, and the elastic response that keeps props from phasing through
// one another.
pub use crate::collision::trimesh::{TriMesh, Triangle};

pub use crate::collision::tessellate::{collision_mesh, contact_mesh};

pub use crate::collision::contact::{
    aabbs_overlap, contact_between_meshes, contact_between_props, Contact,
};

pub use crate::collision::resolve::{resolve_contacts, substep_count};

// The second contact response: a black hole takes what it touches.
pub use crate::collision::absorb::absorb_contacts;
pub use crate::collision::aggregate::{
    contact_clusters, hydrostatic_profile, impact_outcome, lattice_points, lattice_spacing_m,
    layered_particle_body, particle_body, particle_radius_m, ImpactOutcome, LayeredBody,
    ParticleBody, PlanetProfile,
};
pub use crate::collision::collision::{
    apply_contact_forces, contact_is_simulated, fluid_courant_seconds, fluid_radius_m,
    fluid_smoothing_m, merge_contacts, particle_energy, push_contacts, shortest_contact_seconds,
    smoothing_length_m, CollisionEvent, ContactPass, ParticleEnergy,
};

// The `collision` layer's tuning surface: hull shape, narrow phase, response.
pub use crate::collision::constants::{
    EDGE_AXIS_BUDGET, MAX_SUBSTEPS, MAX_SUBSTEP_DISPLACEMENT_UNITS, MIN_AXIS_LENGTH,
    NORMAL_TIE_TOLERANCE, PLANE_THICKNESS_UNITS, SPHERE_SUBDIVISIONS, SPH_COURANT,
    SPH_MAX_SMOOTHING_FRACTION, SPH_MIN_SMOOTHING_FRACTION, SPH_SMOOTHING_FACTOR,
    SPH_SOUND_SPEED_FLOOR_FRACTION, SPH_VISCOSITY_ALPHA, SPH_VISCOSITY_BETA, SPH_VISCOSITY_EPSILON,
    SURFACE_EPSILON_UNITS,
};

// Re-export the render-bridge surface so consumers can write
// `physics_sandbox::transform_from(...)` without knowing its exact module
// path (keeps the public API stable even if we later split the bridge).
pub use crate::render::bridge::{sync_scene_to_ecs_system, transform_from};

// Analytic eclipse shadows: the material every body is drawn with, and the geometry behind it.
pub use crate::render::eclipse::{
    limb_light, ring_light, star_visible_fraction, star_visible_fraction_all, BodyMaterial,
    EclipseExtension, EclipseUniform,
};

// The Sun, the planets and their moons drawn from their Blender models, and how each is turned.
pub use crate::projects::interstellar::attitude::{attitude_of, Attitude};
pub use crate::render::exposure::{
    adapt_exposure_system, exposure_at, exposure_ev100, fill_light, starlight_lux, ExposurePlugin,
};
pub use crate::render::origin::{
    count_from_origin_system, drawn_from_the_camera, give_places_system, move_origin_system,
    DrawOrigin, DrawOriginPlugin,
};
pub use crate::render::surfaces::{planets_dir, surface_of, Surface, SurfacesPlugin, SURFACES};
pub use crate::render::weather::{Weather, WeatherPlugin, WeatherSeed};

// Performance: the quality-versus-frame-time switches, read from the environment, and the benchmark.
pub use crate::performance::{
    apply_performance_settings_system, AntiAliasing, BenchConfig, PerformancePlugin,
    PerformanceSettings, SettingsError, SkyDetail, SkyMode,
};

// Re-export the scene-plugin surface so consumers can write
// `physics_sandbox::{ScenePlugin, MirroredBody}` without
// depending on the exact module path.
pub use crate::render::plugin::{
    advance_clocks_system, clamp_dt, spawn_scene_entities, step_scene_system,
    sync_mirror_entities_system, update_eclipse_occluders_system, GpuPhysicsPlugin, MirroredBody,
    PhysicsBackend, ScenePlugin,
};

// Motion trails: the last few units of each body's path, fading out behind it.
pub use crate::core::wormhole::{separation, WormholeSpace};
pub use crate::render::accretion_disc::{
    advance_accretion_disc_system, blackbody_rgb, disc_source, ergosphere_outline, AccretionDisc,
    AccretionDiscPlugin, DiscParticle, DiscProfile, Plunge,
};
pub use crate::render::binary_disc::{BinaryClump, BinaryDisc, BinaryDiscPlugin, PlaneHoles};
pub use crate::render::binary_ray::{BinaryRayEnd, RayBinary};
pub use crate::render::binary_view::{
    sync_binary_view_system, BinaryMaterial, BinarySphere, BinaryUniform, BinaryViewPlugin,
};
pub use crate::render::black_hole_view::{
    gas_image, hide_hole_body_system, hole_body, ray_marched, sphere_radius_rg, splat_gas,
    sync_black_hole_view_system, toggle_black_hole_view_system, toggle_stars_system,
    update_gas_texture_system, BlackHoleMaterial, BlackHoleSphere, BlackHoleUniform, BlackHoleView,
    BlackHoleViewPlugin,
};
pub use crate::render::kerr_ray::{
    composite, emitter, march, march_with, DiscShading, RayCrossing, RayEnd, RayHole, RayTrace,
};
pub use crate::render::light_streams::{
    advance_light_streams_system, draw_light_streams_system, stream_source, LightStreamGizmos,
    LightStreams, LightStreamsPlugin, Photon,
};
pub use crate::render::trail::{
    apply_experiment_trail_length, draw_trails_system, record_trails_system, toggle_trails_system,
    TrailConfig, TrailGizmos, TrailPath, TrailPlugin, TrailSegment, Trails,
};
pub use crate::render::wormhole_camera::{
    far_rotation, place_line, travel, wormhole_camera_system, WormholePlace, WormholeTraveller,
};
pub use crate::render::wormhole_ray::{RayBody, RaySky, RayWormhole};
pub use crate::render::wormhole_view::{
    ray_wormhole, reshape_wormhole_system, sync_wormhole_bodies_system, sync_wormhole_mouth_system,
    sync_wormhole_view_system, WormholeMaterial, WormholeMouth, WormholeSphere, WormholeUniform,
    WormholeViewPlugin,
};
// The real sky behind the black holes and the wormhole: the shader's twin, the uniform and the
// loader (`render::sky`), and the files `fetch-sky` makes from NASA's maps and the Hipparcos and
// Tycho-2 catalogues (`sky`).
pub use crate::render::sky::{
    cells_round, cube_image, footprint_reach, glow_weight, jacobian, largest_stretch, load_sky,
    load_sky_system, narrowest_cell_rad, point_star_light, point_stars, sky_dir, sky_from_world,
    star_tables, table_image, tangent_basis, LoadedSky, SkyAssets, SkyBinding, SkyFiles, SkyPlugin,
    SkyUniform,
};
pub use crate::sky::catalogue::{
    johnson_from_tycho, read_hipparcos, read_tdat, read_tycho2, shuffle_reach_rad, shuffled,
    star_colour, temperature_from_b_minus_v, CatalogueStar, TdatFields,
};
pub use crate::sky::constants::{
    BRIGHT_STARS_FILE, B_MINUS_V_RANGE, CALIBRATION_BRIGHT_STAR_CLEARANCE_DEG,
    CALIBRATION_BRIGHT_V, CALIBRATION_MIN_PATCHES, CALIBRATION_PATCHES_PER_FACE_EDGE,
    COLOURLESS_TEMPERATURE_K, DETAILS, ELSEWHERE_SEED, FACES, FAINTEST_V,
    GALACTIC_NODE_LONGITUDE_DEG, HEASARC_TABLES_URL, HIPPARCOS_EPOCH_YR, HIPPARCOS_FILE,
    HIPPARCOS_LIMIT_V, LUMINANCE, MILKYWAY_SUPERSAMPLE, NASA_STAR_MAPS_URL,
    NORTH_GALACTIC_POLE_DEC_DEG, NORTH_GALACTIC_POLE_RA_DEG, SHUFFLE_ANYWHERE_V, SKY_DIR_NAME,
    SKY_EPOCH_YR, SKY_FILE_VERSION, STARGLOW_FACE_TEXELS, STARGLOW_FILE, STARS_ELSEWHERE_FILE,
    STARS_FILE, STAR_CELLS_PER_FACE_EDGE, STAR_TEMPERATURE_STEP_K, STAR_V_OFFSET, STAR_V_STEPS,
    TYCHO2_FILE,
};
pub use crate::sky::cube::{
    cell_of, cell_width_rad, decode_rgb9e5, downsample, encode_rgb9e5, face_uv, face_with_mips,
    mip_count, render_face, rgb9e5_max, texel_solid_angle,
};
pub use crate::sky::fetch::{
    calibrate, detail, star_glow, write_cube, Calibration, Detail, Equirect, FetchOptions,
};
pub use crate::sky::files::{CubeFile, GpuStar, StarFile};
pub use crate::sky::frame::{carried, equatorial, from_rows, galactic_from_icrs, ra_dec};
pub use crate::sky::milkyway_file;
// The fluid experiments (`experiment_11`, `experiment_12`), run and drawn in metres.
pub use crate::render::stream::{
    bed_mesh, fluid_setup, grid_indices, grid_normals, readout, water_mesh, world_point, yaw_pitch,
    Stream, StreamReadout, StreamViewPlugin, TracerTrails, WaterBuffer,
};
// What the in-place app shows (the picker or a fluid experiment), switched without a restart.
pub use crate::render::showing::{Showing, ShowingPlugin, Switching};
pub use crate::render::stream_gpu::{
    gpu_step_budget, step_on_gpu, StreamBackend, StreamDevice, StreamGpu, StreamGpuPlugin,
};
pub use crate::render::water_surface::{
    surface_colour, surface_normal, surface_point, water_colour, SurfaceGrid, WaterMaterial,
    WaterSurface,
};

// The floor grid: a tracing aid drawn on the ground plane as render-only entities.
pub use crate::render::grid::{
    floor_grid_segments, floor_half_size, grid_core_extent_units, spawn_floor_grid, FloorGridLine,
    FloorGridPlugin, GridLayout, GridLineKind, GridSegment,
};

// The `render` layer's own constants: lighting, mesh proxies, and the grid. Camera
// framing is per experiment now, in `projects::interstellar::constants`.
pub use crate::render::constants::{
    BACKGROUND_COLOR, CAMERA_FAR_UNITS, CAMERA_NEAR_UNITS, ECLIPSE_SHADER_PATH,
    GRID_AXIS_THICKNESS_UNITS, GRID_AXIS_X_COLOR, GRID_AXIS_Z_COLOR, GRID_COARSE_SPACING_UNITS,
    GRID_CORE_EXTENT_UNITS, GRID_LIFT_UNITS, GRID_MAJOR_COLOR, GRID_MAJOR_EVERY,
    GRID_MAJOR_THICKNESS_UNITS, GRID_MINOR_COLOR, GRID_MINOR_THICKNESS_UNITS, GRID_SPACING_UNITS,
    LIGHT_POSITION_UNITS, LINE_VISUAL_THICKNESS_UNITS, MAX_ECLIPSE_OCCLUDERS,
    MISSION_MARKER_ANGULAR_RADIUS, MISSION_MIN_WATCH_S, MISSION_PLANNED_PATH_ALPHA,
    PLACEMENT_DISTANCE_UNITS, PLACEMENT_RADII_CLEARANCE, STAR_EMISSIVE_SCALE,
    STAR_LIGHT_RANGE_UNITS, STAR_LUMENS_PER_SOLAR_LUMINOSITY, TRAIL_HEAD_ALPHA, TRAIL_LENGTH_UNITS,
    TRAIL_LINE_WIDTH_PX, TRAIL_MAX_SAMPLES, TRAIL_MAX_TURN_RADIANS, TRAIL_MIN_SAMPLE_SPACING_UNITS,
    TRAIL_MIN_SPACING_FRACTION, TRAIL_MOON_SAMPLES_PER_ORBIT, TRAIL_TAIL_ALPHA,
    TRAIL_TARGET_SEGMENTS,
};
// The real sky's constants (`render::sky`).
pub use crate::render::constants::{
    SKY_ANISOTROPY, SKY_BRIGHTNESS, SKY_FAR_TILT_DEG, SKY_FAR_TURN_DEG, SKY_HANDOVER,
    SKY_MAX_MAGNIFICATION, SKY_SHADER_PATH, SKY_STAR_REACH_SIGMAS, SKY_STAR_SIGMA_PX,
    SKY_STAR_TEXTURE_WIDTH, SKY_TILT_DEG, SKY_TURN_DEG,
};

// Re-export the camera surface. `spawn_scene_entities` attaches
// `FreeFlyController` to the camera entity it spawns, so both halves of the
// contract are reachable from the crate root.
pub use crate::input::camera::{
    apply_camera_settings_system, cycle_camera_speed_system, orbit_camera_system,
    toggle_camera_lock_system, CameraLock, CameraSettings, CameraSpeed, CameraTarget,
    FreeFlyCameraPlugin, FreeFlyController, Orbit, OwnSpeed, Place,
};

// Keyboard control of the simulation clock: pause, single-step, speed.
pub use crate::input::controls::{simulation_controls_system, SimulationControlsPlugin};

// The menu's two halves: the input mode and the `Esc` binding here, the panel in `ui`.
pub use crate::input::menu::{
    menu_toggle_system, MenuInputPlugin, MenuPage, MenuState, SettingsTab,
};
pub use crate::input::panel::PanelFocus;
pub use crate::input::popup::PopupState;

// The object placer's three halves: state and keys here, the panel in `ui`, the spawn in
// `render`.
pub use crate::input::placement::{placement_input_system, PlacementInputPlugin, PlacementState};
pub use crate::render::placement::{place_object_system, placement_position, PlacementPlugin};
pub use crate::ui::placement::{
    placement_panel_system, placement_rows, PlacementPanelPlugin, PlacementRow,
};

// The key bindings as data, read by both `--help` and the menu.
pub use crate::bindings::{
    binding_help_text, binding_rows, is_bindable, key_label, key_name, keymap_or_default,
    parse_key, Action, ActionInfo, BindingGroup, BindingRow, KeyBinding, KeyMap,
};

// The `input` layer's own constants: the camera's feel, and the speed-key factor.
pub use crate::input::constants::{
    CAMERA_BOOST_MULTIPLIER, CAMERA_MOVE_SPEED_UNITS_S, CAMERA_PRECISION_MULTIPLIER,
    LOOK_SENSITIVITY_RAD_PER_PX, PITCH_LIMIT_MARGIN_RAD, TIME_SCALE_DECADE_FACTOR,
    TIME_SCALE_KEY_FACTOR,
};

// Re-export the debug-overlay surface. `DebugUiPlugin` is the only type
// `main.rs` needs to reference, but we also re-export the system fn for
// tests that want to inspect it directly.
pub use crate::ui::overlay::{
    camera_lock_line, camera_speed_line, clock_lines, debug_overlay_system, distance_lines,
    experiment_line, human_duration, mission_overlay_system, prop_lines, units_to_metres,
    DebugUiPlugin,
};

// The `ui` layer's own constants: overlay row budgets and crosshair appearance.
pub use crate::ui::arrival::{
    arrival_popup_system, arrival_rows, duration_label, energy_label, ArrivalPopupConfig,
    ArrivalPopupPlugin,
};
pub use crate::ui::constants::{
    ARRIVAL_LABEL_COLUMN_PX, ARRIVAL_POPUP_WIDTH_PX, COMPASS_DIM_ALPHA, COMPASS_LABEL_SIZE_PX,
    COMPASS_MARGIN_PX, COMPASS_RADIUS_PX, COMPASS_THICKNESS_PX, COMPASS_X_COLOR_SRGBA,
    COMPASS_Y_COLOR_SRGBA, COMPASS_Z_COLOR_SRGBA, CROSSHAIR_ARM_LENGTH_PX, CROSSHAIR_COLOR_SRGBA,
    CROSSHAIR_GAP_PX, CROSSHAIR_THICKNESS_PX, GAS_FRONT_GROWN_SHOWN, JOULES_PER_TONNE_OF_TNT,
    MAX_DISTANCE_ROWS, MAX_PROP_ROWS, MENU_KEY_COLUMN_PX, MENU_SECTION_GAP_PX, MENU_WIDTH_PX,
    PLACEMENT_PANEL_MARGIN_PX, PLACEMENT_PANEL_WIDTH_PX,
};

// Re-export the compass surface. `compass_axes` is public so the projection is
// property-testable independently of egui.
pub use crate::ui::menu::{
    anti_aliasing_label, experiment_list, menu_system, restart_launch, running_entry,
    settings_rows, start, MenuPanelPlugin, MenuRequests, SaveTarget, SettingsRow,
};
// The experiment picker the program opens on, and the settings described as data.
pub use crate::ui::picker::{picker_system, PickerPlugin};
pub use crate::ui::settings::{draw_group, Applies, Field, Group, Kind, Uses};

pub use crate::ui::compass::{
    compass_axes, compass_system, CompassAxis, CompassConfig, CompassPlugin,
};
pub use crate::ui::wormhole_map::{
    toggle_wormhole_map_system, wormhole_map_system, WormholeMap, WormholeMapPlugin,
    WormholeMapVisibility,
};

// Re-export the crosshair surface. `crosshair_segments` is public so the
// geometry is reusable (and property-testable) independently of egui.
pub use crate::ui::crosshair::{
    crosshair_segments, crosshair_system, CrosshairConfig, CrosshairPlugin,
};
pub use crate::ui::gas_hud::{gas_rows, thickened_text, GasHudPlugin};
pub use crate::ui::hud::{
    debug_panel_shown, hud_shown, toggle_hud_system, DebugPanel, HudPlugin, HudVisibility,
};
pub use crate::ui::stream_hud::{key_hint, stream_rows, StreamHudPlugin};
// The gas past a shape (`experiment_13`), run on the GPU and drawn in metres.
pub use crate::compute::gas_tracers::{GpuGasTracers, Rake, TracerSetup, TRACER_SHADER};
pub use crate::compute::lattice_boltzmann::{GpuGas, GAS_SHADER};
// A tokamak's ions on the GPU; the physics they follow is `physics_utils::plasma`, reached by path.
pub use crate::compute::plasma_ions::{GpuPlasma, IonGroup, IonState, PLASMA_SHADER};
// The fusion reactor (`experiment_14`) they are followed in.
pub use crate::projects::fluids::reactor::{
    CutPage, HeldPlasma, Operation, ReactorMachine, ReactorSettings, SectionQuantity,
};
pub use crate::render::constants::{
    GAS_BACKGROUND, GAS_FORCE_HISTORY_STEPS, GAS_LINE_WIDTH_CELLS, GAS_SEGMENTS_SHADER_PATH,
    GAS_SLICE_SHADER_PATH, GAS_SMOKE_WIDTH_CELLS, GAS_SMOOTH_EDGE_DEG,
};
pub use crate::render::gas::{
    force_figures, rake_at, shape_parts, sound_round_steps, GasProblem, GasReadout, GasView,
    GasViewPlugin, GridView,
};
pub use crate::render::reactor::{ReactorPart, ReactorProblem, ReactorView, ReactorViewPlugin};
pub use crate::ui::reactor_hud::ReactorHudPlugin;

// Re-export the physics surface so consumers can write
// `physics_sandbox::gravitational_constant_calculator(..)` and
// `physics_sandbox::GRAVITATIONAL_CONSTANT` without naming the layer.
pub use crate::physics_utils::physics_constants::{
    BASALT_TILLOTSON_A, BASALT_TILLOTSON_ALPHA, BASALT_TILLOTSON_B, BASALT_TILLOTSON_BETA,
    BASALT_TILLOTSON_BULK_A_PA, BASALT_TILLOTSON_BULK_B_PA, BASALT_TILLOTSON_E0_J_KG,
    BASALT_TILLOTSON_ECV_J_KG, BASALT_TILLOTSON_EIV_J_KG, BASALT_TILLOTSON_RHO0_KG_M3,
    DISRUPTION_COEFFICIENT, DISRUPTION_REFERENCE_DENSITY_KG_M3, DISRUPTION_VELOCITY_EXPONENT,
    FCC_PACKING_FRACTION, GRAVITATIONAL_CONSTANT, IRON_TILLOTSON_A, IRON_TILLOTSON_ALPHA,
    IRON_TILLOTSON_B, IRON_TILLOTSON_BETA, IRON_TILLOTSON_BULK_A_PA, IRON_TILLOTSON_BULK_B_PA,
    IRON_TILLOTSON_E0_J_KG, IRON_TILLOTSON_ECV_J_KG, IRON_TILLOTSON_EIV_J_KG,
    IRON_TILLOTSON_RHO0_KG_M3, STANDARD_GRAVITY_M_S2, SUPERCATASTROPHIC_EXPONENT,
    SUPERCATASTROPHIC_ONSET,
};
// Air, by the U.S. Standard Atmosphere 1976 (`fluid::air`).
pub use crate::physics_utils::physics_constants::{
    AIR_HEAT_CAPACITY_RATIO, AIR_MOLECULAR_WEIGHT_KG_KMOL, SEA_LEVEL_PRESSURE_PA,
    SEA_LEVEL_TEMPERATURE_K, SUTHERLAND_BETA, SUTHERLAND_TEMPERATURE_K,
    UNIVERSAL_GAS_CONSTANT_J_KMOL_K,
};
// Soft contact: a contact resolved as a force, for bodies simulated as particles.
pub use crate::physics_utils::soft_contact::{
    contact_duration, contact_stiffness, damping_ratio_for_restitution,
    restitution_for_damping_ratio, spring_dashpot_force,
};
// Hot rock: the Tillotson thermal pressure and the smoothing kernel that makes it a force.
pub use crate::physics_utils::thermal::{
    cubic_spline_gradient, cubic_spline_kernel, particle_density, sphere_moment_of_inertia,
    tillotson_cold_energy, tillotson_pressure, tillotson_sound_speed, tillotson_thermal_pressure,
    TillotsonParameters,
};
// Planetary impacts: escape speed, impact energy, and what survives.
pub use crate::physics_utils::impacts::{
    catastrophic_disruption_threshold, largest_remnant_fraction, mutual_escape_speed,
    specific_impact_energy,
};
pub use crate::physics_utils::physics_formulas::gravitational_constant_calculator;

// Newton's three laws of motion.
pub use crate::physics_utils::newtons_laws::{
    acceleration_from_net_force, inertial_position, net_force, reaction_force,
};

// Kinematics: the constant-acceleration relations and the state that carries
// position, velocity, and acceleration together.
pub use crate::physics_utils::kinematics::{
    average_acceleration, average_velocity, displacement, position_after, speed_from_displacement,
    time_to_reach_velocity, velocity_after, MotionState,
};

// Special relativity: the sub-layer's whole public surface. Flattened like the rest
// of `physics_utils`, so a caller writes `physics_sandbox::lorentz_factor(v)` — but note
// these all return `Option`, unlike every other physics function in the crate. See
// `physics_utils/relativity/README.md` for why `None` beats a benign fallback here.
pub use crate::physics_utils::relativity::constants::SPEED_OF_LIGHT_M_S;
pub use crate::physics_utils::relativity::dynamics::{
    longitudinal_acceleration, longitudinal_force, transverse_acceleration, transverse_force,
};
pub use crate::physics_utils::relativity::length_contraction::{
    contracted_length, length_contraction_deficit, proper_length,
};
pub use crate::physics_utils::relativity::lorentz::{
    beta_from_velocity, is_subluminal, lorentz_factor, lorentz_factor_minus_one,
};
pub use crate::physics_utils::relativity::momentum::{
    momentum_excess, relativistic_momentum, velocity_from_momentum,
};
pub use crate::physics_utils::relativity::time_dilation::{
    clock_lag_seconds, dilated_time, proper_time,
};
pub use crate::physics_utils::relativity::velocity::{compose_velocities, transform_velocity};
// Note `relativistic_kinetic_energy` rather than `kinetic_energy`: the parent layer's Newtonian
// `½mv²` is re-exported under that name, and a caller should have to say which one they mean.
pub use crate::physics_utils::relativity::energy::{
    relativistic_kinetic_energy, rest_energy, total_energy, velocity_after_work, work_done,
};

// Conservation of momentum and energy, plus the collision solvers that follow
// from them.
pub use crate::physics_utils::conservation_laws::{
    collision_energy_loss, coulomb_friction_speed_change, elastic_collision_1d,
    energy_is_conserved, gravitational_potential_energy, kinetic_energy,
    kinetic_energy_is_conserved, momentum, momentum_is_conserved, perfectly_inelastic_collision_1d,
    restitution_collision_1d, total_kinetic_energy, total_mechanical_energy, total_momentum,
};

// Demos: the app driven by a script and filmed (`demo`), and what one draws over it.
pub use crate::demo::constants::{
    DEMO_EVERY_VAR, DEMO_FRAMES_VAR, DEMO_FRAMES_WAITING, DEMO_FRAME_S, DEMO_VAR,
};
pub use crate::demo::player::{eased, key_named, Demo, DemoPlugin, Pose as DemoPose};
pub use crate::demo::script::{
    parse as parse_demo, Action as DemoAction, Script as DemoScript, ScriptError, Step as DemoStep,
};
pub use crate::ui::demo::{demo_overlay_system, DemoOverlayPlugin};
