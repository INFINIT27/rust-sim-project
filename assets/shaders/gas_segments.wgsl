// The gas's smoke and flow lines (`src/render/gas.rs`), drawn from the segments the GPU writes
// (`src/compute/gas_tracers.wgsl`): a ribbon a segment, four vertices placed here from their
// index alone, facing the camera.
//
// Exhaust (`look.y` 2): from pale yellow through orange to grey as it slows from its nozzle's speed to
// the wind's. Speed, not heat: the solver's gas has one temperature.
// Smoke (`look.y` 0): white, its opacity the particle's (fading in as it leaves the rake and out at the end of its life). Lines (1):
// coloured by the gas's speed over the wind's, blue slow, white at the wind, amber fast.

#import bevy_pbr::{
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
}

struct SegmentView {
    // nx, ny, nz, a node's spacing in metres
    grid: vec4<f32>,
    // the ribbon's width in metres, smoke (0), lines (1) or exhaust (2)
    look: vec4<f32>,
    colour: vec4<f32>,
}

struct Segment {
    start: vec4<f32>,
    finish: vec4<f32>,
}

@group(2) @binding(0) var<uniform> look: SegmentView;
@group(2) @binding(1) var<storage, read> segments: array<Segment>;

struct Vertex {
    @builtin(vertex_index) index: u32,
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) colour: vec4<f32>,
    @location(1) across: f32,
}

// The lattice point `p` in the world, as `GridView::world` places it.
fn world(p: vec3<f32>) -> vec3<f32> {
    let g = look.grid;
    return vec3<f32>(
        (p.x + 0.5 - 0.5 * g.x) * g.w,
        (p.z + 0.5) * g.w,
        -(p.y + 0.5 - 0.5 * g.y) * g.w,
    );
}

fn speed_colour(r: f32) -> vec3<f32> {
    let slow = vec3<f32>(0.25, 0.45, 1.0);
    let wind = vec3<f32>(0.92, 0.95, 1.0);
    let fast = vec3<f32>(1.0, 0.65, 0.15);
    if (r < 1.0) {
        return mix(slow, wind, clamp(r, 0.0, 1.0));
    }
    return mix(wind, fast, clamp((r - 1.0) / 0.5, 0.0, 1.0));
}

// The exhaust's colour, `glow` from 0 (at the wind's speed) to 1 (its nozzle's).
fn exhaust_colour(glow: f32) -> vec3<f32> {
    let spent = vec3<f32>(0.30, 0.27, 0.26);
    let orange = vec3<f32>(1.0, 0.33, 0.06);
    let bright = vec3<f32>(1.0, 0.86, 0.55);
    if (glow < 0.4) {
        return mix(spent, orange, glow / 0.4);
    }
    return mix(orange, bright, (glow - 0.4) / 0.6);
}

@vertex
fn vertex(v: Vertex) -> Out {
    var out: Out;
    let s = segments[v.index / 4u];
    let corner = v.index % 4u;
    let a = world(s.start.xyz);
    let b = world(s.finish.xyz);
    let along = b - a;
    if (s.start.w <= 0.0 || dot(along, along) < 1e-24) {
        // Nothing to draw: all four corners at one point outside the view.
        out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    let at = select(a, b, (corner & 1u) == 1u);
    let side = select(-1.0, 1.0, (corner & 2u) == 2u);
    let eye = normalize(view.world_position - at);
    var across = cross(along, eye);
    if (dot(across, across) < 1e-24) {
        across = cross(along, vec3<f32>(0.0, 1.0, 0.0));
    }
    let point = at + side * 0.5 * look.look.x * normalize(across);
    out.clip = position_world_to_clip(point);
    var colour = look.colour.rgb;
    if (look.look.y >= 1.5) {
        colour *= exhaust_colour(s.finish.w);
    } else if (look.look.y >= 0.5) {
        colour *= speed_colour(s.finish.w);
    }
    out.colour = vec4<f32>(colour, look.colour.a * clamp(s.start.w, 0.0, 1.0));
    out.across = side;
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // Soft at the edges.
    let edge = 1.0 - in.across * in.across;
    return vec4<f32>(in.colour.rgb, in.colour.a * edge);
}
