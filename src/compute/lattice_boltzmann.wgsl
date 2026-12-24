// The three-dimensional gas on the GPU: the transcription of `src/fluid/gas_twin.rs`, function for
// function. Read that file's documentation for the scheme and its sources; the comments here say
// only what is the GPU's own.
//
// A step is two dispatches:
//   1. `step`: one thread a node. It pulls what its neighbours sent, closes its links into the
//      shape (Bouzidi), takes the open-end condition, collides, writes its populations to `f_out`
//      and its `[u, ρ]` to `fields`, and its workgroup sums the force of its links into `partial`.
//   2. `sum_force`: one workgroup sums `partial` and appends the step's
//      force to `history` (whose first entry counts them).
// The two population buffers swap each step (bind group a reads `f_a`, b reads `f_b`).
//
// Layout: populations shifted (`f_i − w_i`), structure of arrays, `f[i N + k]`; node `k` is
// `(z ny + y) nx + x`. `nodes[k]` is node `k`'s first link, with the top bit set for a solid
// node; `nodes[k + 1]` (masked) is one past its last. `boundary` holds the inflow of each row
// `(y, z)` at `z ny + y`, then the relaxation time of each column `x` at `ny nz + x` (in `.x`).

const WORKGROUP: u32 = 256u;
const Q: u32 = 19u;
const SOLID_BIT: u32 = 0x80000000u;
const NO_NODE: u32 = 0xffffffffu;
const SIDE_PERIODIC: u32 = 1u;
const SIDE_OPEN: u32 = 2u;
const CS2: f32 = 0.33333334;

struct Params {
    // nx, ny, nz, N
    size: vec4<u32>,
    // ends, banks, lids, the dispatch's width in workgroups
    kinds: vec4<u32>,
    // Smagorinsky's constant, the outlet's density, unused, unused
    values: vec4<f32>,
}

struct Link {
    toward: u32,
    q: f32,
    next: u32,
    after: u32,
    // what a jet's face adds to what comes back; 0 on the shape
    blow: f32,
    // 1 if its force counts as the shape's, 0 on a jet's face and lip
    felt: f32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> f_in: array<f32>;
@group(0) @binding(2) var<storage, read_write> f_out: array<f32>;
@group(0) @binding(3) var<storage, read> nodes: array<u32>;
@group(0) @binding(4) var<storage, read> links: array<Link>;
@group(0) @binding(5) var<storage, read> boundary: array<vec4<f32>>;
@group(0) @binding(6) var<storage, read_write> fields: array<vec4<f32>>;
@group(0) @binding(7) var<storage, read_write> partial: array<vec4<f32>>;
@group(0) @binding(8) var<storage, read_write> history: array<vec4<f32>>;

// D3Q19, numbered as `fluid::lattice_boltzmann_3d` (Hecht & Harting's Eq. 3, rest first).
var<private> CX: array<i32, 19> = array<i32, 19>(0, 1, -1, 0, 0, 0, 0, 1, 1, 1, 1, -1, -1, -1, -1, 0, 0, 0, 0);
var<private> CY: array<i32, 19> = array<i32, 19>(0, 0, 0, 1, -1, 0, 0, 1, -1, 0, 0, 1, -1, 0, 0, 1, 1, -1, -1);
var<private> CZ: array<i32, 19> = array<i32, 19>(0, 0, 0, 0, 0, 1, -1, 0, 0, 1, -1, 0, 0, 1, -1, 1, -1, 1, -1);
var<private> OPP: array<u32, 19> = array<u32, 19>(0u, 2u, 1u, 4u, 3u, 6u, 5u, 12u, 11u, 14u, 13u, 8u, 7u, 10u, 9u, 18u, 17u, 16u, 15u);
var<private> W: array<f32, 19> = array<f32, 19>(
    0.33333334,
    0.055555556, 0.055555556, 0.055555556, 0.055555556, 0.055555556, 0.055555556,
    0.027777778, 0.027777778, 0.027777778, 0.027777778, 0.027777778, 0.027777778,
    0.027777778, 0.027777778, 0.027777778, 0.027777778, 0.027777778, 0.027777778,
);

var<workgroup> shared_force: array<vec4<f32>, WORKGROUP>;

// `at`, at most one node off `0..n`, brought onto it: wrapped if `periodic`; -1 when off it.
//
// No `%` here. With `((at % n) + n) % n`, on an RTX 4070 SUPER under Vulkan, the nodes at `x = 0`
// of a 48-node periodic box read zeros (a solid node's) from the rows a shape crossed at
// `x ≈ 15`, and at `z = 0` of a 24-node one from rows it crossed at `z ≈ 15`, where the twin
// reads `x = 47` and `z = 23`: as if `-1 % n` were taken unsigned (`2³² − 1` is `15` modulo both).
// A box with no shape cannot show it, every column alike
// (`the_gpu_s_force_on_a_tilted_wing_is_its_twin_s` does).
fn wrap(at: i32, n: i32, periodic: bool) -> i32 {
    if (at >= 0 && at < n) {
        return at;
    }
    if (periodic) {
        return select(at - n, at + n, at < 0);
    }
    return -1;
}

fn shifted_moments(f: ptr<function, array<f32, 19>>) -> vec4<f32> {
    var excess = 0.0;
    var momentum = vec3<f32>(0.0);
    for (var i = 0u; i < Q; i++) {
        let v = (*f)[i];
        excess += v;
        momentum += v * vec3<f32>(f32(CX[i]), f32(CY[i]), f32(CZ[i]));
    }
    return vec4<f32>(momentum, excess);
}

// The twin's `bounce_off_shape`.
fn bounce_off_shape(k: u32, f: ptr<function, array<f32, 19>>) -> vec3<f32> {
    let n = params.size.w;
    var force = vec3<f32>(0.0);
    let first = nodes[k] & ~SOLID_BIT;
    let last = nodes[k + 1u] & ~SOLID_BIT;
    for (var l = first; l < last; l++) {
        let link = links[l];
        let into = link.toward;
        let back = OPP[into];
        let q = link.q;
        let reached = f_in[into * n + k];
        var returned = reached;
        if (link.next != NO_NODE && link.after != NO_NODE && q < 0.5) {
            returned = q * (2.0 * q + 1.0) * reached
                + (1.0 + 2.0 * q) * (1.0 - 2.0 * q) * f_in[into * n + link.next]
                - q * (1.0 - 2.0 * q) * f_in[into * n + link.after];
        } else if (link.next != NO_NODE && q >= 0.5) {
            returned = reached / (q * (2.0 * q + 1.0)) + (2.0 * q - 1.0) / q * f_in[back * n + k]
                - (2.0 * q - 1.0) / (2.0 * q + 1.0) * f_in[back * n + link.next];
        }
        (*f)[back] = returned + link.blow;
        // Not on a jet's face or lip: its thrust is not the shape's drag.
        let exchanged = link.felt * (reached + returned);
        force += exchanged * vec3<f32>(f32(CX[into]), f32(CY[into]), f32(CZ[into]));
    }
    return force;
}

// The twin's `open_end`: `velocity.w` is 1 for an inlet (hold `velocity.xyz`), else 0 (hold
// `density`).
fn open_end(f: ptr<function, array<f32, 19>>, inward: i32, velocity: vec4<f32>, density: f32) {
    var across = 0.0;
    var leaving = 0.0;
    var sideways = vec2<f32>(0.0);
    for (var i = 0u; i < Q; i++) {
        let v = (*f)[i];
        if (CX[i] == 0) {
            across += v;
            sideways += v * vec2<f32>(f32(CY[i]), f32(CZ[i]));
        } else if (CX[i] == -inward) {
            leaving += v;
        }
    }
    let s = f32(inward);
    let known = across + 2.0 * leaving;
    var rho = density;
    var u = vec3<f32>(0.0);
    if (velocity.w > 0.5) {
        u = velocity.xyz;
        rho = 1.0 + (known + s * u.x) / (1.0 - s * u.x);
    } else {
        u = vec3<f32>(s * (density - 1.0 - known) / density, 0.0, 0.0);
    }
    let nn = vec2<f32>(0.5 * sideways.x - rho * u.y / 3.0, 0.5 * sideways.y - rho * u.z / 3.0);
    for (var i = 0u; i < Q; i++) {
        if (CX[i] != inward) {
            continue;
        }
        let cy = f32(CY[i]);
        let cz = f32(CZ[i]);
        let cu = f32(CX[i]) * u.x + cy * u.y + cz * u.z;
        var share = rho / 6.0;
        if (cy == 0.0 && cz == 0.0) {
            share = rho / 3.0;
        }
        (*f)[i] = (*f)[OPP[i]] + share * cu - (cy * nn.x + cz * nn.y);
    }
}

// The twin's `collide`: writes the outgoing populations of node `k` and returns `[u, ρ]`.
fn collide(k: u32, f: ptr<function, array<f32, 19>>, tau0: f32, smagorinsky: f32) -> vec4<f32> {
    let n = params.size.w;
    let moments = shifted_moments(f);
    let excess = moments.w;
    let rho = 1.0 + excess;
    let u = moments.xyz / rho;
    var diag = vec3<f32>(0.0); // xx, yy, zz
    var off = vec3<f32>(0.0); // xy, xz, yz
    for (var i = 0u; i < Q; i++) {
        let v = (*f)[i];
        let c = vec3<f32>(f32(CX[i]), f32(CY[i]), f32(CZ[i]));
        diag += v * c * c;
        off += v * vec3<f32>(c.x * c.y, c.x * c.z, c.y * c.z);
    }
    let neq_diag = diag - vec3<f32>(excess * CS2) - rho * u * u;
    let neq_off = off - rho * vec3<f32>(u.x * u.y, u.x * u.z, u.y * u.z);
    var tau = tau0;
    if (smagorinsky != 0.0) {
        let qq = dot(neq_diag, neq_diag) + 2.0 * dot(neq_off, neq_off);
        tau = 0.5 * (tau0 + sqrt(tau0 * tau0 + 18.0 * smagorinsky * sqrt(qq) / rho));
    }
    let keep = 4.5 * (1.0 - 1.0 / tau);
    let usq = 1.5 * dot(u, u);
    for (var i = 0u; i < Q; i++) {
        let c = vec3<f32>(f32(CX[i]), f32(CY[i]), f32(CZ[i]));
        let cu = dot(c, u);
        let q_pi = dot(c * c - vec3<f32>(CS2), neq_diag)
            + 2.0 * (c.x * c.y * neq_off.x + c.x * c.z * neq_off.y + c.y * c.z * neq_off.z);
        f_out[i * n + k] = W[i] * (rho * (3.0 * cu + 4.5 * cu * cu - usq) + excess + keep * q_pi);
    }
    return vec4<f32>(u, rho);
}

// The twin's `update_node`: node `k`'s step; returns the force of its links.
fn update_node(k: u32) -> vec3<f32> {
    let n = params.size.w;
    if ((nodes[k] & SOLID_BIT) != 0u) {
        for (var i = 0u; i < Q; i++) {
            f_out[i * n + k] = 0.0;
        }
        fields[k] = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        return vec3<f32>(0.0);
    }
    let nx = i32(params.size.x);
    let ny = i32(params.size.y);
    let nz = i32(params.size.z);
    let x = i32(k % params.size.x);
    let y = i32((k / params.size.x) % params.size.y);
    let z = i32(k / (params.size.x * params.size.y));
    let open = params.kinds.x == SIDE_OPEN;
    var f: array<f32, 19>;
    for (var i = 0u; i < Q; i++) {
        let sx = wrap(x - CX[i], nx, params.kinds.x == SIDE_PERIODIC);
        let sy = wrap(y - CY[i], ny, params.kinds.y == SIDE_PERIODIC);
        let sz = wrap(z - CZ[i], nz, params.kinds.z == SIDE_PERIODIC);
        if (sx >= 0 && sy >= 0 && sz >= 0) {
            f[i] = f_in[i * n + u32((sz * ny + sy) * nx + sx)];
        } else if (sx < 0 && sy >= 0 && sz >= 0 && open) {
            f[i] = f_in[i * n + k];
        } else {
            f[i] = f_in[OPP[i] * n + k];
        }
    }
    let force = bounce_off_shape(k, &f);
    if (open) {
        if (x == 0) {
            let u = boundary[u32(z * ny + y)];
            open_end(&f, 1, vec4<f32>(u.xyz, 1.0), 0.0);
        } else if (x == nx - 1) {
            open_end(&f, -1, vec4<f32>(0.0), params.values.y);
        }
    }
    let tau0 = boundary[u32(ny * nz + x)].x;
    fields[k] = collide(k, &f, tau0, params.values.x);
    return force;
}

// Sums `shared_force` over the workgroup into its first entry. Every thread must call it.
fn reduce(lid: u32) {
    for (var stride = WORKGROUP / 2u; stride > 0u; stride = stride / 2u) {
        workgroupBarrier();
        if (lid < stride) {
            shared_force[lid] += shared_force[lid + stride];
        }
    }
    workgroupBarrier();
}

@compute @workgroup_size(WORKGROUP)
fn step(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_index) lid: u32,
) {
    let index = group.y * params.kinds.w + group.x;
    let k = index * WORKGROUP + lid;
    var force = vec3<f32>(0.0);
    if (k < params.size.w) {
        force = update_node(k);
    }
    shared_force[lid] = vec4<f32>(force, 0.0);
    reduce(lid);
    if (lid == 0u && index * WORKGROUP < params.size.w) {
        partial[index] = shared_force[0];
    }
}

@compute @workgroup_size(WORKGROUP)
fn sum_force(@builtin(local_invocation_index) lid: u32) {
    let groups = (params.size.w + WORKGROUP - 1u) / WORKGROUP;
    var sum = vec4<f32>(0.0);
    for (var g = lid; g < groups; g += WORKGROUP) {
        sum += partial[g];
    }
    shared_force[lid] = sum;
    reduce(lid);
    if (lid == 0u) {
        let count = bitcast<u32>(history[0].x);
        history[1u + count] = shared_force[0];
        history[0].x = bitcast<f32>(count + 1u);
    }
}
