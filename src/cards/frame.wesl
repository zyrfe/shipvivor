import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(1) @binding(0) var<uniform> rim: vec4<f32>;

// Integrate the signed edge distance across a screen pixel at the current tilt.
fn coverage(distance: f32) -> f32 {
    return saturate(0.5 - distance / max(fwidth(distance), 0.001));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let point = (in.uv - 0.5) * in.size;
    let unit = in.border_radius_x.x / 5.0; // The node has a five-unit corner radius.
    // Rasterize a little beyond the painted edge so the outside half of its
    // coverage ramp survives clipping against the material's rectangular quad.
    let bleed = max(length(dpdx(point)), length(dpdy(point)));
    let near = 0.5 * in.size - abs(point) - bleed;
    let radius = in.border_radius_x.x;
    let q = vec2(radius) - near;
    let edge = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;

    let navy = vec3(0.00368, 0.01161, 0.01938);
    var color = mix(rim.rgb, navy, coverage(edge + unit));
    let at_corner = max(near.x, near.y) - 23.0 * unit;
    let binding = coverage(max(at_corner, -edge - 3.0 * unit));
    color = mix(color, vec3(0.638, 0.462, 0.205), binding);
    let pin = length(near - vec2(4.6 * unit)) - 1.55 * unit;
    color = mix(color, vec3(0.871, 0.680, 0.356), coverage(pin));
    return vec4(color, coverage(edge) * rim.a);
}
