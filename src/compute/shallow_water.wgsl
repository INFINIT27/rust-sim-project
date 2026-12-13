// The shallow-water solver on the GPU: a transcription of `src/fluid/twin.rs`, function for
// function, and held to it by `tst/compute/shallow_water_gpu_tests.rs`. The scheme, its sources and
// why each piece is as it is are in that file and in `src/fluid/shallow_water.rs`.
//
// An advance is:
//   `fastest_partial`  once: each workgroup's fastest wave in the cells as they are, into `partial`;
//   then for each step, two dispatches:
//     `plan_step`      one workgroup: the fastest over all, the step into `control`, and every
//                      tracer moved through the cells by that step;
//     `update_cells`   every cell a step on, from `cells_in` into `cells_out`, and each workgroup's
//                      fastest wave in what it wrote, into `partial`, for the next step's plan;
//   `stats_partial`    once at the end: each workgroup's share of the panel's figures, into `stats`.
// The two cell buffers swap each step, and an advance takes an even number of steps, so the water
// always ends where it began, in the buffer the renderer draws. A step planned at `0` (the time
// asked for is done) copies the cells through unchanged.

const WORKGROUP: u32 = 256u;
const DRY: f32 = 1e-6;
// The shallowest water the panel's fastest speed and highest Froude number count: thinner is a film
// at a wet edge. `fluid::constants::TWIN_FIGURE_DEPTH_M`.
const FIGURE: f32 = 0.01;
const COURANT: f32 = 0.5;

const WEST: u32 = 0u;
const EAST: u32 = 1u;
const SOUTH: u32 = 2u;
const NORTH: u32 = 3u;

const WALL: u32 = 0u;
const OUTFLOW: u32 = 1u;
const INFLOW: u32 = 2u;
const DEPTH: u32 = 3u;

struct Params {
    nx: u32,
    ny: u32,
    dx: f32,
    dy: f32,
    gravity: f32,
    manning: f32,
    groups: u32,
    tracers: u32,
    kind: vec4<u32>,
    discharge: vec4<f32>,
    depth: vec4<f32>,
    span_from: vec4<f32>,
    span_to: vec4<f32>,
}

struct Control {
    dt: f32,
    left: f32,
    elapsed: f32,
    steps: u32,
    last_dt: f32,
    pad0: f32,
    pad1: f32,
    pad2: f32,
}

struct Face {
    left: vec3<f32>,
    right: vec3<f32>,
}

// `[x, y, u, v]` and `[age, surface, alive, 0]`.
struct Tracer {
    motion: vec4<f32>,
    state: vec4<f32>,
}

@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var<storage, read> cells_in: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> cells_out: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> partial: array<f32>;
@group(0) @binding(4) var<storage, read_write> control: Control;
@group(0) @binding(5) var<storage, read_write> tracers: array<Tracer>;
@group(0) @binding(6) var<storage, read_write> stats: array<vec4<f32>>;

var<workgroup> shared_max: array<f32, WORKGROUP>;
var<workgroup> shared_stats: array<vec4<f32>, WORKGROUP>;
var<workgroup> shared_dt: f32;

fn velocity(h: f32, q: f32) -> f32 {
    if (h > DRY) {
        return q / h;
    }
    return 0.0;
}

fn hll(g: f32, hl: f32, ul: f32, vl: f32, hr: f32, ur: f32, vr: f32) -> vec3<f32> {
    let cl = sqrt(g * hl);
    let cr = sqrt(g * hr);
    let c1 = min(ul - cl, ur - cr);
    let c2 = max(ul + cl, ur + cr);
    let fl = vec2<f32>(hl * ul, hl * ul * ul + 0.5 * g * hl * hl);
    let fr = vec2<f32>(hr * ur, hr * ur * ur + 0.5 * g * hr * hr);
    var f = vec2<f32>(0.0, 0.0);
    if (c1 >= 0.0) {
        f = fl;
    } else if (c2 <= 0.0) {
        f = fr;
    } else if (c2 - c1 > 0.0) {
        let span = c2 - c1;
        f.x = (c2 * fl.x - c1 * fr.x) / span + c1 * c2 / span * (hr - hl);
        f.y = (c2 * fl.y - c1 * fr.y) / span + c1 * c2 / span * (hr * ur - hl * ul);
    }
    var carried = vr;
    if (ul + ur > 0.0) {
        carried = vl;
    }
    return vec3<f32>(f.x, f.y, carried * f.x);
}

fn face_flux(g: f32, left: vec4<f32>, right: vec4<f32>) -> Face {
    let unl = velocity(left.x, left.y);
    let utl = velocity(left.x, left.z);
    let unr = velocity(right.x, right.y);
    let utr = velocity(right.x, right.z);
    let top = max(left.w, right.w);
    let hl = max(left.x + left.w - top, 0.0);
    let hr = max(right.x + right.w - top, 0.0);
    let flux = hll(g, hl, unl, utl, hr, unr, utr);
    let correction_left = 0.5 * g * (left.x * left.x - hl * hl);
    let correction_right = 0.5 * g * (right.x * right.x - hr * hr);
    return Face(
        vec3<f32>(flux.x, flux.y + correction_left, flux.z),
        vec3<f32>(flux.x, flux.y + correction_right, flux.z),
    );
}

fn side_kind(side: u32, along: f32) -> u32 {
    let kind = p.kind[side];
    if (kind == INFLOW && !(along >= p.span_from[side] && along < p.span_to[side])) {
        return WALL;
    }
    return kind;
}

fn along_x_side(j: i32) -> f32 {
    return (f32(j) + 0.5) * p.dy;
}

fn along_y_side(i: i32) -> f32 {
    return (f32(i) + 0.5) * p.dx;
}

fn inward_of(side: u32) -> f32 {
    if (side == WEST || side == SOUTH) {
        return 1.0;
    }
    return -1.0;
}

fn ghost(side: u32, inside: vec4<f32>, along: f32) -> vec4<f32> {
    let along_x = side == WEST || side == EAST;
    let inward = inward_of(side);
    var normal = inside.z;
    var tangent = inside.y;
    if (along_x) {
        normal = inside.y;
        tangent = inside.z;
    }
    var h = inside.x;
    var n = normal;
    var t = tangent;
    let kind = side_kind(side, along);
    if (kind == WALL || (kind == OUTFLOW && inward * normal > 0.0)) {
        n = -normal;
    } else if (kind == INFLOW) {
        if (p.depth[side] >= 0.0) {
            h = p.depth[side];
        }
        n = inward * p.discharge[side];
        t = 0.0;
    } else if (kind == DEPTH) {
        h = p.depth[side];
        n = h * velocity(inside.x, normal);
        t = h * velocity(inside.x, tangent);
    }
    if (along_x) {
        return vec4<f32>(h, n, t, inside.w);
    }
    return vec4<f32>(h, t, n, inside.w);
}

fn inflow(side: u32, inside: vec4<f32>) -> vec3<f32> {
    let inward = inward_of(side);
    var h = inside.x;
    if (p.depth[side] >= 0.0) {
        h = p.depth[side];
    }
    let q = inward * p.discharge[side];
    if (h <= DRY) {
        return vec3<f32>(q, 0.0, 0.0);
    }
    return vec3<f32>(q, q * q / h + 0.5 * p.gravity * h * h, 0.0);
}

fn at(i: i32, j: i32) -> vec4<f32> {
    return cells_in[u32(j * i32(p.nx) + i)];
}

fn cell(i: i32, j: i32) -> vec4<f32> {
    let nx = i32(p.nx);
    let ny = i32(p.ny);
    if (i < 0) {
        return ghost(WEST, at(0, j), along_x_side(j));
    }
    if (i >= nx) {
        return ghost(EAST, at(nx - 1, j), along_x_side(j));
    }
    if (j < 0) {
        return ghost(SOUTH, at(i, 0), along_y_side(i));
    }
    if (j >= ny) {
        return ghost(NORTH, at(i, ny - 1), along_y_side(i));
    }
    return at(i, j);
}

fn x_face(i: i32, j: i32) -> Face {
    let nx = i32(p.nx);
    let along = along_x_side(j);
    if (i == 0 && side_kind(WEST, along) == INFLOW) {
        let f = inflow(WEST, cell(0, j));
        return Face(f, f);
    }
    if (i == nx && side_kind(EAST, along) == INFLOW) {
        let f = inflow(EAST, cell(nx - 1, j));
        return Face(f, f);
    }
    let l = cell(i - 1, j);
    let r = cell(i, j);
    return face_flux(p.gravity, l, r);
}

fn y_face(i: i32, j: i32) -> Face {
    let ny = i32(p.ny);
    let along = along_y_side(i);
    var face: Face;
    if (j == 0 && side_kind(SOUTH, along) == INFLOW) {
        let f = inflow(SOUTH, cell(i, 0));
        face = Face(f, f);
    } else if (j == ny && side_kind(NORTH, along) == INFLOW) {
        let f = inflow(NORTH, cell(i, ny - 1));
        face = Face(f, f);
    } else {
        let b = cell(i, j - 1);
        let t = cell(i, j);
        face = face_flux(p.gravity, b.xzyw, t.xzyw);
    }
    face.left = face.left.xzy;
    face.right = face.right.xzy;
    return face;
}

fn update(k: u32, dt: f32) -> vec4<f32> {
    let c = cells_in[k];
    if (dt <= 0.0) {
        return c;
    }
    let i = i32(k % p.nx);
    let j = i32(k / p.nx);
    let sx = dt / p.dx;
    let sy = dt / p.dy;
    let west = x_face(i, j).right;
    let east = x_face(i + 1, j).left;
    let south = y_face(i, j).right;
    let north = y_face(i, j + 1).left;
    var change = vec3<f32>(0.0, 0.0, 0.0);
    change += sx * west;
    change += -sx * east;
    change += sy * south;
    change += -sy * north;
    let h0 = c.x;
    let h = max(h0 + change.x, 0.0);
    var qx = c.y + change.y;
    var qy = c.z + change.z;
    if (h <= DRY) {
        qx = 0.0;
        qy = 0.0;
    } else if (p.manning > 0.0 && h0 > DRY) {
        let q0 = sqrt(c.y * c.y + c.z * c.z);
        let factor = 1.0 + p.gravity * p.manning * p.manning * dt * q0 / (h0 * pow(h, 4.0 / 3.0));
        qx /= factor;
        qy /= factor;
    }
    return vec4<f32>(h, qx, qy, c.w);
}

fn speed(c: vec4<f32>) -> f32 {
    let u = abs(velocity(c.x, c.y));
    let v = abs(velocity(c.x, c.z));
    return max(u, v) + sqrt(p.gravity * c.x);
}

fn plan(fastest: f32, remaining: f32) -> f32 {
    if (remaining <= 0.0) {
        return 0.0;
    }
    let size = min(p.dx, p.dy);
    var stable = COURANT * size;
    if (fastest > 0.0) {
        stable = COURANT * min(size, size / fastest);
    }
    return min(stable, remaining);
}

// The index of the cell under `(x, y)`, or `-1` off the grid.
fn cell_under(x: f32, y: f32) -> i32 {
    let ci = floor(x / p.dx);
    let cj = floor(y / p.dy);
    if (ci < 0.0 || cj < 0.0 || ci >= f32(p.nx) || cj >= f32(p.ny)) {
        return -1;
    }
    return i32(cj) * i32(p.nx) + i32(ci);
}

fn cell_velocity(i: i32, j: i32) -> vec2<f32> {
    let c = at(i, j);
    return vec2<f32>(velocity(c.x, c.y), velocity(c.x, c.z));
}

// The velocity at `(x, y)` in `.xy`, and in `.z` `1` where there is one, `0` where the twin's is
// `None`.
fn velocity_at(x: f32, y: f32) -> vec3<f32> {
    let under = cell_under(x, y);
    if (under < 0) {
        return vec3<f32>(0.0, 0.0, 0.0);
    }
    if (cells_in[u32(under)].x <= DRY) {
        return vec3<f32>(0.0, 0.0, 0.0);
    }
    let nx = i32(p.nx);
    let ny = i32(p.ny);
    let fx = clamp(x / p.dx - 0.5, 0.0, f32(nx - 1));
    let fy = clamp(y / p.dy - 0.5, 0.0, f32(ny - 1));
    let i0 = i32(floor(fx));
    let j0 = i32(floor(fy));
    let i1 = min(i0 + 1, nx - 1);
    let j1 = min(j0 + 1, ny - 1);
    let tx = fx - f32(i0);
    let ty = fy - f32(j0);
    let low = mix(cell_velocity(i0, j0), cell_velocity(i1, j0), tx);
    let high = mix(cell_velocity(i0, j1), cell_velocity(i1, j1), tx);
    return vec3<f32>(mix(low, high, ty), 1.0);
}

fn advect_tracer(tracer: Tracer, dt: f32) -> Tracer {
    if (tracer.state.z <= 0.5 || dt <= 0.0) {
        return tracer;
    }
    var out = tracer;
    out.state.x = tracer.state.x + dt;
    let x = tracer.motion.x;
    let y = tracer.motion.y;
    let first = velocity_at(x, y);
    if (first.z <= 0.5) {
        out.state.z = 0.0;
        return out;
    }
    let mx = x + 0.5 * dt * first.x;
    let my = y + 0.5 * dt * first.y;
    let middle = velocity_at(mx, my);
    if (middle.z <= 0.5) {
        out.state.z = 0.0;
        return out;
    }
    let nx = x + dt * middle.x;
    let ny = y + dt * middle.y;
    let under = cell_under(nx, ny);
    if (under < 0) {
        out.state.z = 0.0;
        return out;
    }
    out.motion = vec4<f32>(nx, ny, middle.x, middle.y);
    let c = cells_in[u32(under)];
    out.state.y = c.x + c.w;
    return out;
}

fn cell_stats(k: u32, c: vec4<f32>) -> vec4<f32> {
    let i = k % p.nx;
    var speed = 0.0;
    var froude = 0.0;
    if (c.x >= FIGURE) {
        let u = velocity(c.x, c.y);
        let v = velocity(c.x, c.z);
        speed = sqrt(u * u + v * v);
        froude = speed / sqrt(p.gravity * c.x);
    }
    var outflow = 0.0;
    if (i == p.nx - 1u) {
        outflow = c.y * p.dy;
    }
    return vec4<f32>(c.x, outflow, speed, froude);
}

fn combine(a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(a.x + b.x, a.y + b.y, max(a.z, b.z), max(a.w, b.w));
}

// The largest value in `shared_max`, left in its first entry.
fn reduce_max(local: u32) {
    workgroupBarrier();
    var width = WORKGROUP / 2u;
    loop {
        if (width == 0u) {
            break;
        }
        if (local < width) {
            shared_max[local] = max(shared_max[local], shared_max[local + width]);
        }
        workgroupBarrier();
        width = width / 2u;
    }
}

@compute @workgroup_size(256)
fn fastest_partial(
    @builtin(global_invocation_id) global: vec3<u32>,
    @builtin(local_invocation_index) local: u32,
    @builtin(workgroup_id) group: vec3<u32>,
) {
    let k = global.x;
    var s = 0.0;
    if (k < p.nx * p.ny) {
        s = speed(cells_in[k]);
    }
    shared_max[local] = s;
    reduce_max(local);
    if (local == 0u) {
        partial[group.x] = shared_max[0];
    }
}

@compute @workgroup_size(256)
fn plan_step(@builtin(local_invocation_index) local: u32) {
    var most = 0.0;
    for (var g = local; g < p.groups; g += WORKGROUP) {
        most = max(most, partial[g]);
    }
    shared_max[local] = most;
    reduce_max(local);
    if (local == 0u) {
        let dt = plan(shared_max[0], control.left);
        control.dt = dt;
        if (dt > 0.0) {
            control.left -= dt;
            control.elapsed += dt;
            control.steps += 1u;
            control.last_dt = dt;
        }
        shared_dt = dt;
    }
    workgroupBarrier();
    let dt = shared_dt;
    for (var t = local; t < p.tracers; t += WORKGROUP) {
        tracers[t] = advect_tracer(tracers[t], dt);
    }
}

@compute @workgroup_size(256)
fn update_cells(
    @builtin(global_invocation_id) global: vec3<u32>,
    @builtin(local_invocation_index) local: u32,
    @builtin(workgroup_id) group: vec3<u32>,
) {
    let k = global.x;
    var s = 0.0;
    if (k < p.nx * p.ny) {
        let next = update(k, control.dt);
        cells_out[k] = next;
        s = speed(next);
    }
    shared_max[local] = s;
    reduce_max(local);
    if (local == 0u) {
        partial[group.x] = shared_max[0];
    }
}

@compute @workgroup_size(256)
fn stats_partial(
    @builtin(global_invocation_id) global: vec3<u32>,
    @builtin(local_invocation_index) local: u32,
    @builtin(workgroup_id) group: vec3<u32>,
) {
    let k = global.x;
    var share = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    if (k < p.nx * p.ny) {
        share = cell_stats(k, cells_in[k]);
    }
    shared_stats[local] = share;
    workgroupBarrier();
    var width = WORKGROUP / 2u;
    loop {
        if (width == 0u) {
            break;
        }
        if (local < width) {
            shared_stats[local] = combine(shared_stats[local], shared_stats[local + width]);
        }
        workgroupBarrier();
        width = width / 2u;
    }
    if (local == 0u) {
        stats[group.x] = shared_stats[0];
    }
}
