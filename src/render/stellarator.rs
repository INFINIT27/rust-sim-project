//! `experiment_14` with our stellarator in it: its bent coils and the shell that holds them, the plasma inside, and the power it makes.
//!
//! [`spawn_reactor_system`](crate::render::reactor::spawn_reactor_system) hands over to [`begin_stellarator`] when that is the machine chosen. What is drawn, and the field its ions fly in, takes some seconds to work out ([`Shape`]): that is done on another thread, and
//! [`finish_stellarator_system`] builds the scene once it is there. [`run_stellarator_system`] then moves it each frame: its plasma by [`Run`], its ions on the GPU.
//!
//! # What is drawn
//!
//! The cases of its coils, the shell between them and the hub they lean on; the blanket with the wall that faces the plasma; the glow, a section, field lines and the ions' trails, as in the tokamaks. With the panel turned to stress, the steel is coloured by how hard it is strained, each piece by the figure reckoned for it.
//! The field, when it is asked for, is drawn as surfaces inside it, coloured by its strength.
//!
//! Its divertor's plates are the bright stripes on the wall, where what leaks out was reckoned to land; and out between its coils go what heats it, fuels it, pumps it, and its salt ([`stellarator_parts`](crate::projects::fluids::stellarator_parts)). With the exhaust or the salt switched on, streaks show what goes through them, as in the tokamaks.
//! The water that cools its plates is not drawn: its way has not been designed.

use std::f64::consts::TAU;
use std::sync::Arc;
use std::time::Instant;

use bevy::math::{Vec3, Vec4};
use bevy::pbr::{
    MaterialMeshBundle, NotShadowCaster, PbrBundle, PointLight, PointLightBundle, StandardMaterial,
};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::Buffer;
use bevy::render::view::NoFrustumCulling;
use bevy::tasks::{block_on, AsyncComputeTaskPool, Task};
use bevy::time::Real;

use crate::bindings::{keymap_or_default, Action, KeyMap};
use crate::compute::device::GpuDevice;
use crate::compute::gas_tracers::SEGMENT_BYTES;
use crate::compute::plasma_ions::GpuPlasma;
use crate::input::panel::PanelFocus;
use crate::physics_utils::plasma::constants::{
    ALPHA, DEUTERON, JOULES_PER_KEV, PELLET_ARRIVES, TRITON,
};
use crate::physics_utils::plasma::orbit::{self, Species};
use crate::physics_utils::plasma::particles::Lifecycle;
use crate::physics_utils::plasma::power::Discharge;
use crate::physics_utils::plasma::stellarator::edge_m;
use crate::physics_utils::plasma::tables::FieldTable;
use crate::projects::fluids::constants::*;
use crate::projects::fluids::reactor::{
    ions_drawn, product_speeds_m_s, quantity_at, CutPage, History, Moment, ReactorSettings,
};
use crate::projects::fluids::reactor_flow::{vessel_scale, Flight, Path};
use crate::projects::fluids::reactor_magnets::shade;
use crate::projects::fluids::reactor_water::salt_kg_s;
use crate::projects::fluids::stellarator_parts::{
    exhaust_paths, fittings, gas_paths, pellet_track, salt_courses, Divertor, Fitted, Fitting,
};
use crate::projects::fluids::stellarator_run::Run;
use crate::projects::fluids::stellarator_shape::{case_half_m, in_scene, round_ring, Shape};
use crate::render::constants::*;
use crate::render::gas::segments_mesh;
use crate::render::reactor::{
    groups_of, heat_colour, ion_room, landed, reactions_shown, shown, streak_buffers,
    streak_counts, write_streaks, Births, ReactorGlowMaterial, ReactorPart, ReactorProblem,
    ReactorSegmentsMaterial, SegmentLook, ALPHAS, ASH, DEUTERIUM, LINES, MAX_STEPS_PER_FRAME,
    NEUTRONS, TRITIUM,
};
use crate::render::reactor_magnets::{between_stops, field_colour};
use crate::render::reactor_water::{pipe_mesh, DrawnWater};
use crate::render::showing::Showing;

type Place = [f64; 3];

/// Surfaces put together into one mesh, in the scene's places.
#[derive(Default)]
pub struct Sheets {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colours: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Sheets {
    /// One through `rows` of places in the ring, each as many, coloured by row and column. `closed` says whether the last row is joined to the first, and the last of each row to its first.
    pub fn add(
        &mut self,
        rows: &[Vec<Place>],
        closed: [bool; 2],
        colour: &dyn Fn(usize, usize) -> [f32; 3],
    ) {
        let (high, wide) = (rows.len(), rows[0].len());
        let first = self.positions.len() as u32;
        let at = |i: usize, j: usize| Vec3::from_array(in_scene(rows[i][j]));
        let beside = |k: usize, count: usize, closed: bool| {
            if closed {
                ((k + count - 1) % count, (k + 1) % count)
            } else {
                (k.saturating_sub(1), (k + 1).min(count - 1))
            }
        };
        for (i, row) in rows.iter().enumerate() {
            for (j, place) in row.iter().enumerate() {
                let (up, down) = beside(i, high, closed[0]);
                let (left, right) = beside(j, wide, closed[1]);
                let normal = (at(down, j) - at(up, j)).cross(at(i, right) - at(i, left));
                self.positions.push(in_scene(*place));
                self.normals.push(normal.normalize_or_zero().to_array());
                let [r, g, b] = colour(i, j);
                self.colours.push([r, g, b, 1.0]);
            }
        }
        for i in 0..if closed[0] { high } else { high - 1 } {
            for j in 0..if closed[1] { wide } else { wide - 1 } {
                let of = |i: usize, j: usize| first + ((i % high) * wide + j % wide) as u32;
                let (a, b) = (of(i, j), of(i, j + 1));
                let (c, d) = (of(i + 1, j + 1), of(i + 1, j));
                self.indices.extend([a, d, c, a, c, b]);
            }
        }
    }

    /// The mesh they make.
    pub fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colours)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// An sRGB colour, linear.
pub(super) fn linear([r, g, b]: [u8; 3]) -> [f32; 3] {
    let [r, g, b, _] = Color::srgb_u8(r, g, b).to_linear().to_f32_array();
    [r, g, b]
}

/// The colour of steel strained by `share` of what it may be: that of the panel's map.
pub fn strain_colour(share: f64) -> [u8; 3] {
    if share > 1.0 {
        REACTOR_CUT_OVER_SRGB
    } else {
        between_stops(&REACTOR_CUT_MACHINE_SRGB, share)
    }
}

/// Whether the coil is one of those taken away where the machine is cut open.
pub(super) fn is_lid(middle: &[Place]) -> bool {
    let sum = middle
        .iter()
        .fold([0.0; 2], |s, p| [s[0] + p[0], s[1] + p[1]]);
    sum[1].atan2(sum[0]).abs() < REACTOR_HALF_CUT_DEG.to_radians()
}

/// The steel of `shape`: what is beside the opening, and what is in it. Coloured by how hard it is strained, `pushed` times as hard as at the field it is run at, or if that is nothing plainly.
pub fn steel_meshes(shape: &Shape, pushed: Option<f64>) -> [Mesh; 2] {
    let colour = |plain: usize, used: f64| match pushed {
        Some(times) => linear(strain_colour(used * times)),
        None => REACTOR_STELLARATOR_STEEL[plain],
    };
    let mut sheets = [Sheets::default(), Sheets::default()];
    // How far down and up the hub goes.
    let mut hub_m = (0.0_f64, 0.0_f64);
    let frames: Vec<_> = shape.coils.iter().map(|coil| coil.frames()).collect();
    let lids: Vec<bool> = shape
        .coils
        .iter()
        .map(|coil| is_lid(&coil.middle))
        .collect();
    for (c, coil) in shape.coils.iter().enumerate() {
        let sheet = &mut sheets[usize::from(lids[c])];
        let (deep, wide) = case_half_m(coil);
        let corners = [(deep, wide), (deep, -wide), (-deep, -wide), (-deep, wide)]
            .map(|(inwards, across)| coil.beside(&frames[c], inwards, across));
        for k in 0..4 {
            let face = [corners[k].clone(), corners[(k + 1) % 4].clone()];
            sheet.add(&face, [false, true], &|_, j| {
                colour(0, shape.case_used(c, j))
            });
        }
        // The hub, a fin from its inner side to the axis, as thick as the share of that side it leans on.
        let count = coil.middle.len();
        let leans: Vec<Option<f64>> = (0..count).map(|k| shape.hub_used(c, k)).collect();
        let Some(start) =
            (0..count).find(|k| leans[*k].is_some() && leans[(k + count - 1) % count].is_none())
        else {
            continue;
        };
        let run: Vec<usize> = (start..start + count)
            .map(|k| k % count)
            .take_while(|k| leans[*k].is_some())
            .collect();
        let half_m = REACTOR_STELLARATOR_HOLDING.hub.1 * wide;
        for k in &run {
            let up = coil.middle[*k][2];
            hub_m = (hub_m.0.min(up), hub_m.1.max(up));
        }
        for side in [-half_m, half_m] {
            let place = |k: usize, near: bool| {
                let [x, y, z] = coil.middle[k];
                let out = x.hypot(y);
                let along = if near {
                    out - deep
                } else {
                    0.9 * REACTOR_STELLARATOR_COLUMN_M
                };
                let (c, s) = (x / out, y / out);
                [along * c - side * s, along * s + side * c, z]
            };
            let rows = [true, false].map(|near| run.iter().map(|&k| place(k, near)).collect());
            sheet.add(&rows, [false, false], &|_, j| {
                colour(2, leans[run[j]].unwrap_or_default())
            });
        }
    }
    // The column they meet in: how hard that is strained is not reckoned.
    let column = |up: f64, across: f64| -> Vec<Place> {
        let round = REACTOR_STELLARATOR_PIECES[0];
        (0..round)
            .map(|k| round_ring((across, up), TAU * k as f64 / round as f64))
            .collect()
    };
    let grey = match pushed {
        Some(_) => linear(REACTOR_CUT_UNKNOWN_SRGB),
        None => REACTOR_STELLARATOR_STEEL[2],
    };
    let half = REACTOR_STELLARATOR_COLUMN_M;
    for rows in [
        [column(hub_m.1, half), column(hub_m.0, half)],
        [column(hub_m.1, 0.0), column(hub_m.1, half)],
        [column(hub_m.0, half), column(hub_m.0, 0.0)],
    ] {
        sheets[0].add(&rows, [false, true], &|_, _| grey);
    }
    // The shell, both its faces.
    let half_m = 0.5 * REACTOR_STELLARATOR_HOLDING.shell_m;
    for plate in &shape.plates {
        let lid = plate.ends.iter().any(|end| lids[end.0]);
        for off in [-half_m, half_m] {
            let rows = [plate.ends, plate.next].map(|ends| {
                ends.map(|(coil, k)| {
                    let (at, inwards) = (shape.coils[coil].middle[k], frames[coil][k][1]);
                    [0, 1, 2].map(|i| at[i] + off * inwards[i])
                })
                .to_vec()
            });
            sheets[usize::from(lid)].add(&rows, [false; 2], &|_, _| colour(1, plate.used));
        }
    }
    sheets.map(Sheets::mesh)
}

/// The surface `off_m` outside the plasma's edge, over the ring from one angle to another.
fn round_plasma(major_m: f64, off_m: f64, (from, to): (f64, f64)) -> Vec<Vec<Place>> {
    let [across, round] = REACTOR_STELLARATOR_PIECES;
    let turns = ((to - from) / TAU * round as f64).ceil() as usize;
    (0..=turns)
        .map(|i| {
            let phi = from + (to - from) * i as f64 / turns as f64;
            (0..across)
                .map(|j| {
                    let way = TAU * j as f64 / across as f64;
                    let ((r, z), (a, b)) = (
                        edge_m(major_m, way, phi),
                        (
                            edge_m(major_m, way - 1.0e-3, phi),
                            edge_m(major_m, way + 1.0e-3, phi),
                        ),
                    );
                    let (dr, dz) = (b.0 - a.0, b.1 - a.1);
                    let long = dr.hypot(dz);
                    round_ring((r + off_m * dz / long, z - off_m * dr / long), phi)
                })
                .collect()
        })
        .collect()
}

/// The blanket with its wall: what is beside the opening, and what is in it.
pub fn blanket_meshes(major_m: f64, thick_m: f64) -> [Mesh; 2] {
    let half = REACTOR_HALF_CUT_DEG.to_radians();
    [(half, TAU - half), (-half, half)].map(|arc| {
        let mut sheets = Sheets::default();
        let plain = |_: usize, _: usize| REACTOR_STELLARATOR_WALL[0];
        let [wall, back] =
            [REACTOR_STELLARATOR_WALL_M, thick_m].map(|off_m| round_plasma(major_m, off_m, arc));
        for end in [0, wall.len() - 1] {
            sheets.add(
                &[wall[end].clone(), back[end].clone()],
                [false, true],
                &plain,
            );
        }
        sheets.add(&wall, [false, true], &plain);
        sheets.add(&back, [false, true], &plain);
        sheets.mesh()
    })
}

/// The plates of `divertor`, just before the wall: those beside the opening, and those in it.
pub fn plate_meshes(divertor: &Divertor) -> [Mesh; 2] {
    let mut sheets = [Sheets::default(), Sheets::default()];
    for part in 0..2 {
        for n in (0..divertor.is_plate.len()).filter(|n| divertor.is_plate[*n]) {
            let [a, b, c, d] = divertor.corners(n, part, -REACTOR_STELLARATOR_PLATES_PROUD_M);
            let lid = is_lid(&[a, b, c, d]);
            sheets[usize::from(lid)].add(&[vec![a, d], vec![b, c]], [false; 2], &|_, _| {
                REACTOR_STELLARATOR_WALL[1]
            });
        }
    }
    sheets.map(Sheets::mesh)
}

/// The mouths in the wall of what goes in and out: beside the opening, and in it.
pub fn mouth_meshes(divertor: &Divertor) -> [Mesh; 2] {
    let mut sheets = [Sheets::default(), Sheets::default()];
    let through = |f: &Fitted| !matches!(f.what, Fitting::SaltIn | Fitting::SaltOut);
    for fitted in fittings().iter().filter(|f| through(f)) {
        let before_m = -1.5 * REACTOR_STELLARATOR_PLATES_PROUD_M;
        let rings = fitted.mouth(&divertor.landed.wall, before_m);
        sheets[usize::from(fitted.is_in_lid())]
            .add(&rings, [false, true], &|_, _| REACTOR_STELLARATOR_MOUTH);
    }
    sheets.map(Sheets::mesh)
}

/// The surface of `shape`'s plasma with `level` of it within, all the way round, coloured by the field in it at `times` the strength it is run at.
pub fn surface_mesh(shape: &Shape, level: f64, times: f64) -> Mesh {
    let [across, round] = REACTOR_STELLARATOR_PIECES;
    let spot = |i: usize, j: usize| {
        let phi = TAU * i as f64 / round as f64;
        let way = TAU * j as f64 / across as f64;
        (shape.inside.spot(level, way, phi), phi)
    };
    let rows: Vec<Vec<Place>> = (0..round)
        .map(|i| {
            (0..across)
                .map(|j| {
                    let (at, phi) = spot(i, j);
                    round_ring(at, phi)
                })
                .collect()
        })
        .collect();
    let mut sheets = Sheets::default();
    sheets.add(&rows, [true, true], &|i, j| {
        let ((r, z), phi) = spot(i, j);
        let [[x, y, up], _] = shape.inside.table.between([r, z], phi);
        linear(field_colour(shade(times * x.hypot(y).hypot(up))))
    });
    sheets.mesh()
}

/// The cut through the plasma at `phi`, coloured by `values` of the share of the plasma within.
pub fn section_mesh(shape: &Shape, values: &dyn Fn(f64) -> f64, phi: f64) -> Mesh {
    let across = REACTOR_STELLARATOR_PIECES[0];
    // Evenly far apart: what is within goes as the square of the way out.
    let level = |i: usize| (i as f64 / REACTOR_SURFACES as f64).powi(2);
    let rows: Vec<Vec<Place>> = (0..=REACTOR_SURFACES)
        .map(|i| {
            (0..across)
                .map(|j| {
                    let way = TAU * j as f64 / across as f64;
                    round_ring(shape.inside.spot(level(i), way, phi), phi)
                })
                .collect()
        })
        .collect();
    let mut sheets = Sheets::default();
    sheets.add(&rows, [false, true], &|i, _| {
        let [r, g, b, _] = heat_colour(values(level(i)));
        [r, g, b]
    });
    sheets.mesh()
}

/// `table` with a field `times` as strong.
pub fn stronger(table: &FieldTable, times: f64) -> FieldTable {
    let mut table = table.clone();
    for node in &mut table.nodes {
        for part in &mut node[..3] {
            *part *= times as f32;
        }
    }
    table
}

/// Where `species` of its fuel is born, and how fast, in a plasma of average temperature `kev`.
fn warm_births(shape: &Shape, discharge: &Discharge, species: Species, kev: f64) -> Vec<[f32; 3]> {
    let born = |((r, z, _), level): ((f64, f64, f64), f64)| {
        let here = discharge.temperature_at_kev(kev, level);
        let spread = (here * JOULES_PER_KEV / species.mass_kg).sqrt();
        [r, z, spread].map(|v| v as f32)
    };
    let places = shape.fuel.iter();
    places
        .map(|([r, z, phi], level)| born(((*r, *z, *phi), *level)))
        .collect()
}

/// Its ions' births, all of them.
fn births(shape: &Shape, discharge: &Discharge, kev: f64) -> Births {
    let round = |places: &[(Place, f64)]| places.iter().map(|b| b.0[2] as f32).collect();
    Births {
        warm: [DEUTERON, TRITON, ALPHA].map(|species| warm_births(shape, discharge, species, kev)),
        made: product_speeds_m_s().map(|speed| {
            let places = shape.reactions.iter();
            places
                .map(|b| [b.0[0], b.0[1], speed].map(|v| v as f32))
                .collect()
        }),
        around: [round(&shape.fuel), round(&shape.reactions)],
    }
}

/// The stellarator being worked out.
#[derive(Resource)]
pub struct StellaratorStarting {
    working: Task<Option<Shape>>,
    run: Run,
    gpu: GpuDevice,
    scope: StateScoped<Showing>,
}

/// The ways of what goes in and out, and where its streaks are drawn from.
struct Flows {
    exhaust: Vec<Path>,
    gas: Vec<Path>,
    streaks: [Buffer; 5],
    salt: DrawnWater,
}

/// The meshes that change as it runs.
struct Drawn {
    glow: Vec<Handle<ReactorGlowMaterial>>,
    steel: [Handle<Mesh>; 2],
    field: Vec<(f64, Handle<Mesh>)>,
    /// The cut's two faces, and where round the ring each is.
    section: Vec<(f64, Handle<Mesh>)>,
}

/// The running stellarator.
#[derive(Resource)]
pub struct StellaratorView {
    /// Its plasma, and what guards it.
    pub run: Run,
    /// What it did since it was lit.
    pub history: History,
    /// What is drawn, and how its steel is strained.
    pub shape: Arc<Shape>,
    /// Its ions.
    pub ions: GpuPlasma,
    /// How many ions each fuel or spent helium ion drawn stands for.
    pub ions_each: f64,
    /// Whether it is stopped.
    pub paused: bool,
    /// Whether another plasma has been asked for, in the place of this one.
    pub start_again: bool,
    /// Whether it has been asked to be shut down.
    pub stop: bool,
    /// Steps a frame: the settings', changed by the keys.
    pub steps_per_frame: u32,
    /// Seconds of the ions' time a real second, over the last second.
    pub ion_pace: f64,
    /// The pellets on their way.
    pub flights: Vec<Flight>,
    /// How deep the last one got into the plasma, in metres.
    pub pellet_depth_m: Option<f64>,
    drawn: Drawn,
    flows: Flows,
    gpu: GpuDevice,
    /// The clock pellets and streaks are drawn by: real seconds, but for pauses.
    flow_s: f64,
    /// How many of the burn's pellets have been given a flight.
    pellets_seen: u64,
    least_each: f64,
    /// The temperature the ions were last set to.
    ions_kev: f64,
    /// The field they fly in and what is coloured by it, over the one it is run at.
    field_times: f64,
    /// What the steel was last coloured by.
    strained: Option<f64>,
    /// What the section was last coloured by.
    painted: Option<(f64, f64, crate::projects::fluids::reactor::SectionQuantity)>,
    since: Instant,
    ions_then_s: f64,
}

/// Set about working out the stellarator `settings` ask for. The scene has its camera and daylight already.
pub fn begin_stellarator(
    commands: &mut Commands,
    settings: &ReactorSettings,
    gpu: GpuDevice,
    scope: StateScoped<Showing>,
) {
    let run = match Run::new(settings) {
        Ok(run) => run,
        Err(why) => {
            commands.insert_resource(ReactorProblem(format!("reactor.toml: {why}")));
            return;
        }
    };
    let machine = settings.machine.tokamak();
    let as_run = settings.machine.operation();
    let discharge = settings
        .clone()
        .with_operation(as_run)
        .discharge(run.volume_m3);
    commands.insert_resource(StellaratorStarting {
        working: AsyncComputeTaskPool::get()
            .spawn(async move { Shape::new(&machine, &discharge, REACTOR_STELLARATOR_KEV) }),
        run,
        gpu,
        scope,
    });
}

/// Remove it, running or not yet.
pub fn end_stellarator(commands: &mut Commands) {
    commands.remove_resource::<StellaratorStarting>();
    commands.remove_resource::<StellaratorView>();
}

/// Build the scene once what is in it has been worked out.
pub fn finish_stellarator_system(
    mut commands: Commands,
    starting: Option<ResMut<StellaratorStarting>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    segment_materials: Option<ResMut<Assets<ReactorSegmentsMaterial>>>,
    glow_materials: Option<ResMut<Assets<ReactorGlowMaterial>>>,
) {
    let Some(mut starting) = starting.filter(|s| s.working.is_finished()) else {
        return;
    };
    let starting = &mut *starting;
    let shape = block_on(&mut starting.working);
    commands.remove_resource::<StellaratorStarting>();
    let Some(shape) = shape else {
        commands.insert_resource(ReactorProblem(
            "the stellarator's field does not close, or its steel does not hold it".into(),
        ));
        return;
    };
    let (run, gpu, scope) = (
        starting.run.clone(),
        starting.gpu.clone(),
        starting.scope.clone(),
    );
    let settings = &run.asked;
    let shape = Arc::new(shape);
    let machine = settings.machine.tokamak();
    let scale = vessel_scale(&machine) as f32;
    let kev = run.burn.kev;

    // Its ions, in the field asked for. Beside a coil it is far stronger than any that is held ever meets.
    let field_times = settings.field_t / machine.field_t;
    let table = stronger(&shape.inside.table, field_times);
    let step_s = orbit::step_s(
        ALPHA,
        table.strongest_within_t(REACTOR_STELLARATOR_STEP_WITHIN),
    );
    let groups = groups_of(settings, step_s, births(&shape, &run.burn.discharge, kev));
    let mut ions = match GpuPlasma::new(gpu.clone(), &table, step_s, groups) {
        Ok(ions) => ions,
        Err(why) => {
            commands.insert_resource(ReactorProblem(format!("reactor.toml: {why}")));
            return;
        }
    };
    let life = settings.lifecycle(run.volume_m3);
    let least_each = life.fuel_for(life.supply.wanted_m3).fuel() / f64::from(settings.fuel_ions);
    let (counts, ions_each) = ions_drawn(
        run.burn.contents(),
        least_each,
        ion_room(settings.fuel_ions),
    );
    for (group, count) in [DEUTERIUM, TRITIUM, ASH].into_iter().zip(counts) {
        ions.set_active(group, count);
    }
    for group in [ALPHAS, NEUTRONS] {
        ions.set_active(
            group,
            reactions_shown(settings.reactions, run.burn.flow.fusion_w),
        );
    }
    bevy::log::info!(
        "reactor: {}, {} fuel ions, a step of {:.2e} s, on {}",
        settings.machine.label(),
        settings.fuel_ions,
        step_s,
        gpu.info.name
    );

    // The machine.
    let steel = steel_meshes(&shape, None).map(|mesh| meshes.add(mesh));
    let blanket =
        blanket_meshes(machine.major_radius_m, machine.gap_m).map(|mesh| meshes.add(mesh));
    let solid = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.55,
        metallic: 0.0,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let plates = plate_meshes(&shape.divertor).map(|mesh| meshes.add(mesh));
    let mouths = mouth_meshes(&shape.divertor).map(|mesh| meshes.add(mesh));
    for pair in [&steel, &blanket, &plates, &mouths] {
        for (mesh, part) in pair.iter().zip([ReactorPart::Machine, ReactorPart::Lid]) {
            commands.spawn((
                PbrBundle {
                    mesh: mesh.clone(),
                    material: solid.clone(),
                    visibility: shown(part.is_shown(settings)),
                    ..default()
                },
                part,
                scope.clone(),
            ));
        }
    }

    // What goes through between its coils: the salt's pipes with the salt, the rest with the machine.
    let wall = &shape.divertor.landed.wall;
    for fitted in fittings() {
        // From within the blanket, behind the wall and its mouth in it.
        let points = [0.5 * machine.gap_m, REACTOR_STELLARATOR_PIPE_M]
            .map(|off_m| in_scene(fitted.at(wall, off_m)).map(f64::from));
        let ([red, green, blue], hides, part) = match fitted.what {
            Fitting::Launcher => (REACTOR_STELLARATOR_FITTED[0], 1.0, ReactorPart::Machine),
            Fitting::Pellets | Fitting::Gas => {
                (REACTOR_STELLARATOR_FITTED[1], 1.0, ReactorPart::Machine)
            }
            Fitting::Pump => (REACTOR_STELLARATOR_FITTED[2], 1.0, ReactorPart::Machine),
            Fitting::SaltIn => {
                let ([r, g, b, _], _) = REACTOR_SALT_LOOK.0;
                ([r, g, b], REACTOR_PIPE_HIDES, ReactorPart::Water)
            }
            Fitting::SaltOut => (REACTOR_SALT_LOOK.1, REACTOR_PIPE_HIDES, ReactorPart::Water),
        };
        let part = match part {
            ReactorPart::Machine if fitted.is_in_lid() => ReactorPart::Lid,
            other => other,
        };
        if part == ReactorPart::Water && fitted.is_in_lid() {
            continue;
        }
        commands.spawn((
            PbrBundle {
                mesh: meshes.add(pipe_mesh(&points, fitted.radius_m)),
                material: materials.add(StandardMaterial {
                    base_color: Color::linear_rgba(red, green, blue, hides),
                    alpha_mode: if hides < 1.0 {
                        AlphaMode::Blend
                    } else {
                        AlphaMode::Opaque
                    },
                    perceptual_roughness: 0.5,
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                }),
                visibility: shown(part.is_shown(settings)),
                ..default()
            },
            part,
            scope.clone(),
        ));
    }
    let flows = Flows {
        exhaust: exhaust_paths(&shape.inside, &shape.divertor),
        gas: gas_paths(&shape.inside, wall),
        streaks: streak_buffers(&gpu),
        salt: DrawnWater::of(
            &gpu,
            settings.machine,
            salt_courses(&shape.inside, REACTOR_SALT_MOST_KG_S),
        ),
    };

    // The trails and the field lines.
    if let Some(mut segment_materials) = segment_materials {
        let floats: Vec<f32> = shape
            .lines
            .iter()
            .flat_map(|(level, line)| {
                line.windows(2).flat_map(move |pair| {
                    let ([a, b, c], [x, y, z]) = (in_scene(pair[0]), in_scene(pair[1]));
                    [a, b, c, 1.0, x, y, z, *level as f32]
                })
            })
            .collect();
        let bytes: Vec<u8> = floats.iter().flat_map(|v| v.to_le_bytes()).collect();
        let line_count = (bytes.len() as u64 / SEGMENT_BYTES) as u32;
        let lines = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("stellarator field lines"),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.queue.write_buffer(&lines, 0, &bytes);
        let crowd = (REACTOR_LOOK_IONS / settings.fuel_ions as f32).min(4.0);
        let trails = [
            (DEUTERIUM, ReactorPart::Fuel, crowd),
            (TRITIUM, ReactorPart::Fuel, crowd),
            (ALPHAS, ReactorPart::Alphas, 1.0),
            (NEUTRONS, ReactorPart::Neutrons, 1.0),
            (ASH, ReactorPart::Alphas, crowd),
        ]
        .into_iter()
        .filter_map(|(index, part, share)| {
            let group = ions.groups().nth(index)?;
            let count = group.count * group.segments();
            Some((
                ions.trail_buffer(index)?,
                count,
                part,
                REACTOR_LOOKS[index],
                share,
            ))
        })
        .collect::<Vec<_>>();
        let field = (
            lines,
            line_count,
            ReactorPart::FieldLines,
            REACTOR_LOOKS[LINES],
            1.0,
        );
        let streaks = flows.streaks.iter().zip(REACTOR_STREAK_ROOM);
        let streaks = streaks
            .zip(REACTOR_STREAK_LOOKS)
            .map(|((buffer, room), look)| {
                let count = room * REACTOR_STREAK_PIECES as u32;
                (buffer.clone(), count, ReactorPart::Exhaust, look, 1.0)
            });
        let salt = flows.salt.segments.iter().map(|buffer| {
            let (look, count) = (REACTOR_SALT_LOOK.0, flows.salt.count);
            (buffer.clone(), count, ReactorPart::Water, look, 1.0)
        });
        for (segments, count, part, look, share) in
            trails.into_iter().chain(streaks).chain([field]).chain(salt)
        {
            let ([r, g, b, bright], [width, pixels]) = look;
            let cold = if part == ReactorPart::Fuel { 1.0 } else { 0.0 };
            commands.spawn((
                MaterialMeshBundle {
                    mesh: meshes.add(segments_mesh(count)),
                    material: segment_materials.add(ReactorSegmentsMaterial {
                        look: SegmentLook {
                            size: Vec4::new(width * scale, pixels, cold, REACTOR_COLD_SHINES),
                            colour: Vec4::new(r, g, b, bright * share),
                            warm: if part == ReactorPart::Water {
                                Vec3::from_array(REACTOR_SALT_LOOK.1).extend(1.0)
                            } else {
                                Vec4::ZERO
                            },
                        },
                        segments,
                    }),
                    visibility: shown(part.is_shown(settings)),
                    ..default()
                },
                part,
                // Placed by their shader, not where the mesh says.
                NoFrustumCulling,
                NotShadowCaster,
                scope.clone(),
            ));
        }
    }

    // The glow, the field when it is asked for, and the light on the walls.
    let mut glow = Vec::new();
    let mut field = Vec::new();
    if let Some(mut glow_materials) = glow_materials {
        let mut shine = |mesh: Handle<Mesh>, colour: Vec4, part: ReactorPart| {
            let material = glow_materials.add(ReactorGlowMaterial { colour });
            commands.spawn((
                MaterialMeshBundle {
                    mesh,
                    material: material.clone(),
                    visibility: shown(part.is_shown(settings)),
                    ..default()
                },
                part,
                NoFrustumCulling,
                NotShadowCaster,
                scope.clone(),
            ));
            material
        };
        for (surface, colour) in REACTOR_GLOW {
            let level = (surface as f64 / REACTOR_SURFACES as f64).powi(2);
            // Its colour is the material's own.
            let mut mesh = surface_mesh(&shape, level, field_times);
            mesh.remove_attribute(Mesh::ATTRIBUTE_COLOR);
            glow.push(shine(
                meshes.add(mesh),
                Vec4::from_array(colour),
                ReactorPart::Glow,
            ));
        }
        for level in REACTOR_STELLARATOR_FIELD_ON {
            let mesh = meshes.add(surface_mesh(&shape, level, field_times));
            let white = Vec4::new(1.0, 1.0, 1.0, REACTOR_FIELD_SHINES);
            shine(mesh.clone(), white, ReactorPart::Magnets);
            field.push((level, mesh));
        }
    }
    let (lights, share, reach_m) = REACTOR_STELLARATOR_LIGHTS;
    let lumens = share * REACTOR_LIGHTS.1;
    for k in 0..lights {
        let phi = TAU * (k as f64 + 0.5) / lights as f64;
        let at = in_scene(round_ring(shape.inside.spot(0.0, 0.0, phi), phi));
        commands.spawn((
            PointLightBundle {
                point_light: PointLight {
                    color: Color::linear_rgb(1.0, 0.35, 0.42),
                    intensity: lumens * scale * scale,
                    range: reach_m,
                    radius: 0.8 * scale,
                    ..default()
                },
                transform: Transform::from_translation(Vec3::from_array(at)),
                visibility: shown(settings.show_glow),
                ..default()
            },
            ReactorPart::Glow,
            scope.clone(),
        ));
    }

    // The cut, on each face of the opening.
    let paint = materials.add(StandardMaterial {
        unlit: true,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let section: Vec<(f64, Handle<Mesh>)> = [-REACTOR_HALF_CUT_DEG, REACTOR_HALF_CUT_DEG]
        .map(|degrees| {
            let phi = degrees.to_radians();
            (phi, meshes.add(section_mesh(&shape, &|_| 0.0, phi)))
        })
        .to_vec();
    for (_, mesh) in &section {
        commands.spawn((
            PbrBundle {
                mesh: mesh.clone(),
                material: paint.clone(),
                visibility: shown(ReactorPart::Section.is_shown(settings)),
                ..default()
            },
            ReactorPart::Section,
            NoFrustumCulling,
            NotShadowCaster,
            scope.clone(),
        ));
    }

    commands.insert_resource(StellaratorView {
        history: History::default(),
        ions,
        ions_each,
        paused: false,
        start_again: false,
        stop: false,
        steps_per_frame: settings.steps_per_frame,
        ion_pace: 0.0,
        flights: Vec::new(),
        pellet_depth_m: None,
        flows,
        gpu,
        flow_s: 0.0,
        pellets_seen: 0,
        drawn: Drawn {
            glow,
            steel,
            field,
            section,
        },
        least_each,
        ions_kev: kev,
        field_times,
        strained: None,
        painted: None,
        since: Instant::now(),
        ions_then_s: 0.0,
        shape,
        run,
    });
}

/// The clock keys, as the tokamaks': pause, and more or fewer of the ions' steps a frame.
pub fn stellarator_keys_system(
    keys: Res<ButtonInput<KeyCode>>,
    keymap: Option<Res<KeyMap>>,
    panel: Option<Res<PanelFocus>>,
    view: Option<ResMut<StellaratorView>>,
) {
    let Some(mut view) = view.filter(|_| !panel.is_some_and(|panel| panel.keyboard)) else {
        return;
    };
    let keymap = keymap_or_default(&keymap);
    if keymap.just_pressed(&keys, Action::Pause) {
        view.paused = !view.paused;
    }
    if keymap.just_pressed(&keys, Action::TimeFaster) {
        view.steps_per_frame = (view.steps_per_frame * 2).min(MAX_STEPS_PER_FRAME);
    }
    if keymap.just_pressed(&keys, Action::TimeSlower) {
        view.steps_per_frame = (view.steps_per_frame / 2).max(1);
    }
    if keymap.just_pressed(&keys, Action::TimeReset) {
        view.steps_per_frame = view.run.asked.steps_per_frame;
    }
}

/// Move the pellets on by `real_s`, and shoot what the run has shot since. Gives the cloud round the one that boils, if one does: `(R, Z, φ)` and how wide.
fn fly(view: &mut StellaratorView, life: &Lifecycle, real_s: f64) -> Option<[f32; 4]> {
    let burn = &view.run.burn;
    let scale = vessel_scale(&burn.discharge.machine);
    view.flow_s += real_s;
    for flight in &mut view.flights {
        flight.gone_m += real_s * REACTOR_PELLET_DRAWN_M_S * scale;
    }
    view.flights.retain(|flight| !flight.is_over());
    if burn.pellets > view.pellets_seen {
        view.pellets_seen = burn.pellets;
        let ions = PELLET_ARRIVES * life.supply.pellet.atoms();
        let wall = &view.shape.divertor.landed.wall;
        let inside = &view.shape.inside;
        if let Some((path, left)) = pellet_track(inside, wall, &burn.discharge, burn.kev, ions) {
            let flight = Flight {
                path,
                left,
                ions,
                gone_m: 0.0,
            };
            view.pellet_depth_m = Some(flight.depth_m());
            if view.flights.len() < REACTOR_STREAK_ROOM[4] as usize {
                view.flights.push(flight);
            }
        }
    }
    let boiling = view.flights.iter().find(|f| f.share_left() < 1.0)?;
    let [x, y, z] = boiling.path.at(boiling.gone_m);
    // The scene's back in the ring's: `z` is up there, and `y` the other way.
    Some([x.hypot(z), y, (-z).atan2(x), REACTOR_CLOUD_M * scale].map(|v| v as f32))
}

/// Write the streaks of what goes in and out, and of its salt.
fn flow(view: &StellaratorView, life: &Lifecycle) {
    let run = &view.run;
    // Of a plasma that is out nothing follows the field to the plates, and the gas is shut off.
    let counts = if run.burn.disruption.is_some() {
        [0; 4]
    } else {
        streak_counts(&run.settings, life, &life.leaving_per_s(&run.burn.plasma))
    };
    let scale = vessel_scale(&run.burn.discharge.machine);
    write_streaks(
        &view.gpu,
        &view.flows.streaks,
        [&view.flows.exhaust, &view.flows.gas],
        &view.flights,
        counts,
        (view.flow_s, scale, run.asked.cut_open),
    );
    if run.asked.show_water {
        let made = run.burn.yields(run.asked.machine, run.heating_w());
        let salt = made.map_or(0.0, |made| salt_kg_s(made.heat_w));
        view.flows
            .salt
            .write(&view.gpu, &run.loads, salt, view.flow_s);
    }
}

/// One frame: its plasma moves on, and what is drawn follows it.
pub fn run_stellarator_system(
    mut commands: Commands,
    time: Res<Time<Real>>,
    settings: Res<ReactorSettings>,
    view: Option<ResMut<StellaratorView>>,
    mut meshes: ResMut<Assets<Mesh>>,
    glow_materials: Option<ResMut<Assets<ReactorGlowMaterial>>>,
    mut parts: Query<(&ReactorPart, &mut Visibility, Option<&mut PointLight>)>,
) {
    let Some(mut view) = view else {
        return;
    };
    if view.ions.has_failed() {
        commands.insert_resource(ReactorProblem(
            "the GPU failed: the reactor has stopped".into(),
        ));
        commands.remove_resource::<StellaratorView>();
        return;
    }
    let view = &mut *view;
    // What the menu can change at once; the machine and the ions are the run's own.
    let before = view.run.asked.clone();
    let mut asked = ReactorSettings {
        machine: before.machine,
        scenario: before.scenario,
        fuel_ions: before.fuel_ions,
        reactions: before.reactions,
        steps_per_frame: before.steps_per_frame,
        ..settings.clone()
    };
    if settings.machine != before.machine {
        // Another has been chosen for the next start: this one keeps its own controls.
        asked = asked.with_operation(before.operation());
    }
    view.run.asked = asked;
    if std::mem::take(&mut view.start_again) {
        if let Ok(run) = Run::new(&view.run.asked) {
            view.run = run;
            view.history = History::default();
            view.flights.clear();
            view.pellets_seen = 0;
        }
    }
    if std::mem::take(&mut view.stop) {
        view.run.stop();
    }
    // A stall, or a window dragged, is not time to catch up.
    let real_s = if view.paused {
        0.0
    } else {
        f64::from(time.delta_seconds()).min(0.1)
    };
    let span = real_s * view.run.asked.discharge_pace;
    // At a quick pace a frame is long: its limits are looked at again and again within it.
    let looks = ((span / REACTOR_LOOKED_AT_S).ceil() as usize).clamp(1, REACTOR_LOOKS_MOST);
    let span = (span / looks as f64).min(REACTOR_LOOKED_AT_S);
    for _ in 0..looks {
        view.run.advance(span);
    }
    let life = view.run.settings.lifecycle(view.run.volume_m3);
    let cloud = fly(view, &life, real_s);
    flow(view, &life);
    let (run, shape) = (&view.run, view.shape.clone());
    let (burn, discharge) = (&run.burn, run.burn.discharge);
    view.history.note(Moment::of(burn, run.heating_w()));

    // The field, if another is asked for.
    let times = run.asked.field_t / run.asked.machine.tokamak().field_t;
    if times != view.field_times {
        view.field_times = times;
        if let Err(why) = view.ions.set_field(&stronger(&shape.inside.table, times)) {
            bevy::log::warn!("reactor: {why}");
        }
        for (level, mesh) in &view.drawn.field {
            meshes.insert(mesh, surface_mesh(&shape, *level, times));
        }
    }
    let on_stress = run.asked.show_cutaway && run.asked.cut_page == CutPage::Stress;
    let strained = on_stress.then(|| Shape::pushed(run.asked.field_t));
    if strained != view.strained {
        view.strained = strained;
        for (handle, mesh) in view.drawn.steel.iter().zip(steel_meshes(&shape, strained)) {
            meshes.insert(handle, mesh);
        }
    }

    // The ions as many and as hot as the plasma's, and fusing as often.
    let room = ion_room(run.asked.fuel_ions);
    let in_it = landed(burn.contents(), &view.flights, run.settings.tritium_share);
    let (counts, each) = ions_drawn(&in_it, view.least_each, room);
    view.ions_each = each;
    for (group, count) in [DEUTERIUM, TRITIUM, ASH].into_iter().zip(counts) {
        view.ions.set_active(group, count);
    }
    let kev = burn.kev;
    for group in [DEUTERIUM, TRITIUM] {
        view.ions.set_cloud(group, cloud);
        let share = (REACTOR_COLD_KEV / kev).min(1.0).sqrt();
        view.ions.set_cold(group, share, REACTOR_WARMS_STEPS);
    }
    if (kev - view.ions_kev).abs() > REACTOR_FOLLOWS.0 * view.ions_kev {
        for (group, species) in [(DEUTERIUM, DEUTERON), (TRITIUM, TRITON), (ASH, ALPHA)] {
            view.ions.warm(group, (kev / view.ions_kev).sqrt());
            let places = warm_births(&shape, &discharge, species, kev);
            if let Err(why) = view.ions.set_births(group, places) {
                bevy::log::warn!("reactor: {why}");
            }
        }
        view.ions_kev = kev;
    }
    let letting = reactions_shown(run.asked.reactions, burn.flow.fusion_w);
    view.ions.set_active(ALPHAS, letting);
    view.ions.set_active(NEUTRONS, letting);

    // The cut, as the plasma warms and fills.
    let (fuel, quantity) = (burn.contents().fuel(), run.asked.section);
    let moved = |then: f64, now: f64| (now - then).abs() > REACTOR_FOLLOWS.0 * then;
    if view
        .painted
        .is_none_or(|(k, f, q)| moved(k, kev) || moved(f, fuel) || q != quantity)
    {
        view.painted = Some((kev, fuel, quantity));
        let life = run.asked.lifecycle(run.volume_m3);
        let full = life.discharge_of(&life.fuel_for(life.supply.wanted_m3));
        let full_m3 = full.fuel_density_at_m3(0.0);
        let values = |inside: f64| quantity_at(&discharge, kev, quantity, full_m3, inside);
        for (phi, mesh) in &view.drawn.section {
            meshes.insert(mesh, section_mesh(&shape, &values, *phi));
        }
    }

    // As bright as it is dense, over what it is run at; and gone with it.
    let usual_m3 = run.asked.machine.operation().density_e20 * 1.0e20;
    let left = burn.disruption.map_or(1.0, |d| d.heat_left());
    let shining = (left * discharge.electron_density_m3 / usual_m3).clamp(0.0, 2.0) as f32;
    if let Some(mut materials) = glow_materials {
        for ((_, [r, g, b, bright]), handle) in REACTOR_GLOW.iter().zip(&view.drawn.glow) {
            if let Some(material) = materials.get_mut(handle) {
                material.colour = Vec4::new(*r, *g, *b, bright * shining);
            }
        }
    }
    let scale = vessel_scale(&discharge.machine) as f32;
    let gone = burn.disruption.is_some_and(|d| d.is_over());
    for (part, mut visibility, light) in &mut parts {
        // The coils' field is there without a plasma.
        let of_plasma = matches!(part, ReactorPart::Glow | ReactorPart::Section);
        visibility.set_if_neq(shown(part.is_shown(&settings) && !(gone && of_plasma)));
        if let Some(mut light) = light {
            light.intensity =
                REACTOR_STELLARATOR_LIGHTS.1 * REACTOR_LIGHTS.1 * scale * scale * shining;
        }
    }

    view.ions
        .submit(if view.paused { 0 } else { view.steps_per_frame });
    let elapsed = view.since.elapsed().as_secs_f64();
    if elapsed >= 1.0 {
        view.ion_pace = (view.ions.time_s() - view.ions_then_s) / elapsed;
        view.ions_then_s = view.ions.time_s();
        view.since = Instant::now();
    }
}

#[cfg(test)]
#[path = "../../tst/render/stellarator_tests.rs"]
mod tests;

/// The tests that open a GPU: see the `gpu-tests` feature in `Cargo.toml`.
#[cfg(all(test, feature = "gpu-tests"))]
#[path = "../../tst/render/stellarator_gpu_tests.rs"]
mod gpu_tests;
