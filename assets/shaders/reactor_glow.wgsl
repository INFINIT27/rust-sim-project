// The plasma's glow (`src/render/reactor.rs`), and the coils' field, whose colour is its corners' own: a surface as a thin shining shell you can see
// through, added to what is behind. Such a shell is brighter where it is seen edge on, as the line of
// sight runs further through it: by one over the cosine of the angle, up to a limit.

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
}

// How many times brighter than face on the rim may be.
const RIM: f32 = 7.0;

// linear colour, and brightness face on
@group(2) @binding(0) var<uniform> colour: vec4<f32>;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let to_eye = normalize(view.world_position - in.world_position.xyz);
    let facing = abs(dot(normalize(in.world_normal), to_eye));
    let through = 1.0 / max(facing, 1.0 / RIM);
    var own = colour.rgb;
#ifdef VERTEX_COLORS
    own *= in.color.rgb;
#endif
    return vec4<f32>(own * colour.a * through, 0.0);
}
