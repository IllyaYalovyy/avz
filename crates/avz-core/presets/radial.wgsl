// a circular spectrum with an open center and adjustable placement.
// No source image or video is sampled or changed; output is premultiplied light.
// Parameters and slots are declared in the adjacent JSON schema.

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

// This frame's coarse spectrum: 512 log-spaced buckets from 20 Hz to 16 kHz,
// each in 0..1 after the global normalization (`analysis::spectrum`).
@group(0) @binding(3) var spectrum: texture_2d<f32>;

// The palette's accent ramp, as `ribbons` walks it: pal[1] through pal[4],
// leaving pal[0] to the backdrop so the panel never dissolves into it.
fn accent(t: f32) -> vec3<f32> {
    let x = clamp(t, 0.0, 1.0) * 3.0;
    let stop = min(u32(x), 2u);
    return mix(g.pal[stop + 1u].rgb, g.pal[stop + 2u].rgb, x - f32(stop));
}

// One bucket of the spectrum, interpolated between the two texels `at` falls
// between. `at` is in buckets, and reads off either end clamp to the edge.
fn bucket(at: f32, buckets: i32) -> f32 {
    let low = i32(floor(at));
    let t = at - floor(at);
    let a = textureLoad(spectrum, vec2<i32>(clamp(low, 0, buckets - 1), 0), 0).r;
    let b = textureLoad(spectrum, vec2<i32>(clamp(low + 1, 0, buckets - 1), 0), 0).r;
    return mix(a, b, t);
}

// A bar's level: its slice of the spectrum, averaged over four evenly spaced
// taps. Four fixed taps rather than a loop over the slice: `bar_count` is a
// user's knob, and a loop whose length the user sets would let one parameter
// multiply the frame time (the reasoning `ribbons` applies to `blur`).
fn bar_level(bar: f32, count: f32) -> f32 {
    let buckets = i32(textureDimensions(spectrum).x);
    let span = f32(buckets - 1) / count;
    let start = bar * span;

    var sum = 0.0;
    for (var tap = 0; tap < 4; tap++) {
        let at = start + span * (f32(tap) + 0.5) / 4.0;
        sum += bucket(at, buckets);
    }
    return clamp(sum / 4.0, 0.0, 1.0);
}

// Where the panel's top-left corner sits, from the anchor's nine-grid index:
// column = index % 3 (left, center, right), row = index / 3 (top, center,
// bottom) — `config::Position::ALL` order, which the schema's variant list
// repeats verbatim.
fn panel_origin(anchor: i32, panel: vec2<f32>, margin: f32) -> vec2<f32> {
    let column = anchor % 3;
    let row = anchor / 3;

    var origin = vec2<f32>(0.0);
    switch column {
        case 0: { origin.x = margin; }
        case 1: { origin.x = (g.resolution.x - panel.x) * 0.5; }
        default: { origin.x = g.resolution.x - margin - panel.x; }
    }
    switch row {
        case 0: { origin.y = margin; }
        case 1: { origin.y = (g.resolution.y - panel.y) * 0.5; }
        default: { origin.y = g.resolution.y - margin - panel.y; }
    }
    return origin;
}

// The fullscreen triangle: three vertices, no vertex buffer, no index buffer.
@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    let index = i32(vertex);
    let x = f32(index / 2) * 4.0 - 1.0;
    let y = f32(index & 1) * 4.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let anchor = i32(g.params[0].x + 0.5);
    let panel = vec2<f32>(g.params[0].y, g.params[0].z) * g.resolution;
    let margin = g.params[0].w * min(g.resolution.x, g.resolution.y);
    let local = position.xy - panel_origin(anchor, panel, margin);
    if any(local < vec2<f32>(0.0)) || any(local > panel) { return vec4<f32>(0.0); }
    let count = g.params[1].x;
    let detail = g.params[1].y;
    let glow = g.params[1].z;
    let brightness = g.params[1].w;
    let opacity = g.params[2].x;
    let short = min(panel.x, panel.y);
    let p = (local - panel * 0.5) / short;
    let r = length(p);
    // Fully clear center for cover artwork. Both sides carry bass below,
    // treble above, closing the frequency seam at both poles.
    if r < 0.245 { return vec4<f32>(0.0); }
    let frequency = acos(clamp(p.y / max(r, 0.0001), -1.0, 1.0)) / 3.14159265;
    let bar_at = min(frequency * count, count - 0.0001);
    let level = bar_level(floor(bar_at), count);
    let pitch = fract(bar_at);
    let aa = min(count / (3.14159265 * max(r * short, 1.0)), 0.25);
    let sides = smoothstep(detail * 0.5 - aa, detail * 0.5 + aa, pitch)
        * (1.0 - smoothstep(1.0 - detail * 0.5 - aa, 1.0 - detail * 0.5 + aa, pitch));
    let edge = 0.75 / short;
    let outer = 0.26 + 0.18 * level;
    let lit = smoothstep(0.26 - edge, 0.26 + edge, r)
        * (1.0 - smoothstep(outer - edge, outer + edge, r));
    let halo = glow * exp(-pow((r - outer) * short / 2.0, 2.0)) * 0.15
        * smoothstep(0.25, 0.26, r);
    let energy = (lit + halo) * sides * smoothstep(0.0, 0.03, level);
    var color = accent(0.35 + frequency * 0.25 + g.centroid * 0.1) * energy * brightness;
    color /= 1.0 + max(color.r, max(color.g, color.b));
    color *= opacity;
    return vec4<f32>(color, max(color.r, max(color.g, color.b)));
}
