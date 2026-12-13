// motes — drifting dust, barely lit (issue #46).
//
// Sparse dust motes in two depth layers, drifting slowly on one seeded
// heading, the way dust crosses a shaft of afternoon light. The mids lift
// them gently into view, the air band gives them continuous glints, and hits
// do nothing at all — this is the quietest preset avz ships,
// an atmosphere over a background rather than a visual.
//
// Determinism: drift is linear in frame time along a fixed heading; every
// mote is a hash of its lattice cell (AGENTS.md). Output is linear and
// **premultiplied** (VISION.md §5.3); silence settles the dust to nothing.
//
//   params[0].x  density       params[1].x  twinkle
//   params[0].y  size          params[1].y  tint
//   params[0].z  drift         params[1].z  glow
//   params[0].w  heading       params[1].w  brightness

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

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn accent(t: f32) -> vec3<f32> {
    let x = clamp(t, 0.0, 1.0) * 3.0;
    let stop = min(u32(x), 2u);
    return mix(g.pal[stop + 1u].rgb, g.pal[stop + 2u].rgb, x - f32(stop));
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    let index = i32(vertex);
    let x = f32(index / 2) * 4.0 - 1.0;
    let y = f32(index & 1) * 4.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let density = g.params[0].x;
    let size = g.params[0].y;
    let drift = g.params[0].z;
    let heading = g.params[0].w;
    let twinkle = g.params[1].x;
    let tint = g.params[1].y;
    let glow = g.params[1].z;
    let brightness = g.params[1].w;

    let p = (position.xy - 0.5 * g.resolution) / min(g.resolution.x, g.resolution.y);
    let dir = vec2<f32>(cos(heading * TAU), sin(heading * TAU));
    var color = vec3<f32>(0.0);
    for (var layer = 0; layer < 2; layer++) {
        let l = f32(layer);
        let cells = (7.0 + 5.0 * l) * sqrt(max(density, 1e-3));
        let q = p * cells - dir * g.time * drift * (1.0 - 0.4 * l) * cells + l * 53.0;
        let home = floor(q);
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let cell = home + vec2<f32>(f32(x), f32(y));
                let deal = hash21(cell + g.seed);
                if deal > 0.22 { continue; }
                let at = vec2<f32>(
                    hash21(cell + vec2<f32>(g.seed, 3.1)),
                    hash21(cell + vec2<f32>(7.9, g.seed)),
                ) * 0.6 + 0.2;
                let d = length(q - cell - at) / cells;
                let radius = max(size * (0.5 + deal) * (1.0 - 0.35 * l), 0.65 / min(g.resolution.x, g.resolution.y));
                // Compact support fits the neighbour search even at maximum size.
                let support = 0.7 / cells;
                let cut = 1.0 - smoothstep(support * 0.65, support, d);
                let speck = exp(-pow(d / radius, 2.0));
                let halo = glow * exp(-pow(d / (radius * 2.5), 2.0)) * 0.12;
                let wink = 0.85 + 0.15 * sin(g.time * (0.5 + deal) + deal * TAU * 19.0);
                let sparkle = mix(1.0, wink, clamp(twinkle * g.air_env, 0.0, 1.0));
                let dust = mix(vec3<f32>(0.85, 0.88, 0.9), accent(0.4 + deal), tint);
                color += dust * (speck + halo) * cut * sparkle * (1.0 - 0.4 * l);
            }
        }
    }

    // The mids lift the dust into view; silence settles it.
    color *= brightness * (0.2 + 0.5 * g.mid_env + 0.3 * g.rms_env) * g.rms_env;
    color = max(color, vec3<f32>(0.0));
    // Roll highlights off without clipping individual color channels.
    color /= 1.0 + max(color.r, max(color.g, color.b));

    let alpha = clamp(max(color.r, max(color.g, color.b)), 0.0, 1.0);
    return vec4<f32>(color, alpha);
}
