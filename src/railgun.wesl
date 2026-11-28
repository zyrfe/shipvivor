// A hull a railgun slug went through: each slug's tunnel is cut clean out of her, so
// the sea and sky show through, and its rim glows from the heat of it and cools to a
// scorched ring.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

struct Tunnels {
    // Each tunnel's entry in the world, and its radius in metres.
    a: array<vec4f, 6>,
    // Each tunnel's exit in the world, and how hot its rim still is, from 1 to 0.
    b: array<vec4f, 6>,
    // How many tunnels are in use.
    count: vec4f,
}
@group(3) @binding(100) var<uniform> tunnels: Tunnels;

const HOT: vec3f = vec3f(9.0, 4.2, 1.4);
const ARC: vec3f = vec3f(1.6, 3.4, 9.0);

// Distance from `p` to the segment from `a` to `b`.
fn to_segment(p: vec3f, a: vec3f, b: vec3f) -> f32 {
    let ab = b - a;
    let t = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-6), 0.0, 1.0);
    return distance(p, a + ab * t);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let p = in.world_position.xyz;
    // The nearest tunnel, as a share of its radius, and its heat.
    var near = 1e6;
    var heat = 0.0;
    let count = u32(tunnels.count.x);
    for (var i = 0u; i < 6u; i++) {
        if i < count {
            let r = max(tunnels.a[i].w, 0.01);
            let d = to_segment(p, tunnels.a[i].xyz, tunnels.b[i].xyz) / r;
            if d < near {
                near = d;
                heat = tunnels.b[i].w;
            }
        }
    }
    if near < 1.0 {
        discard;
    }

    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );
    // Soot round the hole, the steel at its lip burnt bare and blued.
    let soot = smoothstep(2.3, 1.15, near);
    pbr_input.material.base_color = vec4f(
        mix(pbr_input.material.base_color.rgb, vec3f(0.035, 0.03, 0.028), soot * 0.85),
        pbr_input.material.base_color.a
    );
    var lit: vec4f;
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        lit = apply_pbr_lighting(pbr_input);
    } else {
        lit = pbr_input.material.base_color;
    }
    // The lip glows white-orange while it is hot, with a blue flicker of the arc in the
    // first moments, and cools to a dull red before it goes dark.
    let lip = smoothstep(1.45, 1.0, near);
    let glow = HOT * heat * heat + ARC * pow(heat, 8.0);
    let color = vec4f(lit.rgb + glow * lip, lit.a);

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, color);
    return out;
}
