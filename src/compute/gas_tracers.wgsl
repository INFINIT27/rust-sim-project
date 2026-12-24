// What the gas carries and how it flows, for the views: smoke and flow lines, from the gas's own
// fields (`lattice_boltzmann.wgsl` writes them). See `src/compute/gas_tracers.rs`.
//
// - `advect_smoke`: one thread a particle. A particle rides the gas, by the midpoint rule over the
//   steps the gas just took, at the velocity interpolated between the eight nodes round it. Each has
//   its own place on the rake upstream (`release_at`) and its own time: it is released there once a
//   life, whatever became of it, and is not drawn from when it leaves the box or runs into the shape
//   until then. So the rake gives smoke evenly, and no clump can last. When the rake is raised or
//   lowered the smoke goes with it, so what is seen is always the one layer. Each writes its streak,
//   from where it was to where it is, for drawing.
// - `average_flow`: one thread a node. Keeps the running average of the gas's velocity.
// - `trace_lines`: one thread a line. A line starts on the rake and follows the average flow, or the
//   gas as it is now (a streamline), by the midpoint rule, half a node at a time, until it leaves
//   the box or meets the shape; it writes its segments for drawing, any left over at nothing.
// - `advect_exhaust`: one thread a particle of the jets' exhaust, moved as the smoke is but released
//   over the nozzles' exits. It writes how much faster than the wind it still goes, for its colour.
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

// How bright the smoke is between its bands, against 1 in the middle of one.
const BAND_FLOOR: f32 = 0.1;
// The golden ratio's fraction in 32 bits: its multiples, wrapped, spread evenly over the rake
// however many there are.
const GOLDEN: u32 = 0x9e3779b9u;
const TAU: f32 = 6.2831855;
// Two more such fractions, of 0.7548776662 and its square, for places spread over a disc: the
// first solves x^3 + x^2 = 1, as the golden ratio's solves x^2 + x = 1.
const SPREAD_A: u32 = 0xc13fa9a9u;
const SPREAD_B: u32 = 0x91e10da5u;
// The exhaust starts this many nodes out of the exit, clear of its solid disc, and over this part of
// the exit's radius, clear of its rim.
const EXIT_AHEAD: f32 = 1.5;
const EXIT_PART: f32 = 0.9;

struct Params {
    // nx, ny, nz, N
    size: vec4<u32>,
    // ends, banks, lids, whether the lines follow the average flow (1) or the gas now (0)
    sides: vec4<u32>,
    // particles, bands of smoke across the rake, lines, the average's dispatch
    // width in workgroups
    counts: vec4<u32>,
    // the rake: y from, y to, its height z, and how far up it has moved since the last frame
    rake: vec4<f32>,
    // steps the gas took, a particle's life in steps, a streak's length in steps, a line's points
    values: vec4<f32>,
    // how much the gas now counts for in its average; the exhaust's particles, their life in
    // steps, and the wind in nodes a step
    mean: vec4<f32>,
}

struct Segment {
    // the start; `w` its opacity
    start: vec4<f32>,
    // the end; `w` its colour's number (a line's speed over the wind's, unused for smoke)
    finish: vec4<f32>,
}

struct Jet {
    // the exit's middle; `w` its radius
    exit: vec4<f32>,
    // the way it blows; `w` its speed, nodes a step
    along: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> fields: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> nodes: array<u32>;
@group(0) @binding(3) var<storage, read_write> smoke: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read_write> smoke_segments: array<Segment>;
@group(0) @binding(5) var<storage, read_write> line_segments: array<Segment>;
// The gas's average velocity at each node; one element when there are no lines to follow it.
@group(0) @binding(6) var<storage, read_write> average: array<vec4<f32>>;

// The exhaust's own, in `advect_exhaust`'s layout only.
@group(0) @binding(7) var<storage, read_write> exhaust: array<vec4<f32>>;
@group(0) @binding(8) var<storage, read_write> exhaust_segments: array<Segment>;
@group(0) @binding(9) var<storage, read> jets: array<Jet>;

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

// The gas's velocity at `p`, or its average there, between the eight nodes round it.
fn velocity_in(p: vec3<f32>, averaged: bool) -> vec3<f32> {
    let base = floor(p);
    let t = p - base;
    let b = vec3<i32>(base);
    var u = vec3<f32>(0.0);
    for (var corner = 0u; corner < 8u; corner++) {
        let o = vec3<i32>(i32(corner & 1u), i32((corner >> 1u) & 1u), i32((corner >> 2u) & 1u));
        let w = mix(1.0 - t, t, vec3<f32>(o));
        let k = node(b.x + o.x, b.y + o.y, b.z + o.z);
        var at_node: vec3<f32>;
        if (averaged) {
            at_node = average[k].xyz;
        } else {
            at_node = fields[k].xyz;
        }
        u += w.x * w.y * w.z * at_node;
    }
    return u;
}

fn velocity(p: vec3<f32>) -> vec3<f32> {
    return velocity_in(p, false);
}

// Whether `p` is in the box: the inlet to the last column but one, and inside any walls.
fn inside_box(p: vec3<f32>) -> bool {
    let n = vec3<f32>(params.size.xyz);
    let inside = p.x >= 0.0 && p.x <= n.x - 2.0;
    let across = params.sides.y == SIDE_PERIODIC || (p.y >= 0.0 && p.y <= n.y - 1.0);
    let up = params.sides.z == SIDE_PERIODIC || (p.z >= 0.0 && p.z <= n.z - 1.0);
    return inside && across && up;
}

// Where along the rake particle `i` is released, in `[0, 1)`.
fn release_at(i: u32) -> f32 {
    return f32((i * GOLDEN) >> 8u) / 16777216.0;
}

@compute @workgroup_size(WORKGROUP)
fn advect_smoke(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= params.counts.x) {
        return;
    }
    let steps = params.values.x;
    let life = params.values.y;
    let f = release_at(i);
    let start = vec3<f32>(1.0, mix(params.rake.x, params.rake.y, f), params.rake.z);
    var p = smoke[i];
    // Before the inlet: out of sight, waiting for its next release.
    var alive = p.x >= 0.0;
    if (alive && params.rake.w != 0.0) {
        // Moved with the rake.
        p.z = onto(p.z + params.rake.w, params.size.z, params.sides.z == SIDE_PERIODIC);
    }
    var was = p.xyz;
    var u = vec3<f32>(0.0);
    let age = p.w + steps;
    if (age >= life) {
        // Released, as far into the frame as its age says.
        let since = age - life * floor(age / life);
        u = velocity(start);
        was = start;
        p = vec4<f32>(start + since * u, since);
        alive = true;
    } else if (alive) {
        u = velocity(p.xyz);
        if (steps > 0.0) {
            u = velocity(p.xyz + 0.5 * steps * u);
            var next = p.xyz + steps * u;
            next.y = onto(next.y, params.size.y, params.sides.y == SIDE_PERIODIC);
            next.z = onto(next.z, params.size.z, params.sides.z == SIDE_PERIODIC);
            p = vec4<f32>(next, age);
            // Wrapped across a periodic side: no streak across the box.
            if (distance(was, p.xyz) > 2.0 * steps * length(u) + 1.0) {
                was = p.xyz;
            }
        }
    } else {
        p.w = age;
    }
    if (!alive || !inside_box(p.xyz) || is_solid(p.xyz)) {
        smoke[i] = vec4<f32>(-1.0, start.yz, p.w);
        smoke_segments[i] = Segment(vec4<f32>(start, 0.0), vec4<f32>(start, 0.0));
        return;
    }
    smoke[i] = p;
    let lived = p.w / life;
    let fade = clamp(lived / FADE_IN, 0.0, 1.0) * clamp((1.0 - lived) / FADE_OUT, 0.0, 1.0);
    // Shaded in bands by where it was released: evenly bright smoke would hide how it is folded.
    let band = mix(BAND_FLOOR, 1.0, 0.5 - 0.5 * cos(TAU * f * f32(params.counts.y)));
    let tail = params.values.z * u;
    let back = select(was, p.xyz - tail, length(tail) > length(p.xyz - was));
    smoke_segments[i] = Segment(vec4<f32>(back, fade * band), vec4<f32>(p.xyz, 0.0));
}

// Where exhaust particle `i` is released: its own place on its nozzle's exit, evenly over the disc.
fn nozzle_place(i: u32) -> vec3<f32> {
    let count = arrayLength(&jets);
    let jet = jets[i % count];
    let j = i / count;
    let r = EXIT_PART * jet.exit.w * sqrt(f32((j * SPREAD_A) >> 8u) / 16777216.0);
    let turn = TAU * f32((j * SPREAD_B) >> 8u) / 16777216.0;
    // Pitched at most 30 degrees off `x`, the jet is never along `y`.
    let a = jet.along.xyz;
    let side = normalize(cross(a, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(side, a);
    return jet.exit.xyz + EXIT_AHEAD * a + r * (cos(turn) * side + sin(turn) * up);
}

@compute @workgroup_size(WORKGROUP)
fn advect_exhaust(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= u32(params.mean.y)) {
        return;
    }
    let steps = params.values.x;
    let life = params.mean.z;
    let start = nozzle_place(i);
    var p = exhaust[i];
    var alive = p.x >= 0.0;
    var u = vec3<f32>(0.0);
    let age = p.w + steps;
    if (age >= life) {
        let since = age - life * floor(age / life);
        u = velocity(start);
        p = vec4<f32>(start + since * u, since);
        alive = true;
    } else if (alive) {
        u = velocity(p.xyz);
        u = velocity(p.xyz + 0.5 * steps * u);
        var next = p.xyz + steps * u;
        next.y = onto(next.y, params.size.y, params.sides.y == SIDE_PERIODIC);
        next.z = onto(next.z, params.size.z, params.sides.z == SIDE_PERIODIC);
        p = vec4<f32>(next, age);
    } else {
        p.w = age;
    }
    if (!alive || !inside_box(p.xyz) || is_solid(p.xyz)) {
        exhaust[i] = vec4<f32>(-1.0, start.yz, p.w);
        exhaust_segments[i] = Segment(vec4<f32>(start, 0.0), vec4<f32>(start, 0.0));
        return;
    }
    exhaust[i] = p;
    let wind = params.mean.w;
    let glow = (length(u) - wind) / max(jets[i % arrayLength(&jets)].along.w - wind, 0.1 * wind);
    let fade = clamp((1.0 - p.w / life) / FADE_OUT, 0.0, 1.0);
    // No longer than it has come, so none reaches back into its nozzle.
    let tail = min(params.values.z, p.w) * u;
    exhaust_segments[i] = Segment(
        vec4<f32>(p.xyz - tail, fade),
        vec4<f32>(p.xyz, clamp(glow, 0.0, 1.0)),
    );
}

@compute @workgroup_size(WORKGROUP)
fn average_flow(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_index) lid: u32,
) {
    let k = (group.y * params.counts.w + group.x) * WORKGROUP + lid;
    if (k < params.size.w) {
        average[k] = mix(average[k], fields[k], params.mean.x);
    }
}

@compute @workgroup_size(WORKGROUP)
fn trace_lines(@builtin(global_invocation_id) id: vec3<u32>) {
    let line = id.x;
    let lines = params.counts.z;
    if (line >= lines) {
        return;
    }
    let points = u32(params.values.w);
    let averaged = params.sides.w == 1u;
    let wind = max(length(velocity_in(vec3<f32>(1.0, params.rake.xz), averaged)), 1e-6);
    let f = (f32(line) + 0.5) / f32(lines);
    var p = vec3<f32>(1.0, mix(params.rake.x, params.rake.y, f), params.rake.z);
    var alive = true;
    for (var k = 0u; k + 1u < points; k++) {
        let at = line * (points - 1u) + k;
        if (!alive) {
            line_segments[at] = Segment(vec4<f32>(p, 0.0), vec4<f32>(p, 0.0));
            continue;
        }
        let u = velocity_in(p, averaged);
        let speed = length(u);
        if (speed < 1e-7) {
            alive = false;
            line_segments[at] = Segment(vec4<f32>(p, 0.0), vec4<f32>(p, 0.0));
            continue;
        }
        let mid = p + 0.5 * LINE_STEP * u / speed;
        let um = velocity_in(mid, averaged);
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
