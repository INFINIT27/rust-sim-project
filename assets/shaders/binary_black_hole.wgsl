// Two black holes, ray-marched: for each pixel, the light that reaches the camera through it is
// followed backwards through the two holes' superposed Kerr–Schild metric until it falls into one
// of them or comes from the sky.
//
// The Rust twin of this file is `src/render/binary_ray.rs`, written function for function the same
// and tested against the `f64` reference, `physics_utils::relativity::superposed`. Change the twin
// first, let its tests say whether the change is right, then make the same change here.
// `binary_view_tests::the_shader_mirrors_its_twin` checks this file's text for the twin's
// functions and thresholds.
//
// Units: total masses (M = 1), relative to the centre of mass, Kerr–Schild axes (the orbit's axis
// along +z). World axes map to Kerr–Schild ones as [z, x, y].

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
}
#import physics_sandbox::sky::{footprint, real_sky, sky_mode}

struct Binary {
    // xyz = the centre of mass in world units, w = world units per M.
    centre: vec4<f32>,
    // Each hole: xyz where it is (M, Kerr–Schild axes, from the centre of mass), w its mass.
    heavy: vec4<f32>,
    light: vec4<f32>,
    // x = step fraction, y = the sphere's radius in M, z = exposure.
    march: vec4<f32>,
    // x = most steps, y = what to draw (0 the sky, 1 the test pattern), w = whether the sky has
    // stars (1) or is left clear (0).
    limits: vec4<u32>,
    // The circumbinary disc: x = inner edge, y = outer edge (M), z = temperature scale T_s (K),
    // w = the streams' flux. y = 0 is no disc.
    disc: vec4<f32>,
}

@group(2) @binding(0) var<uniform> binary: Binary;
// The disc's gas over the plane round the centre of mass, over (turn, sqrt(r / outer)):
// r = coverage, g and b = 1/2 + 1/2 coverage * velocity. Splatted from the clumps every frame.
@group(2) @binding(1) var gas_texture: texture_2d<f32>;
@group(2) @binding(2) var gas_sampler: sampler;

// Mirrors BINARY_RAY_SKY_M.
const SKY_M: f32 = 105.0;
// Mirrors PEAK_FLUX: the largest value of x³(1 − √x), at x = 36/49.
const PEAK_FLUX: f32 = 0.0566528;
// Mirrors OPAQUE_TRANSMITTANCE: below this much light let through, a ray stops.
const OPAQUE_TRANSMITTANCE: f32 = 0.02;

// Where, in Kerr–Schild M, the pixel's depth is taken from: the first gas the light passed
// through, or a hole's centre for its shadow. w = 1 once set; 0 leaves the pixel at the back.
var<private> depth_point: vec4<f32>;
// Where the light came from when it reached the sky: xyz = the direction (Kerr–Schild axes),
// w = the light still let through, 0 if it never reached it. With `escaped_colour`, the light
// gathered before, the fragment finishes the pixel with the sky, where it can take the sky's
// footprint from pixel to pixel.
var<private> escaped: vec4<f32>;
var<private> escaped_colour: vec3<f32>;

fn set_depth(point: vec3<f32>) {
    if depth_point.w == 0.0 {
        depth_point = vec4<f32>(point, 1.0);
    }
}
// Mirrors BINARY_RAY_PHOTON_SPHERE.
const PHOTON_SPHERE: f32 = 3.0;
// The depth written for the sky: just in front of the cleared depth (0 in Bevy's reversed Z).
const SKY_DEPTH: f32 = 1.0e-12;

fn to_kerr_schild(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(v.z, v.x, v.y);
}

fn from_kerr_schild(v: vec3<f32>) -> vec3<f32> {
    return v.yzx;
}

// Mirrors `hole_pieces`: f = 2m/r, n, and r.
struct HolePieces {
    f: f32,
    n: vec3<f32>,
    r: f32,
}

fn hole_pieces(hole: vec4<f32>, x: vec3<f32>) -> HolePieces {
    let offset = x - hole.xyz;
    let r = length(offset);
    return HolePieces(2.0 * hole.w / r, offset / r, r);
}

struct Rates {
    dx: vec3<f32>,
    dp: vec3<f32>,
}

// Mirrors `rates`: Hamilton's equations for p_t = -1, by the closed-form inverse.
fn rates(x: vec3<f32>, p: vec3<f32>) -> Rates {
    let a = hole_pieces(binary.heavy, x);
    let b = hole_pieces(binary.light, x);
    let f1 = a.f;
    let f2 = b.f;
    let n1 = a.n;
    let n2 = b.n;
    let c1 = dot(n1, p);
    let c2 = dot(n2, p);
    let l1 = 1.0 + c1;
    let l2 = 1.0 + c2;
    let cos_12 = dot(n1, n2);
    let s = cos_12 - 1.0;
    let d = 1.0 - s * s * f1 * f2;
    let q = f1 * l1 * l1 - 2.0 * s * f1 * f2 * l1 * l2 + f2 * l2 * l2;
    let q_l1 = 2.0 * f1 * l1 - 2.0 * s * f1 * f2 * l2;
    let q_l2 = 2.0 * f2 * l2 - 2.0 * s * f1 * f2 * l1;
    let dx = p - 0.5 * (q_l1 * n1 + q_l2 * n2) / d;

    let q_s = -2.0 * f1 * f2 * l1 * l2;
    let q_f1 = l1 * l1 - 2.0 * s * f2 * l1 * l2;
    let q_f2 = l2 * l2 - 2.0 * s * f1 * l1 * l2;
    let d_s = -2.0 * s * f1 * f2;
    let d_f1 = -s * s * f2;
    let d_f2 = -s * s * f1;
    let grad_f1 = -f1 * n1 / a.r;
    let grad_f2 = -f2 * n2 / b.r;
    let grad_l1 = (p - c1 * n1) / a.r;
    let grad_l2 = (p - c2 * n2) / b.r;
    let grad_s = (n2 - cos_12 * n1) / a.r + (n1 - cos_12 * n2) / b.r;
    let grad_q = q_l1 * grad_l1 + q_l2 * grad_l2 + q_s * grad_s + q_f1 * grad_f1 + q_f2 * grad_f2;
    let grad_d = d_s * grad_s + d_f1 * grad_f1 + d_f2 * grad_f2;
    let dp = 0.5 * (grad_q * d - q * grad_d) / (d * d);
    return Rates(dx, dp);
}

struct RayState {
    x: vec3<f32>,
    p: vec3<f32>,
}

// Mirrors `rk4`.
fn rk4(x: vec3<f32>, p: vec3<f32>, h: f32) -> RayState {
    let k1 = rates(x, p);
    let k2 = rates(x + 0.5 * h * k1.dx, p + 0.5 * h * k1.dp);
    let k3 = rates(x + 0.5 * h * k2.dx, p + 0.5 * h * k2.dp);
    let k4 = rates(x + h * k3.dx, p + h * k3.dp);
    return RayState(
        x + h / 6.0 * (k1.dx + 2.0 * k2.dx + 2.0 * k3.dx + k4.dx),
        p + h / 6.0 * (k1.dp + 2.0 * k2.dp + 2.0 * k3.dp + k4.dp),
    );
}

// Mirrors `nearest`: the distance to the nearer hole that has a mass.
fn nearest(x: vec3<f32>) -> f32 {
    var closest = 1.0e30;
    if binary.heavy.w > 0.0 {
        closest = min(closest, length(x - binary.heavy.xyz));
    }
    if binary.light.w > 0.0 {
        closest = min(closest, length(x - binary.light.xyz));
    }
    return closest;
}

// Mirrors `camera_lapse`: sqrt(1 - f1 - f2), or 0 where nothing can sit still.
fn camera_lapse(camera: vec3<f32>) -> f32 {
    let f = hole_pieces(binary.heavy, camera).f + hole_pieces(binary.light, camera).f;
    if f >= 1.0 {
        return 0.0;
    }
    return sqrt(1.0 - f);
}

// Mirrors `start_momentum`. w = 1 when light can arrive from `direction`, 0 when it cannot.
fn start_momentum(camera: vec3<f32>, direction: vec3<f32>) -> vec4<f32> {
    let n = -normalize(direction);
    let a = hole_pieces(binary.heavy, camera);
    let b = hole_pieces(binary.light, camera);
    let c1 = dot(a.n, n);
    let c2 = dot(b.n, n);
    let qa = 1.0 + a.f * c1 * c1 + b.f * c2 * c2;
    let qb = a.f * c1 + b.f * c2;
    let qc = a.f + b.f - 1.0;
    let discriminant = qb * qb - qa * qc;
    if discriminant < 0.0 {
        return vec4<f32>(0.0);
    }
    let s = (-qb + sqrt(discriminant)) / qa;
    if s <= 0.0 {
        return vec4<f32>(0.0);
    }
    let k1 = 1.0 + s * c1;
    let k2 = 1.0 + s * c2;
    let p_t = -1.0 + a.f * k1 + b.f * k2;
    if p_t >= 0.0 {
        return vec4<f32>(0.0);
    }
    return vec4<f32>((s * n + a.f * k1 * a.n + b.f * k2 * b.n) / -p_t, 1.0);
}

// Mirrors `step_length`: backwards in time, a fraction of the distance to the nearer hole.
fn step_length(x: vec3<f32>, dx: vec3<f32>) -> f32 {
    return -binary.march.x * nearest(x) / length(dx);
}

// Whether `x`, moving at `dx`, has fallen into `hole` (backwards in time): at its horizon, or
// inside its photon sphere still falling in.
fn falls_in(hole: vec4<f32>, x: vec3<f32>, dx: vec3<f32>) -> bool {
    if hole.w <= 0.0 {
        return false;
    }
    let offset = x - hole.xyz;
    let r = length(offset);
    return r <= 2.0 * hole.w * 1.001 || (r <= PHOTON_SPHERE * hole.w && dot(offset, dx) > 0.0);
}

// Mirrors `gas_coordinates`: x = the turn round the centre of mass, y = sqrt(r / outer).
fn gas_coordinates(position: vec3<f32>) -> vec2<f32> {
    let turn = atan2(position.y, position.x) / 6.2831853;
    let r = length(position.xy);
    return vec2<f32>(turn - floor(turn), sqrt(clamp(r / binary.disc.y, 0.0, 1.0)));
}

// Mirrors `disc_profile`: (temperature, flux over the peak) at r. The thin disc from the inner
// edge out; inside it the streams, at the peak temperature and their own flux.
fn disc_profile(r: f32) -> vec2<f32> {
    let inner = binary.disc.x;
    if r < inner {
        return vec2<f32>(binary.disc.z * pow(PEAK_FLUX, 0.25), binary.disc.w);
    }
    let x = inner / r;
    let q = x * x * x * (1.0 - sqrt(x));
    return vec2<f32>(binary.disc.z * pow(max(q, 0.0), 0.25), q / PEAK_FLUX);
}

// Mirrors `redshift`: g = 1/(lapse u^t (1 - p.v)), u^t from the superposed metric. 0 where there
// is no answer.
fn redshift(position: vec3<f32>, momentum: vec3<f32>, velocity: vec3<f32>, lapse: f32) -> f32 {
    var norm = -1.0 + dot(velocity, velocity);
    let a = hole_pieces(binary.heavy, position);
    let ka = 1.0 + dot(a.n, velocity);
    norm = norm + a.f * ka * ka;
    let b = hole_pieces(binary.light, position);
    let kb = 1.0 + dot(b.n, velocity);
    norm = norm + b.f * kb * kb;
    if norm >= 0.0 {
        return 0.0;
    }
    let u_t = 1.0 / sqrt(-norm);
    let g = 1.0 / (lapse * u_t * (1.0 - dot(momentum, velocity)));
    if g > 0.0 {
        return g;
    }
    return 0.0;
}

// Mirrors `disc_colour`: a blackbody at g T, times g^4 times the flux.
fn disc_colour(position: vec3<f32>, momentum: vec3<f32>, velocity: vec3<f32>, lapse: f32) -> vec3<f32> {
    let g = redshift(position, momentum, velocity, lapse);
    if g <= 0.0 {
        return vec3<f32>(0.0);
    }
    let sample = disc_profile(length(position));
    let g2 = g * g;
    return blackbody(g * sample.x) * max(sample.y, 0.0) * g2 * g2;
}

// Mirrors `disc_pattern`: rings every 5 M and spokes every 30°, orange in the disc, blue inside.
fn disc_pattern(position: vec3<f32>) -> vec3<f32> {
    let r = length(position);
    let ring = fract(r / 5.0) < 0.5;
    let spoke = fract(atan2(position.y, position.x) / 0.5235988) < 0.5;
    let shade = select(0.55, 1.0, ring != spoke);
    var tint = vec3<f32>(0.3, 0.75, 1.0);
    if r >= binary.disc.x {
        tint = vec3<f32>(1.0, 0.62, 0.25);
    }
    return tint * shade;
}

// Mirrors `sky_pattern`: lines every 15° of latitude and longitude, orange above the orbit's plane
// and blue below.
fn sky_pattern(d: vec3<f32>) -> vec3<f32> {
    let latitude = asin(clamp(d.z, -1.0, 1.0));
    let longitude = atan2(d.y, d.x);
    let step = 0.2617994;
    let a = latitude / step;
    let b = longitude / step;
    let line = abs(a - round(a)) < 0.06 || abs(b - round(b)) < 0.06;
    var tint = vec3<f32>(0.3, 0.75, 1.0);
    if d.z >= 0.0 {
        tint = vec3<f32>(1.0, 0.62, 0.25);
    }
    if line {
        return tint;
    }
    return 0.25 * tint;
}

// Mirrors `tone_map`: 1 - e^(-exposure I) per channel.
fn tone_map(radiance: vec3<f32>, exposure: f32) -> vec3<f32> {
    return vec3<f32>(1.0) - exp(-exposure * max(radiance, vec3<f32>(0.0)));
}

// Mirrors `finish`: rgb (tone-mapped, not premultiplied) and alpha from what a ray gathered.
fn finish(colour: vec3<f32>, transmittance: f32) -> vec4<f32> {
    let alpha = 1.0 - transmittance;
    if alpha <= 0.0 {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(tone_map(colour / alpha, binary.march.z), alpha);
}

// Mirrors `march_with` and `composite`: the light followed back through every crossing of the
// plane within the disc, each adding its colour times its coverage times the light still let
// through. A shadow is black and opaque, and so is light that ran out of steps; the sky ends on the
// stars, or lets through what is left. In the test pattern the disc is opaque and the cavity clear.
fn march(camera: vec3<f32>, direction: vec3<f32>, lapse: f32) -> vec4<f32> {
    let start = start_momentum(camera, direction);
    if start.w == 0.0 {
        return vec4<f32>(0.0);
    }
    let pattern = binary.limits.y == 1u;
    var p = start.xyz;
    var x = camera;
    let escape = max(length(camera), SKY_M) * 1.05;
    var colour = vec3<f32>(0.0);
    var transmittance = 1.0;
    for (var step = 0u; step < binary.limits.x; step = step + 1u) {
        let dx = rates(x, p).dx;
        if falls_in(binary.heavy, x, dx) {
            set_depth(binary.heavy.xyz);
            return finish(colour, 0.0);
        }
        if falls_in(binary.light, x, dx) {
            set_depth(binary.light.xyz);
            return finish(colour, 0.0);
        }
        if length(x) > escape && dot(x, dx) < 0.0 {
            let d = -normalize(dx);
            if pattern {
                return vec4<f32>(sky_pattern(d), 1.0);
            }
            if binary.limits.w == 1u {
                // The sky is added in `fragment`: `star_field(d, lapse)` or the real sky.
                escaped = vec4<f32>(d, transmittance);
                escaped_colour = colour;
                return finish(colour, 0.0);
            }
            return finish(colour, transmittance);
        }
        let h = step_length(x, dx);
        let next = rk4(x, p, h);
        if x.z * next.x.z < 0.0 || (next.x.z == 0.0 && x.z != 0.0) {
            let t = x.z / (x.z - next.x.z);
            let q = x + t * (next.x - x);
            let position = vec3<f32>(q.x, q.y, 0.0);
            let r = length(position);
            if r <= binary.disc.y {
                let momentum = p + t * (next.p - p);
                if pattern {
                    if r >= binary.disc.x {
                        set_depth(position);
                        return vec4<f32>(disc_pattern(position), 1.0);
                    }
                } else {
                    let sample = textureSampleLevel(gas_texture, gas_sampler, gas_coordinates(position), 0.0);
                    let covered = clamp(sample.r, 0.0, 1.0);
                    if covered > 0.0 {
                        set_depth(position);
                        let flow = 2.0 * sample.gb - 1.0;
                        let velocity = vec3<f32>(flow / covered, 0.0);
                        colour = colour + transmittance * covered * disc_colour(position, momentum, velocity, lapse);
                        transmittance = transmittance * (1.0 - covered);
                    }
                    if transmittance < OPAQUE_TRANSMITTANCE {
                        return finish(colour, 0.0);
                    }
                }
            }
        }
        x = next.x;
        p = next.p;
    }
    return finish(colour, 0.0);
}

// Mirrors `hash`: Chris Wellons' lowbias32.
fn hash(value: u32) -> u32 {
    var x = value;
    x = x ^ (x >> 16u);
    x = x * 0x7feb352du;
    x = x ^ (x >> 15u);
    x = x * 0x846ca68bu;
    x = x ^ (x >> 16u);
    return x;
}

// Mirrors `unit`: a number in [0, 1) from a hash.
fn unit(h: u32) -> f32 {
    return f32(h >> 8u) / 16777216.0;
}

// Mirrors `STAR_LAYERS` (cells per radian, chance of a star, brightest star) and `STAR_SIZE_RAD`.
const STAR_FINE: vec3<f32> = vec3<f32>(150.0, 0.08, 0.12);
const STAR_COARSE: vec3<f32> = vec3<f32>(40.0, 0.3, 0.35);
const STAR_SIZE_RAD: f32 = 0.0012;

// Mirrors `star_field`: the stars seen in direction d, scattered evenly over the whole sky.
fn star_field(d: vec3<f32>, lapse: f32) -> vec3<f32> {
    var total = vec3<f32>(0.0);
    var blueshift = 1.0;
    if lapse > 0.0 {
        blueshift = 1.0 / lapse;
    }
    for (var layer = 0u; layer < 2u; layer = layer + 1u) {
        let settings = select(STAR_COARSE, STAR_FINE, layer == 0u);
        let cells = settings.x;
        let base = floor(d * cells - 0.5);
        for (var k = 0u; k < 8u; k = k + 1u) {
            let cell = base + vec3<f32>(f32(k & 1u), f32((k >> 1u) & 1u), f32(k >> 2u));
            var h = hash(
                bitcast<u32>(i32(cell.x))
                    ^ hash(bitcast<u32>(i32(cell.y)) ^ hash(bitcast<u32>(i32(cell.z)) ^ (layer + 1u))),
            );
            if unit(h) >= settings.y {
                continue;
            }
            h = hash(h);
            let jx = unit(h);
            h = hash(h);
            let jy = unit(h);
            h = hash(h);
            let jz = unit(h);
            let jitter = vec3<f32>(jx, jy, jz) - 0.5;
            let star = normalize((cell + 0.5 + 0.8 * jitter) / cells);
            if any(floor(star * cells) != cell) {
                continue;
            }
            h = hash(h);
            let brightness = settings.z * (0.05 + 0.95 * pow(unit(h), 6.0));
            h = hash(h);
            let temperature = 2500.0 + 9500.0 * unit(h);
            let offset = d - star;
            let spot = exp(-dot(offset, offset) / (STAR_SIZE_RAD * STAR_SIZE_RAD));
            total = total + blackbody(temperature * blueshift) * brightness * spot;
        }
    }
    return total;
}

// Mirrors `blackbody`: linear RGB of a blackbody, brightest channel 1.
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

struct FragmentOutput {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// Bevy's reversed-Z depth of a point in Kerr–Schild M, through the view's projection.
fn depth_of(point: vec3<f32>) -> f32 {
    let units = binary.centre.w;
    let world = binary.centre.xyz + units * vec3<f32>(point.y, point.z, point.x);
    let clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return clamp(clip.z / clip.w, SKY_DEPTH, 1.0);
}

// The pixel: the light reaching the camera through it, from where it enters the sphere, with its
// depth from `depth_point`.
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let units = binary.centre.w;
    let camera_world = view.world_position;
    let direction = to_kerr_schild(normalize(in.world_position.xyz - camera_world));
    var camera = to_kerr_schild((camera_world - binary.centre.xyz) / units);
    let lapse = camera_lapse(camera);

    // From outside the sphere the light is followed from where it enters it.
    let sphere = binary.march.y;
    let b = dot(camera, direction);
    let c = dot(camera, camera) - sphere * sphere;
    var inside = true;
    if c > 0.0 {
        let discriminant = b * b - c;
        if discriminant <= 0.0 || b > 0.0 {
            inside = false;
        } else {
            camera = camera + (-b - sqrt(discriminant)) * direction;
        }
    }

    depth_point = vec4<f32>(0.0);
    escaped = vec4<f32>(0.0);
    escaped_colour = vec3<f32>(0.0);
    var pixel = vec4<f32>(0.0);
    if inside {
        pixel = march(camera, direction, lapse);
    }

    // The sky, over the pixel's footprint on it. Every pixel reaches the derivatives here.
    let seen = from_kerr_schild(escaped.xyz);
    let sky_footprint = footprint(seen, select(0.0, 1.0, escaped.w > 0.0), from_kerr_schild(direction));
    if escaped.w > 0.0 {
        var light = vec3<f32>(0.0);
        if sky_mode() == 2u {
            light = real_sky(seen, sky_footprint.dx, sky_footprint.dy, sky_footprint.camera_area, lapse, false);
        } else {
            light = star_field(escaped.xyz, lapse);
        }
        pixel = finish(escaped_colour + escaped.w * light, 0.0);
    }
    if pixel.a <= 0.0 {
        discard;
    }
    var depth = SKY_DEPTH;
    if depth_point.w == 1.0 {
        depth = depth_of(depth_point.xyz);
    }
    var out: FragmentOutput;
    out.colour = pixel;
    out.depth = depth;
    return out;
}
