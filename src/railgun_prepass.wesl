// The depth, shadow and normal passes of a hull a railgun slug went through: each
// tunnel is cut out of them too, so the sea behind shows through it and light falls
// through it.
import bevy_pbr::prepass::io as prepass_io;
import bevy_pbr::render::pbr_prepass_functions;

struct Tunnels {
    a: array<vec4f, 6>,
    b: array<vec4f, 6>,
    count: vec4f,
}
@group(3) @binding(100) var<uniform> tunnels: Tunnels;

fn to_segment(p: vec3f, a: vec3f, b: vec3f) -> f32 {
    let ab = b - a;
    let t = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-6), 0.0, 1.0);
    return distance(p, a + ab * t);
}

fn bored(p: vec3f) -> bool {
    let count = u32(tunnels.count.x);
    for (var i = 0u; i < 6u; i++) {
        if i < count {
            let r = max(tunnels.a[i].w, 0.01);
            if to_segment(p, tunnels.a[i].xyz, tunnels.b[i].xyz) < r {
                return true;
            }
        }
    }
    return false;
}

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: prepass_io::VertexOutput) -> prepass_io::FragmentOutput {
    if bored(in.world_position.xyz) {
        discard;
    }
    var out: prepass_io::FragmentOutput;
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
@if(NORMAL_PREPASS)
    out.normal = vec4(normalize(in.world_normal) * 0.5 + vec3(0.5), 1.0);
@if(MOTION_VECTOR_PREPASS)
    out.motion_vector = pbr_prepass_functions::calculate_motion_vector(in.world_position, in.previous_world_position);
    return out;
}
@else
@fragment
fn fragment(in: prepass_io::VertexOutput) {
    if bored(in.world_position.xyz) {
        discard;
    }
}
