//! Golden frames: every shipped preset, rendered to a hash (`docs/TESTING.md`).
//!
//! A shader regression is invisible everywhere else. Unit tests cover the DSP,
//! `pipeline_render.rs` covers which frames were drawn, and `render_e2e.rs`
//! covers whether the mp4 opens — none of them would notice a preset that
//! quietly stopped drawing its rings. This does: it renders hand-built
//! `FeatureFrame`s, never audio, so the expected picture depends on nothing but
//! the WGSL, the uniform layout, and the seed.
//!
//! **Software adapter only.** GPU float differences across machines are expected
//! (`AGENTS.md`, determinism), so a golden hash from a hardware adapter would be
//! a hash of that machine. `scripts/quality.d/95-golden-frames-run-on-the-software-adapter.sh`
//! keeps it that way.
//!
//! **Regenerating.** When a preset changes on purpose:
//!
//! ```bash
//! AVZ_UPDATE_GOLDEN=1 cargo test -p avz-core --test golden_frames
//! ```
//!
//! That rewrites `tests/golden/<preset>.txt`; commit the new hashes with the
//! shader change and say in the commit message what moved. Never regenerate to
//! make a red test green without looking at why it went red.
//!
//! **The hashes are of composited frames.** Since RFC-001 Step 18 a preset draws
//! premultiplied light into its own layer and the compositor stacks it over the
//! palette backdrop (`VISION.md` §5.3), so what reaches the encoder — and what is
//! hashed here — is the whole layer stack, exactly as `pipeline::render` builds
//! it. A preset that went transparent would show up as the backdrop alone.
//!
//! **Feedback presets are warmed up.** A preset that declares `needs_feedback` is
//! drawn from frame 0 up to the golden frame, because its picture is a function
//! of every frame before it. See [`render_hash_on`].
//!
//! Needs Mesa's software Vulkan driver: `sudo dnf install mesa-vulkan-drivers`.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use avz_core::analysis::{EMPTY_HISTORY, FeatureFrame, ONSET_SLOTS, SPECTRUM_BINS};
use avz_core::config::{self, Palette};
use avz_core::render::{
    AdapterChoice, BUILT_INS, Backdrop, Card, CardText, Compositor, Globals, Gpu, Layer,
    LinearPalette, Offscreen, PRESETS, PackedParams, ParamKind, Preset, TextCard, Visualizer,
    palette,
};
use sha2::{Digest, Sha256};

/// Small enough that lavapipe renders a frame in milliseconds, and 256-byte
/// aligned per row so a readback padding bug cannot hide in these hashes.
const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;
const FPS: u32 = 30;

/// Fixed forever: a golden hash is a hash of its seed too.
const GOLDEN_SEED: u64 = 1337;

/// The frames every preset is pinned at: the first, one early, one well into a
/// song. Frame 0 catches a shader that only works once `time` has advanced.
const GOLDEN_FRAMES: [usize; 3] = [0, 10, 100];

/// See `pipeline_render.rs`: one Vulkan device per process, or the loader's
/// debug-utils terminator segfaults when two tests open devices at once.
static ONE_DEVICE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn one_device_at_a_time() -> MutexGuard<'static, ()> {
    ONE_DEVICE_AT_A_TIME
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn golden_file(preset: &Preset) -> PathBuf {
    golden_dir().join(format!("{}.txt", preset.name))
}

/// The palette every preset's golden hashes are rendered with.
///
/// `ember` is the default (`Config::default`), so the committed preset hashes
/// are hashes of a zero-config render. The other four built-ins are pinned by
/// `every_built_in_renders_its_golden_frame` instead.
fn ember() -> LinearPalette {
    named("ember")
}

fn named(name: &str) -> LinearPalette {
    palette::resolve(&Palette::Named(name.to_owned()))
        .unwrap_or_else(|err| panic!("`{name}` ships: {err}"))
}

/// The features of golden frame `frame_index`, built by hand.
///
/// Not analyzed from audio: the point of a golden frame is that its input is
/// written down, so a change in the DSP cannot silently rewrite the picture the
/// shader is being held to. The three frames span the shader's inputs — silence,
/// a hit, and a loud sustained passage.
///
/// Every other index is that loud sustained passage, which is what a feedback
/// preset's warm-up frames are drawn from: an onset at frame 0, then a hundred
/// frames of dense material for its trail to accumulate out of.
fn synthetic_frame(frame_index: usize) -> FeatureFrame {
    match frame_index {
        // Near silence, with the onset impulse at full: only the flash shows.
        0 => FeatureFrame {
            rms: 0.02,
            rms_env: 0.02,
            onset: 1.0,
            flux: 0.9,
            centroid: 0.0,
            ..FeatureFrame::default()
        },
        // A kick decaying under a bright cymbal: every envelope in play.
        10 => FeatureFrame {
            rms: 0.55,
            rms_env: 0.61,
            bass: 0.90,
            bass_env: 0.72,
            low_mid: 0.40,
            low_mid_env: 0.35,
            mid: 0.25,
            mid_env: 0.30,
            high: 0.80,
            high_env: 0.65,
            air: 0.45,
            air_env: 0.50,
            flux: 0.30,
            onset: 0.25,
            centroid: 0.70,
        },
        // A dense, loud passage: every ring packed, nothing transient.
        _ => FeatureFrame {
            rms: 0.95,
            rms_env: 0.93,
            bass: 0.50,
            bass_env: 0.55,
            low_mid: 0.85,
            low_mid_env: 0.80,
            mid: 1.00,
            mid_env: 0.95,
            high: 0.35,
            high_env: 0.40,
            air: 0.20,
            air_env: 0.22,
            flux: 0.05,
            onset: 0.0,
            centroid: 0.35,
        },
    }
}

/// The coarse spectrum of golden frame `frame_index`, built by hand.
///
/// Written down rather than analyzed, for the reason [`synthetic_frame`] is: the
/// point of a golden frame is that its input lives in this file, so a change in
/// the DSP cannot silently rewrite the picture a preset is held to.
///
/// The shape is a bass hump under a harmonic comb and a formant that walks with
/// the frame — spectral structure at three scales, so a preset that averages
/// buckets together, reads them at the wrong offset, or ignores them entirely
/// renders a different frame. Its overall level follows the frame's `rms_env`,
/// so the silent golden frame has a silent spectrum too.
fn synthetic_spectrum(frame_index: usize) -> Vec<f32> {
    let level = synthetic_frame(frame_index).rms_env;
    let walk = (frame_index % 20) as f32 / 20.0;

    (0..SPECTRUM_BINS)
        .map(|bucket| {
            let x = bucket as f32 / (SPECTRUM_BINS - 1) as f32;
            let hump = (-(x / 0.18).powi(2)).exp();
            let formant = (-(((x - (0.35 + 0.25 * walk)) / 0.06).powi(2))).exp();
            let comb = 0.5 + 0.5 * (std::f32::consts::TAU * x * 40.0).cos();
            let tilt = 1.0 - 0.8 * x;

            (level * (0.7 * hump + 0.5 * formant) * tilt * (0.55 + 0.45 * comb)).clamp(0.0, 1.0)
        })
        .collect()
}

/// A spectrum with no energy in it, for the frames drawn from silent features.
fn silent_spectrum() -> Vec<f32> {
    vec![0.0; SPECTRUM_BINS]
}

/// How often the golden song is struck: every twelfth frame, from the first.
///
/// 0.4 s apart at 30 fps — a brisk backbeat, and slower than the 1.6 s a
/// `particles` burst lives, so a golden frame well into the song has several
/// bursts on it at different ages rather than one.
const GOLDEN_ONSET_EVERY: usize = 12;

/// The recent hits of golden frame `frame_index`, built by hand.
///
/// Written down rather than detected, for the reason [`synthetic_frame`] is: a
/// change in the onset detector must not silently rewrite the picture a burst
/// preset is held to. The rule is closed-form in `frame_index`, so a preset drawn
/// at frame 100 alone sees exactly the window it would have seen had frames
/// 0..99 been drawn first.
///
/// Frame 0 is a hit, which is what makes `synthetic_frame(0)`'s full onset
/// impulse and this agree with one another.
fn synthetic_onsets(frame_index: usize) -> Vec<f32> {
    let hits: Vec<usize> = (0..=frame_index).step_by(GOLDEN_ONSET_EVERY).collect();

    let mut history = EMPTY_HISTORY;
    let ordinals = hits.len().saturating_sub(ONSET_SLOTS)..hits.len();
    for (slot, ordinal) in history.chunks_exact_mut(2).zip(ordinals.rev()) {
        // The same `frame_index / fps` divide `Globals::for_frame` makes, so a
        // shader subtracting a birth from `time` subtracts two exact siblings.
        slot[0] = (hits[ordinal] as f64 / f64::from(FPS)) as f32;
        slot[1] = ordinal as f32;
    }
    history.to_vec()
}

/// A history with no hits in it, for the frames drawn from silent features.
fn silent_onsets() -> Vec<f32> {
    EMPTY_HISTORY.to_vec()
}

/// A preset's parameters at the defaults its schema declares.
///
/// The golden hashes are hashes of a *default* render, which is what makes
/// `param_reaches_declared_uniform_slot` able to assert that setting a parameter
/// back to its default reproduces them.
fn defaults(preset: &Preset) -> PackedParams {
    preset
        .schema()
        .expect("the shipped schema parses")
        .resolve(&toml::Table::new())
        .expect("the shipped defaults pack")
}

/// Whether `preset` samples the previous frame, and so must be warmed up.
fn needs_feedback(preset: &Preset) -> bool {
    preset
        .schema()
        .expect("the shipped schema parses")
        .needs_feedback
}

/// Whether `preset` samples the frame's coarse spectrum.
fn needs_spectrum(preset: &Preset) -> bool {
    preset
        .schema()
        .expect("the shipped schema parses")
        .needs_spectrum
}

/// The layer stack of one render: a backdrop, a visualizer layer over it, and the
/// compositor that flattens them into the frame that is read back.
///
/// The same stack `pipeline::render` builds, at test resolution. `backdrop` is
/// `None` for the tests that want the preset's own premultiplied light with
/// nothing under it.
struct Stage {
    target: Offscreen,
    visual: Layer,
    visualizer: Visualizer,
    compositor: Compositor,
}

impl Stage {
    fn new(gpu: &Gpu, preset: &Preset, colors: LinearPalette, backdrop: Option<Backdrop>) -> Self {
        let target = Offscreen::new(gpu, WIDTH, HEIGHT).expect("a 320x180 frame");
        let visual = Layer::new(gpu, WIDTH, HEIGHT, "visualizer");
        let visualizer = Visualizer::new(gpu, preset, &visual).expect("the preset compiles");

        let background = backdrop.map(|style| style.layer(gpu, WIDTH, HEIGHT, colors));
        let layers: Vec<&Layer> = background.iter().chain([&visual]).collect();
        let compositor = Compositor::new(gpu, &layers).expect("frame-sized layers");

        Self {
            target,
            visual,
            visualizer,
            compositor,
        }
    }

    fn draw(&self, gpu: &Gpu, globals: &Globals, spectrum: &[f32], onsets: &[f32]) {
        self.visualizer
            .draw(gpu, &self.visual, globals, spectrum, onsets);
    }

    /// Composite the stack and read the frame back, tightly packed.
    fn read(&self, gpu: &Gpu) -> Vec<u8> {
        self.compositor.composite(gpu, &self.target);
        self.target.read_rgba(gpu).expect("the frame reads back")
    }
}

/// Render one preset frame on lavapipe and hash the RGBA bytes.
///
/// Opens its own device, so callers must not already hold [`one_device_at_a_time`].
fn render_hash(preset: &Preset, frame_index: usize, seed: u64) -> String {
    render_hash_with(preset, frame_index, seed, defaults(preset))
}

/// [`render_hash`], with the preset's parameters chosen by the caller.
fn render_hash_with(
    preset: &Preset,
    frame_index: usize,
    seed: u64,
    params: PackedParams,
) -> String {
    render_hash_on(preset, frame_index, seed, ember(), params)
}

/// [`render_hash_with`], with the palette chosen by the caller too.
///
/// The preset is composited over the default backdrop, which is the stack a
/// zero-config `avz render` builds.
///
/// A preset that samples the previous frame is drawn from frame 0 up to
/// `frame_index`, exactly as `pipeline::render` would draw it, and only the last
/// frame is composited and hashed. Hashing a feedback preset's frame 100 in
/// isolation would pin a picture with no trails in it — which is to say, none of
/// what the preset is for. A preset without feedback draws the one frame asked
/// for.
fn render_hash_on(
    preset: &Preset,
    frame_index: usize,
    seed: u64,
    colors: LinearPalette,
    params: PackedParams,
) -> String {
    let _device = one_device_at_a_time();
    let gpu = Gpu::new(AdapterChoice::Software)
        .expect("golden frames need lavapipe: `sudo dnf install mesa-vulkan-drivers`");
    let stage = Stage::new(&gpu, preset, colors, Some(Backdrop::default()));

    let first = if needs_feedback(preset) {
        0
    } else {
        frame_index
    };
    for index in first..=frame_index {
        let globals = Globals::for_frame(
            index,
            FPS,
            (WIDTH, HEIGHT),
            seed,
            synthetic_frame(index),
            colors,
            params,
        );
        stage.draw(
            &gpu,
            &globals,
            &synthetic_spectrum(index),
            &synthetic_onsets(index),
        );
    }
    let pixels = stage.read(&gpu);

    assert_eq!(pixels.len(), (WIDTH * HEIGHT * 4) as usize);
    hex(&pixels)
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// `<key> <sha256>` per line, the way every `tests/golden/*.txt` stores it.
///
/// The key is a frame index for a preset file and a palette name for
/// `palettes.txt`; the format is the same so the regenerate ritual is too.
fn read_golden(path: &PathBuf) -> Vec<(String, String)> {
    let text = fs::read_to_string(path).unwrap_or_else(|err| {
        panic!(
            "{}: {err}. Regenerate with `AVZ_UPDATE_GOLDEN=1 cargo test -p avz-core \
             --test golden_frames`",
            path.display()
        )
    });

    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let (key, hash) = line
                .split_once(char::is_whitespace)
                .unwrap_or_else(|| panic!("`{line}` is not `<key> <sha256>`"));
            (key.to_owned(), hash.trim().to_owned())
        })
        .collect()
}

fn write_golden(path: &PathBuf, header: &str, hashes: &[(String, String)]) {
    fs::create_dir_all(path.parent().expect("tests/golden")).expect("create tests/golden");

    let mut text = format!(
        "# {header}.\n\
         # sha256 of the RGBA bytes of a {WIDTH}x{HEIGHT} software-adapter render.\n\
         # Regenerate: AVZ_UPDATE_GOLDEN=1 cargo test -p avz-core --test golden_frames\n",
    );
    for (key, hash) in hashes {
        text.push_str(&format!("{key} {hash}\n"));
    }
    fs::write(path, text).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
}

/// The recorded hashes of one preset, keyed by frame index.
fn recorded(preset: &Preset) -> Vec<(usize, String)> {
    read_golden(&golden_file(preset))
        .into_iter()
        .map(|(index, hash)| {
            let index = index
                .parse()
                .unwrap_or_else(|_| panic!("`{index}` is a frame index"));
            (index, hash)
        })
        .collect()
}

fn updating() -> bool {
    std::env::var_os("AVZ_UPDATE_GOLDEN").is_some()
}

/// The harness itself: every shipped preset draws exactly the frames it drew
/// when its hashes were committed. A WGSL edit, a uniform-layout drift, or a
/// changed default palette all land here.
#[test]
fn every_preset_renders_its_golden_frames() {
    for preset in PRESETS {
        let hashes: Vec<(usize, String)> = GOLDEN_FRAMES
            .iter()
            .map(|&index| (index, render_hash(preset, index, GOLDEN_SEED)))
            .collect();

        if updating() {
            let text: Vec<(String, String)> = hashes
                .iter()
                .map(|(index, hash)| (index.to_string(), hash.clone()))
                .collect();
            write_golden(
                &golden_file(preset),
                &format!(
                    "Golden frame hashes for the `{}` preset, seed {GOLDEN_SEED}, \
                     synthetic features",
                    preset.name,
                ),
                &text,
            );
            continue;
        }

        assert_eq!(
            recorded(preset),
            hashes,
            "preset `{}` no longer renders its golden frames. If the change was \
             intended, regenerate with `AVZ_UPDATE_GOLDEN=1 cargo test -p avz-core \
             --test golden_frames` and commit the new hashes with the shader.",
            preset.name,
        );
    }
}

/// The frame every built-in palette is pinned at.
///
/// Frame 10 drives every envelope, so the background (slot 0) and the whole
/// accent ramp (slots 1..4) are on screen at once. A palette whose only
/// difference from another lived in a slot this frame does not read would slip
/// through the distinctness check below.
const PALETTE_FRAME: usize = 10;

fn palette_golden_file() -> PathBuf {
    golden_dir().join("palettes.txt")
}

/// Every built-in renders `pulse` into a different, stable picture.
///
/// Two failures live here, and no other test would see either. A palette that
/// reaches no pixel — resolved, uploaded, and then ignored — makes `--palette`
/// decoration, and every hash below would be the same string. And a change to a
/// built-in's colors, or to the Oklab resample under them, silently rewrites
/// every video anyone ever rendered with that name.
#[test]
fn every_built_in_palette_renders_a_distinct_stable_frame() {
    let preset = Preset::by_name("pulse").expect("pulse ships");

    let hashes: Vec<(String, String)> = BUILT_INS
        .iter()
        .map(|built_in| {
            let hash = render_hash_on(
                preset,
                PALETTE_FRAME,
                GOLDEN_SEED,
                named(built_in.name),
                defaults(preset),
            );
            (built_in.name.to_owned(), hash)
        })
        .collect();

    // Checked before the regenerate branch: `AVZ_UPDATE_GOLDEN=1` must never be
    // able to bless two names that render one picture.
    let distinct: BTreeSet<&str> = hashes.iter().map(|(_, hash)| hash.as_str()).collect();
    assert_eq!(
        distinct.len(),
        BUILT_INS.len(),
        "two built-in palettes render the same frame: {hashes:?}",
    );

    if updating() {
        write_golden(
            &palette_golden_file(),
            &format!(
                "Golden hashes of `pulse` frame {PALETTE_FRAME}, seed {GOLDEN_SEED}, under \
                 every built-in palette"
            ),
            &hashes,
        );
        return;
    }

    assert_eq!(
        read_golden(&palette_golden_file()),
        hashes,
        "a built-in palette no longer renders the frame its hash was committed \
         from. If the change was intended, regenerate with `AVZ_UPDATE_GOLDEN=1 \
         cargo test -p avz-core --test golden_frames` and say in the commit \
         message which palette moved.",
    );

    // `ember` is the default, so the preset's own golden frame must be the frame
    // `ember` renders. Without this the two files could drift apart and each
    // stay internally consistent.
    let ember = hashes
        .iter()
        .find(|(name, _)| name == "ember")
        .map(|(_, hash)| hash.clone())
        .expect("`ember` ships");
    let from_preset_file = recorded(preset)
        .into_iter()
        .find(|(index, _)| *index == PALETTE_FRAME)
        .map(|(_, hash)| hash)
        .expect("frame 10 is a golden frame");
    assert_eq!(
        ember, from_preset_file,
        "the preset golden frames were rendered with a palette that is not the default",
    );
}

/// An inline palette reaches the pixels, and not by accident of length: two
/// colors are resampled onto five slots, and the frame that comes out is not the
/// frame any built-in renders.
#[test]
fn an_inline_palette_reaches_the_pixels() {
    let preset = Preset::by_name("pulse").expect("pulse ships");
    let inline = palette::resolve(&Palette::Inline(vec![
        "#04070f".parse().expect("a color"),
        "#f2e9d8".parse().expect("a color"),
    ]))
    .expect("two colors resolve");

    let drawn = render_hash_on(preset, PALETTE_FRAME, GOLDEN_SEED, inline, defaults(preset));
    let ember = render_hash_on(
        preset,
        PALETTE_FRAME,
        GOLDEN_SEED,
        named("ember"),
        defaults(preset),
    );

    assert_ne!(
        drawn, ember,
        "an inline palette resolves but never reaches a pixel"
    );
}

/// A value away from the schema's default, whatever the parameter's type.
///
/// Derived rather than written down, so a preset author who adds a parameter
/// gets it covered by `param_reaches_declared_uniform_slot` without touching
/// this file — which is the whole of RFC-001 G3.
fn off_default(kind: &ParamKind) -> toml::Value {
    match kind {
        ParamKind::Float { default, min, max } => {
            let other = if (*default - *max).abs() > f32::EPSILON {
                *max
            } else {
                *min
            };
            toml::Value::Float(f64::from(other))
        }
        ParamKind::Int { default, min, max } => {
            let other = if default != max { *max } else { *min };
            toml::Value::Integer(other)
        }
        ParamKind::Bool { default } => toml::Value::Boolean(!default),
        ParamKind::Enum { default, variants } => {
            let other = variants
                .iter()
                .find(|variant| *variant != default)
                .unwrap_or_else(|| panic!("an enum with one variant tunes nothing"));
            toml::Value::String(other.clone())
        }
        ParamKind::Color { default } => {
            let inverted = format!("#{:02x}{:02x}{:02x}", !default.r, !default.g, !default.b);
            toml::Value::String(inverted)
        }
    }
}

/// Every schema parameter reaches the uniform slot it declares, and the schema's
/// own defaults are what the committed golden hashes were rendered from.
///
/// Two failures this catches, neither of which any other test would notice:
/// a parameter packed into a slot the shader does not read (the knob does
/// nothing), and a schema default drifting away from the constant the shader
/// used before it had parameters (every golden hash silently rewritten).
#[test]
fn param_reaches_declared_uniform_slot() {
    // Frame 10 drives every envelope, the flux, and the onset, so every `pulse`
    // parameter has something to act on.
    const FRAME: usize = 10;

    for preset in PRESETS {
        let schema = preset.schema().expect("the shipped schema parses");

        let baseline = render_hash_with(preset, FRAME, GOLDEN_SEED, defaults(preset));
        let recorded = recorded(preset)
            .into_iter()
            .find(|(index, _)| *index == FRAME)
            .map(|(_, hash)| hash)
            .expect("frame 10 is a golden frame");
        assert_eq!(
            baseline, recorded,
            "preset `{}` renders its golden frames only at its schema defaults",
            preset.name,
        );

        for param in &schema.params {
            let mut overrides = toml::Table::new();
            overrides.insert(param.name.clone(), off_default(&param.kind));
            let packed = schema
                .resolve(&overrides)
                .unwrap_or_else(|err| panic!("`{}` off its default: {err}", param.name));

            assert_ne!(
                render_hash_with(preset, FRAME, GOLDEN_SEED, packed),
                baseline,
                "`{}.{}` packs into params[{}].{} but no pixel depends on it",
                preset.name,
                param.name,
                param.slot.index,
                param.slot.component,
            );
        }
    }
}

/// Determinism, on one machine and one adapter: the same uniform renders the
/// same pixels. A shader that read a wall clock or an unseeded RNG fails here
/// long before anyone compares two machines.
#[test]
fn same_inputs_same_hash_twice() {
    let preset = Preset::by_name("pulse").expect("pulse ships");

    let once = render_hash(preset, 10, GOLDEN_SEED);
    let twice = render_hash(preset, 10, GOLDEN_SEED);

    assert_eq!(
        once, twice,
        "the same frame rendered two different pictures"
    );
}

/// The seed reaches the shader. Without this, `--seed` could be plumbed through
/// every layer and quietly dropped by the last one.
#[test]
fn different_seed_different_hash() {
    let preset = Preset::by_name("pulse").expect("pulse ships");

    // Frame 10 has `high_env` up, so the seeded sparkle grid is on screen.
    let one = render_hash(preset, 10, 1);
    let other = render_hash(preset, 10, 2);

    assert_ne!(
        one, other,
        "the seed does not reach the noise in the shader"
    );
}

/// Two frames of the same song look different. A preset wired to a uniform it
/// never reads would pass every hash test above by rendering one still image.
#[test]
fn a_loud_frame_and_a_quiet_one_are_different_pictures() {
    let preset = Preset::by_name("pulse").expect("pulse ships");

    let quiet = render_hash(preset, 0, GOLDEN_SEED);
    let loud = render_hash(preset, 100, GOLDEN_SEED);

    assert_ne!(
        quiet, loud,
        "pulse renders the same frame however loud it is"
    );
}

/// Every feature `pulse` claims to be driven by actually moves its pixels.
///
/// The M2 acceptance criterion — "pulse visibly distinguishes kick (bass),
/// vocals (mid), cymbals (high)" — as an assertion. Changing one field of the
/// uniform and nothing else must change the frame. A field misplaced in the
/// layout, or dropped from the shader, reads as a still picture here.
#[test]
fn every_feature_pulse_reacts_to_changes_the_frame() {
    let preset = Preset::by_name("pulse").expect("pulse ships");

    // A mid-song frame: `time` is non-zero, so features that only move the
    // animation (the ring drift `low_mid_env` sets) have somewhere to move.
    let baseline = FeatureFrame {
        rms_env: 0.5,
        centroid: 0.5,
        ..FeatureFrame::default()
    };

    /// One feature of the uniform, and the way to turn it up.
    type Driver = (&'static str, fn(&mut FeatureFrame));

    let driven: [Driver; 8] = [
        ("rms_env", |f| f.rms_env = 1.0),
        ("bass_env", |f| f.bass_env = 1.0),
        ("low_mid_env", |f| f.low_mid_env = 1.0),
        ("mid_env", |f| f.mid_env = 1.0),
        ("high_env", |f| f.high_env = 1.0),
        ("air_env", |f| f.air_env = 1.0),
        ("flux", |f| f.flux = 1.0),
        ("onset", |f| f.onset = 1.0),
    ];

    let params = defaults(preset);
    let _device = one_device_at_a_time();
    let gpu = Gpu::new(AdapterChoice::Software).expect("golden frames need lavapipe");
    let stage = Stage::new(&gpu, preset, ember(), Some(Backdrop::default()));

    let draw = |features: FeatureFrame| {
        let globals = Globals::for_frame(
            10,
            FPS,
            (WIDTH, HEIGHT),
            GOLDEN_SEED,
            features,
            ember(),
            params,
        );
        stage.draw(
            &gpu,
            &globals,
            &synthetic_spectrum(10),
            &synthetic_onsets(10),
        );
        hex(&stage.read(&gpu))
    };

    let still = draw(baseline);
    for (name, drive) in driven {
        let mut features = baseline;
        drive(&mut features);
        assert_ne!(
            draw(features),
            still,
            "`{name}` reaches the uniform but never reaches a pixel"
        );
    }

    // The centroid walks the palette, so it must move the hue rather than the
    // geometry. Compare against a *different* centroid, not against zero.
    let warm = draw(FeatureFrame {
        centroid: 1.0,
        ..baseline
    });
    assert_ne!(warm, still, "`centroid` never reaches a pixel");
}

/// Every preset draws a layer the backdrop can be seen through.
///
/// The premultiplied contract (`VISION.md` §5.3) is one line at the bottom of a
/// shader, and it is the easiest line for the next preset author to get wrong:
/// `return vec4<f32>(color, 1.0)` compiles, renders, hashes, and looks fine on
/// its own — while covering the background layer with an opaque rectangle in
/// every render anyone makes with it. Nothing else in this file would notice,
/// because a golden hash blesses whatever it is shown.
///
/// So: on a silent frame, with no backdrop under it, a preset's own layer must
/// have somewhere it did not fully cover. An opaque shader has no such pixel.
#[test]
fn every_preset_draws_a_layer_the_backdrop_shows_through() {
    for preset in PRESETS {
        let _device = one_device_at_a_time();
        let gpu = Gpu::new(AdapterChoice::Software).expect("golden frames need lavapipe");
        let stage = Stage::new(&gpu, preset, ember(), None);

        // Silence: nothing to draw, so nothing to hide the backdrop with.
        let globals = Globals::for_frame(
            10,
            FPS,
            (WIDTH, HEIGHT),
            GOLDEN_SEED,
            FeatureFrame::default(),
            ember(),
            defaults(preset),
        );
        stage.draw(&gpu, &globals, &silent_spectrum(), &silent_onsets());
        let pixels = stage.read(&gpu);

        let opaque = pixels.chunks_exact(4).filter(|px| px[3] == 255).count();
        assert_eq!(
            opaque,
            0,
            "preset `{}` covers the frame on a silent frame: {opaque} of {} pixels \
             are opaque. Its fragment shader returns a hardcoded alpha instead of \
             the coverage of the light it drew, and no background layer will ever \
             be visible under it.",
            preset.name,
            (WIDTH * HEIGHT) as usize,
        );
    }
}

/// `nebula` reads the previous frame, and reads it into the picture.
///
/// The plumbing is proven in `feedback_texture.rs` against a shader that does
/// nothing else. This proves the shipped preset is wired to it: frame 30 of a
/// render that began at frame 0 carries thirty frames of trail, and frame 30 of
/// a render that began at frame 30 carries none. Nothing else in this file would
/// notice a `nebula` that dropped `textureSample` — its golden hashes would
/// simply be blessed without trails.
#[test]
fn nebula_frames_depend_on_the_frames_before_them() {
    const FRAME: usize = 30;

    let nebula = Preset::by_name("nebula").expect("nebula ships");
    assert!(needs_feedback(nebula), "nebula asks for the previous frame");

    let warm = render_hash(nebula, FRAME, GOLDEN_SEED);

    // The same frame, rendered cold: one draw, black feedback beneath it.
    let cold = {
        let _device = one_device_at_a_time();
        let gpu = Gpu::new(AdapterChoice::Software).expect("golden frames need lavapipe");
        let stage = Stage::new(&gpu, nebula, ember(), Some(Backdrop::default()));
        let globals = Globals::for_frame(
            FRAME,
            FPS,
            (WIDTH, HEIGHT),
            GOLDEN_SEED,
            synthetic_frame(FRAME),
            ember(),
            defaults(nebula),
        );
        stage.draw(
            &gpu,
            &globals,
            &synthetic_spectrum(FRAME),
            &synthetic_onsets(FRAME),
        );
        hex(&stage.read(&gpu))
    };

    assert_ne!(
        warm, cold,
        "nebula renders frame {FRAME} the same warm or cold: the trail reaches no pixel",
    );
}

/// `--sample 3s --adapter software` must produce "stable, non-black, evolving
/// output" (RFC-001 Step 17). Stable and evolving are the hashes above; that it
/// is *lit* is this, and a screen-blended trail saturating to white would fail it
/// as surely as a shader that drew nothing.
///
/// The visualizer layer is composited with **no backdrop under it**: with the
/// palette gradient beneath, every pixel of every frame would be lit and this
/// test would pass on a `nebula` that had stopped drawing entirely.
#[test]
fn nebula_renders_a_lit_frame_that_is_neither_black_nor_blown_out() {
    let nebula = Preset::by_name("nebula").expect("nebula ships");

    let _device = one_device_at_a_time();
    let gpu = Gpu::new(AdapterChoice::Software).expect("golden frames need lavapipe");
    let stage = Stage::new(&gpu, nebula, ember(), None);

    // Ninety frames is the three seconds `--sample 3s` renders at 30 fps: long
    // enough for the trail to reach whatever level it settles at.
    for index in 0..90 {
        let globals = Globals::for_frame(
            index,
            FPS,
            (WIDTH, HEIGHT),
            GOLDEN_SEED,
            synthetic_frame(index),
            ember(),
            defaults(nebula),
        );
        stage.draw(
            &gpu,
            &globals,
            &synthetic_spectrum(index),
            &synthetic_onsets(index),
        );
    }
    let pixels = stage.read(&gpu);

    let lit = pixels
        .chunks_exact(4)
        .filter(|px| px[..3] != [0, 0, 0])
        .count();
    let white = pixels
        .chunks_exact(4)
        .filter(|px| px[..3] == [255, 255, 255])
        .count();
    let total = (WIDTH * HEIGHT) as usize;

    assert!(
        lit * 2 > total,
        "after 90 frames only {lit} of {total} pixels are lit: nebula renders black",
    );
    assert!(
        white * 4 < total,
        "after 90 frames {white} of {total} pixels are pure white: the trail blew out",
    );
}

/// A spectrum with `buckets` at full scale and everything else silent.
fn hot(buckets: std::ops::Range<usize>) -> Vec<f32> {
    let mut spectrum = silent_spectrum();
    spectrum[buckets].fill(1.0);
    spectrum
}

/// One frame of `ribbons` over no backdrop, drawn from a loud frame's features
/// and the spectrum given. What comes back is the preset's own light.
fn ribbon_light(spectrum: &[f32]) -> Vec<u8> {
    const FRAME: usize = 100;

    let ribbons = Preset::by_name("ribbons").expect("ribbons ships");

    let _device = one_device_at_a_time();
    let gpu = Gpu::new(AdapterChoice::Software).expect("golden frames need lavapipe");
    let stage = Stage::new(&gpu, ribbons, ember(), None);
    let globals = Globals::for_frame(
        FRAME,
        FPS,
        (WIDTH, HEIGHT),
        GOLDEN_SEED,
        synthetic_frame(FRAME),
        ember(),
        defaults(ribbons),
    );
    stage.draw(&gpu, &globals, spectrum, &synthetic_onsets(FRAME));

    stage.read(&gpu)
}

/// How many pixels of the left and right thirds of `frame` carry any light.
fn lit_thirds(frame: &[u8]) -> (usize, usize) {
    let third = WIDTH as usize / 3;
    let mut left = 0;
    let mut right = 0;

    for (index, pixel) in frame.chunks_exact(4).enumerate() {
        if pixel[..3] == [0, 0, 0] {
            continue;
        }
        match index % WIDTH as usize {
            column if column < third => left += 1,
            column if column >= WIDTH as usize - third => right += 1,
            _ => {}
        }
    }

    (left, right)
}

/// `ribbons` reads the spectrum texture, and reads it *positionally*: the width
/// of the frame is the frequency axis.
///
/// The plumbing is proven in `spectrum_texture.rs` against a shader that does
/// nothing else. This proves the shipped preset is wired to it, and wired the
/// right way round. Nothing else in this file would notice a `ribbons` that
/// dropped its `textureLoad` and drew flat lines — its golden hashes would
/// simply be blessed without the spectrum in them.
#[test]
fn ribbons_draws_its_light_where_the_spectrum_has_energy() {
    let ribbons = Preset::by_name("ribbons").expect("ribbons ships");
    assert!(needs_spectrum(ribbons), "ribbons asks for the spectrum");

    let quarter = SPECTRUM_BINS / 4;
    let (bass_left, bass_right) = lit_thirds(&ribbon_light(&hot(0..quarter)));
    let (air_left, air_right) = lit_thirds(&ribbon_light(&hot(3 * quarter..SPECTRUM_BINS)));

    assert!(
        bass_left > 10 * bass_right.max(1),
        "energy in the lowest buckets lit {bass_left} pixels on the left and \
         {bass_right} on the right: the frequency axis is not the frame's width",
    );
    assert!(
        air_right > 10 * air_left.max(1),
        "energy in the highest buckets lit {air_left} pixels on the left and \
         {air_right} on the right: the frequency axis runs backwards",
    );
}

/// A silent spectrum under a loud frame draws nothing. The ribbon *is* the
/// spectrum: a preset that drew its lanes whatever the texture said would have
/// passed every hash above, and would ignore the music.
#[test]
fn ribbons_draws_nothing_where_the_spectrum_is_silent() {
    let frame = ribbon_light(&silent_spectrum());

    assert!(
        frame.chunks_exact(4).all(|pixel| pixel[..3] == [0, 0, 0]),
        "ribbons drew light from a spectrum with no energy in it",
    );
}

/// `--sample 3s --adapter software` must produce stable, non-black, evolving
/// output, as for `nebula`: that the frame is *lit* without blowing out.
#[test]
fn ribbons_renders_a_lit_frame_that_is_neither_black_nor_blown_out() {
    let frame = ribbon_light(&synthetic_spectrum(100));

    let lit = frame
        .chunks_exact(4)
        .filter(|pixel| pixel[..3] != [0, 0, 0])
        .count();
    let white = frame
        .chunks_exact(4)
        .filter(|pixel| pixel[..3] == [255, 255, 255])
        .count();
    let total = (WIDTH * HEIGHT) as usize;

    assert!(
        lit * 50 > total && lit * 3 < total,
        "ribbons should occupy 2–33% of the frame with localized strokes, got {lit}/{total}",
    );
    assert!(
        white * 4 < total,
        "{white} of {total} pixels are pure white: the ribbons blew out",
    );
}

/// Text card at the midpoint and end of its fade-in, at 30 fps.
const CARD_FRAMES: [usize; 2] = [39, 48];

fn card_golden_file() -> PathBuf {
    golden_dir().join("text-card.txt")
}

/// The card as the golden frames set it: large enough that a 320x180 frame
/// carries readable ink, and words with an ascender, a descender, and a space.
fn card_config() -> config::Text {
    config::Text {
        size: 0.16,
        ..config::Config::default().text
    }
}

fn card_words() -> CardText {
    CardText {
        title: Some("Sine Tones".to_owned()),
        artist: Some("avz test fixture".to_owned()),
    }
}

/// The card composited over the palette gradient on `frame_index`, hashed.
///
/// No visualizer: the card is what is being pinned, and `pulse` drawing over the
/// same pixels would hide a card that stopped rendering.
fn card_hash(frame_index: usize) -> String {
    let _device = one_device_at_a_time();
    let gpu = Gpu::new(AdapterChoice::Software).expect("golden frames need lavapipe");

    let target = Offscreen::new(&gpu, WIDTH, HEIGHT).expect("a 320x180 frame");
    let background = Backdrop::default().layer(&gpu, WIDTH, HEIGHT, ember());
    let layer = Layer::new(&gpu, WIDTH, HEIGHT, "text card");
    let compositor = Compositor::new(&gpu, &[&background, &layer]).expect("two 320x180 layers");

    let card = Card::prepare(&card_config(), &card_words(), (WIDTH, HEIGHT))
        .expect("the bundled font reads")
        .expect("latin words leave ink");
    let text = TextCard::new(&gpu, &card, ember()).expect("the card's pass builds");

    text.draw(&gpu, &layer, frame_index, FPS);
    compositor.composite(&gpu, &target);

    hex(&target.read_rgba(&gpu).expect("the frame reads back"))
}

/// The text card draws the same two frames it drew when its hashes were
/// committed: the same glyphs, in the same place, at the same two opacities.
///
/// This is the only test that would notice a `cosmic-text` upgrade that reshaped
/// the words, a font swap, a nine-grid anchor that moved, or an envelope whose
/// midpoint drifted. The unit tests hold the geometry and the envelope to their
/// arithmetic; only a hash holds the *picture* to what a human once looked at.
#[test]
fn the_text_card_renders_its_golden_frames() {
    let hashes: Vec<(String, String)> = CARD_FRAMES
        .iter()
        .map(|&index| (index.to_string(), card_hash(index)))
        .collect();

    // Checked before the regenerate branch: a card that ignored `frame_index`
    // would draw one picture twice, and `AVZ_UPDATE_GOLDEN=1` must never bless it.
    assert_ne!(
        hashes[0].1, hashes[1].1,
        "the card renders the middle of its fade and its full opacity alike: \
         the envelope never reaches a pixel",
    );

    if updating() {
        write_golden(
            &card_golden_file(),
            "Golden hashes of the text card, set in the bundled font, over the `ember` \
             gradient",
            &hashes,
        );
        return;
    }

    assert_eq!(
        read_golden(&card_golden_file()),
        hashes,
        "the text card no longer renders the frames its hashes were committed \
         from. If the change was intended, regenerate with `AVZ_UPDATE_GOLDEN=1 \
         cargo test -p avz-core --test golden_frames` and say in the commit \
         message what moved.",
    );
}

/// Before `in_at` there is no card, and the frame is the backdrop alone.
///
/// The card layer is always composited when a card exists, so a shader that
/// ignored the opacity would paint the type over every frame of the song.
#[test]
fn the_text_card_is_invisible_before_it_fades_in() {
    let _device = one_device_at_a_time();
    let gpu = Gpu::new(AdapterChoice::Software).expect("golden frames need lavapipe");

    let target = Offscreen::new(&gpu, WIDTH, HEIGHT).expect("a 320x180 frame");
    let background = Backdrop::default().layer(&gpu, WIDTH, HEIGHT, ember());
    let layer = Layer::new(&gpu, WIDTH, HEIGHT, "text card");
    let compositor = Compositor::new(&gpu, &[&background, &layer]).expect("two 320x180 layers");
    let bare = Compositor::new(&gpu, &[&background]).expect("one 320x180 layer");

    let card = Card::prepare(&card_config(), &card_words(), (WIDTH, HEIGHT))
        .expect("the bundled font reads")
        .expect("latin words leave ink");
    let text = TextCard::new(&gpu, &card, ember()).expect("the card's pass builds");

    // Frame 0 is `0.0s`, and the default card is asked for at `1.0s`.
    text.draw(&gpu, &layer, 0, FPS);
    compositor.composite(&gpu, &target);
    let before = target.read_rgba(&gpu).expect("the frame reads back");

    bare.composite(&gpu, &target);
    let backdrop = target.read_rgba(&gpu).expect("the frame reads back");

    assert_eq!(
        before, backdrop,
        "the card is drawn a second before it is asked for",
    );
}

/// The card, at 960x540, across its whole envelope, in `target/text-card/`.
///
/// A hash says the card did not change; it does not say the card is well set.
/// Leading, margins, and the rise are typography, and typography is looked at:
///
/// ```bash
/// cargo test -p avz-core --test golden_frames -- --ignored dump_text_card
/// ```
///
/// `#[ignore]`d because it writes files and asserts nothing.
#[test]
#[ignore = "writes PNGs for the manual typography pass; asserts nothing"]
fn dump_text_card_frames() {
    const WIDE: u32 = 960;
    const TALL: u32 = 540;
    /// The whole envelope of the default `[text]`, at 30 fps: before it is asked
    /// for (`1.0s`), halfway up the fade, the first fully opaque frame (`1.6s`),
    /// the middle of the hold, halfway down the fade out, and the first frame
    /// after the card is gone (`8.2s`).
    const KEPT: [usize; 6] = [25, 39, 48, 120, 237, 246];

    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/text-card");
    fs::create_dir_all(&out).expect("create target/text-card");

    let _device = one_device_at_a_time();
    let gpu = Gpu::new(AdapterChoice::Software).expect("the typography pass needs lavapipe");
    let target = Offscreen::new(&gpu, WIDE, TALL).expect("a 960x540 frame");
    let background = Backdrop::default().layer(&gpu, WIDE, TALL, ember());
    let layer = Layer::new(&gpu, WIDE, TALL, "text card");
    let compositor = Compositor::new(&gpu, &[&background, &layer]).expect("two 960x540 layers");

    let card = Card::prepare(&config::Config::default().text, &card_words(), (WIDE, TALL))
        .expect("the bundled font reads")
        .expect("latin words leave ink");
    let text = TextCard::new(&gpu, &card, ember()).expect("the card's pass builds");

    for index in KEPT {
        text.draw(&gpu, &layer, index, FPS);
        compositor.composite(&gpu, &target);
        let pixels = target.read_rgba(&gpu).expect("the frame reads back");

        let path = out.join(format!("{index:03}.png"));
        image::RgbaImage::from_raw(WIDE, TALL, pixels)
            .expect("the frame is WIDE x TALL RGBA")
            .save(&path)
            .unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    }
}

/// The M2 tuning instrument: one PNG per driving feature, in `target/pulse-tuning/`.
///
/// `VISION.md` §9 budgets a manual pass in which `pulse` is looked at, not
/// asserted on — "feels musical" has no assertion, and neither does "the kick
/// reads as a kick". This renders the isolated frames that pass needs, so the
/// ritual is a command rather than a scratch file someone rewrites every time:
///
/// ```bash
/// cargo test -p avz-core --test golden_frames -- --ignored dump_pulse
/// ```
///
/// `#[ignore]`d because it writes files and asserts nothing.
#[test]
#[ignore = "writes PNGs for the manual tuning pass; asserts nothing"]
fn dump_pulse_tuning_frames() {
    let preset = Preset::by_name("pulse").expect("pulse ships");
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/pulse-tuning");
    fs::create_dir_all(&out).expect("create target/pulse-tuning");

    let loud = FeatureFrame {
        rms_env: 0.8,
        centroid: 0.5,
        ..FeatureFrame::default()
    };
    let cases: [(&str, FeatureFrame); 5] = [
        ("00-quiet", FeatureFrame::default()),
        (
            "01-kick-bass",
            FeatureFrame {
                bass_env: 1.0,
                ..loud
            },
        ),
        (
            "02-vocals-mid",
            FeatureFrame {
                mid_env: 1.0,
                ..loud
            },
        ),
        (
            "03-cymbals-high",
            FeatureFrame {
                high_env: 1.0,
                ..loud
            },
        ),
        (
            "04-onset-flash",
            FeatureFrame {
                onset: 1.0,
                bass_env: 1.0,
                ..loud
            },
        ),
    ];

    let _device = one_device_at_a_time();
    let gpu = Gpu::new(AdapterChoice::Software).expect("the tuning pass needs lavapipe");
    let stage = Stage::new(&gpu, preset, ember(), Some(Backdrop::default()));

    let params = defaults(preset);
    for (name, features) in cases {
        let globals = Globals::for_frame(
            10,
            FPS,
            (WIDTH, HEIGHT),
            GOLDEN_SEED,
            features,
            ember(),
            params,
        );
        stage.draw(
            &gpu,
            &globals,
            &synthetic_spectrum(10),
            &synthetic_onsets(10),
        );
        let pixels = stage.read(&gpu);

        let path = out.join(format!("{name}.png"));
        image::RgbaImage::from_raw(WIDTH, HEIGHT, pixels)
            .expect("the frame is WIDTH x HEIGHT RGBA")
            .save(&path)
            .unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    }
}

/// The same instrument for `nebula`, in `target/nebula-tuning/`.
///
/// A trail preset cannot be looked at one frame at a time — its whole character
/// is what a hundred frames leave behind — so this dumps a *sequence*, at
/// 960x540 and the frame indices where the trail has and has not converged:
///
/// ```bash
/// cargo test -p avz-core --test golden_frames -- --ignored dump_nebula
/// ```
///
/// The features are a slow bass swell with a hit every second, which is what the
/// dark-folk material `nebula` is tuned against sounds like to the analyzer.
///
/// `#[ignore]`d because it writes files and asserts nothing.
#[test]
#[ignore = "writes PNGs for the manual tuning pass; asserts nothing"]
fn dump_nebula_tuning_frames() {
    const WIDE: u32 = 960;
    const TALL: u32 = 540;
    const KEPT: [usize; 6] = [0, 1, 5, 30, 60, 120];

    let preset = Preset::by_name("nebula").expect("nebula ships");
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/nebula-tuning");
    fs::create_dir_all(&out).expect("create target/nebula-tuning");

    let _device = one_device_at_a_time();
    let gpu = Gpu::new(AdapterChoice::Software).expect("the tuning pass needs lavapipe");
    let target = Offscreen::new(&gpu, WIDE, TALL).expect("a 960x540 frame");
    let background = Backdrop::default().layer(&gpu, WIDE, TALL, ember());
    let visual = Layer::new(&gpu, WIDE, TALL, "visualizer");
    let visualizer = Visualizer::new(&gpu, preset, &visual).expect("nebula compiles");
    let compositor = Compositor::new(&gpu, &[&background, &visual]).expect("two 960x540 layers");

    let params = defaults(preset);
    for index in 0..=KEPT[KEPT.len() - 1] {
        let seconds = index as f32 / FPS as f32;
        // A bass swell that breathes once every four seconds, a hit on the beat.
        let swell = 0.5 + 0.5 * (seconds * 0.5).sin();
        let features = FeatureFrame {
            rms_env: 0.35 + 0.45 * swell,
            bass_env: swell,
            centroid: 0.25 + 0.4 * swell,
            onset: f32::from(index % FPS as usize == 0),
            ..FeatureFrame::default()
        };

        let globals = Globals::for_frame(
            index,
            FPS,
            (WIDE, TALL),
            GOLDEN_SEED,
            features,
            ember(),
            params,
        );
        visualizer.draw(
            &gpu,
            &visual,
            &globals,
            &synthetic_spectrum(index),
            &synthetic_onsets(index),
        );

        if !KEPT.contains(&index) {
            continue;
        }
        compositor.composite(&gpu, &target);
        let pixels = target.read_rgba(&gpu).expect("the frame reads back");
        let path = out.join(format!("{index:03}.png"));
        image::RgbaImage::from_raw(WIDE, TALL, pixels)
            .expect("the frame is WIDE x TALL RGBA")
            .save(&path)
            .unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    }
}

/// The same instrument for `ribbons`, in `target/ribbons-tuning/`.
///
/// ```bash
/// cargo test -p avz-core --test golden_frames -- --ignored dump_ribbons
/// ```
///
/// A hash says the ribbons did not change; it does not say they read as ribbons.
/// The spectrum is a moving formant over a bass hump — a voice over a kick — so
/// what the frames show is whether the stack tracks the music across the
/// frequency axis rather than merely wobbling.
///
/// `#[ignore]`d because it writes files and asserts nothing.
#[test]
#[ignore = "writes PNGs for the manual tuning pass; asserts nothing"]
fn dump_ribbons_tuning_frames() {
    const WIDE: u32 = 960;
    const TALL: u32 = 540;
    const KEPT: [usize; 5] = [0, 10, 25, 60, 100];

    let preset = Preset::by_name("ribbons").expect("ribbons ships");
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/ribbons-tuning");
    fs::create_dir_all(&out).expect("create target/ribbons-tuning");

    let _device = one_device_at_a_time();
    let gpu = Gpu::new(AdapterChoice::Software).expect("the tuning pass needs lavapipe");
    let target = Offscreen::new(&gpu, WIDE, TALL).expect("a 960x540 frame");
    let background = Backdrop::default().layer(&gpu, WIDE, TALL, ember());
    let visual = Layer::new(&gpu, WIDE, TALL, "visualizer");
    let visualizer = Visualizer::new(&gpu, preset, &visual).expect("ribbons compiles");
    let compositor = Compositor::new(&gpu, &[&background, &visual]).expect("two 960x540 layers");

    let params = defaults(preset);
    for index in KEPT {
        let globals = Globals::for_frame(
            index,
            FPS,
            (WIDE, TALL),
            GOLDEN_SEED,
            synthetic_frame(index),
            ember(),
            params,
        );
        visualizer.draw(
            &gpu,
            &visual,
            &globals,
            &synthetic_spectrum(index),
            &synthetic_onsets(index),
        );

        compositor.composite(&gpu, &target);
        let pixels = target.read_rgba(&gpu).expect("the frame reads back");
        let path = out.join(format!("{index:03}.png"));
        image::RgbaImage::from_raw(WIDE, TALL, pixels)
            .expect("the frame is WIDE x TALL RGBA")
            .save(&path)
            .unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    }
}

/// The remaining panel preset leaves every pixel outside its rectangle alone.
const PANEL_PRESETS: &[&str] = &["bars"];

/// Rectangle owned by bars at its default bottom-left anchor.
fn default_panel_rect(default_of: &dyn Fn(&str) -> f32) -> (u32, u32, u32, u32) {
    let margin = default_of("margin") * WIDTH.min(HEIGHT) as f32;
    let width = default_of("width") * WIDTH as f32;
    let height = default_of("height") * HEIGHT as f32;
    let y = HEIGHT as f32 - margin - height;
    (
        margin as u32,
        y as u32,
        (margin + width) as u32,
        (y + height) as u32,
    )
}

/// A panel preset owns its rectangle and nothing else (#31, #32): on a loud
/// frame, every pixel outside the panel is *exactly* the pixel a silent render
/// leaves — which is what lets a background image or video show through
/// untouched — and the panel itself is visibly lit.
#[test]
fn a_panel_preset_lights_only_its_panel() {
    for name in PANEL_PRESETS {
        let preset = PRESETS
            .iter()
            .find(|preset| preset.name == *name)
            .unwrap_or_else(|| panic!("`{name}` ships"));

        let _device = one_device_at_a_time();
        let gpu = Gpu::new(AdapterChoice::Software)
            .expect("panel tests need lavapipe: `sudo dnf install mesa-vulkan-drivers`");
        let stage = Stage::new(&gpu, preset, ember(), Some(Backdrop::default()));
        let params = defaults(preset);

        // Silence first: zero features and an empty spectrum must leave the
        // backdrop alone everywhere, panel included.
        let silent = Globals::for_frame(
            10,
            FPS,
            (WIDTH, HEIGHT),
            GOLDEN_SEED,
            FeatureFrame::default(),
            ember(),
            params,
        );
        stage.draw(&gpu, &silent, &silent_spectrum(), &silent_onsets());
        let backdrop_only = stage.read(&gpu);

        // Then the loud golden frame 10, a kick under a cymbal.
        let loud = Globals::for_frame(
            10,
            FPS,
            (WIDTH, HEIGHT),
            GOLDEN_SEED,
            synthetic_frame(10),
            ember(),
            params,
        );
        stage.draw(&gpu, &loud, &synthetic_spectrum(10), &synthetic_onsets(10));
        let lit = stage.read(&gpu);

        // The schema's own defaults decide where the panel is. Two pixels of
        // slack absorb the panel's edge falling between texels.
        let schema = preset.schema().expect("the shipped schema parses");
        let default_of = |param: &str| -> f32 {
            let found = schema
                .params
                .iter()
                .find(|p| p.name == param)
                .unwrap_or_else(|| panic!("`{name}` declares `{param}`"));
            match found.kind {
                ParamKind::Float { default, .. } => default,
                ref other => panic!("`{param}` is {}, expected float", other.type_name()),
            }
        };
        let (x0, y0, x1, y1) = default_panel_rect(&default_of);
        const SLACK: u32 = 2;

        let mut inside_changed = 0u32;
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let at = ((y * WIDTH + x) * 4) as usize;
                let (was, now) = (&backdrop_only[at..at + 4], &lit[at..at + 4]);

                let outside = x + SLACK < x0 || x > x1 + SLACK || y + SLACK < y0 || y > y1 + SLACK;
                if outside {
                    assert_eq!(
                        was, now,
                        "`{name}` painted outside its panel at ({x}, {y}): \
                         rect is ({x0}, {y0})..({x1}, {y1})"
                    );
                } else if was != now {
                    inside_changed += 1;
                }
            }
        }

        let panel_area = (x1 - x0) * (y1 - y0);
        assert!(
            inside_changed * 10 >= panel_area,
            "`{name}` barely lit its own panel on a loud frame: \
             {inside_changed} of {panel_area} pixels changed"
        );
    }
}

/// Contact-sheet source frames for visual review; uses the real software renderer.
/// Set AVZ_GALLERY_DIR to keep before/after captures in separate directories.
#[test]
#[ignore = "writes visual review PNGs; run explicitly when tuning presets"]
fn dump_preset_gallery() {
    let out = std::env::var_os("AVZ_GALLERY_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/preset-gallery")
        });
    fs::create_dir_all(&out).expect("create gallery directory");
    let _device = one_device_at_a_time();
    let gpu = Gpu::new(AdapterChoice::Software).expect("gallery needs lavapipe");
    let (width, height) = if std::env::var_os("AVZ_GALLERY_HD").is_some() {
        (1920, 1080)
    } else {
        (640, 360)
    };
    let colors =
        named(&std::env::var("AVZ_GALLERY_PALETTE").unwrap_or_else(|_| "ember".to_owned()));
    let mut background_config = config::Config::default().background;
    if let Some(path) = std::env::var_os("AVZ_GALLERY_BACKGROUND") {
        background_config.source = Some(config::BackgroundSource::Image(PathBuf::from(path)));
    }
    let background = avz_core::render::Background::load(&background_config)
        .expect("load gallery background")
        .layer(&gpu, width, height, colors);
    for preset in PRESETS {
        let target = Offscreen::new(&gpu, width, height).expect("gallery target");
        let visual = Layer::new(&gpu, width, height, "gallery visual");
        let visualizer = Visualizer::new(&gpu, preset, &visual).expect("preset compiles");
        let compositor = Compositor::new(&gpu, &[&background, &visual]).expect("gallery layers");
        let first = if needs_feedback(preset) { 0 } else { 100 };
        for index in first..=100 {
            let globals = Globals::for_frame(
                index,
                FPS,
                (width, height),
                GOLDEN_SEED,
                synthetic_frame(index),
                colors,
                defaults(preset),
            );
            visualizer.draw(
                &gpu,
                &visual,
                &globals,
                &synthetic_spectrum(index),
                &synthetic_onsets(index),
            );
        }
        compositor.composite(&gpu, &target);
        image::RgbaImage::from_raw(width, height, target.read_rgba(&gpu).expect("read gallery"))
            .expect("RGBA frame")
            .save(out.join(format!("{}.png", preset.name)))
            .expect("save gallery");
    }
}

#[test]
fn retired_presets_are_rejected_without_aliases() {
    let retired = [
        "particles",
        "kaleido",
        "ink",
        "meter",
        "tunnel",
        "starfield",
        "horizon",
        "scope",
        "rain",
        "tiles",
        "orbits",
        "stained",
        "strings",
        "embers",
        "veil",
        "grain",
        "ripples",
        "heartline",
    ];
    for name in retired {
        let error = Preset::by_name(name).expect_err("retired preset must not alias another look");
        assert!(
            error.to_string().contains(name),
            "error identifies the old config value"
        );
    }
}

/// Look at the visual layer alone, so an opaque backdrop cannot hide coverage
/// errors. Bright mono is the worst palette for clipping; ember covers color.
#[test]
fn curated_defaults_preserve_background_and_highlight_headroom() {
    let _device = one_device_at_a_time();
    let gpu = Gpu::new(AdapterChoice::Software).expect("visual tests need lavapipe");
    for palette_name in ["ember", "mono"] {
        let colors = named(palette_name);
        for preset in PRESETS {
            let stage = Stage::new(&gpu, preset, colors, None);
            for index in 0..60 {
                let globals = Globals::for_frame(
                    index,
                    FPS,
                    (WIDTH, HEIGHT),
                    GOLDEN_SEED,
                    FeatureFrame {
                        rms_env: 1.0,
                        bass_env: 1.0,
                        low_mid_env: 1.0,
                        mid_env: 1.0,
                        high_env: 1.0,
                        air_env: 1.0,
                        onset: 1.0,
                        flux: 1.0,
                        centroid: 0.6,
                        ..FeatureFrame::default()
                    },
                    colors,
                    defaults(preset),
                );
                stage.draw(
                    &gpu,
                    &globals,
                    &vec![1.0; SPECTRUM_BINS],
                    &synthetic_onsets(index),
                );
            }
            let pixels = stage.read(&gpu);
            let total = pixels.len() / 4;
            let visible = pixels.chunks_exact(4).filter(|p| p[3] > 2).count();
            let clear = pixels.chunks_exact(4).filter(|p| p[3] < 64).count();
            let clipped = pixels
                .chunks_exact(4)
                .filter(|p| p[..3].contains(&255))
                .count();
            assert!(
                visible > 5,
                "{} became invisible in {palette_name}",
                preset.name
            );
            assert!(
                clear * 2 > total,
                "{} obscures too much background in {palette_name}",
                preset.name
            );
            assert_eq!(
                clipped, 0,
                "{} clips highlights in {palette_name}",
                preset.name
            );
        }
    }
}

/// A tiny bass change must not move the whole field at late song timestamps.
/// The old time * audio clock produced large discontinuities at one hour.
#[test]
fn bass_perturbations_remain_small_late_in_a_song() {
    let _device = one_device_at_a_time();
    let gpu = Gpu::new(AdapterChoice::Software).expect("motion tests need lavapipe");
    for name in ["pulse", "nebula"] {
        let preset = Preset::by_name(name).expect("curated preset");
        for index in [30, 108_000] {
            let render = |bass: f32| {
                let stage = Stage::new(&gpu, preset, ember(), None);
                for warmup in 0..20 {
                    let globals = Globals::for_frame(
                        index + warmup,
                        FPS,
                        (WIDTH, HEIGHT),
                        GOLDEN_SEED,
                        FeatureFrame {
                            bass_env: bass,
                            low_mid_env: bass,
                            ..synthetic_frame(100)
                        },
                        ember(),
                        defaults(preset),
                    );
                    stage.draw(&gpu, &globals, &synthetic_spectrum(100), &silent_onsets());
                }
                stage.read(&gpu)
            };
            let before = render(0.5);
            let after = render(0.501);
            let difference: f64 = before
                .iter()
                .zip(after)
                .map(|(&a, b)| f64::from(a.abs_diff(b)))
                .sum();
            let mean = difference / before.len() as f64 / 255.0;
            assert!(
                mean < 0.002,
                "{name} jumps with a tiny bass change at frame {index}: mean {mean}"
            );
        }
    }
}

/// These are frequency displays, not RMS-driven decorative shapes. Holding all
/// scalar features fixed, moving energy from bass to treble must move the light.
#[test]
fn spectrum_overlays_follow_frequency_and_honor_silence_and_opacity() {
    let _device = one_device_at_a_time();
    let gpu = Gpu::new(AdapterChoice::Software).expect("spectrum tests need lavapipe");
    for name in ["bars", "ribbons", "spectrum", "mirror", "radial"] {
        let preset = Preset::by_name(name).expect("spectrum preset");
        let stage = Stage::new(&gpu, preset, ember(), None);
        let draw = |spectrum: &[f32], params| {
            let globals = Globals::for_frame(
                100,
                FPS,
                (WIDTH, HEIGHT),
                GOLDEN_SEED,
                synthetic_frame(100),
                ember(),
                params,
            );
            stage.draw(&gpu, &globals, spectrum, &silent_onsets());
            stage.read(&gpu)
        };
        let silent = draw(&silent_spectrum(), defaults(preset));
        assert!(
            silent.iter().all(|&v| v == 0),
            "{name} paints a silent spectrum"
        );
        let quarter = SPECTRUM_BINS / 4;
        let bass = draw(&hot(0..quarter), defaults(preset));
        let treble = draw(&hot(3 * quarter..SPECTRUM_BINS), defaults(preset));
        let center = |frame: &[u8]| {
            let mut weight = 0.0;
            let mut sum = 0.0;
            for (index, pixel) in frame.chunks_exact(4).enumerate() {
                let coordinate = if name == "radial" {
                    index / WIDTH as usize
                } else {
                    index % WIDTH as usize
                };
                weight += f64::from(pixel[3]);
                sum += coordinate as f64 * f64::from(pixel[3]);
            }
            assert!(weight > 10.0, "{name} ignored active frequency bands");
            sum / weight
        };
        if name == "radial" {
            assert!(
                center(&bass) > center(&treble) + 5.0,
                "radial bass must be below treble"
            );
        } else {
            assert!(
                center(&treble) > center(&bass) + 10.0,
                "{name} bass must be left of treble"
            );
        }
        let mut overrides = toml::Table::new();
        overrides.insert("opacity".into(), toml::Value::Float(0.0));
        let params = preset.schema().unwrap().resolve(&overrides).unwrap();
        let hidden = draw(&vec![1.0; SPECTRUM_BINS], params);
        assert!(
            hidden.iter().all(|&v| v == 0),
            "{name}: zero opacity paints the source"
        );
    }
}

#[test]
fn anchored_spectra_leave_every_pixel_outside_their_panel_untouched() {
    let _device = one_device_at_a_time();
    let gpu = Gpu::new(AdapterChoice::Software).expect("panel tests need lavapipe");
    for name in ["bars", "spectrum", "mirror", "radial"] {
        let preset = Preset::by_name(name).unwrap();
        for (anchor, column, row) in [("top-left", 0, 0), ("center", 1, 1), ("bottom-right", 2, 2)]
        {
            let schema = preset.schema().unwrap();
            let mut overrides = toml::Table::new();
            overrides.insert("anchor".into(), toml::Value::String(anchor.into()));
            overrides.insert("width".into(), toml::Value::Float(0.4));
            overrides.insert("height".into(), toml::Value::Float(0.4));
            overrides.insert("margin".into(), toml::Value::Float(0.08));
            let params = schema.resolve(&overrides).unwrap();
            let stage = Stage::new(&gpu, preset, ember(), None);
            let globals = Globals::for_frame(
                100,
                FPS,
                (WIDTH, HEIGHT),
                GOLDEN_SEED,
                synthetic_frame(100),
                ember(),
                params,
            );
            stage.draw(&gpu, &globals, &vec![1.0; SPECTRUM_BINS], &silent_onsets());
            let pixels = stage.read(&gpu);
            let w = WIDTH as f32 * 0.4;
            let h = HEIGHT as f32 * 0.4;
            let margin = HEIGHT as f32 * 0.08;
            let origin = |extent: f32, size: f32, cell| match cell {
                0 => margin,
                1 => (extent - size) * 0.5,
                _ => extent - margin - size,
            };
            let x0 = origin(WIDTH as f32, w, column);
            let y0 = origin(HEIGHT as f32, h, row);
            let mut painted = 0;
            for (i, pixel) in pixels.chunks_exact(4).enumerate() {
                let x = (i % WIDTH as usize) as f32 + 0.5;
                let y = (i / WIDTH as usize) as f32 + 0.5;
                let outside = x < x0 || x > x0 + w || y < y0 || y > y0 + h;
                let center = name == "radial"
                    && (x - x0 - w * 0.5).hypot(y - y0 - h * 0.5) < h.min(w) * 0.24;
                if outside || center {
                    assert_eq!(
                        pixel,
                        &[0, 0, 0, 0],
                        "{name}/{anchor} paints protected pixel {x},{y}"
                    );
                }
                painted += usize::from(pixel[3] > 0);
            }
            assert!(
                painted > 10,
                "{name}/{anchor} did not draw inside its panel"
            );
        }
    }
}
