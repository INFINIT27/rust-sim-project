// What the gas carries and how it flows, for the views: smoke and flow lines, from the gas's own
// fields (`lattice_boltzmann.wgsl` writes them). See `src/compute/gas_tracers.rs`.
//
// - `advect_smoke`: one thread a particle. A particle rides the gas, by the midpoint rule over the
//   steps the gas just took, at the velocity interpolated between the eight nodes round it. One
//   that has lived its life, left the box or run into the shape starts again at its emitter on the
//   rake upstream. Each writes its streak, from where it was to where it is, for drawing.
// - `trace_lines`: one thread a line. A line starts on the rake and follows the gas as it is now (a
//   streamline), by the midpoint rule, half a node at a time, until it leaves the box or meets the
//   shape; it writes its segments for drawing, any left over at nothing.
//
// Positions are in nodes, node `(x, y, z)` at the point `(x, y, z)`.

const WORKGROUP: u32 = 64u;
const SOLID_BIT: u32 = 0x80000000u;
const SIDE_PERIODIC: u32 = 1u;
// A line's step, in nodes.
const LINE_STEP: f32 = 0.5;
// Of a particle's life, the part over which it fades in, and fades out.
const FADE_IN: f32 = 0.05;
const FADE_OUT: f32 = 0.25;

struct Params {
    // nx, ny, nz, N
    size: vec4<u32>,
    // ends, banks, lids, the frame's number (a seed)
    sides: vec4<u32>,
    // particles, emitters across, emitter rows, lines
    counts: vec4<u32>,
    // the rake: y from, y to, z from, z to
    rake: vec4<f32>,
    // steps the gas took, a particle's life in steps, a streak's length in steps, a line's points
    values: vec4<f32>,
}

struct Segment {
    // the start; `w` its opacity
    start: vec4<f32>,
    // the end; `w` its colour's number (a particle's emitter row, a line's speed over the wind's)
    finish: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> fields: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> nodes: array<u32>;
@group(0) @binding(3) var<storage, read_write> smoke: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read_write> smoke_segments: array<Segment>;
@group(0) @binding(5) var<storage, read_write> line_segments: array<Segment>;

// `at` along an axis of `n` nodes: wrapped if periodic, held to the box if not.
fn onto(at: f32, n: u32, periodic: bool) -> f32 {
    let size = f32(n);
    if (periodic) {
        return at - size * floor(at / size);
    }
    return clamp(at, 0.0, size - 1.0);
}

fn node(x: i32, y: i32, z: i32) -> u32 {
    let n = vec3<i32>(params.size.xyz);
    var p = vec3<i32>(x, y, z);
    // Wrapped where periodic (the index past the last node is the first), held otherwise. In
    // floats, not by `%` of a negative number, which the solver's `wrap` explains.
    if (params.sides.y == SIDE_PERIODIC) {
        p.y = p.y - n.y * i32(floor(f32(p.y) / f32(n.y)));
    }
    if (params.sides.z == SIDE_PERIODIC) {
        p.z = p.z - n.z * i32(floor(f32(p.z) / f32(n.z)));
    }
    p = clamp(p, vec3<i32>(0), n - vec3<i32>(1));
    return u32((p.z * n.y + p.y) * n.x + p.x);
}

fn is_solid(p: vec3<f32>) -> bool {
    let k = node(i32(round(p.x)), i32(round(p.y)), i32(round(p.z)));
    return (nodes[k] & SOLID_BIT) != 0u;
}

// The gas's velocity at `p`, between the eight nodes round it.
fn velocity(p: vec3<f32>) -> vec3<f32> {
    let base = floor(p);
    let t = p - base;
    let b = vec3<i32>(base);
    var u = vec3<f32>(0.0);
    for (var corner = 0u; corner < 8u; corner++) {
        let o = vec3<i32>(i32(corner & 1u), i32((corner >> 1u) & 1u), i32((corner >> 2u) & 1u));
        let w = mix(1.0 - t, t, vec3<f32>(o));
        u += w.x * w.y * w.z * fields[node(b.x + o.x, b.y + o.y, b.z + o.z)].xyz;
    }
    return u;
}

// Whether `p` is in the box: the inlet to the last column but one, and inside any walls.
fn inside_box(p: vec3<f32>) -> bool {
    let n = vec3<f32>(params.size.xyz);
    let inside = p.x >= 0.0 && p.x <= n.x - 2.0;
    let across = params.sides.y == SIDE_PERIODIC || (p.y >= 0.0 && p.y <= n.y - 1.0);
    let up = params.sides.z == SIDE_PERIODIC || (p.z >= 0.0 && p.z <= n.z - 1.0);
    return inside && across && up;
}

// A number in `[0, 1)` from two others, by an integer hash of xor-shifts and multiplies: only how
// evenly it spreads the smoke matters, and nothing is measured from it.
fn random(a: u32, b: u32) -> f32 {
    var h = a * 0x9e3779b9u ^ b;
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return f32(h >> 8u) / 16777216.0;
}

// Where emitter `e` releases its smoke: across the rake's width, one row at each height.
fn emitter(e: u32) -> vec3<f32> {
    let across = params.counts.y;
    let rows = params.counts.z;
    let i = e % across;
    let j = (e / across) % rows;
    let fy = (f32(i) + 0.5) / f32(across);
    let fz = (f32(j) + 0.5) / f32(rows);
    return vec3<f32>(
        1.0,
        mix(params.rake.x, params.rake.y, fy),
        mix(params.rake.z, params.rake.w, fz),
    );
}

fn emitter_row(e: u32) -> f32 {
    return f32((e / params.counts.y) % params.counts.z);
}

@compute @workgroup_size(WORKGROUP)
fn advect_smoke(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= params.counts.x) {
        return;
    }
    let steps = params.values.x;
    let life = params.values.y;
    let emitters = params.counts.y * params.counts.z;
    let e = i % emitters;
    var p = smoke[i];
    var u = velocity(p.xyz);
    var was = p.xyz;
    if (steps > 0.0) {
        let mid = p.xyz + 0.5 * steps * u;
        u = velocity(mid);
        var next = p.xyz + steps * u;
        next.y = onto(next.y, params.size.y, params.sides.y == SIDE_PERIODIC);
        next.z = onto(next.z, params.size.z, params.sides.z == SIDE_PERIODIC);
        p = vec4<f32>(next, p.w + steps);
        // Wrapped across a periodic side: no streak across the box.
        if (distance(was, p.xyz) > 2.0 * steps * length(u) + 1.0) {
            was = p.xyz;
        }
    }
    if (p.w >= life || !inside_box(p.xyz) || is_solid(p.xyz)) {
        // Released again, a fraction of a frame's travel in so the emitters' smoke is even.
        let start = emitter(e);
        let jitter = random(i, params.sides.w) * steps * max(u.x, 0.0);
        p = vec4<f32>(start + vec3<f32>(jitter, 0.0, 0.0), 0.0);
        was = p.xyz;
    }
    smoke[i] = p;
    let age = p.w / life;
    let alpha = clamp(age / FADE_IN, 0.0, 1.0) * clamp((1.0 - age) / FADE_OUT, 0.0, 1.0);
    let tail = params.values.z * u;
    let back = select(was, p.xyz - tail, length(tail) > length(p.xyz - was));
    smoke_segments[i] = Segment(vec4<f32>(back, alpha), vec4<f32>(p.xyz, emitter_row(e)));
}

@compute @workgroup_size(WORKGROUP)
fn trace_lines(@builtin(global_invocation_id) id: vec3<u32>) {
    let line = id.x;
    let lines = params.counts.w;
    if (line >= lines) {
        return;
    }
    let points = u32(params.values.w);
    let wind = max(length(velocity(vec3<f32>(1.0, params.rake.x, params.rake.z))), 1e-6);
    let f = (f32(line) + 0.5) / f32(lines);
    var p = vec3<f32>(1.0, mix(params.rake.x, params.rake.y, f), 0.5 * (params.rake.z + params.rake.w));
    var alive = true;
    for (var k = 0u; k + 1u < points; k++) {
        let at = line * (points - 1u) + k;
        if (!alive) {
            line_segments[at] = Segment(vec4<f32>(p, 0.0), vec4<f32>(p, 0.0));
            continue;
        }
        let u = velocity(p);
        let speed = length(u);
        if (speed < 1e-7) {
            alive = false;
            line_segments[at] = Segment(vec4<f32>(p, 0.0), vec4<f32>(p, 0.0));
            continue;
        }
        let mid = p + 0.5 * LINE_STEP * u / speed;
        let um = velocity(mid);
        var next = p + LINE_STEP * um / max(length(um), 1e-7);
        let periodic_y = params.sides.y == SIDE_PERIODIC;
        let periodic_z = params.sides.z == SIDE_PERIODIC;
        var wrapped = next;
        wrapped.y = onto(next.y, params.size.y, periodic_y);
        wrapped.z = onto(next.z, params.size.z, periodic_z);
        // A step that wraps round a periodic side is not drawn across the box.
        let shown = select(0.0, 1.0, distance(wrapped, next) < 0.5);
        line_segments[at] = Segment(vec4<f32>(p, shown), vec4<f32>(next, speed / wind));
        p = wrapped;
        if (!inside_box(p) || is_solid(p)) {
            alive = false;
        }
    }
}
