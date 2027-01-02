// The real sky behind the black hole, the binary and the wormhole: NASA's Milky Way map and the
// Hipparcos and Tycho-2 stars, seen over each pixel's footprint on the sky. Imported by the three
// ray-marching shaders by its path, `"shaders/sky.wgsl"`: Bevy waits for an import given so, but not
// for one given by a name, and a pipeline made before it is there stays broken.
//
// The Rust twin of this file is `src/render/sky.rs`, written function for function the same and
// tested there. Change the twin first, let its tests say whether the change is right, then make the
// same change here. `sky_tests::the_shader_mirrors_its_twin` checks this file's text for the twin's
// functions, lines and constants.
//
// Point stars follow DNGR (James, von Tunzelmann, Franklin & Thorne 2015, CQG 32 065001,
// App. A.3.1): a star of light F lights a pixel of footprint J with F G(J⁻¹ Δ) / |det J| (G a
// Gaussian truncated at REACH_SIGMAS and scaled to hold 1 within the cut), so its
// image holds F times its magnification and stays a pixel or two across. The map and the stars'
// glow are sampled over the same footprint.

struct Sky {
    // World axes to the near sky's ICRS ones.
    near: mat3x3<f32>,
    // World axes (the far side's own) to the far sky's.
    far: mat3x3<f32>,
    // x = the stars' flux scale, y = the sky's brightness.
    light: vec4<f32>,
    // x = the mode (0 off, 1 the generated stars, 2 the real sky), y = star cells along a face's
    // edge, z = where the far side's cell offsets start.
    setup: vec4<u32>,
}

@group(2) @binding(10) var<uniform> sky: Sky;
// The Milky Way: a cube map with mips.
@group(2) @binding(11) var milkyway: texture_cube<f32>;
@group(2) @binding(12) var cube_sampler: sampler;
// The stars' glow, near (layer 0) and far (layer 1).
@group(2) @binding(13) var starglow: texture_cube_array<f32>;
// The stars, near then far: xyz = the direction's bits, w = V (low 16 bits) and T (high 16).
@group(2) @binding(14) var stars: texture_2d<u32>;
// Each cell's first star, near cells then far ones; a cell's stars end where the next begins.
@group(2) @binding(15) var star_cells: texture_2d<u32>;

// Mirrors SKY_STAR_SIGMA_PX, SKY_STAR_REACH_SIGMAS, SKY_MAX_MAGNIFICATION and SKY_HANDOVER.
const SIGMA_PX: f32 = 0.6;
const REACH_SIGMAS: f32 = 3.0;
const MAX_MAGNIFICATION: f32 = 1000.0;
const HANDOVER_START: f32 = 0.5;
const HANDOVER_END: f32 = 1.0;
// Mirrors SKY_STAR_TEXTURE_WIDTH.
const TABLE_WIDTH: u32 = 4096u;
// Mirrors STAR_V_OFFSET, STAR_V_STEPS and STAR_TEMPERATURE_STEP_K (`sky::files::GpuStar`).
const V_OFFSET: f32 = 2.0;
const V_STEPS: f32 = 4096.0;
const TEMPERATURE_STEP_K: f32 = 10.0;
// Mirrors LUMINANCE (BT.709).
const LUMINANCE: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);
const TAU: f32 = 6.2831855;
const FRAC_PI_2: f32 = 1.5707964;
const FRAC_PI_4: f32 = 0.7853982;
const FRAC_1_SQRT_2: f32 = 0.70710677;

// What the sky shows: 0 nothing, 1 the generated stars, 2 the real sky.
fn sky_mode() -> u32 {
    return sky.setup.x;
}

struct Basis {
    across: vec3<f32>,
    upward: vec3<f32>,
}

// Mirrors `tangent_basis`.
fn tangent_basis(d: vec3<f32>) -> Basis {
    let helper = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(d.x) < 0.9);
    let across = normalize(cross(d, helper));
    return Basis(across, cross(d, across));
}

// Mirrors `jacobian`.
fn jacobian(d: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>) -> mat2x2<f32> {
    let b = tangent_basis(d);
    return mat2x2<f32>(
        vec2<f32>(dot(b.across, dx), dot(b.upward, dx)),
        vec2<f32>(dot(b.across, dy), dot(b.upward, dy)),
    );
}

// Mirrors `largest_stretch`.
fn largest_stretch(j: mat2x2<f32>) -> f32 {
    let frobenius = dot(j[0], j[0]) + dot(j[1], j[1]);
    let det = determinant(j);
    let root = sqrt(max(frobenius * frobenius - 4.0 * det * det, 0.0));
    return sqrt(0.5 * (frobenius + root));
}

// Mirrors `footprint_reach`.
fn footprint_reach(j: mat2x2<f32>) -> f32 {
    return REACH_SIGMAS * SIGMA_PX * largest_stretch(j);
}

// Mirrors `narrowest_cell_rad`.
fn narrowest_cell_rad(cells: u32) -> f32 {
    return FRAC_PI_2 / f32(cells) * FRAC_1_SQRT_2;
}

// Mirrors `glow_weight`.
fn glow_weight(reach: f32, cells: u32) -> f32 {
    let cell = narrowest_cell_rad(cells);
    return smoothstep(HANDOVER_START * cell, HANDOVER_END * cell, reach);
}

// Mirrors `kerr_ray::blackbody`.
fn star_blackbody(temperature: f32) -> vec3<f32> {
    let t = clamp(temperature, 1000.0, 40000.0) / 100.0;
    var red = 255.0;
    var green = 0.0;
    var blue = 255.0;
    if t <= 66.0 {
        green = 99.4708 * log(t) - 161.11957;
    } else {
        red = 329.69873 * pow(t - 60.0, -0.13320476);
        green = 288.12217 * pow(t - 60.0, -0.07551485);
    }
    if t < 66.0 {
        if t <= 19.0 {
            blue = 0.0;
        } else {
            blue = 138.51773 * log(t - 10.0) - 305.0448;
        }
    }
    let srgb = clamp(vec3<f32>(red, green, blue) / 255.0, vec3<f32>(0.0), vec3<f32>(1.0));
    let low = srgb / 12.92;
    let high = pow((srgb + 0.055) / 1.055, vec3<f32>(2.4));
    let linear = select(high, low, srgb <= vec3<f32>(0.04045));
    return linear / max(max(max(linear.x, linear.y), linear.z), 1.0e-12);
}

// Mirrors `sky::catalogue::star_colour`: the blackbody colour with a luminance of 1.
fn star_colour(temperature_k: f32) -> vec3<f32> {
    let c = star_blackbody(temperature_k);
    return c / max(dot(LUMINANCE, c), 1.0e-6);
}

// Mirrors `point_star_light`.
fn point_star_light(
    star: vec3<f32>,
    v: f32,
    temperature_k: f32,
    d: vec3<f32>,
    j: mat2x2<f32>,
    camera_area: f32,
    flux_scale: f32,
    lapse: f32,
) -> vec3<f32> {
    let b = tangent_basis(d);
    let offset = star - d;
    let delta = vec2<f32>(dot(b.across, offset), dot(b.upward, offset));
    let det = determinant(j);
    if abs(det) < 1.0e-30 {
        return vec3<f32>(0.0);
    }
    let inverse = mat2x2<f32>(vec2<f32>(j[1].y, -j[0].y), vec2<f32>(-j[1].x, j[0].x)) * (1.0 / det);
    let pixels = inverse * delta;
    let r2 = dot(pixels, pixels) / (SIGMA_PX * SIGMA_PX);
    if r2 > REACH_SIGMAS * REACH_SIGMAS || dot(star, d) <= 0.0 {
        return vec3<f32>(0.0);
    }
    let reach2 = REACH_SIGMAS * REACH_SIGMAS;
    let g = exp(-0.5 * r2) / (TAU * SIGMA_PX * SIGMA_PX * (1.0 - exp(-0.5 * reach2)));
    let area = max(abs(det), camera_area / MAX_MAGNIFICATION);
    var blueshift = 1.0;
    if lapse > 0.0 {
        blueshift = 1.0 / lapse;
    }
    let flux = flux_scale * pow(10.0, -0.4 * v);
    return star_colour(temperature_k * blueshift) * (flux * g / area);
}

// Mirrors `sky::cube`'s `face_axes`: x = the face, then (s_c, t_c, |r_c|).
fn face_axes(d: vec3<f32>) -> vec4<f32> {
    let a = abs(d);
    if a.x >= a.y && a.x >= a.z {
        if d.x >= 0.0 {
            return vec4<f32>(0.0, -d.z, -d.y, a.x);
        }
        return vec4<f32>(1.0, d.z, -d.y, a.x);
    }
    if a.y >= a.z {
        if d.y >= 0.0 {
            return vec4<f32>(2.0, d.x, d.z, a.y);
        }
        return vec4<f32>(3.0, d.x, -d.z, a.y);
    }
    if d.z >= 0.0 {
        return vec4<f32>(4.0, d.x, -d.y, a.z);
    }
    return vec4<f32>(5.0, -d.x, -d.y, a.z);
}

// Mirrors the `index` closure in `sky::cube::cell_of`: the row or column, even in angle.
fn cell_index(x: f32, rc: f32, cells: u32) -> u32 {
    let a = atan(x / rc) / FRAC_PI_4;
    return min(u32(max((a + 1.0) * 0.5 * f32(cells), 0.0)), cells - 1u);
}

// Mirrors `sky::cube::cell_of`.
fn cell_of(d: vec3<f32>, cells: u32) -> u32 {
    let f = face_axes(d);
    return u32(f.x) * cells * cells + cell_index(f.z, f.w, cells) * cells + cell_index(f.y, f.w, cells);
}

fn table_at(i: u32) -> vec2<i32> {
    return vec2<i32>(i32(i % TABLE_WIDTH), i32(i / TABLE_WIDTH));
}

// Mirrors `point_stars` (with `cells_round` inline): the stars of the cells round d, each cell
// once. `far` reads the far side's cells.
fn point_stars(d: vec3<f32>, j: mat2x2<f32>, camera_area: f32, lapse: f32, far: bool) -> vec3<f32> {
    let cells = sky.setup.y;
    let start = select(0u, sky.setup.z, far);
    let reach = footprint_reach(j);
    let b = tangent_basis(d);
    var seen: array<u32, 9>;
    var count = 0u;
    var total = vec3<f32>(0.0);
    for (var i = 0; i < 3; i = i + 1) {
        for (var k = 0; k < 3; k = k + 1) {
            let probe = normalize(d + reach * (f32(i - 1) * b.across + f32(k - 1) * b.upward));
            let cell = cell_of(probe, cells);
            var known = false;
            for (var m = 0u; m < count; m = m + 1u) {
                if seen[m] == cell {
                    known = true;
                }
            }
            if known {
                continue;
            }
            seen[count] = cell;
            count = count + 1u;
            let first = textureLoad(star_cells, table_at(start + cell), 0).x;
            let last = textureLoad(star_cells, table_at(start + cell + 1u), 0).x;
            for (var s = first; s < last; s = s + 1u) {
                let texel = textureLoad(stars, table_at(s), 0);
                let star = bitcast<vec3<f32>>(texel.xyz);
                let v = f32(texel.w & 0xffffu) / V_STEPS - V_OFFSET;
                let t = f32(texel.w >> 16u) * TEMPERATURE_STEP_K;
                total = total + point_star_light(star, v, t, d, j, camera_area, sky.light.x, lapse);
            }
        }
    }
    return total;
}

// The real sky seen in world direction `world_d`, with the pixel's footprint `world_dx`,
// `world_dy` (how the direction changes one pixel across and down), by a camera whose own pixel
// is `camera_area` steradians, through `lapse`; `far` is the wormhole's far side. The Milky Way,
// then the stars: as points while the footprint is small against the cells, their glow as it
// grows.
fn real_sky(
    world_d: vec3<f32>,
    world_dx: vec3<f32>,
    world_dy: vec3<f32>,
    camera_area: f32,
    lapse: f32,
    far: bool,
) -> vec3<f32> {
    var m = sky.near;
    var layer = 0u;
    if far {
        m = sky.far;
        layer = 1u;
    }
    let d = normalize(m * world_d);
    let dx = m * world_dx;
    let dy = m * world_dy;
    let map = textureSampleGrad(milkyway, cube_sampler, d, dx, dy).rgb;
    let j = jacobian(d, dx, dy);
    let w = glow_weight(footprint_reach(j), sky.setup.y);
    var starlight = vec3<f32>(0.0);
    if w > 0.0 {
        starlight = w * textureSampleGrad(starglow, cube_sampler, d, layer, dx, dy).rgb;
    }
    if w < 1.0 {
        starlight = starlight + (1.0 - w) * point_stars(d, j, camera_area, lapse, far);
    }
    return sky.light.y * (map + starlight);
}

struct Footprint {
    dx: vec3<f32>,
    dy: vec3<f32>,
    camera_area: f32,
}

// The footprint of the sky direction `seen` (world axes) from pixel to pixel, and the camera's
// own pixel's solid angle from `camera_direction`. Where a neighbour's light ended elsewhere
// (`kind` differs: the shadow, a body, the other side) the camera's own footprint stands in.
// Takes derivatives, so it must be called where every pixel of the quad reaches it.
fn footprint(seen: vec3<f32>, kind: f32, camera_direction: vec3<f32>) -> Footprint {
    let seen_dx = dpdx(seen);
    let seen_dy = dpdy(seen);
    let camera_dx = dpdx(camera_direction);
    let camera_dy = dpdy(camera_direction);
    let camera_area = length(cross(camera_dx, camera_dy));
    if fwidth(kind) > 0.0 {
        return Footprint(camera_dx, camera_dy, camera_area);
    }
    return Footprint(seen_dx, seen_dy, camera_area);
}
