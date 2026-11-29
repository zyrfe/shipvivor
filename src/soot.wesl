// The black smoke of burning oil, as soft sprites turned to the eye. Each reads one puff
// from a baked sheet of billows: red how thick the smoke is, green how well its tops
// are lit from above, blue how much a fire below lights it. The sun and the sky light
// it by those, and a fresh puff over a fierce fire glows from beneath.
import bevy_pbr::render::forward_io::{Vertex, decompress_vertex};
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, lights, fog};
import bevy_pbr::render::view_transformations::position_world_to_clip;
@if(TONEMAP_IN_SHADER) import bevy_core_pipeline::tonemapping::tone_mapping;

const PI: f32 = 3.14159265;
// The smoke of burning oil: near black, with a little brown in it.
const SOOT: vec3f = vec3f(0.045, 0.040, 0.036);
// Extinction through the thickest of a puff.
const OPACITY: f32 = 3.2;
// Puffs baked along each side of the sheet.
const SHEET: f32 = 2.;

struct PallLight {
    fire: vec4f,
}
@group(3) @binding(0) var<uniform> pall: PallLight;
@group(3) @binding(1) var billows: texture_2d<f32>;
@group(3) @binding(2) var billows_sampler: sampler;

struct SpriteVertex {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) centre: vec3f,
    @location(2) @interpolate(flat) tag: u32,
    @location(3) near: f32,
}

@vertex
fn vertex(in: Vertex) -> SpriteVertex {
    let local = decompress_vertex(in, in.instance_index);
    let model = get_world_from_local(in.instance_index);
    let centre = model[3].xyz;
    let radius = length(model[0].xyz);
    let tag = get_tag(in.instance_index);
    let seed = f32((tag >> 8u) & 255u);
    // Turned a little either way by its seed, so that no two puffs sit alike, but
    // never so far that the lit tops of its billows lie anywhere but up.
    let turn = (fract(seed * 0.618) - 0.5) * 0.9;
    let c = cos(turn);
    let s = sin(turn);
    let corner = vec2f(c * local.position.x - s * local.position.y, s * local.position.x + c * local.position.y);
    let eye = view.world_position;
    let back = normalize(eye - centre);
    let right = normalize(cross(vec3f(0., 1., 0.), back) + vec3f(1e-4, 0., 0.));
    let up = cross(back, right);
    // Drawn on the face of the puff nearest the eye rather than through its middle, so
    // that the sea cuts less of it where it lies on the water. Never past the eye.
    let gap = distance(eye, centre);
    let forward = min(radius * 0.7, max(gap - radius * 0.2 - 1., 0.));
    let world = centre + back * forward + (right * corner.x + up * corner.y) * radius;
    var out: SpriteVertex;
    out.position = position_world_to_clip(world);
    // Which puff on the sheet, and which way round it is drawn.
    let pick = (tag >> 8u) & 3u;
    let flip = select(1., -1., ((tag >> 10u) & 1u) == 1u);
    let cell = vec2f(f32(pick & 1u), f32(pick >> 1u));
    out.uv = (cell + (vec2f(local.position.x * flip, -local.position.y) * 0.5 + 0.5)) / SHEET;
    out.centre = centre;
    out.tag = tag;
    out.near = gap / max(radius, 0.01);
    return out;
}

@fragment
fn fragment(in: SpriteVertex) -> @location(0) vec4f {
    let baked = textureSample(billows, billows_sampler, in.uv);
    let thick = f32(in.tag & 255u) / 255.;
    let glow = f32((in.tag >> 16u) & 255u) / 255.;
    // Thinned as the eye comes into it, so it does not black out the whole view.
    let inside = smoothstep(0.4, 1.4, in.near);
    let alpha = (1. - exp(-baked.r * thick * OPACITY)) * inside;
    if alpha < 0.004 {
        discard;
    }
    var sun = vec3f(0.);
    var high = 0.5;
    if lights.n_directional_lights > 0u {
        sun = lights.directional_lights[0].color.rgb * view.exposure;
        high = max(lights.directional_lights[0].direction_to_light.y, 0.08);
    }
    let sky = lights.ambient_color.rgb * view.exposure;
    let lit = baked.g;
    var light = SOOT * (sun * (0.1 + 0.9 * lit) * high / PI + sky * (0.25 + 0.4 * lit));
    light += pall.fire.rgb * glow * baked.b * baked.b * 4.;
    var colour = vec4f(light, alpha);
    // Linear haze, as the rest of the scene has.
    if fog.mode == 1u {
        let span = max(fog.be.y - fog.be.x, 1.);
        let clear = clamp((fog.be.y - distance(in.centre, view.world_position)) / span, 0., 1.);
        colour = vec4f(mix(fog.base_color.rgb, colour.rgb, clear), colour.a);
    }
    @if(TONEMAP_IN_SHADER) {
        colour = tone_mapping(colour, view.color_grading);
    }
    return colour;
}
