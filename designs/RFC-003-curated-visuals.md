# RFC-003: A Curated Visual Library

| Field | Value |
|---|---|
| Status | Implemented locally (2026-10-11) |
| Author(s) | avz contributors |
| Supersedes | RFC-001 preset lineup (not renderer architecture) |
| Superseded by | - |

## Summary

Replace the 28-preset collection with ten deliberately restrained treatments for
music videos over artwork or footage. The owner requested an audit, removal of
weak effects, and substantial refinement of the survivors. Review uses actual
software-rendered frames as well as shader source; visual taste remains a human
judgment, not something a hash can certify.

## Goals

- **G1** Keep the image or footage legible, with distinct, useful treatments.
- **G2** Fix spatial artifacts, abrupt motion, excessive glow and highlight clipping.
- **G3** Preserve deterministic Vulkan rendering and schema-based configuration.
- **G4** Record a decision for every existing preset and a migration path.

## Non-Goals

New renderer, dependencies, beat tracking, editing timeline, new post-processing
controls, or changes to the original-audio muxing and encoding pipeline.

## Background and Motivation

The 640×360 software gallery at frame 100 (seed 1337, synthetic spectrum and
onset history, feedback warmed from frame zero) exposes broad additive glows,
repetitive full-frame patterns, and competing focal points. Source inspection
also finds elapsed time multiplied by changing audio envelopes, making motion
jump more as a song progresses; cell-local dust clipped at lattice boundaries;
and noise re-randomized at fixed ticks rather than continuously varying.

## User Impact

| Audience | Impact |
|---|---|
| End users | Ten curated presets, calmer defaults and revised rendering. Removed names require an explicit replacement. |
| Contributors | Same WGSL + schema + registry pattern. Reusable visual gallery and behavioral regressions. |
| Operators / packagers | Same dependencies and output formats. |

## Considered Options

### Option A - Retain everything and lower intensity

**Pros:** configurations continue to resolve; small patch.

**Cons:** preserves duplicated concepts and spatial/motion defects; leaves the
user to curate the library. Does not satisfy the requested removal.

### Option B - Curate and refine the surviving shaders

**Pros:** focused library; fixes causes instead of dimming artifacts; preserves
established architecture and parameter vocabulary for retained presets.

**Cons:** removed names break old configs; deliberate changes invalidate goldens.

## Decision

**Chosen option: Option B.** Ten treatments retain minimal geometry, spectrum,
clouds, light and atmosphere. Existing unknown-preset errors remain explicit.
No compatibility aliases: a renamed effect would misrepresent old configurations.
Prior versions in Git remain the route for reproducing retired looks.

Design review against docs/DESIGN-REVIEW.md: authorized by the owner's explicit
cleanup request; alternatives, breakage and rollback are documented; no new
abstraction or dependency; verification includes actual pixels and encoded
output. Accepted for implementation under that request.

## Design

| Preset | Decision | Evidence / treatment or replacement |
|---|---|---|
| pulse | Rework | Dense concentric screen and solid central disc; replace with thin rings, bounded motion and localized detail. |
| nebula | Refine | Useful organic field; remove time × bass phase jump, soften beat injection and refine cloud density. |
| ribbons | Refine | Jagged spectrum traces, broad glow; wider weighted spectrum filtering, thinner strokes, localized halos. |
| bars | Refine | Useful anchored spectrum; soften horizontal edges, quiet color ramp and glow. |
| aurora | Refine | Heavy curtains and stepped flicker; soften overlapping light, continuous shimmer, slower drift. |
| motes | Rework | Dense grid-like dust and clipped halos; sample neighboring cells, correct density direction, continuous glints. |
| fireflies | Refine | Useful sparse lights; remove frame-wide halo tails and epoch-switched flares. |
| mist | Refine | Useful ground atmosphere; lower, layered wisps with softened density and less tint. |
| beam | Refine | Useful directional light; textured shaft, softer illumination, restrained dust. |
| halo | Refine | Useful localized light; softer highlight rolloff, calmer breathing and muted color. |
| particles | Remove | Repetitive central fireworks; use fireflies or motes for suspended light. |
| kaleido | Remove | Repeated luminous facets dominate artwork; use pulse for geometry or nebula for abstraction. |
| ink | Remove | Flat, sharply bounded cellular blobs; use nebula for organic movement. |
| meter | Remove | Diagnostic LED ladder; bars covers the compact audio-display use case. |
| tunnel | Remove | Dense aliased center and full-frame rings; use pulse. |
| starfield | Remove | Hard radial streak pattern; use motes. |
| horizon | Remove | Literal neon sunset/grid competes with source art; use aurora. |
| scope | Remove | Polygonal luminous knot; use ribbons. |
| rain | Remove | Visible repeating columns; use motes. |
| tiles | Remove | Flat equalizer wall; use bars. |
| orbits | Remove | Accumulating washed-out trails; use fireflies. |
| stained | Remove | Full-frame flashing mosaic; use nebula. |
| strings | Remove | Repeated thick bars and clipped displacement; use ribbons. |
| embers | Remove | Thin synthetic fire strip; use motes or mist. |
| veil | Remove | Uniform illuminated border; halo offers a more deliberate light source. |
| grain | Remove | Positive-only noise lifts blacks and is not film grain; use motes for atmospheric texture. |
| ripples | Remove | Overlapping blurry circles; use pulse for clean geometry. |
| heartline | Remove | Medical trace motif; use bars for a compact music indicator. |

Retained presets keep parameter names and ranges, with revised documented
defaults. Clock rates depend only on time and config; audio modulates bounded
shape offsets or light. Spatial falloff must finish locally rather than tinting
the whole picture. Highlights receive a hue-preserving shoulder. No shader
samples the source artwork; existing premultiplied compositing stays intact.
The default preset remains pulse but gets the redesigned minimal treatment.

## Testing Strategy

| Risk / invariant | Layer | Verification |
|---|---|---|
| Removed names linger or silently alias | Registry/config | Curated inventory and rejected-name regression |
| Dead parameters / determinism | Software rendering | Existing slot-sensitivity and golden tests |
| Artwork obscured or light clipped | Software rendering | Loud-frame coverage and channel-headroom assertions |
| Motion jumps in long songs | Software rendering | Audio perturbation compared at early and late timestamps |
| Resolution-dependent artifacts | Manual | Gallery and 1080p frames |
| Pipeline integration | End to end | Static and looped-video backgrounds; encoded clips, ffprobe, existing e2e tests |

Inspect before/after galleries, multiple times and palettes. Automated bounds
catch obvious failures but cannot prove artistic quality. Run scripts/quality.sh.

## Goals Alignment

| Goal | How addressed |
|---|---|
| G1 | Smaller catalog, negative space, bounded glow |
| G2 | Shader-level corrections and restrained defaults |
| G3 | Existing pipeline and deterministic time contract |
| G4 | Audit above and updated preset reference |

## Development Plan

- [x] **Step 1** - Render and review all 28 presets; compare alternatives and accept design.
- [x] **Step 2** - Remove retired assets and tests, refine all ten survivors, update reference docs.
- [x] **Step 3** - Review renders, add regression coverage, regenerate approved goldens.
- [x] **Step 4** - Run local quality gate and hand off previews and migration notes.

## Open Questions

- [x] **Q1** - Direction? Restrained overlays preserving artwork, with a small abstract selection; no style references were supplied.
- [x] **Q2** - Existing tracking issue? None open at intake. This RFC tracks the local change; no merge or push was requested.

## References

- [Vision](../VISION.md), §1, §5.3 and §6
- [Design review](../docs/DESIGN-REVIEW.md)
- [Preset reference](../docs/PRESETS.md)

## Visual verification record

- Reviewed all 28 original software-rendered frames at 640×360; compared all ten
  survivors at the same seed, palette, time and synthetic input.
- Reviewed all ten at 1920×1080 over image input in glacier, then encoded all ten
  at 640×360 with a synthesized kick/melody/high-frequency test signal.
- Rendered motes and nebula over a repeating one-second background clip, with a
  title card, at 1920×1080/30 fps. ffprobe confirmed 120 video frames and MP3 audio
  in each four-second output; original-audio packet handling is also exercised
  by the existing pipeline integration test.
- Encoded tonal input exposed residual serration in ribbons; added smooth
  interpolation between filtered frequency control points and re-reviewed the
  resulting encoded frame before final handoff.
- Existing ribbon coverage and pipeline loudness tests were revised to measure
  local strokes and the active ring respectively. The loudness test uses a
  constant white accent over black to isolate light response from hue changes,
  retaining its Pearson correlation requirement above 0.9.
- Review assets are local build outputs under target/preset-review, not shipped
  assets. The background is an installed Fedora wallpaper, not user artwork.
  Synthetic audio and short clips do not replace a listening review with the
  owner's production tracks; those were not supplied. Hardware-GPU visual
  comparison and full-length listening remain outside this verification pass.
- Opt-in frame dumps and the analysis performance benchmark remain ignored by
  the standard gate. The gallery and ribbon dump were explicitly run here;
  the unrelated performance benchmark was not run.

Final validation: `./scripts/quality.sh` passed after the last shader change;
`git diff --check` passed. Changes are uncommitted and unpushed. No existing
GitHub issue tracks this request, and no remote merge was performed.

## Amendment: Spectrum overlays (2026-10-12)

**Status: Implemented and verified locally.** The owner clarified that several
spectrum visualizations are required and that image/video remains the primary
picture. Curation must retain a useful range of music indicators, not just
atmospheric treatments. This supersedes the ten-preset count above; the final
catalog has thirteen presets, five of them reading the actual spectrum.

Considered restoring the old tiled wall and scope, adding modes to bars, and
adding three separate discoverable presets. Restore was rejected because those
looks obscure artwork or do not read the spectrum. Modes would hide materially
different layouts inside one schema. Choose separate `spectrum`, `mirror`, and
`radial` WGSL/schema pairs, using the existing spectrum binding and compositor.
No renderer change or dependency. Existing `bars` and `ribbons` remain.

- `spectrum`: a fine interpolated frequency contour in an anchored rectangle.
- `mirror`: spectrum bars extending equally above and below a baseline.
- `radial`: frequency bars around a transparent center, mirrored around the
  vertical axis so the frequency mapping closes without a discontinuity.
- All three have anchor, width, height, margin, brightness and opacity controls.
  Panel backgrounds are fully transparent; no rectangular backing, source
  grading, or source movement. Silence draws nothing.
- Add opacity to bars/ribbons and vertical placement to ribbons. Their opacity
  defaults to 1 for compatibility with the previous refinement; ribbon position
  defaults to its existing center. Users can move it down over artwork.
- Same schema-only extension pattern; averaging and interpolation are bounded
  functions of this frame's spectrum. Palette and deterministic timing remain.

Design review: satisfies VISION §1 and §6, preserves premultiplied light and
separate layers; bounded panels protect the source. Tradeoff: three more shaders
have similar small helper functions, which preserves self-contained presets.
Verify genuine frequency response, silence, exact panel transparency at multiple
anchors, zero opacity, radial center, goldens, and image/video previews.

- [x] Implement the three spectrum overlays and placement/opacity controls.
- [x] Add behavioral tests and inspect actual renders over source media.
- [x] Update guides, regenerate inspected goldens and pass the local gate.

Spectrum verification: inspected all five styles over the installed wallpaper,
then encoded each over a repeating video background at 1920×1080/30 fps. Each
three-second preview contains 90 frames and MP3 audio; inspected decoded frames
from those outputs. Ribbons were placed lower with `vertical_position=0.78` and
`opacity=0.75`. Local preview assets are in `target/spectrum-review`.

Regression tests hold scalar audio features fixed while moving energy from bass
to treble, verify silence and zero opacity, and check exact transparency outside
three panel placements and inside the radial center. The focused rendering
suite passed (22 tests, five optional dumps ignored).

Final amendment validation: `./scripts/quality.sh` passed with `VK_DRIVER_FILES`
and `VK_ICD_FILENAMES` selecting the installed lavapipe ICD, as the repository's
GPU-less quality hook does. The initial unrestricted driver enumeration emitted
PowerVR initialization errors and failed the CLI quiet-output assertion despite
a successful render. No application workaround was added for that host driver
problem. Format, clippy, all enabled tests and project quality hooks passed with
lavapipe selected; `git diff --check` passed. The opt-in analysis performance
benchmark and hardware visual comparison were not run. Changes remain local,
uncommitted and unpushed.
