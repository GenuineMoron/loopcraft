//! Built-in instruments and effects as parameter tables.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamDesc {
    pub id: &'static str,
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    /// Non-empty for stepped parameters: the value is an index into these labels.
    pub choices: &'static [&'static str],
}

const fn p(id: &'static str, name: &'static str, min: f32, max: f32, default: f32) -> ParamDesc {
    ParamDesc { id, name, min, max, default, choices: &[] }
}

const fn choice(id: &'static str, name: &'static str, choices: &'static [&'static str], default: f32) -> ParamDesc {
    ParamDesc { id, name, min: 0.0, max: (choices.len() - 1) as f32, default, choices }
}

const WAVES: &[&str] = &["Sine", "Triangle", "Saw", "Square", "Noise"];
const OFF_ON: &[&str] = &["Off", "On"];

/// Sampler parameter indexes.
pub mod sampler {
    pub const ATTACK: usize = 0;
    pub const DECAY: usize = 1;
    pub const SUSTAIN: usize = 2;
    pub const RELEASE: usize = 3;
    pub const ROOT: usize = 4;
    pub const ONE_SHOT: usize = 5;
    pub const START: usize = 6;
    pub const END: usize = 7;
    /// 0 off, 1 forward, 2 ping-pong.
    pub const LOOP: usize = 8;
    pub const LOOP_START: usize = 9;
    pub const LOOP_END: usize = 10;
    pub const REVERSE: usize = 11;
    pub const GAIN: usize = 12;
    pub const TUNE: usize = 13;
    pub const DECLICK: usize = 14;
    /// 0 off, 1 time-stretched to follow the project tempo (the stored one: a tempo automation
    /// clip moves the song, not the stretched audio).
    pub const STRETCH: usize = 15;
    /// The sample's own tempo in BPM; 0 when it is not known (nothing is stretched then).
    pub const TEMPO: usize = 16;
    /// Semitones. With `STRETCH` on the length stays; otherwise the sample is repitched, as by `TUNE`.
    pub const PITCH: usize = 17;

    /// The playable region and the loop region inside it, as ordered fractions of the sample
    /// (a start after the end swaps the two; loop points outside the region move to its edge).
    pub fn regions(p: &super::Plugin) -> ((f32, f32), (f32, f32)) {
        let ordered = |a: usize, b: usize| {
            let (x, y) = (p.get(a), p.get(b));
            (x.min(y), x.max(y))
        };
        let (lo, hi) = ordered(START, END);
        let (a, b) = ordered(LOOP_START, LOOP_END);
        ((lo, hi), (a.clamp(lo, hi), b.clamp(lo, hi)))
    }
}

/// Triple Osc parameter indexes; oscillator `i` starts at `i * OSC_STRIDE`.
pub mod osc3 {
    pub const OSC_STRIDE: usize = 4;
    pub const WAVE: usize = 0;
    pub const COARSE: usize = 1;
    pub const FINE: usize = 2;
    pub const LEVEL: usize = 3;
    pub const ATTACK: usize = 12;
    pub const DECAY: usize = 13;
    pub const SUSTAIN: usize = 14;
    pub const RELEASE: usize = 15;
    pub const CUTOFF: usize = 16;
    pub const RESONANCE: usize = 17;
}

/// Wavetable parameter indexes.
pub mod wavetable {
    pub const TABLE: usize = 0;
    pub const POSITION: usize = 1;
    pub const LFO_RATE: usize = 2;
    pub const LFO_DEPTH: usize = 3;
    /// A choice: the value is the voice count minus one.
    pub const UNISON: usize = 4;
    pub const DETUNE: usize = 5;
    pub const SPREAD: usize = 6;
    pub const CUTOFF: usize = 7;
    pub const RESONANCE: usize = 8;
    pub const ATTACK: usize = 9;
    pub const DECAY: usize = 10;
    pub const SUSTAIN: usize = 11;
    pub const RELEASE: usize = 12;
}

/// Additive synth parameter indexes.
pub mod additive {
    /// How many partials sound, 1..=32.
    pub const HARMONICS: usize = 0;
    /// The spectral tilt: 0 is close to a sine, 1 gives every partial the same level.
    pub const BRIGHTNESS: usize = 1;
    /// -1 leaves only the even partials, 1 only the odd ones.
    pub const ODD_EVEN: usize = 2;
    /// Where the resonance sits (0..1 is 200 Hz to 5 kHz) and how far it lifts the partials near it.
    pub const FORMANT: usize = 3;
    pub const FORMANT_AMOUNT: usize = 4;
    /// How far the partials are stretched off the harmonic series, as on a stiff string or a bell.
    pub const STRETCH: usize = 5;
    /// How far the brightness follows the envelope: above 0 the sound darkens as the envelope
    /// falls, below 0 it brightens.
    pub const ENV_AMOUNT: usize = 6;
    pub const ATTACK: usize = 7;
    pub const DECAY: usize = 8;
    pub const SUSTAIN: usize = 9;
    pub const RELEASE: usize = 10;
}

/// SoundFont Player parameter indexes.
pub mod soundfont {
    /// The preset's place in the file, ordered by bank and program.
    pub const PRESET: usize = 0;
    /// 0 plays every note with the volume envelope the file gives it, 1 with the one below.
    pub const ENVELOPE: usize = 1;
    pub const ATTACK: usize = 2;
    pub const DECAY: usize = 3;
    pub const SUSTAIN: usize = 4;
    pub const RELEASE: usize = 5;
}

/// Slicer parameter indexes. Slice `n` plays on key `ROOT_KEY + n`.
pub mod slicer {
    /// 0 cuts the sample into `SLICES` equal parts, 1 at its transients.
    pub const MODE: usize = 0;
    pub const SLICES: usize = 1;
    /// How weak a transient still starts a slice: 0 keeps the strongest only, 1 all of them.
    pub const SENSITIVITY: usize = 2;
    /// Fade at both ends of a slice, in milliseconds.
    pub const FADE: usize = 3;
    /// 0 plays the whole slice whatever the note's length, 1 only while the note is held; either
    /// way it ends where the next slice starts.
    pub const PLAY: usize = 4;
}

/// Parametric EQ parameter indexes; band `n` (0-based) is at `FREQ + n`, `GAIN + n`, `Q + n`.
pub mod parametric_eq {
    pub const BANDS: usize = 5;
    pub const FREQ: usize = 0;
    pub const GAIN: usize = BANDS;
    pub const Q: usize = 2 * BANDS;
}

/// Multiband Compressor parameter indexes; band `n` (0 low, 1 mid, 2 high) starts at
/// `n * BAND_STRIDE`.
pub mod multiband {
    pub const BANDS: usize = 3;
    pub const BAND_STRIDE: usize = 3;
    pub const THRESHOLD: usize = 0;
    pub const RATIO: usize = 1;
    pub const GAIN: usize = 2;
    pub const LOW_FREQ: usize = BANDS * BAND_STRIDE;
    pub const HIGH_FREQ: usize = LOW_FREQ + 1;
    pub const ATTACK: usize = LOW_FREQ + 2;
    pub const RELEASE: usize = LOW_FREQ + 3;
}

/// Auto-Pan parameter indexes.
pub mod auto_pan {
    pub const RATE: usize = 0;
    pub const SYNC: usize = 1;
    pub const DEPTH: usize = 2;
    pub const SHAPE: usize = 3;
    pub const PHASE: usize = 4;
    pub(super) const SYNC_LABELS: &[&str] = &["Off", "1/4 beat", "1/2 beat", "1 beat", "2 beats", "4 beats", "8 beats", "16 beats"];
    /// Beats per sweep for each `SYNC` choice; 0 is off, where `RATE` sets the speed.
    pub const SYNC_BEATS: [f32; SYNC_LABELS.len()] = [0.0, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0];
}

/// Drum Synth parameter indexes.
pub mod drum {
    pub const KIND: usize = 0;
    pub const TUNE: usize = 1;
    pub const DECAY: usize = 2;
    pub const TONE: usize = 3;
}

/// Bass Line parameter indexes.
pub mod bass_line {
    pub const WAVE: usize = 0;
    pub const TUNE: usize = 1;
    pub const CUTOFF: usize = 2;
    pub const RESONANCE: usize = 3;
    /// How far the filter's envelope opens the cutoff.
    pub const ENV_MOD: usize = 4;
    /// How long that envelope takes to fall, in seconds.
    pub const DECAY: usize = 5;
    /// How much a note struck harder than [`ACCENT_FROM`] gains in level and filter sweep.
    pub const ACCENT: usize = 6;
    pub const DRIVE: usize = 7;
    /// The velocity above which a note is accented; at full velocity it is fully so.
    pub const ACCENT_FROM: f32 = 0.8;
}

/// Drum Machine parameter indexes. Its pieces play on the keys from [`super::ROOT_KEY`] up, in the
/// order of [`PIECES`], and again every `PIECES.len()` keys above and below.
pub mod drum_machine {
    pub const KICK_TUNE: usize = 0;
    pub const KICK_DECAY: usize = 1;
    pub const SNARE_TONE: usize = 2;
    /// The share of the snare wires in the snare.
    pub const SNARE_SNAP: usize = 3;
    /// Of both hats; a closed hat cuts a ringing open one off.
    pub const HAT_DECAY: usize = 4;
    pub const DRIVE: usize = 5;
    pub const PIECES: [&str; 11] = ["Kick", "Snare", "Closed Hat", "Open Hat", "Clap", "Low Tom", "Mid Tom", "High Tom", "Rimshot", "Cowbell", "Cymbal"];
}

/// Convolution Reverb parameter indexes.
pub mod convolution {
    /// Which synthesised space: room, hall, plate or spring.
    pub const IMPULSE: usize = 0;
    /// How far apart the early reflections lie and how slowly the tail builds.
    pub const SIZE: usize = 1;
    /// Seconds until the tail has fallen by 60 dB, which is also where the response ends.
    pub const DECAY: usize = 2;
    pub const PRE_DELAY: usize = 3;
    /// Filters on the reverberated signal; at the end of its range a cut is out of the path.
    pub const LOW_CUT: usize = 4;
    pub const HIGH_CUT: usize = 5;
    pub const MIX: usize = 6;
    pub const MAX_DECAY: f32 = 4.0;
    pub const MAX_PRE_DELAY_MS: f32 = 250.0;
}

/// Stereo Imager parameter indexes.
pub mod imager {
    pub const WIDTH: usize = 0;
    pub const GAIN: usize = 1;
    /// Constant-power pan, at unity in the centre.
    pub const PAN: usize = 2;
    pub const INVERT_LEFT: usize = 3;
    pub const INVERT_RIGHT: usize = 4;
    /// Everything below this frequency is made mono; 0 is off.
    pub const MONO_BELOW: usize = 5;
    pub const SWAP: usize = 6;
}

/// Pitch Shifter parameter indexes.
pub mod pitch_shifter {
    pub const SEMITONES: usize = 0;
    pub const CENTS: usize = 1;
    /// The length of the grains, in milliseconds: longer is smoother on chords, shorter tighter on drums.
    pub const WINDOW: usize = 2;
    pub const MIX: usize = 3;
}

/// Frequency Shifter parameter indexes. The shift is `SHIFT + FINE` Hz, the same for every partial.
pub mod freq_shifter {
    pub const SHIFT: usize = 0;
    pub const FINE: usize = 1;
    pub const MIX: usize = 2;
}

/// Spectrum Analyser parameter indexes.
pub mod analyser {
    /// How slowly the display falls back after a peak.
    pub const SMOOTHING: usize = 0;
    /// The decibels from the top of the display to its bottom.
    pub const RANGE: usize = 1;
}

const SAMPLER: &[ParamDesc] = &[
    p("attack", "Attack", 0.0, 2.0, 0.0),
    p("decay", "Decay", 0.0, 4.0, 0.5),
    p("sustain", "Sustain", 0.0, 1.0, 1.0),
    p("release", "Release", 0.0, 4.0, 0.03),
    p("root", "Root key", 0.0, 127.0, 60.0),
    choice("one_shot", "One shot", OFF_ON, 1.0),
    p("start", "Start", 0.0, 1.0, 0.0),
    p("end", "End", 0.0, 1.0, 1.0),
    choice("loop", "Loop", &["Off", "Forward", "Ping-pong"], 0.0),
    p("loop_start", "Loop start", 0.0, 1.0, 0.0),
    p("loop_end", "Loop end", 0.0, 1.0, 1.0),
    choice("reverse", "Reverse", OFF_ON, 0.0),
    p("gain", "Gain (dB)", -24.0, 24.0, 0.0),
    p("tune", "Tune (cents)", -100.0, 100.0, 0.0),
    p("declick", "Declick (ms)", 0.0, 20.0, 0.0),
    choice("stretch", "Stretch", &["Off", "To tempo"], 0.0),
    p("tempo", "Tempo (BPM)", 0.0, 522.0, 0.0),
    p("pitch", "Pitch (semis)", -24.0, 24.0, 0.0),
];

const TRIPLE_OSC: &[ParamDesc] = &[
    choice("osc1_wave", "Osc 1 shape", WAVES, 2.0),
    p("osc1_coarse", "Osc 1 coarse", -24.0, 24.0, 0.0),
    p("osc1_fine", "Osc 1 fine", -100.0, 100.0, 0.0),
    p("osc1_level", "Osc 1 level", 0.0, 1.0, 1.0),
    choice("osc2_wave", "Osc 2 shape", WAVES, 2.0),
    p("osc2_coarse", "Osc 2 coarse", -24.0, 24.0, 0.0),
    p("osc2_fine", "Osc 2 fine", -100.0, 100.0, 12.0),
    p("osc2_level", "Osc 2 level", 0.0, 1.0, 0.5),
    choice("osc3_wave", "Osc 3 shape", WAVES, 3.0),
    p("osc3_coarse", "Osc 3 coarse", -24.0, 24.0, -12.0),
    p("osc3_fine", "Osc 3 fine", -100.0, 100.0, 0.0),
    p("osc3_level", "Osc 3 level", 0.0, 1.0, 0.0),
    p("attack", "Attack", 0.0, 2.0, 0.005),
    p("decay", "Decay", 0.0, 4.0, 0.3),
    p("sustain", "Sustain", 0.0, 1.0, 0.7),
    p("release", "Release", 0.0, 4.0, 0.15),
    p("cutoff", "Cutoff", 0.0, 1.0, 1.0),
    p("resonance", "Resonance", 0.0, 1.0, 0.0),
];

const DRUM_SYNTH: &[ParamDesc] = &[
    choice("kind", "Drum", &["Kick", "Snare", "Clap", "Closed Hat", "Open Hat", "Tom", "Rimshot", "Cowbell", "Cymbal"], 0.0),
    p("tune", "Tune", -24.0, 24.0, 0.0),
    p("decay", "Decay", 0.1, 4.0, 1.0),
    p("tone", "Tone", 0.0, 1.0, 0.5),
];

const BASS_LINE: &[ParamDesc] = &[
    choice("wave", "Shape", &["Saw", "Square"], 0.0),
    p("tune", "Tune (semis)", -24.0, 24.0, 0.0),
    p("cutoff", "Cutoff", 0.0, 1.0, 0.35),
    p("resonance", "Resonance", 0.0, 1.0, 0.6),
    p("env_mod", "Env mod", 0.0, 1.0, 0.5),
    p("decay", "Decay", 0.05, 2.0, 0.3),
    p("accent", "Accent", 0.0, 1.0, 0.6),
    p("drive", "Drive", 0.0, 1.0, 0.2),
];

const DRUM_MACHINE: &[ParamDesc] = &[
    p("kick_tune", "Kick tune", -12.0, 12.0, 0.0),
    p("kick_decay", "Kick decay", 0.2, 3.0, 1.0),
    p("snare_tone", "Snare tone", 0.0, 1.0, 0.5),
    p("snare_snap", "Snare snap", 0.0, 1.0, 0.5),
    p("hat_decay", "Hat decay", 0.2, 3.0, 1.0),
    p("drive", "Drive", 0.0, 1.0, 0.0),
];

const PLUCK: &[ParamDesc] = &[p("decay", "Decay", 0.0, 1.0, 0.6), p("damp", "Damping", 0.0, 1.0, 0.4)];

const REVERB: &[ParamDesc] =
    &[p("size", "Room size", 0.0, 1.0, 0.6), p("damp", "Damping", 0.0, 1.0, 0.4), p("wet", "Wet", 0.0, 1.0, 0.3), p("dry", "Dry", 0.0, 1.0, 1.0)];

const CONVOLUTION: &[ParamDesc] = &[
    choice("impulse", "Space", &["Room", "Hall", "Plate", "Spring"], 1.0),
    p("size", "Size", 0.0, 1.0, 0.5),
    p("decay", "Decay (s)", 0.2, convolution::MAX_DECAY, 1.8),
    p("pre_delay", "Pre-delay (ms)", 0.0, convolution::MAX_PRE_DELAY_MS, 0.0),
    freq("low_cut", "Low cut (Hz)", 20.0),
    freq("high_cut", "High cut (Hz)", 20000.0),
    p("mix", "Mix", 0.0, 1.0, 0.3),
];

const DELAY: &[ParamDesc] = &[
    p("time", "Time (beats)", 0.0625, 4.0, 0.75),
    p("feedback", "Feedback", 0.0, 0.95, 0.4),
    p("wet", "Wet", 0.0, 1.0, 0.35),
    choice("ping_pong", "Ping pong", OFF_ON, 1.0),
];

const EQ: &[ParamDesc] = &[
    p("low", "Low (dB)", -18.0, 18.0, 0.0),
    p("mid", "Mid (dB)", -18.0, 18.0, 0.0),
    p("mid_freq", "Mid freq (Hz)", 100.0, 8000.0, 1000.0),
    p("high", "High (dB)", -18.0, 18.0, 0.0),
];

/// What a dynamics effect listens to: the insert itself or its sidechain bus.
const DETECTOR: ParamDesc = choice("detector", "Detector", &["Input", "Sidechain"], 0.0);

const fn threshold(id: &'static str, name: &'static str, default: f32) -> ParamDesc {
    p(id, name, -60.0, 0.0, default)
}

const fn ratio(id: &'static str, name: &'static str, default: f32) -> ParamDesc {
    p(id, name, 1.0, 20.0, default)
}

const COMPRESSOR: &[ParamDesc] = &[
    threshold("threshold", "Threshold (dB)", -18.0),
    ratio("ratio", "Ratio", 4.0),
    p("attack", "Attack (ms)", 0.1, 200.0, 10.0),
    p("release", "Release (ms)", 10.0, 2000.0, 150.0),
    p("makeup", "Gain (dB)", 0.0, 24.0, 0.0),
    DETECTOR,
];

const GATE: &[ParamDesc] = &[
    p("threshold", "Threshold (dB)", -80.0, 0.0, -40.0),
    p("attack", "Attack (ms)", 0.1, 100.0, 1.0),
    p("hold", "Hold (ms)", 0.0, 1000.0, 50.0),
    p("release", "Release (ms)", 5.0, 2000.0, 100.0),
    p("range", "Range (dB)", -80.0, 0.0, -80.0),
    DETECTOR,
];

const fn band_gain(id: &'static str, name: &'static str) -> ParamDesc {
    p(id, name, -12.0, 12.0, 0.0)
}

/// Threshold, ratio and gain for each band, then the two crossovers and the shared timing.
const MULTIBAND: &[ParamDesc] = &[
    threshold("low_threshold", "Low thresh (dB)", -20.0),
    ratio("low_ratio", "Low ratio", 3.0),
    band_gain("low_gain", "Low gain (dB)"),
    threshold("mid_threshold", "Mid thresh (dB)", -20.0),
    ratio("mid_ratio", "Mid ratio", 2.0),
    band_gain("mid_gain", "Mid gain (dB)"),
    threshold("high_threshold", "High thresh (dB)", -20.0),
    ratio("high_ratio", "High ratio", 2.0),
    band_gain("high_gain", "High gain (dB)"),
    p("low_freq", "Low/mid (Hz)", 40.0, 1000.0, 200.0),
    p("high_freq", "Mid/high (Hz)", 1000.0, 16000.0, 3000.0),
    p("attack", "Attack (ms)", 0.1, 200.0, 10.0),
    p("release", "Release (ms)", 10.0, 2000.0, 150.0),
];

const TRANSIENT_SHAPER: &[ParamDesc] =
    &[p("attack", "Attack", -1.0, 1.0, 0.0), p("sustain", "Sustain", -1.0, 1.0, 0.0), p("output", "Output (dB)", -24.0, 12.0, 0.0)];

const FILTER: &[ParamDesc] =
    &[choice("mode", "Mode", &["Low pass", "High pass", "Band pass"], 0.0), p("cutoff", "Cutoff", 0.0, 1.0, 0.6), p("resonance", "Resonance", 0.0, 1.0, 0.2)];

/// The last three came later: their defaults are what the effect did before it had them.
const DISTORTION: &[ParamDesc] = &[
    p("drive", "Drive", 0.0, 1.0, 0.4),
    p("level", "Level", 0.0, 1.0, 0.8),
    choice("curve", "Curve", &["Soft", "Tube", "Hard"], 0.0),
    p("tone", "Tone", 0.0, 1.0, 1.0),
    p("mix", "Mix", 0.0, 1.0, 1.0),
];

const LIMITER: &[ParamDesc] =
    &[p("gain", "Gain (dB)", 0.0, 24.0, 0.0), p("ceiling", "Ceiling (dB)", -24.0, 0.0, -0.3), p("release", "Release (ms)", 1.0, 1000.0, 100.0)];

const ENVELOPE: [ParamDesc; 4] = [
    p("attack", "Attack", 0.0, 2.0, 0.005),
    p("decay", "Decay", 0.0, 4.0, 0.3),
    p("sustain", "Sustain", 0.0, 1.0, 0.7),
    p("release", "Release", 0.0, 4.0, 0.2),
];

const FM: &[ParamDesc] = &[p("ratio", "Ratio", 0.5, 8.0, 2.0), p("amount", "FM amount", 0.0, 10.0, 2.5), ENVELOPE[0], ENVELOPE[1], ENVELOPE[2], ENVELOPE[3]];

const SUPER_SAW: &[ParamDesc] = &[
    p("detune", "Detune", 0.0, 1.0, 0.35),
    p("cutoff", "Cutoff", 0.0, 1.0, 0.8),
    p("resonance", "Resonance", 0.0, 1.0, 0.1),
    ENVELOPE[0],
    ENVELOPE[1],
    ENVELOPE[2],
    ENVELOPE[3],
];

const ADDITIVE: &[ParamDesc] = &[
    p("harmonics", "Harmonics", 1.0, 32.0, 16.0),
    p("brightness", "Brightness", 0.0, 1.0, 0.6),
    p("odd_even", "Odd / even", -1.0, 1.0, 0.0),
    p("formant", "Formant", 0.0, 1.0, 0.5),
    p("formant_amount", "Formant amount", 0.0, 1.0, 0.0),
    p("stretch", "Stretch", 0.0, 1.0, 0.0),
    p("env_amount", "Brightness env", -1.0, 1.0, 0.0),
    ENVELOPE[0],
    ENVELOPE[1],
    ENVELOPE[2],
    ENVELOPE[3],
];

const SOUND_FONT: &[ParamDesc] = &[
    p("preset", "Preset", 0.0, 255.0, 0.0),
    choice("envelope", "Envelope", &["From file", "Custom"], 0.0),
    ENVELOPE[0],
    ENVELOPE[1],
    ENVELOPE[2],
    ENVELOPE[3],
];

const SLICER: &[ParamDesc] = &[
    choice("mode", "Slice at", &["Equal parts", "Transients"], 0.0),
    p("slices", "Slices", 1.0, 64.0, 16.0),
    p("sensitivity", "Sensitivity", 0.0, 1.0, 0.5),
    p("fade", "Fade (ms)", 0.0, 50.0, 2.0),
    choice("play", "Play", &["One shot", "While held"], 0.0),
];

const CHORUS: &[ParamDesc] = &[p("rate", "Rate (Hz)", 0.05, 5.0, 0.8), p("depth", "Depth", 0.0, 1.0, 0.5), p("mix", "Mix", 0.0, 1.0, 0.5)];

const FLANGER: &[ParamDesc] =
    &[p("rate", "Rate (Hz)", 0.05, 5.0, 0.25), p("depth", "Depth", 0.0, 1.0, 0.7), p("feedback", "Feedback", 0.0, 0.95, 0.5), p("mix", "Mix", 0.0, 1.0, 0.5)];

const PHASER: &[ParamDesc] =
    &[p("rate", "Rate (Hz)", 0.05, 5.0, 0.4), p("depth", "Depth", 0.0, 1.0, 0.8), p("feedback", "Feedback", 0.0, 0.9, 0.4), p("mix", "Mix", 0.0, 1.0, 0.5)];

const BITCRUSHER: &[ParamDesc] = &[p("bits", "Bits", 2.0, 16.0, 8.0), p("downsample", "Downsample", 1.0, 40.0, 4.0)];

const TREMOLO: &[ParamDesc] = &[p("rate", "Rate (Hz)", 0.1, 20.0, 5.0), p("depth", "Depth", 0.0, 1.0, 0.6), choice("pan", "Auto-pan", OFF_ON, 0.0)];

/// All but the width came later: their defaults are what the effect did before it had them.
const WIDENER: &[ParamDesc] = &[
    p("width", "Width", 0.0, 2.0, 1.3),
    p("gain", "Gain (dB)", -24.0, 24.0, 0.0),
    p("pan", "Pan", -1.0, 1.0, 0.0),
    choice("invert_left", "Invert left", OFF_ON, 0.0),
    choice("invert_right", "Invert right", OFF_ON, 0.0),
    p("mono_below", "Mono below (Hz)", 0.0, 500.0, 0.0),
    choice("swap", "Swap sides", OFF_ON, 0.0),
];

const PITCH_SHIFTER: &[ParamDesc] = &[
    p("semitones", "Semitones", -12.0, 12.0, 0.0),
    p("cents", "Fine (cents)", -100.0, 100.0, 0.0),
    p("window", "Window (ms)", 20.0, 100.0, 50.0),
    p("mix", "Mix", 0.0, 1.0, 1.0),
];

const FREQ_SHIFTER: &[ParamDesc] =
    &[p("shift", "Shift (Hz)", -1000.0, 1000.0, 100.0), p("fine", "Fine (Hz)", -10.0, 10.0, 0.0), p("mix", "Mix", 0.0, 1.0, 1.0)];

const ANALYSER: &[ParamDesc] = &[p("smoothing", "Smoothing", 0.0, 1.0, 0.6), p("range", "Range (dB)", 40.0, 120.0, 90.0)];

const AUTO_PAN: &[ParamDesc] = &[
    p("rate", "Rate (Hz)", 0.05, 20.0, 1.0),
    choice("sync", "Tempo sync", auto_pan::SYNC_LABELS, 0.0),
    p("depth", "Depth", 0.0, 1.0, 1.0),
    choice("shape", "Shape", &["Sine", "Triangle", "Square"], 0.0),
    p("phase", "Phase (deg)", 0.0, 360.0, 180.0),
];

const VIBRATO: &[ParamDesc] = &[p("rate", "Rate (Hz)", 0.5, 12.0, 5.5), p("depth", "Depth (cents)", 0.0, 100.0, 25.0)];

const RING_MOD: &[ParamDesc] = &[p("frequency", "Frequency (Hz)", 1.0, 5000.0, 220.0), p("mix", "Mix", 0.0, 1.0, 1.0)];

const WAVETABLE: &[ParamDesc] = &[
    choice("table", "Table", &["Shapes", "Pulse width", "Formant", "Harmonics"], 0.0),
    p("position", "Position", 0.0, 1.0, 0.5),
    p("lfo_rate", "LFO rate (Hz)", 0.05, 20.0, 1.0),
    p("lfo_depth", "LFO depth", 0.0, 1.0, 0.0),
    choice("unison", "Unison", &["1 voice", "2 voices", "3 voices", "4 voices", "5 voices", "6 voices", "7 voices"], 0.0),
    p("detune", "Detune", 0.0, 1.0, 0.25),
    p("spread", "Stereo spread", 0.0, 1.0, 0.5),
    p("cutoff", "Cutoff", 0.0, 1.0, 1.0),
    p("resonance", "Resonance", 0.0, 1.0, 0.0),
    ENVELOPE[0],
    ENVELOPE[1],
    ENVELOPE[2],
    ENVELOPE[3],
];

const fn freq(id: &'static str, name: &'static str, default: f32) -> ParamDesc {
    p(id, name, 20.0, 20000.0, default)
}

const fn gain(id: &'static str, name: &'static str) -> ParamDesc {
    p(id, name, -18.0, 18.0, 0.0)
}

const fn q(id: &'static str, name: &'static str, default: f32) -> ParamDesc {
    p(id, name, 0.1, 10.0, default)
}

/// Low shelf, three peaks, high shelf: a row of frequencies, a row of gains, a row of Qs.
const PARAMETRIC_EQ: &[ParamDesc] = &[
    freq("band1_freq", "Low freq", 80.0),
    freq("band2_freq", "Band 2 freq", 250.0),
    freq("band3_freq", "Band 3 freq", 1000.0),
    freq("band4_freq", "Band 4 freq", 4000.0),
    freq("band5_freq", "High freq", 10000.0),
    gain("band1_gain", "Low gain"),
    gain("band2_gain", "Band 2 gain"),
    gain("band3_gain", "Band 3 gain"),
    gain("band4_gain", "Band 4 gain"),
    gain("band5_gain", "High gain"),
    q("band1_q", "Low Q", 0.7),
    q("band2_q", "Band 2 Q", 1.0),
    q("band3_q", "Band 3 Q", 1.0),
    q("band4_q", "Band 4 Q", 1.0),
    q("band5_q", "High Q", 0.7),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PluginKind {
    Sampler,
    TripleOsc,
    DrumSynth,
    Pluck,
    Reverb,
    Delay,
    Eq,
    Compressor,
    Filter,
    Distortion,
    Limiter,
    Fm,
    SuperSaw,
    Additive,
    SoundFont,
    Slicer,
    Chorus,
    Flanger,
    Phaser,
    Bitcrusher,
    Tremolo,
    Widener,
    Wavetable,
    ParametricEq,
    Gate,
    Multiband,
    TransientShaper,
    AutoPan,
    Vibrato,
    RingMod,
    BassLine,
    DrumMachine,
    Convolution,
    PitchShifter,
    FreqShifter,
    Analyser,
}

impl PluginKind {
    pub const ALL: &'static [PluginKind] = &[
        PluginKind::Sampler,
        PluginKind::TripleOsc,
        PluginKind::DrumSynth,
        PluginKind::Pluck,
        PluginKind::Reverb,
        PluginKind::Delay,
        PluginKind::Eq,
        PluginKind::Compressor,
        PluginKind::Filter,
        PluginKind::Distortion,
        PluginKind::Limiter,
        PluginKind::Fm,
        PluginKind::SuperSaw,
        PluginKind::Additive,
        PluginKind::SoundFont,
        PluginKind::Slicer,
        PluginKind::Chorus,
        PluginKind::Flanger,
        PluginKind::Phaser,
        PluginKind::Bitcrusher,
        PluginKind::Tremolo,
        PluginKind::Widener,
        PluginKind::Wavetable,
        PluginKind::ParametricEq,
        PluginKind::Gate,
        PluginKind::Multiband,
        PluginKind::TransientShaper,
        PluginKind::AutoPan,
        PluginKind::Vibrato,
        PluginKind::RingMod,
        PluginKind::BassLine,
        PluginKind::DrumMachine,
        PluginKind::Convolution,
        PluginKind::PitchShifter,
        PluginKind::FreqShifter,
        PluginKind::Analyser,
    ];

    pub fn is_generator(self) -> bool {
        use PluginKind::*;
        matches!(self, Sampler | TripleOsc | DrumSynth | Pluck | Fm | SuperSaw | Wavetable | Additive | SoundFont | Slicer | BassLine | DrumMachine)
    }

    /// Whether the plugin plays the file named by [`Plugin::sample`] (and is silent without it).
    pub fn takes_sample(self) -> bool {
        matches!(self, PluginKind::Sampler | PluginKind::SoundFont | PluginKind::Slicer)
    }

    pub fn label(self) -> &'static str {
        match self {
            PluginKind::Sampler => "Sampler",
            PluginKind::TripleOsc => "Triple Osc",
            PluginKind::DrumSynth => "Drum Synth",
            PluginKind::Pluck => "Pluck",
            PluginKind::Reverb => "Reverb",
            PluginKind::Delay => "Delay",
            PluginKind::Eq => "Equalizer",
            PluginKind::Compressor => "Compressor",
            PluginKind::Filter => "Filter",
            PluginKind::Distortion => "Distortion",
            PluginKind::Limiter => "Limiter",
            PluginKind::Fm => "FM Synth",
            PluginKind::SuperSaw => "Super Saw",
            PluginKind::Additive => "Additive",
            PluginKind::SoundFont => "SoundFont Player",
            PluginKind::Slicer => "Slicer",
            PluginKind::Chorus => "Chorus",
            PluginKind::Flanger => "Flanger",
            PluginKind::Phaser => "Phaser",
            PluginKind::Bitcrusher => "Bitcrusher",
            PluginKind::Tremolo => "Tremolo",
            PluginKind::Widener => "Stereo Imager",
            PluginKind::Wavetable => "Wavetable",
            PluginKind::ParametricEq => "Parametric EQ",
            PluginKind::Gate => "Noise Gate",
            PluginKind::Multiband => "Multiband Compressor",
            PluginKind::TransientShaper => "Transient Shaper",
            PluginKind::AutoPan => "Auto-Pan",
            PluginKind::Vibrato => "Vibrato",
            PluginKind::RingMod => "Ring Modulator",
            PluginKind::BassLine => "Bass Line",
            PluginKind::DrumMachine => "Drum Machine",
            PluginKind::Convolution => "Convolution Reverb",
            PluginKind::PitchShifter => "Pitch Shifter",
            PluginKind::FreqShifter => "Frequency Shifter",
            PluginKind::Analyser => "Spectrum Analyser",
        }
    }

    /// The serde name (`triple-osc`, …), also what commands accept.
    pub fn id(self) -> &'static str {
        match self {
            PluginKind::Sampler => "sampler",
            PluginKind::TripleOsc => "triple-osc",
            PluginKind::DrumSynth => "drum-synth",
            PluginKind::Pluck => "pluck",
            PluginKind::Reverb => "reverb",
            PluginKind::Delay => "delay",
            PluginKind::Eq => "eq",
            PluginKind::Compressor => "compressor",
            PluginKind::Filter => "filter",
            PluginKind::Distortion => "distortion",
            PluginKind::Limiter => "limiter",
            PluginKind::Fm => "fm",
            PluginKind::SuperSaw => "super-saw",
            PluginKind::Additive => "additive",
            PluginKind::SoundFont => "sound-font",
            PluginKind::Slicer => "slicer",
            PluginKind::Chorus => "chorus",
            PluginKind::Flanger => "flanger",
            PluginKind::Phaser => "phaser",
            PluginKind::Bitcrusher => "bitcrusher",
            PluginKind::Tremolo => "tremolo",
            PluginKind::Widener => "widener",
            PluginKind::Wavetable => "wavetable",
            PluginKind::ParametricEq => "parametric-eq",
            PluginKind::Gate => "gate",
            PluginKind::Multiband => "multiband",
            PluginKind::TransientShaper => "transient-shaper",
            PluginKind::AutoPan => "auto-pan",
            PluginKind::Vibrato => "vibrato",
            PluginKind::RingMod => "ring-mod",
            PluginKind::BassLine => "bass-line",
            PluginKind::DrumMachine => "drum-machine",
            PluginKind::Convolution => "convolution",
            PluginKind::PitchShifter => "pitch-shifter",
            PluginKind::FreqShifter => "freq-shifter",
            PluginKind::Analyser => "analyser",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|k| k.id() == id)
    }

    pub fn params(self) -> &'static [ParamDesc] {
        match self {
            PluginKind::Sampler => SAMPLER,
            PluginKind::TripleOsc => TRIPLE_OSC,
            PluginKind::DrumSynth => DRUM_SYNTH,
            PluginKind::Pluck => PLUCK,
            PluginKind::Reverb => REVERB,
            PluginKind::Delay => DELAY,
            PluginKind::Eq => EQ,
            PluginKind::Compressor => COMPRESSOR,
            PluginKind::Filter => FILTER,
            PluginKind::Distortion => DISTORTION,
            PluginKind::Limiter => LIMITER,
            PluginKind::Fm => FM,
            PluginKind::SuperSaw => SUPER_SAW,
            PluginKind::Additive => ADDITIVE,
            PluginKind::SoundFont => SOUND_FONT,
            PluginKind::Slicer => SLICER,
            PluginKind::Chorus => CHORUS,
            PluginKind::Flanger => FLANGER,
            PluginKind::Phaser => PHASER,
            PluginKind::Bitcrusher => BITCRUSHER,
            PluginKind::Tremolo => TREMOLO,
            PluginKind::Widener => WIDENER,
            PluginKind::Wavetable => WAVETABLE,
            PluginKind::ParametricEq => PARAMETRIC_EQ,
            PluginKind::Gate => GATE,
            PluginKind::Multiband => MULTIBAND,
            PluginKind::TransientShaper => TRANSIENT_SHAPER,
            PluginKind::AutoPan => AUTO_PAN,
            PluginKind::Vibrato => VIBRATO,
            PluginKind::RingMod => RING_MOD,
            PluginKind::BassLine => BASS_LINE,
            PluginKind::DrumMachine => DRUM_MACHINE,
            PluginKind::Convolution => CONVOLUTION,
            PluginKind::PitchShifter => PITCH_SHIFTER,
            PluginKind::FreqShifter => FREQ_SHIFTER,
            PluginKind::Analyser => ANALYSER,
        }
    }

    /// How an editor breaks the parameter table into rows of knobs, where the table has a shape of
    /// its own: the length of each row. Empty lays it out in rows of equal length.
    pub fn rows(self) -> &'static [usize] {
        match self {
            // A row per band, then the crossovers and the timing.
            PluginKind::Multiband => &[3, 3, 3, 4],
            _ => &[],
        }
    }

    pub fn param_index(self, id: &str) -> Option<usize> {
        self.params().iter().position(|d| d.id == id)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plugin {
    pub kind: PluginKind,
    #[serde(default)]
    pub params: Vec<f32>,
    /// Sampler and Slicer: path of the audio file. SoundFont Player: path of the `.sf2` file.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sample: String,
}

impl Plugin {
    pub fn new(kind: PluginKind) -> Self {
        Plugin { kind, params: kind.params().iter().map(|d| d.default).collect(), sample: String::new() }
    }

    /// The parameter's value, clamped to its range; the default when the file didn't have it.
    pub fn get(&self, index: usize) -> f32 {
        let Some(d) = self.kind.params().get(index) else { return 0.0 };
        let v = self.params.get(index).copied().unwrap_or(d.default);
        if v.is_finite() { v.clamp(d.min, d.max) } else { d.default }
    }

    pub fn set(&mut self, index: usize, value: f32) -> bool {
        let Some(d) = self.kind.params().get(index) else { return false };
        if self.params.len() <= index {
            self.params = (0..self.kind.params().len()).map(|i| self.get(i)).collect();
        }
        let v = if value.is_finite() { value.clamp(d.min, d.max) } else { d.default };
        if let Some(slot) = self.params.get_mut(index) {
            *slot = if d.choices.is_empty() { v } else { v.round() };
        }
        true
    }

    pub fn set_by_id(&mut self, id: &str, value: f32) -> bool {
        self.kind.param_index(id).is_some_and(|i| self.set(i, value))
    }
}
