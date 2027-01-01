// A cooldown, over an icon: a shade that a hand sweeps away clockwise from the top, bright along the
// hand, and a flash when it's done. Nothing here reads a texture.

import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Clock {
    // The shade, and the hand's light.
    shade: vec4<f32>,
    light: vec4<f32>,
    // x: how much is left (1 to 0); y: the flash; z: each corner's cut (px; 0: the node's radius);
    // w: the screen's pixels to one of the UI's.
    state: vec4<f32>,
}

@group(1) @binding(0) var<uniform> clock: Clock;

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
    let scale = max(clock.state.w, 0.01);
    let size = in.size / scale;
    let p = (in.uv - vec2<f32>(0.5)) * size;
    let d = edge(p, size * 0.5, clock.state.z, corner(p, in.border_radius_x) / scale);
    let cover = clamp(0.5 - d * scale, 0.0, 1.0);
    let left = clock.state.x;
    if cover <= 0.0 || (left <= 0.0 && clock.state.y <= 0.0) {
        discard;
    }
    let far = length(p);
    // Round from the top, clockwise, 0 to 1; gone up to where the hand is. The middle, where the
    // angle means nothing, goes the hand's way.
    let round = fract(atan2(p.x, -p.y + 1e-4) / 6.2831853 + 1.0);
    let at = 1.0 - left;
    // The screen's pixels from the hand, along the circle.
    let past = (round - at) * 6.2831853 * max(far, 1.0) * scale;
    let covered = select(smoothstep(-0.5, 0.5, past), 1.0, left >= 0.9999) * step(1e-5, left);
    var a = clock.shade.a * covered;
    var rgb = clock.shade.rgb;
    // The two hands: where it has got to, and the one at the top it will end on.
    let way = vec2<f32>(sin(at * 6.2831853), -cos(at * 6.2831853));
    let hand = (1.0 - smoothstep(0.3, 1.5, abs(p.x * way.y - p.y * way.x))) * step(0.0, dot(p, way));
    let top = (1.0 - smoothstep(0.3, 1.2, abs(p.x))) * step(p.y, 0.0) * 0.45;
    let lit = max(hand, top) * clock.light.a * step(1e-5, left) * step(left, 0.9999);
    // The flash: from the edge in.
    let flash = clock.state.y * clock.light.a * (0.35 + 0.65 * exp(d / 7.0));
    let k = clamp(lit + flash, 0.0, 1.0);
    rgb = mix(rgb, clock.light.rgb, k / max(k + a * (1.0 - k), 1e-4));
    a = k + a * (1.0 - k);
    return vec4<f32>(rgb, a * cover);
}
