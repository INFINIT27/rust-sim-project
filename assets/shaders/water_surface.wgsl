// The water's surface, placed from the shallow-water solver's cells where they lie: the
// transcription of `src/render/water_surface.rs`, held to it by `tst/render/water_surface_tests.rs`.
//
// The mesh is a flat grid with a vertex per cell, row by row, so a vertex's index is its cell's.
// This shader moves each vertex to the water's surface (or just under the bed where dry), takes its
// normal from its neighbours, and colours it by Froude number, white and opaque where its surface
// is steep enough to be falling; Bevy's PBR fragment lights it.

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_functions,
    view_transformations::position_world_to_clip,
}

const DRY: f32 = 1e-6;
const SINK: f32 = 0.05;
const FILM: f32 = 0.01;
const NO_LEVEL: f32 = 1e30;
const DEEP: vec3<f32> = vec3<f32>(0.02, 0.12, 0.30);
const QUICK: vec3<f32> = vec3<f32>(0.10, 0.38, 0.62);
const FOAM: vec3<f32> = vec3<f32>(0.90, 0.95, 1.0);
const ALPHA: f32 = 0.88;
const AERATE_FROM: f32 = 0.15;
const AERATE_TO: f32 = 0.4;
const AERATED_ALPHA: f32 = 0.97;

struct SurfaceGrid {
    nx: u32,
    ny: u32,
    dx: f32,
    dy: f32,
    gravity: f32,
    clear: f32,
}

@group(2) @binding(100) var<uniform> grid: SurfaceGrid;
@group(2) @binding(101) var<storage, read> cells: array<vec4<f32>>;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @builtin(vertex_index) index: u32,
    @location(0) position: vec3<f32>,
};

fn water_colour(froude: f32, upright: f32) -> vec4<f32> {
    let f = max(froude, 0.0);
    var rgb = mix(DEEP, QUICK, f);
    if (f >= 1.0) {
        rgb = mix(QUICK, FOAM, min(f - 1.0, 1.0));
    }
    let aerated = smoothstep(AERATE_FROM, AERATE_TO, 1.0 - upright);
    return vec4<f32>(mix(rgb, FOAM, aerated), mix(ALPHA, AERATED_ALPHA, aerated));
}

fn world(x: f32, y: f32, z: f32, length: f32, width: f32) -> vec3<f32> {
    return vec3<f32>(x - 0.5 * length, z, 0.5 * width - y);
}

fn surface_point(i_in: i32, j_in: i32) -> vec3<f32> {
    let nx = i32(grid.nx);
    let ny = i32(grid.ny);
    let i = clamp(i_in, 0, nx - 1);
    let j = clamp(j_in, 0, ny - 1);
    let length = f32(grid.nx) * grid.dx;
    let width = f32(grid.ny) * grid.dy;
    var x = (f32(i) + 0.5) * grid.dx;
    var y = (f32(j) + 0.5) * grid.dy;
    if (i == 0) {
        x = 0.0;
    }
    if (i == nx - 1) {
        x = length;
    }
    if (j == 0) {
        y = 0.0;
    }
    if (j == ny - 1) {
        y = width;
    }
    let c = cells[u32(j * nx + i)];
    var z = c.w - SINK;
    if (c.x > FILM) {
        z = c.x + c.w;
    } else {
        let level = wet_level(i, j);
        if (level > -NO_LEVEL) {
            z = min(z, level);
        }
    }
    return world(x, y, z, length, width);
}

fn wet_level(i: i32, j: i32) -> f32 {
    let nx = i32(grid.nx);
    let ny = i32(grid.ny);
    var level = -NO_LEVEL;
    var steps = array<vec2<i32>, 8>(
        vec2<i32>(1, 0), vec2<i32>(-1, 0), vec2<i32>(0, 1), vec2<i32>(0, -1),
        vec2<i32>(1, 1), vec2<i32>(-1, 1), vec2<i32>(1, -1), vec2<i32>(-1, -1),
    );
    for (var k = 0; k < 8; k++) {
        let a = clamp(i + steps[k].x, 0, nx - 1);
        let b = clamp(j + steps[k].y, 0, ny - 1);
        let c = cells[u32(b * nx + a)];
        if (c.x > FILM) {
            level = max(level, c.x + c.w);
        }
    }
    return level;
}

fn surface_normal(i: i32, j: i32) -> vec3<f32> {
    let nx = i32(grid.nx);
    let ny = i32(grid.ny);
    let east = surface_point(min(i + 1, nx - 1), j);
    let west = surface_point(max(i - 1, 0), j);
    let north = surface_point(i, min(j + 1, ny - 1));
    let south = surface_point(i, max(j - 1, 0));
    let along = east - west;
    let across = north - south;
    var n = cross(along, across);
    let size = length(n);
    if (size <= 0.0) {
        return vec3<f32>(0.0, 1.0, 0.0);
    }
    n = n / size;
    if (n.y < 0.0) {
        n = -n;
    }
    return n;
}

fn surface_colour(i: i32, j: i32, normal: vec3<f32>) -> vec4<f32> {
    let c = cells[u32(j * i32(grid.nx) + i)];
    var froude = 0.0;
    if (c.x > DRY) {
        let u = c.y / c.x;
        let v = c.z / c.x;
        froude = sqrt(u * u + v * v) / sqrt(grid.gravity * c.x);
    }
    var colour = water_colour(froude, normal.y);
    if (grid.clear > 0.0) {
        let white = clamp((colour.r - QUICK.r) / (FOAM.r - QUICK.r), 0.0, 1.0);
        colour.a *= 1.0 - exp(-max(c.x, 0.0) / grid.clear) * (1.0 - white);
    }
    return colour;
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    let i = i32(vertex.index % grid.nx);
    let j = i32(vertex.index / grid.nx);
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    let local = surface_point(i, j);
    let normal = surface_normal(i, j);
    var out: VertexOutput;
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(local, 1.0),
    );
    out.position = position_world_to_clip(out.world_position.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(
        normal,
        vertex.instance_index,
    );
#ifdef VERTEX_COLORS
    out.color = surface_colour(i, j, normal);
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = vertex.instance_index;
#endif
#ifdef VISIBILITY_RANGE_DITHER
    out.visibility_range_dither = 0;
#endif
    return out;
}
