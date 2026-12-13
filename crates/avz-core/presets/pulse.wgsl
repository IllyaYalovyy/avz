// Minimal luminous rings. Bounded audio displacement; frame time is the only clock.
// Parameter slots are declared in pulse.json. Output is premultiplied linear light.

struct Globals {
    time: f32,
    resolution: vec2<f32>,
    seed: f32,
    rms: f32,
    rms_env: f32,
    bass: f32,
    bass_env: f32,
    low_mid: f32,
    low_mid_env: f32,
    mid: f32,
    mid_env: f32,
    high: f32,
    high_env: f32,
    air: f32,
    air_env: f32,
    flux: f32,
    onset: f32,
    centroid: f32,
    pal: array<vec4<f32>, 5>,
    params: array<vec4<f32>, 8>,
}

@group(0) @binding(0) var<uniform> g: Globals;

const TAU: f32 = 6.2831853;

// The fullscreen triangle: three vertices, no vertex buffer, no index buffer.
// It covers the clip cube with one primitive, so no seam runs down the middle.
@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    let index = i32(vertex);
    let x = f32(index / 2) * 4.0 - 1.0;
    let y = f32(index & 1) * 4.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

// A seeded hash in 0..1. Two dimensions in, one out, no trigonometry: `sin`
// hashes differ between drivers, and golden frames would drift with them.
fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

// The accent ramp: `pal[1]` through `pal[4]`, walked by `t` in 0..1.
//
// `pal[0]` is the background and stays out of it, so a palette's darkest color
// never becomes a highlight.
fn accent(t: f32) -> vec3<f32> {
    let x = clamp(t, 0.0, 1.0) * 3.0;
    let stop = min(u32(x), 2u);
    return mix(g.pal[stop + 1u].rgb, g.pal[stop + 2u].rgb, x - f32(stop));
}

// A narrow, resolution-aware profile with a local soft halo.
fn stroke(d: f32, width: f32) -> f32 {
    return exp(-pow(d / width, 2.0));
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let short = min(g.resolution.x, g.resolution.y);
    let p = (position.xy - 0.5 * g.resolution) / short;
    let r = length(p);
    let pixel = 1.0 / short;
    let bass = clamp(g.bass_env * g.params[0].x, 0.0, 2.0);
    let radius = 0.19 + 0.018 * bass + 0.003 * g.onset;
    let width = max(0.0018, pixel * 0.75);
    let core = stroke(abs(r - radius), width);
    let halo = stroke(abs(r - radius), width * 5.0) * g.params[1].z * (0.08 + 0.12 * g.flux);

    // Audio changes a bounded offset, never the clock rate. This remains calm
    // at minute sixty as well as at second one.
    let phase = g.time * g.params[0].w * 0.10 + 0.025 * g.low_mid_env;
    let count = i32(g.params[0].y);
    var rings = 0.0;
    for (var i = 0; i < count; i++) {
        let lane = (f32(i) + 1.0) / f32(count + 1);
        let at = radius + 0.025 + lane * (0.09 + 0.002 * g.params[0].z * g.mid_env)
            + 0.004 * sin(phase * TAU + lane * 3.0);
        rings += stroke(abs(r - at), width * 0.65) * (1.0 - lane) * 0.24;
    }
    let angle = atan2(p.y, p.x);
    let highlight = pow(0.5 + 0.5 * cos(angle - phase), 12.0);
    let fine = hash21(position.xy + g.seed * 913.0) - 0.5;
    let texture = 1.0 + fine * g.params[1].y * g.air_env;
    let light = (core * 0.45 + halo + rings) * texture
        * (1.0 + 0.15 * g.onset * g.params[2].x)
        + core * highlight * g.high_env * g.params[1].x * 0.20;
    let tone = mix(accent(0.55), accent(0.25 + g.centroid * 0.45), 0.5);
    var color = tone * light * g.rms_env;
    color *= 1.0 - g.params[1].w * smoothstep(0.18, 0.65, r);
    color = max(color, vec3<f32>(0.0));
    color /= 1.0 + max(color.r, max(color.g, color.b));
    return vec4<f32>(color, max(color.r, max(color.g, color.b)));
}
