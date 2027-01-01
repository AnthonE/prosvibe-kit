// Weathering over StandardMaterial: bevy_pbr's own fragment with the base
// colour, roughness and normal worked on before the lighting.
//
// Uniforms and arithmetic only: no texture, no storage buffer, so WebGL2
// draws what the desktop does. Where a thing is, how it is turned and how big
// it is are read from the mesh's own transform, so one material serves every
// box of a kind.

import bevy_pbr::{
    render::{
        mesh_functions::{get_world_from_local, get_tag},
        pbr_functions::{alpha_discard, winding_corrected_front_facing},
        pbr_fragment::pbr_input_from_standard_material,
    },
    decal::clustered::apply_decals,
};

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

struct Weather {
    // x how far the mottle swings, y how far one thing's value strays from
    // the next's, z relief (1 as made, 0 flat), w the scale of it all.
    value: vec4<f32>,
    // rgb what a streak multiplies by, w how strong.
    streak: vec4<f32>,
    // rgb what grime multiplies by, w how strong.
    grime: vec4<f32>,
    // x how far up grime reaches m, y the ground's height, z 1: use it
    // (else the thing's own foot), w 1: the pattern has tie holes; under 0,
    // how strong the grain along each board is.
    foot: vec4<f32>,
    // x strength, y width m, z how much lighter worn is, w how much rougher.
    wear: vec4<f32>,
    // rgb what shows where the coat is gone, w how much of it does (0: the
    // colour itself, lighter).
    bare: vec4<f32>,
    // rgb what settles on top, w how much.
    dust: vec4<f32>,
    // xyz the mesh's middle, w its shape: 0 anything, 1 a box, 2 an upright
    // cylinder.
    centre: vec4<f32>,
    // xyz its half size, before the transform's scale; w 1: it moves.
    half: vec4<f32>,
    // Courses: x a block's length m, y its height, z half the joint's width,
    // w how far each course is shifted on the last (a share of a length).
    // x 0: none.
    course: vec4<f32>,
    // rgb what a joint multiplies by, w how far a block's value strays.
    joint: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> weather: Weather;

// Noise across a wall, cycles a metre: the fine mottle, the broad one.
const FINE: f32 = 0.65;
const BROAD: f32 = 0.17;
const STREAK_FREQ: f32 = 2.2;
// A tie hole's radius, m.
const TIE_R: f32 = 0.035;

// An integer hash: world coordinates run to hundreds of metres, where a
// fract(sin()) hash has lost its low bits.
fn hash3(c: vec3<i32>) -> f32 {
    var h = (bitcast<u32>(c.x) * 0x8da6b343u) ^ (bitcast<u32>(c.y) * 0xd8163841u) ^ (bitcast<u32>(c.z) * 0xcb1ab31fu);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h >> 8u) * (1.0 / 16777216.0);
}

fn vnoise(p: vec3<f32>) -> f32 {
    let i = vec3<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash3(i), hash3(i + vec3<i32>(1, 0, 0)), u.x);
    let b = mix(hash3(i + vec3<i32>(0, 1, 0)), hash3(i + vec3<i32>(1, 1, 0)), u.x);
    let c = mix(hash3(i + vec3<i32>(0, 0, 1)), hash3(i + vec3<i32>(1, 0, 1)), u.x);
    let d = mix(hash3(i + vec3<i32>(0, 1, 1)), hash3(i + vec3<i32>(1, 1, 1)), u.x);
    return mix(mix(a, b, u.y), mix(c, d, u.y), u.z);
}

// How much of a noise at `freq` cycles/m a pixel `px` metres across can
// carry: whole at six pixels a cycle, gone at two. Past that it is speckle
// that crawls as the camera moves.
fn band(px: f32, freq: f32) -> f32 {
    return clamp(1.5 - px * freq * 3.0, 0.0, 1.0);
}

// Value noise, faded to its mean where the pixel cannot carry it.
fn noise(p: vec3<f32>, freq: f32, px: f32) -> f32 {
    return mix(0.5, vnoise(p * freq), band(px, freq));
}

fn fbm(p: vec3<f32>, freq: f32, px: f32) -> f32 {
    return (noise(p, freq, px) * 0.5
        + noise(p + vec3<f32>(5.1), freq * 2.03, px) * 0.25
        + noise(p + vec3<f32>(9.7), freq * 4.07, px) * 0.125) / 0.875;
}

// How far a point on the surface is from the nearest edge, m: for each edge,
// the further of its two faces. `l` from the middle, `h` the half size. The
// foot's edges are left out unless it moves: there it meets the ground.
fn edge_distance(l: vec3<f32>, h: vec3<f32>, shape: f32, moves: bool) -> f32 {
    let d = abs(h - abs(l));
    let top = select(abs(h.y - l.y), d.y, moves);
    if shape > 1.5 {
        return max(abs(h.x - length(l.xz)), top);
    }
    return min(max(d.x, d.z), min(max(d.x, top), max(d.z, top)));
}

// Courses at `l`: x the joint (1 in it), y the block's own value (-1..1),
// z a tie hole (1 in it), w how deep the joint is, its sides sloped wide
// enough for a pixel to shade.
fn courses(l: vec3<f32>, n: vec3<f32>, h: vec3<f32>, shape: f32, px: f32) -> vec4<f32> {
    let an = abs(n);
    // From the corner, so a wall starts on a whole block.
    let q = l + h;
    var uv = q.xy;
    var size = weather.course.xy;
    var face = select(4, 5, n.z < 0.0);
    if an.y > 0.7 {
        // A top: laid flat, as it is on the sides if they are long boards,
        // else in squares.
        uv = q.xz;
        if weather.course.w < 1.0e-3 || size.y * 3.0 > size.x {
            size = vec2<f32>(size.x);
        }
        face = 3;
    } else if shape > 1.5 {
        // Round a cylinder: a whole number of blocks.
        let girth = 6.2831853 * h.x;
        uv = vec2<f32>((atan2(l.z, l.x) / 6.2831853 + 0.5) * girth, q.y);
        size.x = girth / max(round(girth / size.x), 1.0);
        face = 0;
    } else if an.x > an.z {
        uv = q.zy;
        face = select(1, 2, n.x < 0.0);
    }
    let row = floor(uv.y / size.y);
    let shifted = uv.x + fract(row * weather.course.w) * size.x;
    var col = floor(shifted / size.x);
    let g = vec2<f32>((shifted / size.x - col - 0.5) * size.x, (uv.y / size.y - row - 0.5) * size.y);
    if shape > 1.5 && face == 0 {
        // The last block round is the first again.
        let n_round = max(round(6.2831853 * h.x / size.x), 1.0);
        col = col - n_round * floor(col / n_round);
    }
    let w = weather.course.z;
    let edge = min(size.x * 0.5 - abs(g.x), size.y * 0.5 - abs(g.y));
    var joint = 1.0 - smoothstep(w, w + max(px, 0.002), edge);
    // Gone where it is thinner than a pixel: a far wall keeps its blocks'
    // values and loses the lines.
    joint *= clamp(w / max(px, 1.0e-4) * 1.5 - 0.3, 0.0, 1.0);
    let hole_d = length(abs(g) - size * 0.25);
    var hole = (1.0 - smoothstep(TIE_R, TIE_R + max(px, 0.002), hole_d)) * max(weather.foot.w, 0.0) * (1.0 - step(0.7, an.y));
    hole *= clamp(TIE_R / max(px, 1.0e-4) * 1.5 - 0.3, 0.0, 1.0);
    let own = hash3(vec3<i32>(i32(col) + 17, i32(row) * 3 + 5, face * 11));
    var value = own * 2.0 - 1.0;
    if weather.foot.w < 0.0 {
        // Grain: long down the board, fine across it, each board its own.
        let wander = vnoise(vec3<f32>(uv.x * 1.3, uv.y * 3.0, own * 91.0)) * 0.05;
        let fine = mix(0.5, vnoise(vec3<f32>(uv.x * 1.8, (uv.y + wander) * 75.0, own * 57.0)), band(px, 75.0));
        let wide = mix(0.5, vnoise(vec3<f32>(uv.x * 0.9, (uv.y + wander) * 24.0, own * 33.0)), band(px, 24.0));
        value += (fine * 0.6 + wide * 0.8 - 0.7) * -weather.foot.w;
    }
    let deep = (1.0 - smoothstep(w * 0.5, w + max(px * 3.0, 0.008), edge)) * clamp(w / max(px, 1.0e-4) - 0.5, 0.0, 1.0);
    return vec4<f32>(joint, value, hole, max(deep, hole));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);

    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );

    let scale = weather.value.w;
    let shape = weather.centre.w;
    let moves = weather.half.w > 0.5;
    let seed = f32(get_tag(in.instance_index) & 1023u);

    // The thing's own frame, in metres: its middle at 0, its turn undone,
    // its scale kept.
    let m = get_world_from_local(in.instance_index);
    let sizes = max(vec3<f32>(length(m[0].xyz), length(m[1].xyz), length(m[2].xyz)), vec3<f32>(1.0e-6));
    let ax = m[0].xyz / sizes.x;
    let ay = m[1].xyz / sizes.y;
    let az = m[2].xyz / sizes.z;
    let mid = (m * vec4<f32>(weather.centre.xyz, 1.0)).xyz;
    let wp = in.world_position.xyz;
    let d = wp - mid;
    let l = vec3<f32>(dot(d, ax), dot(d, ay), dot(d, az)) / scale;
    let h = weather.half.xyz * sizes / scale;

    // The face's own normal: the masks ask which way it faces, not which way
    // its map bumps.
    var ng = normalize(in.world_normal);
    if !winding_corrected_front_facing(pbr_input.flags, is_front) {
        ng = -ng;
    }
    let ln = vec3<f32>(dot(ng, ax), dot(ng, ay), dot(ng, az));

    // What stands still is stained in the world's frame, so a wall built of
    // boxes is stained as one. What moves is stained in its own, or the
    // stains would swim.
    var p = wp / scale;
    var n = ng;
    let reach_down = (abs(ax.y) * weather.half.x * sizes.x + abs(ay.y) * weather.half.y * sizes.y + abs(az.y) * weather.half.z * sizes.z);
    var foot = select(mid.y - reach_down, weather.foot.y, weather.foot.z > 0.5) / scale;
    if moves {
        p = l + vec3<f32>(seed * 3.7, 0.0, seed * 1.9);
        n = ln;
        foot = -h.y;
    }
    // The pixel's footprint, metres.
    let px = max(length(dpdx(p)), length(dpdy(p)));

    var c = pbr_input.material.base_color.rgb;
    var rough = pbr_input.material.perceptual_roughness;
    // How proud the surface is, metres: what the relief is shaded from.
    var proud = 0.0;

    // No two things one value, and no wall one value across.
    c *= 1.0 + weather.value.y * (hash3(vec3<i32>(i32(seed), 7, 3)) * 2.0 - 1.0);
    let fine = fbm(p, FINE, px) - 0.5;
    let broad = noise(p + vec3<f32>(31.0), BROAD, px) - 0.5;
    c *= max(1.0 + weather.value.x * (1.6 * fine + 1.2 * broad), 0.0);
    let grit = noise(p + vec3<f32>(3.0), 9.0, px) * 0.6 + noise(p, 31.0, px) * 0.4 - 0.5;
    c *= 1.0 + weather.value.x * 0.5 * grit;
    proud += grit * 0.005;
    // Past 1 the relief is the rock's own: lumps, not grit.
    let crag = max(weather.value.z - 1.0, 0.0);
    let lumps = noise(p + vec3<f32>(17.0), 1.6, px) * 0.6 + noise(p + vec3<f32>(29.0), 4.3, px) * 0.4;
    proud += crag * lumps * 0.07;
    c *= 1.0 + min(crag, 1.0) * 0.5 * (lumps - 0.5);

    // Blocks, boards or panels, each its own value, a joint between them.
    if weather.course.x > 0.0 {
        let k = courses(l, ln, h, shape, px);
        c *= 1.0 + weather.joint.w * k.y;
        c *= mix(vec3<f32>(1.0), weather.joint.rgb, k.x);
        c *= mix(1.0, 0.4, k.z);
        rough = mix(rough, 1.0, max(k.x, k.z) * 0.6);
        proud -= 0.006 * k.w;
    }

    // Grime up from the foot, in a ragged band: splash and soil.
    // Never more than most of a small thing.
    let tall = 2.0 * select(reach_down / scale, h.y, moves);
    let ragged = min(weather.foot.x, tall * 0.7) * (0.6 + 0.8 * noise(p + vec3<f32>(47.0), 0.8, px));
    let grime = (1.0 - smoothstep(0.0, max(ragged, 1.0e-3), p.y - foot)) * weather.grime.w * (1.0 - smoothstep(0.7, 0.9, n.y));
    c = mix(c, c * weather.grime.rgb, clamp(grime, 0.0, 1.0));

    // Streaks on the sides: noise long down the wall and narrow across it.
    let side = 1.0 - smoothstep(0.35, 0.7, abs(n.y));
    let across = p.x * -n.z + p.z * n.x;
    let s1 = mix(0.5, vnoise(vec3<f32>(across * STREAK_FREQ, p.y * 0.16, across * 0.11)), band(px, STREAK_FREQ));
    let s2 = mix(0.5, vnoise(vec3<f32>(across * STREAK_FREQ * 2.7 + 3.0, p.y * 0.35, 1.7)), band(px, STREAK_FREQ * 2.7));
    let streak = smoothstep(0.38, 0.78, s1 * 0.7 + s2 * 0.3) * side * weather.streak.w;
    c = mix(c, c * weather.streak.rgb, clamp(streak, 0.0, 1.0));

    // Wear along the edges: chipped concrete, paint worn to the metal.
    // Ragged, and gone where the band is thinner than a pixel.
    if shape > 0.5 {
        let width = max(weather.wear.y, 0.005);
        // Long stretches that got off lightly, and chips in the rest: one
        // noise alone is a dashed line.
        let luck = smoothstep(0.3, 0.75, noise(p + vec3<f32>(83.0), 1.9, px));
        let chips = 0.6 * noise(p, 0.45 / width, px) + 0.4 * noise(p + vec3<f32>(11.0), 1.7 / width, px);
        let reach = width * (0.2 + 2.0 * luck * smoothstep(0.35, 0.8, chips));
        var wear = (1.0 - smoothstep(reach * 0.5, reach + px, edge_distance(l, h, shape, moves))) * weather.wear.x;
        wear *= clamp(width / max(px, 1.0e-4) - 0.5, 0.0, 1.0);
        c = mix(c, mix(c * weather.wear.z, weather.bare.rgb * (0.8 + 0.4 * chips), weather.bare.w), wear);
        rough = clamp(rough + weather.wear.w * wear, 0.05, 1.0);
        proud -= 0.003 * wear;
    }

    // Dust, sand or snow on what faces up, in patches till there is enough
    // of it to cover.
    let up = smoothstep(0.82, 0.96, n.y);
    let heap = fbm(p + vec3<f32>(13.0), 0.6, px);
    let cut = mix(0.6, 0.0, weather.dust.w);
    let lies = up * smoothstep(cut - 0.12, cut + 0.12, heap) * min(weather.dust.w * 1.4, 1.0);
    c = mix(c, weather.dust.rgb * (0.85 + 0.3 * noise(p, 9.0, px)), lies);
    rough = mix(rough, 1.0, lies * 0.8);
    proud = mix(proud, heap * 0.02, lies);

    // The relief, off how `proud` changes across the screen (Mikkelsen's
    // bump mapping without tangents).
    let sx = dpdx(wp);
    let sy = dpdy(wp);
    let bump = proud * weather.value.z * scale;
    let bx = dpdx(bump);
    let by = dpdy(bump);
    let r1 = cross(sy, ng);
    let r2 = cross(ng, sx);
    let det = dot(sx, r1);
    var grad = sign(det) * (bx * r1 + by * r2);
    // No steeper than a slope of about 1 in 1.5: a pixel that straddles a
    // step has no slope to speak of, and came out black.
    let steep = length(grad) / max(abs(det), 1.0e-12);
    grad *= min(1.0, 0.65 / max(steep, 1.0e-4));
    let bent = abs(det) * ng - grad;
    if weather.value.z > 0.0 && dot(bent, bent) > 0.0 {
        pbr_input.N = normalize(pbr_input.N + normalize(bent) - ng);
    }

    pbr_input.material.base_color = vec4<f32>(c, pbr_input.material.base_color.a);
    pbr_input.material.perceptual_roughness = rough;
    // What is dusty or dirty is not bare metal.
    pbr_input.material.metallic *= 1.0 - max(lies, clamp(grime, 0.0, 1.0) * 0.7);

    apply_decals(&pbr_input);

@if(PREPASS_PIPELINE)
    let out = deferred_output(in, pbr_input);
@if(!PREPASS_PIPELINE)
    var out: FragmentOutput;
@if(!PREPASS_PIPELINE)
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
@if(!PREPASS_PIPELINE)
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
