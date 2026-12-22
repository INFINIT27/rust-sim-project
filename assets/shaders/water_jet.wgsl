// A waterfall's falling sheet, drawn from the solver's parcels where they lie (`src/fluid/jet.rs`,
// `src/render/water_jet.rs`).
//
// The parcels are a grid: a row of the solver's cells one way, the order they were launched in the
// other (round and round the row's slots). So the sheet is the surface through them, a quad between
// each two rows and each two launches, four vertices each, all placed here from their index:
//   - a quad whose four parcels are in the air joins them;
//   - the newest parcels are joined to the brink, at the point each was launched from;
//   - the oldest reach on to the water, as far as the one before them can have fallen since;
//   - any other quad is not drawn.
// Its colour starts as the creek's quick water and whitens as it falls, in streaks that fall with it.

#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    view_transformations::position_world_to_clip,
}

const FLYING: f32 = 2.0;
// How far on the oldest parcels reach, in intervals. Launches fall on whole solver steps, so they
// are up to a step further apart than the interval; a little too far is under the water.
const REACH: f32 = 1.25;
const QUICK: vec3<f32> = vec3<f32>(0.10, 0.38, 0.62);
const FOAM: vec3<f32> = vec3<f32>(0.90, 0.95, 1.0);

struct JetView {
    length: f32,
    width: f32,
    gravity: f32,
    interval: f32,
    drop: f32,
    rows: u32,
    slots: u32,
}

struct Parcel {
    place: vec4<f32>,
    motion: vec4<f32>,
}

@group(2) @binding(100) var<uniform> jet: JetView;
@group(2) @binding(101) var<storage, read> parcels: array<Parcel>;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @builtin(vertex_index) index: u32,
    @location(0) position: vec3<f32>,
};

fn parcel(row: u32, slot: u32) -> Parcel {
    return parcels[row * jet.slots + slot % jet.slots];
}

fn is_flying(p: Parcel) -> bool {
    return p.motion.w == FLYING;
}

// A parcel in the air, `time` later (or earlier) on its path.
fn after(p: Parcel, time: f32) -> Parcel {
    let fall = vec3<f32>(0.0, 0.0, jet.gravity * time);
    let place = p.place.xyz + time * (p.motion.xyz - 0.5 * fall);
    return Parcel(vec4<f32>(place, p.place.w), vec4<f32>(p.motion.xyz - fall, FLYING));
}

// The sheet at `row` between the launches `slot` (`newer` `false`) and `slot + 1` (`true`): see the
// header. Where both have landed but the next has not, it reaches on from that one, so that the sheet
// has no gap beside a row that has landed one launch fewer. Not flying where the sheet is not there.
fn corner(row: u32, slot: u32, newer: bool) -> Parcel {
    let older_parcel = parcel(row, slot);
    let newer_parcel = parcel(row, slot + 1u);
    if (!is_flying(older_parcel) && !is_flying(newer_parcel)) {
        let next = parcel(row, slot + 2u);
        if (!is_flying(next)) {
            return next;
        }
        return after(next, REACH * jet.interval * select(2.0, 1.0, newer));
    }
    if (newer) {
        if (!is_flying(newer_parcel) && is_flying(older_parcel)) {
            return after(older_parcel, older_parcel.motion.z / jet.gravity);
        }
        return newer_parcel;
    }
    if (!is_flying(older_parcel) && is_flying(newer_parcel)) {
        return after(newer_parcel, REACH * jet.interval);
    }
    return older_parcel;
}

// The solver's `(x, y, z)` in the world, as `world_point` in `src/render/stream.rs` has it.
fn world(place: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(place.x - 0.5 * jet.length, place.z, 0.5 * jet.width - place.y);
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = vertex.instance_index;
#endif
    let quad = vertex.index / 4u;
    let row = quad / jet.slots;
    let slot = quad % jet.slots;
    let left = vertex.index & 1u;
    let newer = (vertex.index & 2u) != 0u;
    // Every corner of the quad must be there, and one of them a parcel in the air.
    var there = true;
    var real = false;
    for (var k = 0u; k < 4u; k++) {
        there = there && is_flying(corner(row + (k & 1u), slot, (k & 2u) != 0u));
        real = real || is_flying(parcel(row + (k & 1u), slot + (k >> 1u)));
    }
    if (!there || !real) {
        // All four at one point, outside the view.
        out.position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    let here = corner(row + left, slot, newer);
    // Across the sheet: to the rows on either side that are there.
    var before = here;
    if (row + left > 0u) {
        let p = corner(row + left - 1u, slot, newer);
        if (is_flying(p)) {
            before = p;
        }
    }
    var beyond = here;
    if (row + left + 1u < jet.rows) {
        let p = corner(row + left + 1u, slot, newer);
        if (is_flying(p)) {
            beyond = p;
        }
    }
    let across = world(beyond.place.xyz) - world(before.place.xyz);
    let along = vec3<f32>(here.motion.x, here.motion.z, -here.motion.y);
    let point = world(here.place.xyz);
    out.world_position = vec4<f32>(point, 1.0);
    out.position = position_world_to_clip(point);
    out.world_normal = normalize(cross(along, across));
#ifdef VERTEX_UVS_A
    // Where on the sheet: the row and the launch, which fall with the water.
    out.uv = vec2<f32>(f32(row + left), f32(slot) + f32(newer));
#endif
#ifdef VERTEX_COLORS
    // How far it has fallen, over the drop: `w² = 2 g z`.
    let fallen = here.motion.z * here.motion.z / (2.0 * jet.gravity * jet.drop);
    out.color = vec4<f32>(clamp(fallen, 0.0, 1.0), 0.0, 0.0, 1.0);
#endif
    return out;
}

// A number from `0` to `1` for each lattice point, the same every time: only for the look.
fn scramble(x: u32, y: u32) -> f32 {
    var h = x * 374761393u + y * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    return f32((h ^ (h >> 16u)) & 65535u) / 65535.0;
}

// `scramble` made smooth between lattice points, repeating every `round` along `y`, as the slots do.
fn noise(at: vec2<f32>, round: u32) -> f32 {
    let low = floor(at);
    let t = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), at - low);
    let x = u32(low.x);
    let y = u32(low.y);
    return mix(
        mix(scramble(x, y % round), scramble(x + 1u, y % round), t.x),
        mix(scramble(x, (y + 1u) % round), scramble(x + 1u, (y + 1u) % round), t.x),
        t.y,
    );
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var out: FragmentOutput;
#ifdef VERTEX_UVS_A
#ifdef VERTEX_COLORS
    var plain = in;
    plain.color = vec4<f32>(1.0);
    var pbr = pbr_input_from_standard_material(plain, is_front);
    let to_eye = normalize(view.world_position - in.world_position.xyz);
    var normal = normalize(in.world_normal);
    if (dot(normal, to_eye) < 0.0) {
        normal = -normal;
    }
    pbr.N = normal;
    pbr.world_normal = normal;
    // Streaks: narrow across the sheet, long down it, coarse and fine.
    let coarse = noise(vec2<f32>(in.uv.x * 0.7, in.uv.y / 16.0), jet.slots / 16u);
    let fine = noise(vec2<f32>(in.uv.x * 2.3, in.uv.y / 4.0), jet.slots / 4u);
    let streak = 0.6 * coarse + 0.4 * fine;
    let fallen = in.color.r;
    let white = smoothstep(0.0, 0.7, 0.35 * streak + 0.9 * fallen * (0.4 + streak));
    pbr.material.base_color = vec4<f32>(
        mix(QUICK, FOAM, white),
        mix(0.7, 0.96, white) * mix(1.0, 0.7 + 0.5 * streak, fallen),
    );
    pbr.material.base_color.a = min(pbr.material.base_color.a, 0.96);
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
#endif
#endif
    return out;
}
