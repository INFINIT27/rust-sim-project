// The ions of a tokamak or a stellarator, each followed along its own orbit. See `src/compute/plasma_ions.rs`.
//
// - `push`: one thread an ion. Boris's step (`physics_utils::plasma::orbit` has the formulas and their
//   source) in the field read from a table in (R, Z), or in (R, Z) and the way round where the ring is not alike all round, as many steps as the frame asks. An ion that is
//   lost, or whose life is over, is born again at a place drawn from a list, moving in a random
//   direction. Every few steps it leaves its place in its trail, a ring of points.
// - `draw_trails`: one thread an ion. Writes the trail as segments, the newest brightest.
//
// Metres, seconds and tesla. The machine's axis is +y.

const WORKGROUP: u32 = 64u;
const TAU: f32 = 6.2831855;

// Bits of `kind.w`.
const THERMAL: u32 = 1u;
const OPPOSITE: u32 = 2u;
const CONFINED: u32 = 4u;

struct Params {
    // the table's columns and rows, ions, places to be born
    counts: vec4<u32>,
    // steps to take, steps taken before them, steps between a trail's points, points in it
    steps: vec4<u32>,
    // an ion's life in steps (0: until it is lost), the seed, how many of the group are let be
    // born, the bits above
    kind: vec4<u32>,
    // the table's corner (R, Z) and spacing
    grid: vec4<f32>,
    // half a step times charge over mass, the step, the speed drawn as 1 (0: how warm it is, 1 for most),
    // what every speed is multiplied by before the first step
    motion: vec4<f32>,
    // where ions newly let be born come in: R, Z, the angle round the ring, and how wide (0: anywhere, as
    // the others)
    cloud: vec4<f32>,
    // for those that come in there: their speed over what it will be, the steps they take to warm (0: none);
    // then for a hot group, how much faster the plasma turns about the axis than at the last steps, and how fast it
    // does, in radians a second
    cold: vec4<f32>,
    // how many layers round one of the parts of the ring that are alike the table has, and how many such parts there are (1 and 1: it is alike all round)
    round: vec4<u32>,
}

struct Ion {
    // half a step ahead of `velocity`
    position: vec3<f32>,
    // steps since its life began; in a group without one, 1 if it waits to be let in
    age: u32,
    velocity: vec3<f32>,
    // how many times it has been born
    births: u32,
    // what it has, and keeps once warm; 0 when it is gone
    speed: f32,
    // what that is once warm
    warm: f32,
}

struct Segment {
    // the start; `w` its opacity
    start: vec4<f32>,
    // the end; `w` its colour's number, the ion's speed over the group's
    finish: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: Params;
// B_R, B_phi, B_Z, and the flux passed, 1 at the plasma's edge
@group(0) @binding(1) var<storage, read> table: array<vec4<f32>>;
// R, Z, the speed (a hot group's spread along each axis, or the speed itself), and the way round in a ring that is not alike
@group(0) @binding(2) var<storage, read> places: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> ions: array<Ion>;
// a point, and the birth it belongs to (-1: none)
@group(0) @binding(4) var<storage, read_write> trails: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read_write> segments: array<Segment>;

var<private> state: u32;

// The 32-bit PCG hash (RXS-M-XS) of Jarzynski & Olano, "Hash Functions for GPU Rendering", JCGT 9(3), as
// given at https://www.reedbeta.com/blog/hash-functions-for-gpu-rendering/ (read 2026-12-26; the paper was
// not).
fn pcg(value: u32) -> u32 {
    let s = value * 747796405u + 2891336453u;
    let word = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (word >> 22u) ^ word;
}

// The next number in [0, 1).
fn random() -> f32 {
    state = pcg(state);
    return f32(state >> 8u) / 16777216.0;
}

// A normal number, by Box and Muller's transform.
fn normal() -> f32 {
    let r = sqrt(-2.0 * log(1.0 - random()));
    return r * cos(TAU * random());
}

// A direction, every one as likely.
fn direction() -> vec3<f32> {
    let up = 2.0 * random() - 1.0;
    let turn = TAU * random();
    let flat = sqrt(max(1.0 - up * up, 0.0));
    return vec3<f32>(flat * cos(turn), up, flat * sin(turn));
}

// Where `p` is in the table, in nodes.
fn table_place(p: vec3<f32>) -> vec2<f32> {
    return (vec2<f32>(length(p.xz), p.y) - params.grid.xy) / params.grid.zw;
}

fn in_table(at: vec2<f32>) -> bool {
    let last = vec2<f32>(params.counts.xy - vec2<u32>(1u));
    return all(at >= vec2<f32>(0.0)) && all(at <= last);
}

// The table between the four nodes round `at`.
fn between_in(at: vec2<f32>, layer: u32) -> vec4<f32> {
    let last = vec2<f32>(params.counts.xy - vec2<u32>(2u));
    let base = clamp(floor(at), vec2<f32>(0.0), last);
    let t = clamp(at - base, vec2<f32>(0.0), vec2<f32>(1.0));
    let k = (layer * params.counts.y + u32(base.y)) * params.counts.x + u32(base.x);
    let low = mix(table[k], table[k + 1u], t.x);
    let high = mix(table[k + params.counts.x], table[k + params.counts.x + 1u], t.x);
    return mix(low, high, t.y);
}

// And between the two layers that `p` is between, going round: the last is followed by the first.
fn between(at: vec2<f32>, p: vec3<f32>) -> vec4<f32> {
    if (params.round.x <= 1u) {
        return between_in(at, 0u);
    }
    let layers = f32(params.round.x);
    // The way the plasma's own ring is counted, against that of an angle from +x to +z.
    let turns = atan2(-p.z, p.x) / TAU * f32(params.round.y);
    let layer = (turns - floor(turns)) * layers;
    let low = u32(layer) % params.round.x;
    return mix(between_in(at, low), between_in(at, (low + 1u) % params.round.x), fract(layer));
}

// The way round the ring at `p`, as the plasma's current goes: e_y x the way out.
fn round_at(p: vec3<f32>) -> vec3<f32> {
    let out = p / length(p.xz);
    return vec3<f32>(out.z, 0.0, -out.x);
}

// The ion `i` born again. The same seed, number and birth give the same place and direction in every
// group, so two products of one reaction leave from one place.
fn born(i: u32, births: u32, age: u32, let_in_now: bool) -> Ion {
    state = pcg(i ^ pcg(births ^ pcg(params.kind.y)));
    let place = places[min(u32(random() * f32(params.counts.w)), params.counts.w - 1u)];
    var around = TAU * random();
    if (params.round.x > 1u) {
        // In one of the parts that are alike, at its own place there.
        let part_ = floor(around / TAU * f32(params.round.y));
        around = -(place.w + part_ * TAU / f32(params.round.y));
    }
    var where_at = place.xy;
    var velocity: vec3<f32>;
    if ((params.kind.w & THERMAL) != 0u) {
        velocity = place.z * vec3<f32>(normal(), normal(), normal());
    } else {
        velocity = place.z * direction();
    }
    if ((params.kind.w & OPPOSITE) != 0u) {
        velocity = -velocity;
    }
    if (let_in_now && params.cloud.w > 0.0) {
        // Out of a pellet.
        where_at = params.cloud.xy + params.cloud.w * vec2<f32>(normal(), normal());
        around = params.cloud.z + params.cloud.w * normal() / where_at.x;
    }
    if ((params.kind.w & THERMAL) != 0u) {
        // It moves among ions that go round with the plasma.
        let here = vec3<f32>(cos(around), 0.0, sin(around));
        velocity += params.cold.w * where_at.x * round_at(here);
    }
    var ion: Ion;
    ion.warm = length(velocity);
    if (let_in_now && params.cloud.w > 0.0 && params.cold.y > 0.0) {
        velocity *= params.cold.x;
    }
    ion.position = vec3<f32>(where_at.x * cos(around), where_at.y, where_at.x * sin(around))
        + 0.5 * params.motion.y * velocity;
    ion.age = age;
    ion.velocity = velocity;
    ion.births = births;
    ion.speed = length(velocity);
    return ion;
}

// Whether ion `i` is one of those let be born: which they are does not follow its number, as when one
// with a life is born does.
fn is_let(i: u32) -> bool {
    let draw = f32(pcg(i ^ pcg(params.kind.y + 1u)) >> 8u) / 16777216.0;
    return draw * f32(params.counts.z) < f32(params.kind.z);
}

@compute @workgroup_size(WORKGROUP)
fn push(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= params.counts.z) {
        return;
    }
    var ion = ions[i];
    let life = params.kind.x;
    let let_in = is_let(i);
    if (life == 0u && !let_in) {
        // The plasma holds fewer than it did.
        ion.velocity = vec3<f32>(0.0);
        ion.speed = 0.0;
        ion.age = 1u;
    }
    ion.velocity *= params.motion.w;
    ion.speed *= params.motion.w;
    ion.warm *= params.motion.w;
    if (ion.speed > 0.0 && params.cold.z != 0.0) {
        // The plasma turns faster, or slower, and takes it along.
        let share = ion.warm / ion.speed;
        ion.velocity += params.cold.z * length(ion.position.xz) * round_at(ion.position);
        ion.speed = length(ion.velocity);
        ion.warm = share * ion.speed;
    }
    if (ion.speed > 0.0 && ion.speed < ion.warm) {
        // Its energy rises evenly to what it will have.
        var speed = ion.warm;
        if (params.cold.y > 0.0) {
            let rise = f32(params.steps.x) / params.cold.y;
            speed = min(ion.warm, sqrt(ion.speed * ion.speed + rise * ion.warm * ion.warm));
        }
        ion.velocity *= speed / ion.speed;
        ion.speed = speed;
    }
    for (var n = 0u; n < params.steps.x; n++) {
        if (life > 0u) {
            ion.age += 1u;
            if (ion.age >= life) {
                ion = born(i, ion.births + 1u, 0u, false);
                if (!let_in) {
                    ion.velocity = vec3<f32>(0.0);
                    ion.speed = 0.0;
                }
            }
        } else if (let_in && ion.speed == 0.0) {
            ion = born(i, ion.births + 1u, 0u, ion.age == 1u);
        }
        if (ion.speed > 0.0) {
            let at = table_place(ion.position);
            let here = between(at, ion.position);
            let lost = !in_table(at) || ((params.kind.w & CONFINED) != 0u && here.w >= 1.0);
            if (lost) {
                ion.velocity = vec3<f32>(0.0);
                ion.speed = 0.0;
            } else {
                let r = length(ion.position.xz);
                let out = vec3<f32>(ion.position.x / r, 0.0, ion.position.z / r);
                // e_phi = e_y x out
                let round = vec3<f32>(out.z, 0.0, -out.x);
                let b = here.x * out + here.y * round + vec3<f32>(0.0, here.z, 0.0);
                let t = params.motion.x * b;
                let s = 2.0 * t / (1.0 + dot(t, t));
                let v = ion.velocity;
                ion.velocity = v + cross(v + cross(v, t), s);
                ion.position += params.motion.y * ion.velocity;
            }
        }
        let taken = params.steps.y + n + 1u;
        if (taken % params.steps.z == 0u) {
            let slot = (taken / params.steps.z) % params.steps.w;
            let birth = select(-1.0, f32(ion.births), ion.speed > 0.0);
            trails[i * params.steps.w + slot] = vec4<f32>(ion.position, birth);
        }
    }
    // A magnetic field only turns an ion: hold it to its speed, against roundings that
    // would add up over millions of steps.
    if (ion.speed > 0.0) {
        ion.velocity *= ion.speed / length(ion.velocity);
    }
    ions[i] = ion;
}

@compute @workgroup_size(WORKGROUP)
fn draw_trails(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= params.counts.z) {
        return;
    }
    let points = params.steps.w;
    let newest = (params.steps.y + params.steps.x) / params.steps.z;
    var number = 1.0;
    if (params.motion.z > 0.0) {
        number = ions[i].speed / params.motion.z;
    } else if (ions[i].warm > 0.0) {
        number = ions[i].speed / ions[i].warm;
    }
    // From the oldest point, the slot after the newest's, on.
    for (var k = 0u; k + 1u < points; k++) {
        let a = trails[i * points + (newest + 1u + k) % points];
        let b = trails[i * points + (newest + 2u + k) % points];
        var opacity = f32(k + 1u) / f32(points - 1u);
        if (a.w < 0.0 || a.w != b.w) {
            opacity = 0.0;
        }
        segments[i * (points - 1u) + k] = Segment(vec4<f32>(a.xyz, opacity), vec4<f32>(b.xyz, number));
    }
}
