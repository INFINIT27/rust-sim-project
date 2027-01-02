// The black hole with four dimensions or more, ray-marched: for each pixel, the light that reaches the
// camera is followed backwards to the body or the star it came from, or into the hole.
//
// The Rust twin of this file is `src/render/higher_hole_ray.rs`, and `higher_hole_sky.rs` for the stars,
// written function for function the same and tested against the exact paths. Change the twin first, then make the same change here.
// `higher_hole_view_tests::the_shader_mirrors_its_twin` checks this file's text for the twin's functions
// and constants, and that what it shares with `black_hole.wgsl` is the same text.
//
// Units: horizons, with the hole in the middle. Places have a fourth coordinate, along a hidden direction of
// space; our space is at `slide` along it.

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
}

struct HigherHole {
    // xyz = the camera's place, w = how gravity falls off, d - 3.
    camera: vec4<f32>,
    // x = step fraction, y = exposure, z = how far beside the hole's middle our space is.
    march: vec4<f32>,
    // x = most steps, y = 1 for the stars and the haze, z = how many bodies there are.
    limits: vec4<u32>,
    // What the bodies are within: x, y = the least and most distance out, z, w = and height.
    band: vec4<f32>,
    // Each body: xyz = its place, w = its radius.
    places: array<vec4<f32>, 24>,
    // rgb = its colour, w = its place along the hidden direction.
    colours: array<vec4<f32>, 24>,
}

@group(2) @binding(0) var<uniform> hole: HigherHole;

// Mirrors `HIGHER_HOLE_RAY_REACH`, `HIGHER_HOLE_MAX_BODIES` (and the arrays above), and the others of
// the same names.
const REACH: f32 = 300.0;
const MAX_BODIES: u32 = 24u;
const SLICE_FAR: f32 = 3.0;
const SLICE_MIDDLE: vec3<f32> = vec3<f32>(0.85, 0.85, 0.85);
const SLICE_OVER: vec3<f32> = vec3<f32>(1.5, 0.5, 0.05);
const SLICE_UNDER: vec3<f32> = vec3<f32>(0.1, 0.5, 2.0);
const BODY_GLOW: f32 = 0.35;
const BODY_EDGE: f32 = 0.25;
// Mirrors `HIGHER_HOLE_STAR_SHELLS` (how far off, cells across a side, the largest star).
const STARS_NEAR: vec3<f32> = vec3<f32>(600.0, 28.0, 1.3);
const STARS_MIDDLE: vec3<f32> = vec3<f32>(900.0, 44.0, 1.0);
const STARS_FAR: vec3<f32> = vec3<f32>(1400.0, 68.0, 1.0);
const STAR_CELL: f32 = 4.0;
const HAZE_ACROSS: f32 = 2.3;
const HAZE_ALONG: f32 = 1.2;
const HAZE_CLOUD: f32 = 0.85;
const HAZE_GLOW: f32 = 0.024;
// The very back of the view (reversed Z), so everything else in the scene is in front.
const SKY_DEPTH: f32 = 1.0e-12;

// Mirrors `depth`. The power is whole and small, and the base is over nought.
fn depth(r: f32) -> f32 {
    return pow(r, -hole.camera.w);
}

// Mirrors `bend`.
fn bend(place: vec4<f32>, spin: f32) -> vec4<f32> {
    let squared = dot(place, place);
    let x = depth(sqrt(squared));
    return -place * (0.5 * (hole.camera.w + 2.0) * x * spin / (squared * squared));
}

// Mirrors `sent`.
fn sent(camera: vec3<f32>, direction: vec3<f32>) -> vec3<f32> {
    let n = normalize(camera);
    let outward = dot(direction, n) * n;
    let here = dot(camera, camera);
    let squared = here + hole.march.z * hole.march.z;
    let x = depth(sqrt(squared));
    return outward + (direction - outward) * sqrt(1.0 + x / (1.0 - x) * here / squared);
}

// Mirrors `spin`.
fn spin_of(place: vec4<f32>, v: vec4<f32>) -> f32 {
    let across = place - v * (dot(place, v) / dot(v, v));
    return dot(across, across) * dot(v, v);
}

// Mirrors `body_glow`.
fn body_glow(facing: f32) -> f32 {
    return BODY_GLOW * (BODY_EDGE + (1.0 - BODY_EDGE) * facing);
}

// Mirrors `meets_ball`.
fn meets_ball(from_: vec4<f32>, to_: vec4<f32>, size: f32) -> f32 {
    let d = to_ - from_;
    let a = dot(d, d);
    let b = dot(from_, d);
    let c = dot(from_, from_) - size * size;
    let discriminant = b * b - a * c;
    if c < 0.0 || b >= 0.0 || discriminant < 0.0 {
        return 2.0;
    }
    let t = (-b - sqrt(discriminant)) / a;
    if t <= 1.0 {
        return t;
    }
    return 2.0;
}

struct RayEnd {
    // Where the light is as it leaves the hole behind, and which way it goes, for one that does.
    place: vec4<f32>,
    way: vec4<f32>,
    // 1 = the stars, 0 = no light, 2 = a body.
    kind: f32,
    body: u32,
    // How squarely the body's surface faces the light's way.
    facing: f32,
}

// Mirrors `march`.
fn march(camera: vec3<f32>, direction: vec3<f32>) -> RayEnd {
    var x = vec4<f32>(camera, hole.march.z);
    if length(x) <= 1.0 {
        return RayEnd(vec4<f32>(0.0), vec4<f32>(0.0), 0.0, 0u, 0.0);
    }
    let band = hole.band;
    var v = vec4<f32>(sent(camera, direction), 0.0);
    let spin = spin_of(x, v);
    var r = length(x);
    for (var steps = 0u; steps < hole.limits.x; steps = steps + 1u) {
        if r > REACH && dot(x, v) > 0.0 {
            return RayEnd(x, normalize(v), 1.0, 0u, 0.0);
        }
        let h = hole.march.x * r;
        let a = bend(x, spin);
        let b = bend(x + 0.5 * h * v, spin);
        let c = bend(x + 0.5 * h * v + 0.25 * h * h * a, spin);
        let d = bend(x + h * v + 0.5 * h * h * b, spin);
        let next = x + h * v + h * h / 6.0 * (a + b + c);
        v = v + h / 6.0 * (a + 2.0 * (b + c) + d);
        let r_next = length(next);
        let way = next - x;

        var nearest = 1.5;
        var hit = MAX_BODIES;
        if min(r, r_next) < band.y && max(r, r_next) > band.x
            && min(x.y, next.y) < band.w && max(x.y, next.y) > band.z {
            for (var i = 0u; i < hole.limits.z; i = i + 1u) {
                let body = hole.places[i];
                let place = vec4<f32>(body.xyz, hole.colours[i].w);
                let along = meets_ball(x - place, next - place, body.w);
                if along < nearest {
                    nearest = along;
                    hit = i;
                }
            }
        }
        if hit < MAX_BODIES {
            let body = hole.places[hit];
            let place = vec4<f32>(body.xyz, hole.colours[hit].w);
            let out = (x + nearest * way - place) / body.w;
            let facing = max(-dot(out, normalize(way)), 0.0);
            return RayEnd(vec4<f32>(0.0), vec4<f32>(0.0), 2.0, hit, facing);
        }
        if r_next <= 1.0 {
            return RayEnd(vec4<f32>(0.0), vec4<f32>(0.0), 0.0, 0u, 0.0);
        }
        x = next;
        r = r_next;
    }
    return RayEnd(vec4<f32>(0.0), vec4<f32>(0.0), 0.0, 0u, 0.0);
}

// Mirrors `star_spot`.
fn star_spot(place: vec4<f32>, way: vec4<f32>, distance_: f32) -> vec4<f32> {
    let a = dot(way.xyz, way.xyz);
    let b = dot(place.xyz, way.xyz);
    let discriminant = b * b - a * (dot(place.xyz, place.xyz) - distance_ * distance_);
    if a < 1.0e-6 || discriminant < 0.0 {
        return vec4<f32>(0.0);
    }
    let along = (sqrt(discriminant) - b) / a;
    if along < 0.0 {
        return vec4<f32>(0.0);
    }
    return place + along * way;
}

// Which of `HIGHER_HOLE_STAR_SHELLS`.
fn star_shell(shell: u32) -> vec3<f32> {
    return select(select(STARS_FAR, STARS_MIDDLE, shell == 1u), STARS_NEAR, shell == 0u);
}

// Mirrors `star_side`: xy = where, z = which side.
fn star_side(n: vec3<f32>) -> vec3<f32> {
    let a = abs(n);
    if a.x >= a.y && a.x >= a.z {
        return vec3<f32>(n.yz / a.x, select(0.0, 1.0, n.x < 0.0));
    }
    if a.y >= a.z {
        return vec3<f32>(n.xz / a.y, select(2.0, 3.0, n.y < 0.0));
    }
    return vec3<f32>(n.xy / a.z, select(4.0, 5.0, n.z < 0.0));
}

// Mirrors `star_way`.
fn star_way(side: u32, at: vec2<f32>) -> vec3<f32> {
    let out = 1.0 - 2.0 * f32(side & 1u);
    if side < 2u {
        return normalize(vec3<f32>(out, at.x, at.y));
    }
    if side < 4u {
        return normalize(vec3<f32>(at.x, out, at.y));
    }
    return normalize(vec3<f32>(at.x, at.y, out));
}

struct Star {
    place: vec4<f32>,
    radius: f32,
    brightness: f32,
    temperature: f32,
}

// Mirrors `star_near`.
fn star_near(spot: vec4<f32>, shell: u32) -> Star {
    let layer = star_shell(shell);
    let where_ = star_side(spot.xyz);
    let side = u32(where_.z);
    let cell = clamp(floor((where_.xy + 1.0) * 0.5 * layer.y), vec2<f32>(0.0), vec2<f32>(layer.y - 1.0));
    let column = hash(u32(cell.x) ^ hash(u32(cell.y) ^ hash(6u * shell + side + 1u)));
    let start = unit(column) * STAR_CELL;
    let level = floor((spot.w + start) / STAR_CELL);
    var h = hash(column ^ hash(bitcast<u32>(i32(level)) ^ 0x9e3779b9u));
    let across = unit(h);
    h = hash(h);
    let inside = vec2<f32>(across, unit(h)) * 0.8 + 0.1;
    h = hash(h);
    let radius = layer.z * (0.5 + 0.5 * unit(h));
    let edge = 1.5 * radius;
    h = hash(h);
    let aside = edge + unit(h) * (STAR_CELL - 2.0 * edge);
    h = hash(h);
    let brightness = 0.25 + 1.75 * pow(unit(h), 4.0);
    h = hash(h);
    let temperature = 2500.0 + 9500.0 * unit(h);
    let way = star_way(side, (cell + inside) * 2.0 / layer.y - 1.0);
    return Star(vec4<f32>(way * layer.x, level * STAR_CELL - start + aside), radius, brightness, temperature);
}

// Mirrors `star_shine`.
fn star_shine(star: Star, off: f32, blur_: f32) -> f32 {
    let size = star.radius * star.radius + blur_ * blur_;
    let left = max(1.0 - off * off / size, 0.0);
    return star.brightness * star.radius * star.radius * star.radius / (size * sqrt(size)) * left * left;
}

// Mirrors `star_light`.
fn star_light(place: vec4<f32>, way: vec4<f32>, spots: array<vec4<f32>, 3>, blurs: array<f32, 3>, lapse: f32) -> vec3<f32> {
    var at = spots;
    var wide = blurs;
    var total = vec3<f32>(0.0);
    for (var shell = 0u; shell < 3u; shell = shell + 1u) {
        if all(at[shell] == vec4<f32>(0.0)) {
            continue;
        }
        let star = star_near(at[shell], shell);
        let to = star.place - place;
        let off = length(to - way * (dot(to, way) / dot(way, way)));
        total = total + blackbody(star.temperature / max(lapse, 0.01)) * star_shine(star, off, wide[shell]);
    }
    return total;
}

// Mirrors `star_blur`.
fn star_blur(right: vec4<f32>, down: vec4<f32>) -> f32 {
    return 0.5 * sqrt(dot(right, right) + dot(down, down));
}

// The same, from the pixels beside this one.
fn blur(spot: vec4<f32>) -> f32 {
    return star_blur(dpdxFine(spot), dpdyFine(spot));
}

// Mirrors `slice_colour`.
fn slice_colour(aside: f32) -> vec3<f32> {
    let share = clamp(aside / SLICE_FAR, -1.0, 1.0);
    return mix(SLICE_MIDDLE, select(SLICE_UNDER, SLICE_OVER, share > 0.0), abs(share));
}

// Mirrors `haze_noise`.
fn haze_noise(at: vec4<f32>) -> f32 {
    let base = floor(at);
    let whole = at - base;
    let part = whole * whole * (3.0 - 2.0 * whole);
    var total = 0.0;
    for (var corner = 0u; corner < 16u; corner = corner + 1u) {
        let up = vec4<f32>(f32(corner & 1u), f32((corner >> 1u) & 1u), f32((corner >> 2u) & 1u), f32(corner >> 3u));
        let cell = bitcast<vec4<u32>>(vec4<i32>(base + up));
        let h = hash(cell.x ^ hash(cell.y ^ hash(cell.z ^ hash(cell.w ^ 0x517cc1u))));
        let near = (1.0 - up) + (2.0 * up - 1.0) * part;
        total = total + unit(h) * near.x * near.y * near.z * near.w;
    }
    return total;
}

// Mirrors `haze`.
fn haze(from_: vec3<f32>, right: vec3<f32>, down: vec3<f32>, slide: f32) -> vec3<f32> {
    let blur_ = star_blur(vec4<f32>(right, 0.0), vec4<f32>(down, 0.0));
    var across = HAZE_ACROSS;
    var along = 1.0 / HAZE_ALONG;
    var thick = 0.0;
    var weight = 4.0 / 7.0;
    for (var octave = 0u; octave < 3u; octave = octave + 1u) {
        let kept = clamp(1.5 - 2.0 * blur_ * across, 0.0, 1.0);
        let at = vec4<f32>(from_ * across, slide * along);
        let noise = haze_noise(at + 17.3 * f32(octave));
        thick = thick + weight * (0.5 + (noise - 0.5) * kept);
        across = across * 2.0;
        along = along * 1.5;
        weight = weight * 0.5;
    }
    let cloud = clamp((thick - 0.3) / 0.4, 0.0, 1.0);
    let glow = 1.0 - HAZE_CLOUD + HAZE_CLOUD * cloud * cloud;
    return slice_colour(slide) * (HAZE_GLOW * glow);
}

struct FragmentOutput {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let camera = hole.camera.xyz;
    let at = (in.position.xy - view.viewport.xy) / view.viewport.zw;
    let ahead = view.view_from_clip * vec4<f32>(2.0 * at.x - 1.0, 1.0 - 2.0 * at.y, 1.0, 1.0);
    let direction = normalize((view.world_from_view * vec4<f32>(ahead.xyz / ahead.w, 0.0)).xyz);
    let seen = march(camera, direction);
    // Where the light is at each shell, and how wide a pixel is there. Every pixel reaches the derivatives.
    var spots = array<vec4<f32>, 3>(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
    var mist = vec3<f32>(0.0);
    if seen.kind == 1.0 {
        mist = normalize(seen.way.xyz);
        for (var shell = 0u; shell < 3u; shell = shell + 1u) {
            spots[shell] = star_spot(seen.place, seen.way, star_shell(shell).x);
        }
    }
    let right = dpdxFine(mist);
    let down = dpdyFine(mist);
    let blurs = array<f32, 3>(blur(spots[0]), blur(spots[1]), blur(spots[2]));
    let lapse = sqrt(max(1.0 - depth(max(length(vec4<f32>(camera, hole.march.z)), 1.0)), 0.0));
    var light = vec3<f32>(0.0);
    if seen.kind == 2.0 {
        light = hole.colours[seen.body].rgb * body_glow(seen.facing);
    } else if seen.kind == 1.0 && hole.limits.y == 1u {
        light = star_light(seen.place, seen.way, spots, blurs, lapse) + haze(mist, right, down, hole.march.z);
    }
    light = tone_map(light, hole.march.y);
    var out: FragmentOutput;
    out.colour = vec4<f32>(light, 1.0);
    out.depth = SKY_DEPTH;
    return out;
}

// The same text as `black_hole.wgsl` from here on (checked by a test).

fn hash(value: u32) -> u32 {
    var x = value;
    x = x ^ (x >> 16u);
    x = x * 0x7feb352du;
    x = x ^ (x >> 15u);
    x = x * 0x846ca68bu;
    x = x ^ (x >> 16u);
    return x;
}

fn unit(h: u32) -> f32 {
    return f32(h >> 8u) / 16777216.0;
}

fn blackbody(temperature: f32) -> vec3<f32> {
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

fn tone_map(radiance: vec3<f32>, exposure: f32) -> vec3<f32> {
    return vec3<f32>(1.0) - exp(-exposure * max(radiance, vec3<f32>(0.0)));
}
