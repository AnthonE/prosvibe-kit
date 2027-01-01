// A gauge: health, mana, a level's progress. A well sunk into the panel (dark at its top, as a thing
// cut in is); the fill a glass of colour, lit along its upper half, a bright edge where it ends, a
// slow light moving through it; a mark each tick and a heavier one each so many, over the fill only;
// what was just lost left behind it a moment in another colour; a shield as a pale stretch past the
// fill; and the well's edge beating red while it's low. Upright, it fills from its foot and its top
// is a liquid's: in a round node, an orb.
//
// Nothing here reads a texture. Lengths are in the UI's own pixels, whatever the screen's scale.

import bevy_ui_render::ui_vertex_output::UiVertexOutput;
import bevy_render::globals::Globals;

@group(0) @binding(1) var<uniform> globals: Globals;

struct Gauge {
    // The fill at its foot and its top (linear).
    lo: vec4<f32>,
    hi: vec4<f32>,
    // What was just lost.
    lost: vec4<f32>,
    // The well.
    back: vec4<f32>,
    // x: the fill (0 to 1); y: where what was lost ends; z: a tick's share of the whole (0: none);
    // w: the shield's end.
    amount: vec4<f32>,
    // x: the low beat (0 to 1); y: the light's speed through it; z: every which tick is heavy;
    // w: 1 upright.
    live: vec4<f32>,
    // x: each corner's cut (px; 0: the node's radius); y: the screen's pixels to one of the UI's.
    shape: vec4<f32>,
}

@group(1) @binding(0) var<uniform> gauge: Gauge;

fn corner(p: vec2<f32>, v: vec4<f32>) -> f32 {
    if p.x < 0.0 {
        if p.y < 0.0 { return v.x; }
        return v.w;
    }
    if p.y < 0.0 { return v.y; }
    return v.z;
}

fn edge(p: vec2<f32>, h: vec2<f32>, cut: f32, radius: f32) -> f32 {
    if cut > 0.0 {
        let q = abs(p) - h;
        return max(max(q.x, q.y), (q.x + q.y + min(cut, min(h.x, h.y))) * 0.70710678);
    }
    let r = min(radius, min(h.x, h.y));
    let q = abs(p) - h + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let scale = max(gauge.shape.y, 0.01);
    let size = in.size / scale;
    let h = size * 0.5;
    let p = (in.uv - vec2<f32>(0.5)) * size;
    let d = edge(p, h, gauge.shape.x, corner(p, in.border_radius_x) / scale);
    let cover = clamp(0.5 - d * scale, 0.0, 1.0);
    if cover <= 0.0 {
        discard;
    }
    let inside = -d;
    let upright = gauge.live.w > 0.5;
    let v = in.uv.y;
    // Along the way it fills, and how long that is.
    let long = max(select(size.x, size.y, upright), 1.0);
    let px = 1.0 / long;
    let fill = gauge.amount.x;
    var u = in.uv.x;
    if upright {
        // A liquid's top: two slow swells, still when it's full or empty.
        let swell = sin(p.x * 0.11 + globals.time * 1.7) + 0.6 * sin(p.x * 0.19 - globals.time * 2.3);
        u = 1.0 - v + swell * 1.1 * px * smoothstep(0.0, 0.05, fill) * smoothstep(0.0, 0.03, 1.0 - fill);
    }

    // The well: darker at its top, a beat of red at its edge while the fill is low.
    var color = gauge.back.rgb * (0.55 + 0.45 * smoothstep(0.0, 0.7, v));
    let beat = gauge.live.x * (0.5 + 0.5 * sin(globals.time * 6.0));
    color += vec3<f32>(0.55, 0.03, 0.02) * beat * exp(-inside / 5.0);

    // What was just lost.
    let lost = step(u, gauge.amount.y) * step(fill, u);
    color = mix(color, gauge.lost.rgb * (0.75 + 0.25 * (1.0 - v)), lost * gauge.lost.a);
    // The shield, past the fill.
    let shield = step(u, gauge.amount.w) * step(fill, u);
    color = mix(color, vec3<f32>(0.80, 0.84, 0.88) * (1.0 - 0.35 * v), shield);

    // The fill: a glass of its colour.
    let aa = 0.5 * px / scale;
    let on = (1.0 - smoothstep(fill - aa, fill + aa, u)) * step(1e-4, fill);
    var glass = mix(gauge.hi.rgb, gauge.lo.rgb, smoothstep(0.0, 1.0, v));
    let wave = sin(u * long * 0.045 - globals.time * gauge.live.y) * 0.5 + 0.5;
    if upright {
        // A ball of it: dark round its edge, lit from the top left.
        let deep = clamp(inside / min(h.x, h.y), 0.0, 1.0);
        glass *= 0.35 + 0.65 * smoothstep(0.0, 0.55, deep);
        let smoke = sin(p.x * 0.07 + globals.time * 0.6 + sin(p.y * 0.06 - globals.time * 0.5) * 2.0);
        glass += gauge.hi.rgb * 0.22 * (0.5 + 0.5 * smoke) * deep;
    } else {
        // Lit along its upper half, the light falling off under a hard line; a dark foot.
        let gloss = (1.0 - smoothstep(0.38, 0.52, v)) * (0.20 + 0.16 * (1.0 - v / 0.5));
        glass += vec3<f32>(gloss);
        glass *= 1.0 - 0.28 * smoothstep(0.62, 1.0, v);
        // A slow light through it.
        glass += gauge.hi.rgb * 0.10 * wave * wave * (1.0 - v);
    }
    // A bright edge where it ends (not at the full end).
    let tip = (1.0 - smoothstep(0.0, 2.5 * px, fill - u)) * step(u, fill) * step(fill, 0.995);
    glass += mix(gauge.hi.rgb, vec3<f32>(1.0), 0.5) * 0.55 * tip;
    // The ticks, over the fill: a hair each, a heavier and taller one each `live.z`.
    if gauge.amount.z > 0.0 && gauge.amount.z * long > 2.5 {
        let k = u / gauge.amount.z;
        let which = round(k);
        let near = abs(k - which) * gauge.amount.z * long;
        if which > 0.5 && which * gauge.amount.z < 0.999 {
            let group = which / max(gauge.live.z, 1.0);
            let heavy = step(abs(group - round(group)), 0.01);
            let half = mix(0.5, 1.0, heavy);
            let across = select(v, in.uv.x, upright);
            let line = (1.0 - smoothstep(half - 0.5, half + 0.5, near)) * step(across, mix(0.55, 1.0, heavy));
            glass = mix(glass, vec3<f32>(0.0), line * mix(0.55, 0.85, heavy));
        }
    }
    color = mix(color, glass, on);

    // The edge: a dark line round it all, and shade under the well's top edge.
    let rim = 1.0 - smoothstep(0.5, 1.5, inside);
    color = mix(color, vec3<f32>(0.0), rim * 0.85);
    color *= 1.0 - 0.35 * (1.0 - smoothstep(0.0, 0.22, v)) * (1.0 - on * 0.6);
    if upright {
        // The glass it's in: a light on its shoulder, over the liquid and the empty part.
        let q = (p / h - vec2<f32>(-0.34, -0.50)) * vec2<f32>(1.0, 1.7);
        color += vec3<f32>(0.30) * exp(-dot(q, q) * 9.0);
        color += vec3<f32>(0.05) * (1.0 - smoothstep(0.0, 6.0, abs(inside - 5.0))) * smoothstep(0.2, 1.0, v);
    }
    return vec4<f32>(color, mix(gauge.back.a, 1.0, max(on, max(lost * gauge.lost.a, shield))) * cover);
}
