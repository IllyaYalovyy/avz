// Every preset avz ships, in the order `avz presets` lists them.
//
// This file is `include!`d by `src/render/preset.rs`, which is what lets a new
// preset be *only* files in this directory (RFC-001 G3). Adding one:
//
//   1. drop `<name>.wgsl` and `<name>.json` beside this file,
//   2. add one row below,
//   3. commit its golden hashes:
//      AVZ_UPDATE_GOLDEN=1 cargo test -p avz-core --test golden_frames
//
// Nothing outside `presets/` moves. `scripts/quality.d/96-a-preset-is-only-files-in-presets.sh`
// is what keeps that true.
//
// The `include_str!` paths are relative to *this* file, not to the module that
// includes it.

/// Every preset avz ships, in the order `avz presets` lists them.
pub const PRESETS: &[Preset] = &[
    Preset {
        name: "pulse",
        description: "minimal luminous rings with gentle bass movement and a clear center",
        source: include_str!("pulse.wgsl"),
        schema: include_str!("pulse.json"),
    },
    Preset {
        name: "nebula",
        description: "layered organic clouds with slow flow and restrained beat illumination",
        source: include_str!("nebula.wgsl"),
        schema: include_str!("nebula.json"),
    },
    Preset {
        name: "ribbons",
        description: "fine spectrum ribbons with smooth contours and localized glow",
        source: include_str!("ribbons.wgsl"),
        schema: include_str!("ribbons.json"),
    },
    Preset {
        name: "bars",
        description: "a compact spectrum panel with soft edges and a restrained color ramp",
        source: include_str!("bars.wgsl"),
        schema: include_str!("bars.json"),
    },
    Preset {
        name: "aurora",
        description: "translucent curtains of light with slow drift and continuous shimmer",
        source: include_str!("aurora.wgsl"),
        schema: include_str!("aurora.json"),
    },
    Preset {
        name: "halo",
        description: "a localized wash of light with soft highlights and gentle breathing",
        source: include_str!("halo.wgsl"),
        schema: include_str!("halo.json"),
    },
    Preset {
        name: "motes",
        description: "sparse dust in two depths, drifting with soft continuous glints",
        source: include_str!("motes.wgsl"),
        schema: include_str!("motes.json"),
    },
    Preset {
        name: "fireflies",
        description: "a few wandering lights with gentle independent breathing",
        source: include_str!("fireflies.wgsl"),
        schema: include_str!("fireflies.json"),
    },
    Preset {
        name: "mist",
        description: "low layered wisps that leave the upper picture clear",
        source: include_str!("mist.wgsl"),
        schema: include_str!("mist.json"),
    },
    Preset {
        name: "beam",
        description: "a soft textured shaft of light entering from a top corner",
        source: include_str!("beam.wgsl"),
        schema: include_str!("beam.json"),
    },
    Preset {
        name: "spectrum",
        description: "a smooth spectrum contour in a movable transparent panel",
        source: include_str!("spectrum.wgsl"),
        schema: include_str!("spectrum.json"),
    },
    Preset {
        name: "mirror",
        description: "spectrum bars mirrored around a baseline in a movable transparent panel",
        source: include_str!("mirror.wgsl"),
        schema: include_str!("mirror.json"),
    },
    Preset {
        name: "radial",
        description: "a circular spectrum with an open center and adjustable placement",
        source: include_str!("radial.wgsl"),
        schema: include_str!("radial.json"),
    },
];
