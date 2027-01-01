// Grass: StandardMaterial with a vertex stage that moves the cards (wind,
// footprints, a blast's shock, the fade into the distance) and a fragment
// stage that cuts them out of the blade sheet. The prepass is this same file,
// so depth is laid exactly where the colour is drawn.
//
// No storage buffer and no compute: what changes a frame is a 4x1 texture, so
// WebGL2 draws what the desktop does.

import bevy_pbr::{
    render::{
        mesh_functions,
        mesh_view_bindings::view,
        view_transformations::position_world_to_clip,
    },
};

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, UncompressedVertex, VertexOutput, FragmentOutput, decompress_vertex};
@else
import bevy_pbr::render::{
    forward_io::{Vertex, UncompressedVertex, VertexOutput, FragmentOutput, decompress_vertex},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
import bevy_pbr::render::pbr_prepass_functions::calculate_motion_vector;

struct Meadow {
    // x how far a tuft's tip bends in a full wind m, y a tuft's height m,
    // z how fast it sways rad/s, w how far it flutters m.
    sway: vec4<f32>,
    // x where the cover starts to thin m, y where the last has gone m.
    fade: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> meadow: Meadow;
// Written every frame: [0] the wind's way x z, its strength, the clock;
// [1] the footprints' window: its middle x z, its edge m, the last frame's
// seconds; [2] a blast: x z, its push, seconds since.
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var state: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var trodden: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var trodden_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var blades: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var blades_sampler: sampler;

const TAU: f32 = 6.2831853;
// A blast's front, m/s, and how far it is felt, m.
const SHOCK_MS: f32 = 60.0;
const SHOCK_M: f32 = 45.0;

fn is_ortho() -> bool {
    return view.clip_from_view[3].w == 1.0;
}

// How far into the fade a card is, 0..1: each at its own distance, so the
// cover thins rather than ending on a line.
fn fade_at(at: vec3<f32>, rand: f32) -> f32 {
    if is_ortho() {
        return 0.0;
    }
    let span = max(meadow.fade.y - meadow.fade.x, 0.01);
    let start = meadow.fade.x + span * 0.5 * rand;
    return clamp((distance(at, view.world_position) - start) / (span * 0.5), 0.0, 1.0);
}

// How far a vertex `h` metres up its card is moved, `back` seconds ago.
fn displace(at: vec3<f32>, h: f32, rand: f32, back: f32) -> vec3<f32> {
    if h <= 0.0 {
        return vec3<f32>(0.0);
    }
    let s0 = textureLoad(state, vec2<i32>(0, 0), 0);
    let dir = s0.xy;
    let strength = s0.z;
    let t = s0.w - back;
    let perp = vec2<f32>(-dir.y, dir.x);
    let along = dot(at.xz, dir);

    // Gusts travelling downwind, wavering across it.
    let gust = 0.55 + 0.45 * sin(along * 0.11 - t * 0.9 + sin(dot(at.xz, perp) * 0.05 + t * 0.13) * 1.5);
    let k = clamp(h / max(meadow.sway.y, 0.01), 0.0, 2.5);
    let w = meadow.sway.z;
    let osc = sin(t * w + rand * TAU + along * 0.35);
    // The tip travels with the square of its height, as a stem bends.
    let bend = meadow.sway.x * k * k * strength * (0.75 * gust + 0.35 * osc);
    let fphase = t * w * 3.7 + dot(at, vec3<f32>(2.1, 1.7, 2.9)) + rand * TAU;
    let flutter = meadow.sway.w * k * (0.3 + strength) * sin(fphase);
    var off = vec3<f32>(dir.x * bend + perp.x * flutter, flutter * 0.4, dir.y * bend + perp.y * flutter);

    // A blast: a front running out that flattens what it passes and lets it
    // spring back.
    var push = 0.0;
    let s2 = textureLoad(state, vec2<i32>(2, 0), 0);
    if s2.z > 0.0 {
        let rel = at.xz - s2.xy;
        let d = length(rel);
        let since = s2.w - back - d / SHOCK_MS;
        if since > 0.0 && d < SHOCK_M {
            let fall = 1.0 - smoothstep(5.0, SHOCK_M, d);
            let p = meadow.sway.x * k * k * s2.z * fall * exp(-since / 0.45) * cos(since * 9.0);
            let away = rel / max(d, 0.5);
            off += vec3<f32>(away.x * p, 0.0, away.y * p);
            push = abs(p);
        }
    }
    // Bending a stem shortens it: the tip swings on an arc.
    let swing = abs(bend) + push;
    off.y -= min(swing * swing / max(2.0 * h, 0.05), 0.5 * h);

    // Flattened where something walked, each card its own way.
    let s1 = textureLoad(state, vec2<i32>(1, 0), 0);
    let rel = at.xz - s1.xy;
    let edge = clamp((s1.z * 0.5 - max(abs(rel.x), abs(rel.y))) * 0.5, 0.0, 1.0);
    let tr = textureSampleLevel(trodden, trodden_sampler, at.xz / max(s1.z, 1.0), 0.0).r * edge;
    let a = rand * TAU;
    off = off * (1.0 - tr) + vec3<f32>(cos(a) * 0.7 * h, -0.75 * h, sin(a) * 0.7 * h) * tr;

    let f = fade_at(at, rand);
    return off * (1.0 - f) - vec3<f32>(0.0, h * f, 0.0);
}

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    let v = decompress_vertex(packed, packed.instance_index);
    let at = mesh_functions::mesh_position_local_to_world(
        mesh_functions::get_world_from_local(packed.instance_index), vec4<f32>(v.position, 1.0)).xyz;
    // The second uv is the height above the root and the card's own number.
    let moved = at + displace(at, v.uv_b.x, v.uv_b.y, 0.0);

    var out: VertexOutput;
    out.world_position = vec4<f32>(moved, 1.0);
    out.position = position_world_to_clip(moved);
@if(PREPASS_PIPELINE && UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
@if(!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, packed.instance_index);
    out.uv = v.uv;
    out.uv_b = v.uv_b;
    out.color = v.color;
@if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS) {
    let was = mesh_functions::mesh_position_local_to_world(
        mesh_functions::get_previous_world_from_local(packed.instance_index), vec4<f32>(v.position, 1.0)).xyz;
    let back = textureLoad(state, vec2<i32>(1, 0), 0).w;
    out.previous_world_position = vec4<f32>(was + displace(was, v.uv_b.x, v.uv_b.y, back), 1.0);
}
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        packed.instance_index, mesh_functions::get_world_from_local(packed.instance_index)[3]);
    return out;
}

// The blade sheet here, its alpha sharpened to an edge a pixel wide and the
// cards seen edge-on faded away. Takes derivatives: call it first.
fn blade(uv: vec2<f32>, at: vec3<f32>) -> vec4<f32> {
    let k = exp2(view.mip_bias);
    var c = textureSampleGrad(blades, blades_sampler, uv, dpdx(uv) * k, dpdy(uv) * k);
    let soft = max(fwidth(c.a), 1.0e-3);
    let n = cross(dpdx(at), dpdy(at));
    let v = view.world_position - at;
    let facing = abs(dot(n, v)) / max(length(n) * length(v), 1.0e-8);
    // You look down at grass, and from above every card is near edge-on: cut
    // only the worst.
    let keep = select(smoothstep(0.03, 0.13, facing), 1.0, is_ortho());
    c.a = clamp((c.a * keep - 0.5) / soft + 0.5, 0.0, 1.0);
    return c;
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    var c = blade(in.uv, in.world_position.xyz);
    // Depth already laid is laid for the whole pixel: cover the same, or what
    // is behind the grass shows round every blade.
@if(DEPTH_PREPASS)
    c.a = step(0.5, c.a);
    // Every face lit as the front: a card's normal is its tuft's, the same
    // from either side.
    var pbr_input = pbr_input_from_standard_material(in, true);
    if c.a < 0.05 {
        discard;
    }
    pbr_input.material.base_color = vec4<f32>(pbr_input.material.base_color.rgb * c.rgb, c.a);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    // How much of the pixel it covers, for MSAA.
    out.color.a = c.a;
    return out;
}

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    if blade(in.uv, in.world_position.xyz).a < 0.5 {
        discard;
    }
    var out: FragmentOutput;
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
@if(NORMAL_PREPASS)
    out.normal = vec4(normalize(in.world_normal) * 0.5 + vec3(0.5), 1.0);
@if(MOTION_VECTOR_PREPASS)
    out.motion_vector = calculate_motion_vector(in.world_position, in.previous_world_position);
    return out;
}

@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) {
    if blade(in.uv, in.world_position.xyz).a < 0.5 {
        discard;
    }
}
