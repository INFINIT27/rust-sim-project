// The gas's coloured slice (`src/render/gas.rs`): a plane across the box at a row of nodes, each
// point coloured by the gas there, read from the solver's own fields (`[u, ρ]` a node).
//
// What it shows (`slice.look.y`):
//   0. the speed over the wind's, dark (still) through teal to white (half again the wind);
//   1. the pressure coefficient C_p = (p − p₀) / (½ ρ U²) = c_s² (ρ − 1) / (½ U²), blue below
//      the free stream's pressure, red above, dark at it;
//   2. the vorticity about the vertical, (∂v/∂x − ∂u/∂y) in winds per shape size, by central
//      differences between nodes: blue turning clockwise seen from above, red anticlockwise, dark
//      where it does not turn.
// Each between the four nodes round the point; the shape's nodes grey.

#import bevy_pbr::forward_io::VertexOutput

const SOLID_BIT: u32 = 0x80000000u;
const CS2: f32 = 0.33333334;
const SOLID: vec4<f32> = vec4<f32>(0.35, 0.35, 0.38, 0.95);
const OPACITY: f32 = 0.88;

struct SliceView {
    // nx, ny, nz, a node's spacing in metres
    grid: vec4<f32>,
    // the row, what it shows, the wind in nodes a step, the shape's size in nodes
    look: vec4<f32>,
}

@group(2) @binding(0) var<uniform> slice: SliceView;
@group(2) @binding(1) var<storage, read> fields: array<vec4<f32>>;
@group(2) @binding(2) var<storage, read> nodes: array<u32>;

fn index(x: i32, y: i32) -> u32 {
    let n = vec3<i32>(slice.grid.xyz);
    let cx = clamp(x, 0, n.x - 1);
    let cy = clamp(y, 0, n.y - 1);
    let z = clamp(i32(slice.look.x), 0, n.z - 1);
    return u32((z * n.y + cy) * n.x + cx);
}

fn solid(x: i32, y: i32) -> bool {
    return (nodes[index(x, y)] & SOLID_BIT) != 0u;
}

fn value(x: i32, y: i32) -> f32 {
    let wind = slice.look.z;
    let here = fields[index(x, y)];
    let what = u32(slice.look.y);
    if (what == 0u) {
        return length(here.xyz) / wind;
    }
    if (what == 1u) {
        return CS2 * (here.w - 1.0) / (0.5 * wind * wind);
    }
    let dv_dx = 0.5 * (fields[index(x + 1, y)].y - fields[index(x - 1, y)].y);
    let du_dy = 0.5 * (fields[index(x, y + 1)].x - fields[index(x, y - 1)].x);
    return (dv_dx - du_dy) * slice.look.w / wind;
}

fn diverging(t: f32) -> vec3<f32> {
    let s = clamp(t, -1.0, 1.0);
    // Dark at nothing, so the white smoke reads over it, brightening either way.
    let blue = vec3<f32>(0.20, 0.50, 1.00);
    let red = vec3<f32>(1.00, 0.32, 0.18);
    let dark = vec3<f32>(0.07, 0.08, 0.11);
    if (s < 0.0) {
        return mix(dark, blue, -s);
    }
    return mix(dark, red, s);
}

fn sequential(t: f32) -> vec3<f32> {
    let s = clamp(t, 0.0, 1.0);
    let a = vec3<f32>(0.03, 0.05, 0.20);
    let b = vec3<f32>(0.05, 0.45, 0.55);
    let c = vec3<f32>(0.95, 0.85, 0.35);
    let d = vec3<f32>(1.0, 1.0, 1.0);
    if (s < 0.4) {
        return mix(a, b, s / 0.4);
    }
    if (s < 0.75) {
        return mix(b, c, (s - 0.4) / 0.35);
    }
    return mix(c, d, (s - 0.75) / 0.25);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let h = slice.grid.w;
    let n = slice.grid.xyz;
    // The world point in nodes: x = X/h + nx/2 − ½, y = −Z/h + ny/2 − ½ (`GridView::world`).
    let p = vec2<f32>(
        in.world_position.x / h + 0.5 * n.x - 0.5,
        -in.world_position.z / h + 0.5 * n.y - 0.5,
    );
    let base = floor(p);
    let t = p - base;
    let b = vec2<i32>(base);
    let nearest = vec2<i32>(round(p));
    if (solid(nearest.x, nearest.y)) {
        return SOLID;
    }
    var v = 0.0;
    var weight = 0.0;
    for (var corner = 0u; corner < 4u; corner++) {
        let o = vec2<i32>(i32(corner & 1u), i32(corner >> 1u));
        let w = mix(1.0 - t, t, vec2<f32>(o));
        let at = b + o;
        // The shape's nodes take no part: the gas's own values meet its surface.
        if (!solid(at.x, at.y)) {
            v += w.x * w.y * value(at.x, at.y);
            weight += w.x * w.y;
        }
    }
    v /= max(weight, 1e-6);
    let what = u32(slice.look.y);
    var colour: vec3<f32>;
    if (what == 0u) {
        colour = sequential(v / 1.5);
    } else if (what == 1u) {
        // C_p runs from 1 at a stagnation point to about −2 on the shoulders.
        colour = diverging(select(v / 2.0, v, v > 0.0));
    } else {
        colour = diverging(v / 4.0);
    }
    return vec4<f32>(colour, OPACITY);
}
