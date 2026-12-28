// The reactor's ions' trails and field lines (`src/render/reactor.rs`): a ribbon a segment, four
// vertices placed here from their index alone, facing the camera, added to what is behind. The trails'
// segments are written by `src/compute/plasma_ions.wgsl`, in metres.
//
// A ribbon is never thinner than some pixels: thinner, it is drawn that wide and fainter in
// proportion, so it does not break up in the distance.

#import bevy_pbr::{
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
}

struct SegmentLook {
    // the ribbon's width in metres, its least width in pixels, how much of what is cold is shown so (0: none), and
    // how much brighter that is
    size: vec4<f32>,
    // linear colour, and brightness
    colour: vec4<f32>,
    // what becomes of the colour with warmth, and whether it does (0: not)
    warm: vec4<f32>,
}

struct Segment {
    // `w`: how bright, 0 for none
    start: vec4<f32>,
    // `w`: for an ion, its speed over what it will be once warm; for water, how warm it is, 0 to 1
    finish: vec4<f32>,
}

@group(2) @binding(0) var<uniform> look: SegmentLook;
@group(2) @binding(1) var<storage, read> segments: array<Segment>;

struct Vertex {
    @builtin(vertex_index) index: u32,
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) colour: vec3<f32>,
    @location(1) across: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var out: Out;
    let s = segments[v.index / 4u];
    let corner = v.index % 4u;
    let along = s.finish.xyz - s.start.xyz;
    if (s.start.w <= 0.0 || dot(along, along) < 1e-12) {
        // Nothing to draw: all four corners at one point outside the view.
        out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    let at = select(s.start.xyz, s.finish.xyz, (corner & 1u) == 1u);
    let side = select(-1.0, 1.0, (corner & 2u) == 2u);
    let to_eye = view.world_position - at;
    let distance = max(length(to_eye), 1e-3);
    var across = cross(along, to_eye / distance);
    if (dot(across, across) < 1e-12) {
        across = cross(along, vec3<f32>(0.0, 1.0, 0.0));
    }
    // A pixel's size there: the view is 2 / projection[1][1] high at a distance of 1.
    let pixel = 2.0 * distance / (view.clip_from_view[1][1] * view.viewport.w);
    let width = max(look.size.x, look.size.y * pixel);
    // Fuel just in is nearly still: white, and drawn as a dot at least, till it has the heat of the rest.
    let cold = look.size.z * (1.0 - clamp(s.finish.w * s.finish.w, 0.0, 1.0));
    let end = select(-0.5, 0.5, (corner & 1u) == 1u) * cold * width * normalize(along);
    out.clip = position_world_to_clip(at + end + side * 0.5 * width * normalize(across));
    let own = mix(look.colour.rgb, look.warm.rgb, look.warm.w * clamp(s.finish.w, 0.0, 1.0));
    out.colour = mix(own, vec3<f32>(1.0), cold) * (1.0 + look.size.w * cold) * look.colour.a * min(s.start.w, 1.0) * look.size.x / width;
    out.across = side;
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // Soft at the edges. Added: no alpha, so nothing behind is hidden.
    return vec4<f32>(in.colour * (1.0 - in.across * in.across), 0.0);
}
