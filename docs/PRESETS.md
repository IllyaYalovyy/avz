# Presets

Thirteen curated treatments ship, including five spectrum visualizations.
`avz presets` lists them; `avz presets <name>` prints the schema. Use `--set name=value` or `[visual.params]` in TOML.
All colors come from `--palette`; geometry is deterministic from frame time
and seed. Parameters retain their names and ranges, but defaults and rendered
appearance changed in RFC-003. Brightness uses a soft highlight shoulder.

For artwork or footage, start with `motes`, `mist`, `beam`, or `halo`. For a
frequency display, choose `bars`, `spectrum`, `mirror`, `radial`, or `ribbons`.
`pulse` follows band envelopes and is a geometric accent, not a spectrum plot.
`nebula` and
`aurora` provide a stronger abstract presence; `fireflies` adds sparse lights.
Preview against your own source before a full render:

```bash
avz render song.mp3 --bg cover.jpg --preset motes --sample 10s --no-text
avz render song.mp3 --set background.video=loop.mp4 --preset mist --sample 10s
avz render song.mp3 --bg cover.jpg --preset bars --set anchor=bottom-right
```

`bars`, `spectrum`, `mirror`, and `radial` each occupy an anchored rectangle.
`radial` also leaves its center clear. Other presets draw transparent light
across parts of the frame. Quiet passages reduce their light; atmospheric
presets can retain a faint floor. `nebula` also retains decaying feedback.
Post effects in `[effects]` still transform the finished picture, including
text; they are identity by default and are separate from this preset library.


## Spectrum overlays on images and video

| Preset | Appearance | Placement |
|---|---|---|
| `bars` | Classic rising frequency bars | Movable panel |
| `spectrum` | Thin, smooth frequency contour | Movable panel |
| `mirror` | Bars extending above and below a baseline | Movable panel |
| `radial` | Circular frequency bars with an open center | Movable panel |
| `ribbons` | Three fine flowing spectrum traces | Adjustable vertical position |

These read the actual frequency spectrum, not just the overall volume. The
linear styles place bass on the left and treble on the right; radial places
bass at the bottom and treble at the top, mirrored on both sides. Mirroring is
a visual arrangement of the mono analysis, not a stereo channel display.

Every spectrum style has `opacity`: 0 paints nothing; 1 uses the preset's normal
light coverage. There is no opaque panel backing. The four panel styles share
`anchor`, `width`, `height`, and `margin`. Anchor them away from faces, artwork
and titles. Their default positions/sizes are starting points, not automatic
subject detection. `ribbons.vertical_position` moves its stack down or up.

```bash
avz render song.mp3 --bg cover.jpg --preset spectrum --set anchor=bottom-right --set opacity=0.7
avz render song.mp3 --set background.video=loop.mp4 --preset mirror --set anchor=bottom-center
avz render song.mp3 --bg cover.jpg --preset radial --set anchor=center-right --set opacity=0.6
avz render song.mp3 --bg cover.jpg --preset ribbons --set vertical_position=0.8 --set opacity=0.65
```

## Migration from the previous collection

Removed names produce an unknown-preset error. Choose a replacement explicitly
and remove old preset-specific parameters from the config. There are no aliases.
Use the prior avz version to reproduce the retired look exactly.

| Removed | Suggested replacement |
|---|---|
| `particles`, `orbits` | `fireflies` |
| `ink`, `stained` | `nebula` |
| `kaleido`, `tunnel`, `ripples` | `pulse` |
| `meter`, `tiles`, `heartline` | `bars` |
| `starfield`, `rain`, `grain` | `motes` |
| `horizon` | `aurora` |
| `scope`, `strings` | `ribbons` |
| `embers` | `mist` or `motes` |
| `veil` | `halo` |

These are alternatives for similar uses, not equivalent effects. The full
28-preset audit and rationale are in [RFC-003](../designs/RFC-003-curated-visuals.md).

## `pulse`

minimal luminous rings with gentle bass movement and a clear center

The default. Thin concentric lines leave the center open for artwork. Bass changes a small radial offset; it never changes the clock speed.

```bash
avz render song.mp3 --preset pulse
```

| Parameter | Type | Default | Range | What it does |
|---|---|---|---|---|
| `bass_drive` | float | `0.7` | `0..4` | How much the bass expands the main ring. |
| `ring_count` | int | `2` | `1..32` | Number of faint companion rings outside the main ring. |
| `ring_density` | float | `2` | `0..32` | How far the mids spread the companion rings. |
| `drift_speed` | float | `0.3` | `0..4` | Speed of the slow ring motion and traveling highlight. |
| `sparkle_gain` | float | `0.25` | `0..2` | How brightly the highs lift the localized ring highlight. |
| `grain` | float | `0.015` | `0..0.5` | Strength of static fine texture on the rings, lifted by the air band. |
| `glow` | float | `0.45` | `0..2` | Strength of the local halo, lifted by spectral flux. |
| `vignette` | float | `0.55` | `0..1` | How far the corners of the frame fall off. |
| `flash` | bool | `false` | `true / false` | Whether an onset adds a small brightness accent to the rings. |

## `nebula`

layered organic clouds with slow flow and restrained beat illumination

The strongest abstract treatment. Clouds retain feedback history, so a sample starts with a brief buildup. Use a lower brightness over detailed photography.

```bash
avz render song.mp3 --preset nebula
```

on software rendering, frame time scales with pixel count — preview with `--sample 10s` before committing to 1080p; `octaves = 2` then trims about a further 15%

| Parameter | Type | Default | Range | What it does |
|---|---|---|---|---|
| `flow_scale` | float | `2` | `0.5..8` | How many cloud cells span the short edge of the frame. |
| `turbulence` | float | `0.35` | `0..3` | How hard the bass churns the flow field. |
| `trail_decay` | float | `0.9` | `0..0.98` | How much of the previous frame survives into this one. |
| `burst_strength` | float | `0.08` | `0..3` | How brightly an onset bursts from the centre. |
| `flow_speed` | float | `0.1` | `0..2` | How fast the clouds drift when nothing is playing. |
| `octaves` | int | `4` | `1..6` | Layers of noise: detail, at a cost on software rendering. |
| `warp` | float | `1.1` | `0..2` | How far the flow field drags the clouds into wisps. |
| `vignette` | float | `0.45` | `0..1` | How far the corners of the frame fall off. |
| `brightness` | float | `0.65` | `0..2` | How much light the loudness of the song puts into the clouds. |

## `ribbons`

fine spectrum ribbons with smooth contours and localized glow

Three fine curves read the actual spectrum from bass on the left to air on the right. Silent frequency regions disappear. Five weighted taps filter each frequency control point; smooth interpolation between those points removes serrated FFT peaks.

```bash
avz render song.mp3 --preset ribbons
```

every ribbon reads the spectrum once per pixel, so frame time scales with `ribbon_count` — on software rendering keep it at 5 or below, and preview with `--sample 10s` before committing to 1080p

| Parameter | Type | Default | Range | What it does |
|---|---|---|---|---|
| `ribbon_count` | int | `3` | `1..12` | How many ribbons are stacked across the frame. |
| `amplitude` | float | `0.22` | `0..1.5` | How far a loud band displaces the ribbon that reads it. |
| `thickness` | float | `0.004` | `0.001..0.08` | How wide a ribbon's lit core is, as a fraction of the short edge. |
| `glow` | float | `0.25` | `0..3` | How far the halo around each ribbon reaches into the frame. |
| `spread` | float | `0.32` | `0..1` | How far apart the ribbons rest before the music moves them. |
| `drift_speed` | float | `0.18` | `0..4` | How fast the ribbons travel when nothing is playing. |
| `blur` | float | `8` | `0..8` | Spacing in spectrum buckets of the five weighted smoothing taps. |
| `vignette` | float | `0.45` | `0..1` | How far the corners of the frame fall off. |
| `brightness` | float | `0.75` | `0..2` | How much light the loudness of the song puts into the ribbons. |
| `opacity` | float | `1` | `0..1` | Overlay opacity; 0 leaves the source image or video untouched. |
| `vertical_position` | float | `0.5` | `0.1..0.9` | Vertical center of the ribbon stack, measured from the top of the frame. |

## `bars`

a compact spectrum panel with soft edges and a restrained color ramp

An anchored panel leaves everything outside its rectangle untouched. Choose an anchor away from the text card (for example bottom-right when the title is bottom-left).

```bash
avz render song.mp3 --preset bars
```

the panel is a fraction of the frame and each pixel reads the spectrum four times, so `bars` is among the cheapest presets at any `bar_count` — on software rendering the resolution is what costs, and `--sample` previews at 720p for exactly that reason

| Parameter | Type | Default | Range | What it does |
|---|---|---|---|---|
| `anchor` | enum | `bottom-left` | `top-left / top-center / top-right / center-left / center / center-right / bottom-left / bottom-center / bottom-right` | Which of the nine grid positions the panel sits in, the text card's vocabulary. |
| `width` | float | `0.38` | `0.05..1` | The panel's width, as a fraction of the frame's width. |
| `height` | float | `0.14` | `0.05..1` | The panel's height, as a fraction of the frame's height. |
| `margin` | float | `0.06` | `0..0.4` | The gap between the panel and the frame's edges, as a fraction of the short edge. |
| `bar_count` | int | `24` | `4..96` | How many bars divide the spectrum, bass at the left edge and air at the right. |
| `gap` | float | `0.5` | `0..0.9` | How much of each bar's pitch is empty space between neighbours. |
| `glow` | float | `0.15` | `0..3` | How brightly a bar's tip halos upward into the unlit part of its column. |
| `brightness` | float | `0.7` | `0..2` | How much light the panel puts out overall. |
| `opacity` | float | `1` | `0..1` | Overlay opacity; 0 leaves the source image or video untouched. |

## `aurora`

translucent curtains of light with slow drift and continuous shimmer

Two translucent folds leave room below for the subject. Shimmer changes continuously rather than jumping between random frames.

```bash
avz render song.mp3 --preset aurora
```

a few octaves of value noise per curtain and no textures — frame time scales with pixel count and `curtains`; on software rendering preview with `--sample 10s` before committing to 1080p

| Parameter | Type | Default | Range | What it does |
|---|---|---|---|---|
| `curtains` | int | `2` | `1..4` | How many curtains hang across the sky. |
| `scale` | float | `1.6` | `0.4..6` | How tightly the curtains meander. |
| `drift` | float | `0.07` | `0..2` | How fast the curtains travel when nothing is playing. |
| `sway` | float | `0.35` | `0..3` | How much deeper the bass swings the curtains. |
| `shimmer` | float | `0.3` | `0..2` | How much the air band lifts the continuous shimmer in the folds. |
| `drape` | float | `0.3` | `0.05..1.5` | How far the light hangs down from each curtain's rim. |
| `vignette` | float | `0.35` | `0..1` | How far the corners of the frame fall off. |
| `brightness` | float | `0.45` | `0..2` | How much light the loudness of the song puts into the sky. |

## `motes`

sparse dust in two depths, drifting with soft continuous glints

A quiet general-purpose overlay for still images or footage. More density now means more dust. Neighbouring cells contribute to each pixel, avoiding sliced dots and rectangular halos.

```bash
avz render song.mp3 --preset motes
```

two depth layers with a 3 by 3 cell neighbourhood per pixel; on software rendering preview with `--sample 10s` before choosing full resolution

| Parameter | Type | Default | Range | What it does |
|---|---|---|---|---|
| `density` | float | `0.7` | `0.2..2` | How much dust hangs in the air. |
| `size` | float | `0.006` | `0.003..0.05` | How wide a mote is, as a fraction of the short edge. |
| `drift` | float | `0.018` | `0..0.4` | How fast the dust crosses the frame. |
| `heading` | float | `0.12` | `0..1` | Which way the dust drifts, in turns; 0 is rightward. |
| `twinkle` | float | `0.25` | `0..2` | How much the air band glints the motes. |
| `tint` | float | `0.12` | `0..1` | How much of the palette colors the dust; 0 is plain daylight. |
| `glow` | float | `0.3` | `0..2` | How far the faint halo around each mote reaches. |
| `brightness` | float | `0.45` | `0..1.5` | How much light the song lifts into the dust. |

## `fireflies`

a few wandering lights with gentle independent breathing

Sparse points with independent slow paths, small soft halos and gentle blinks. These are stylized lights, not a simulation of real insects.

```bash
avz render song.mp3 --preset fireflies
```

every pixel visits each fly, so frame time scales with `flies` — the default dozen is negligible; on software rendering keep it under 20 at 1080p

| Parameter | Type | Default | Range | What it does |
|---|---|---|---|---|
| `flies` | int | `8` | `2..24` | How many fireflies wander the frame. |
| `size` | float | `0.005` | `0.002..0.03` | How wide a fly's lamp is, as a fraction of the short edge. |
| `wander` | float | `0.6` | `0.1..1.2` | How far the swarm spreads and roams from the middle. |
| `pace` | float | `0.025` | `0.01..0.3` | How fast the flies wander. |
| `blink` | float | `0.12` | `0.02..1` | How often a fly's lamp cycles, in blinks per second. |
| `flare` | float | `0.2` | `0..2` | How much a hit flares this second's half of the swarm. |
| `tint` | float | `0.2` | `0..1` | How much of the palette colors the lamps; 0 is firefly amber. |
| `brightness` | float | `0.5` | `0..1.5` | How much light the song lifts into the swarm. |

## `mist`

low layered wisps that leave the upper picture clear

Low fog stays near the bottom. Depth layers drift at different speeds; a pale, softly varying density avoids a flat colored strip.

```bash
avz render song.mp3 --preset mist
```

a few noise octaves inside the fog bank and an early exit above it, so frame time is dominated by the resolution

| Parameter | Type | Default | Range | What it does |
|---|---|---|---|---|
| `height` | float | `0.22` | `0.08..0.7` | How high the resting fog bank stands, as a fraction of the frame. |
| `wind` | float | `0.04` | `0..0.6` | How fast the fog drifts sideways. |
| `billow` | float | `1.2` | `0.4..4` | How tightly the fog billows. |
| `thicken` | float | `0.4` | `0..1` | How much the low mids thicken the fog. |
| `layers` | int | `2` | `1..3` | How many depths of fog drift past each other. |
| `pale` | float | `0.7` | `0..1` | How white the fog is; 0 keeps it in the palette's low end. |
| `sway` | float | `0.15` | `0..2` | How much the bass leans the fog bank's ceiling. |
| `brightness` | float | `0.35` | `0..1.5` | How much light the loudness of the song puts into the fog. |

## `beam`

a soft textured shaft of light entering from a top corner

Directional atmosphere for a picture with room for light from a corner. A textured shaft and sparse dust respond gently to the mids.

```bash
avz render song.mp3 --preset beam
```

one wedge and one lattice read per pixel — among the cheapest presets; the resolution is the only cost

| Parameter | Type | Default | Range | What it does |
|---|---|---|---|---|
| `side` | enum | `left` | `left / right` | Which top corner the light enters from. |
| `tilt` | float | `0.5` | `0.1..1` | How steeply the shaft falls: 0.1 hugs the top edge, 1.0 drops straight down. |
| `width` | float | `0.16` | `0.02..0.4` | How wide the shaft is at its waist, as a fraction of the short edge. |
| `reach` | float | `1.2` | `0.3..3` | How far the light carries before it dies. |
| `sway` | float | `0.12` | `0..2` | How much the shaft sways, almost imperceptibly, as if hung. |
| `dust` | float | `0.2` | `0..2` | How much dust drifts visibly inside the light. |
| `lift` | float | `0.08` | `0..2` | How much a hit lifts the lamp, gently. |
| `brightness` | float | `0.3` | `0..1.5` | How much light the loudness of the song puts into the shaft. |

## `halo`

a localized wash of light with soft highlights and gentle breathing

A corner light wash for a still or loop. A broad feather and restrained highlight preserve detail under the light.

```bash
avz render song.mp3 --preset halo
```

one glow and a noise read per pixel — among the cheapest presets; the resolution is the only cost

| Parameter | Type | Default | Range | What it does |
|---|---|---|---|---|
| `anchor` | enum | `top-right` | `top-left / top-center / top-right / center-left / center / center-right / bottom-left / bottom-center / bottom-right` | Which of the nine grid positions the halo breathes in, the text card's vocabulary. |
| `size` | float | `0.4` | `0.1..0.9` | The halo's resting radius, as a fraction of the frame's short edge. |
| `breathe` | float | `0.25` | `0..2` | How much the loudness swells the halo. |
| `softness` | float | `0.85` | `0..1` | How long the halo's feather is; 0 is a lantern edge. |
| `wobble` | float | `0.15` | `0..1` | How much slow noise stirs the halo's rim. |
| `swell` | float | `0.1` | `0..2` | How much a hit swells the halo — gently, never a flash. |
| `margin` | float | `0.08` | `0..0.3` | How far the anchor point is inset from the frame's edges. |
| `brightness` | float | `0.3` | `0..1.5` | How much light the loudness of the song puts into the halo. |

## `spectrum`

a smooth spectrum contour in a movable transparent panel

```bash
avz render song.mp3 --preset spectrum --bg cover.jpg
```

| Parameter | Type | Default | Range | What it does |
|---|---|---|---|---|
| `anchor` | enum | `bottom-right` | `top-left / top-center / top-right / center-left / center / center-right / bottom-left / bottom-center / bottom-right` | Which of the nine grid positions the panel sits in, the text card's vocabulary. |
| `width` | float | `0.42` | `0.05..1` | The panel's width, as a fraction of the frame's width. |
| `height` | float | `0.18` | `0.05..1` | The panel's height, as a fraction of the frame's height. |
| `margin` | float | `0.06` | `0..0.4` | The gap between the panel and the frame's edges, as a fraction of the short edge. |
| `bands` | int | `32` | `4..96` | Number of frequency bands, logarithmically spaced from bass to treble. |
| `thickness` | float | `0.012` | `0.003..0.1` | Line thickness as a fraction of panel height, with a minimum antialiasing width. |
| `glow` | float | `0.15` | `0..3` | Strength of the local halo around the spectrum strokes. |
| `brightness` | float | `0.7` | `0..2` | How much light the panel puts out overall. |
| `opacity` | float | `0.8` | `0..1` | Overlay opacity; 0 leaves the source image or video untouched. |

## `mirror`

spectrum bars mirrored around a baseline in a movable transparent panel

```bash
avz render song.mp3 --preset mirror --bg cover.jpg
```

| Parameter | Type | Default | Range | What it does |
|---|---|---|---|---|
| `anchor` | enum | `bottom-right` | `top-left / top-center / top-right / center-left / center / center-right / bottom-left / bottom-center / bottom-right` | Which of the nine grid positions the panel sits in, the text card's vocabulary. |
| `width` | float | `0.42` | `0.05..1` | The panel's width, as a fraction of the frame's width. |
| `height` | float | `0.18` | `0.05..1` | The panel's height, as a fraction of the frame's height. |
| `margin` | float | `0.06` | `0..0.4` | The gap between the panel and the frame's edges, as a fraction of the short edge. |
| `bands` | int | `32` | `4..96` | Number of frequency bands, logarithmically spaced from bass to treble. |
| `gap` | float | `0.5` | `0..0.9` | How much of each bar's pitch is empty space between neighbours. |
| `glow` | float | `0.15` | `0..3` | Strength of the local halo around the spectrum strokes. |
| `brightness` | float | `0.7` | `0..2` | How much light the panel puts out overall. |
| `opacity` | float | `0.8` | `0..1` | Overlay opacity; 0 leaves the source image or video untouched. |

## `radial`

a circular spectrum with an open center and adjustable placement

```bash
avz render song.mp3 --preset radial --bg cover.jpg
```

| Parameter | Type | Default | Range | What it does |
|---|---|---|---|---|
| `anchor` | enum | `bottom-right` | `top-left / top-center / top-right / center-left / center / center-right / bottom-left / bottom-center / bottom-right` | Which of the nine grid positions the panel sits in, the text card's vocabulary. |
| `width` | float | `0.24` | `0.05..1` | The panel's width, as a fraction of the frame's width. |
| `height` | float | `0.32` | `0.05..1` | The panel's height, as a fraction of the frame's height. |
| `margin` | float | `0.06` | `0..0.4` | The gap between the panel and the frame's edges, as a fraction of the short edge. |
| `bands` | int | `32` | `4..96` | Number of frequency bands, logarithmically spaced from bass to treble. |
| `gap` | float | `0.5` | `0..0.9` | How much of each bar's pitch is empty space between neighbours. |
| `glow` | float | `0.15` | `0..3` | Strength of the local halo around the spectrum strokes. |
| `brightness` | float | `0.7` | `0..2` | How much light the panel puts out overall. |
| `opacity` | float | `0.8` | `0..1` | Overlay opacity; 0 leaves the source image or video untouched. |
