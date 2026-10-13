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

/// Drum Synth parameter indexes.
pub mod drum {
    pub const KIND: usize = 0;
    pub const TUNE: usize = 1;
    pub const DECAY: usize = 2;
    pub const TONE: usize = 3;
}

const SAMPLER: &[ParamDesc] = &[
    p("attack", "Attack", 0.0, 2.0, 0.0),
    p("decay", "Decay", 0.0, 4.0, 0.5),
    p("sustain", "Sustain", 0.0, 1.0, 1.0),
    p("release", "Release", 0.0, 4.0, 0.03),
    p("root", "Root key", 0.0, 127.0, 60.0),
    choice("one_shot", "One shot", OFF_ON, 1.0),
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
    choice("kind", "Drum", &["Kick", "Snare", "Clap", "Closed Hat", "Open Hat", "Tom"], 0.0),
    p("tune", "Tune", -24.0, 24.0, 0.0),
    p("decay", "Decay", 0.1, 4.0, 1.0),
    p("tone", "Tone", 0.0, 1.0, 0.5),
];

const PLUCK: &[ParamDesc] = &[p("decay", "Decay", 0.0, 1.0, 0.6), p("damp", "Damping", 0.0, 1.0, 0.4)];

const REVERB: &[ParamDesc] =
    &[p("size", "Room size", 0.0, 1.0, 0.6), p("damp", "Damping", 0.0, 1.0, 0.4), p("wet", "Wet", 0.0, 1.0, 0.3), p("dry", "Dry", 0.0, 1.0, 1.0)];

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

const COMPRESSOR: &[ParamDesc] = &[
    p("threshold", "Threshold (dB)", -60.0, 0.0, -18.0),
    p("ratio", "Ratio", 1.0, 20.0, 4.0),
    p("attack", "Attack (ms)", 0.1, 200.0, 10.0),
    p("release", "Release (ms)", 10.0, 2000.0, 150.0),
    p("makeup", "Gain (dB)", 0.0, 24.0, 0.0),
];

const FILTER: &[ParamDesc] =
    &[choice("mode", "Mode", &["Low pass", "High pass", "Band pass"], 0.0), p("cutoff", "Cutoff", 0.0, 1.0, 0.6), p("resonance", "Resonance", 0.0, 1.0, 0.2)];

const DISTORTION: &[ParamDesc] = &[p("drive", "Drive", 0.0, 1.0, 0.4), p("level", "Level", 0.0, 1.0, 0.8)];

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

const CHORUS: &[ParamDesc] = &[p("rate", "Rate (Hz)", 0.05, 5.0, 0.8), p("depth", "Depth", 0.0, 1.0, 0.5), p("mix", "Mix", 0.0, 1.0, 0.5)];

const FLANGER: &[ParamDesc] =
    &[p("rate", "Rate (Hz)", 0.05, 5.0, 0.25), p("depth", "Depth", 0.0, 1.0, 0.7), p("feedback", "Feedback", 0.0, 0.95, 0.5), p("mix", "Mix", 0.0, 1.0, 0.5)];

const PHASER: &[ParamDesc] =
    &[p("rate", "Rate (Hz)", 0.05, 5.0, 0.4), p("depth", "Depth", 0.0, 1.0, 0.8), p("feedback", "Feedback", 0.0, 0.9, 0.4), p("mix", "Mix", 0.0, 1.0, 0.5)];

const BITCRUSHER: &[ParamDesc] = &[p("bits", "Bits", 2.0, 16.0, 8.0), p("downsample", "Downsample", 1.0, 40.0, 4.0)];

const TREMOLO: &[ParamDesc] = &[p("rate", "Rate (Hz)", 0.1, 20.0, 5.0), p("depth", "Depth", 0.0, 1.0, 0.6), choice("pan", "Auto-pan", OFF_ON, 0.0)];

const WIDENER: &[ParamDesc] = &[p("width", "Width", 0.0, 2.0, 1.3)];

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
    Chorus,
    Flanger,
    Phaser,
    Bitcrusher,
    Tremolo,
    Widener,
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
        PluginKind::Chorus,
        PluginKind::Flanger,
        PluginKind::Phaser,
        PluginKind::Bitcrusher,
        PluginKind::Tremolo,
        PluginKind::Widener,
    ];

    pub fn is_generator(self) -> bool {
        matches!(self, PluginKind::Sampler | PluginKind::TripleOsc | PluginKind::DrumSynth | PluginKind::Pluck | PluginKind::Fm | PluginKind::SuperSaw)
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
            PluginKind::Chorus => "Chorus",
            PluginKind::Flanger => "Flanger",
            PluginKind::Phaser => "Phaser",
            PluginKind::Bitcrusher => "Bitcrusher",
            PluginKind::Tremolo => "Tremolo",
            PluginKind::Widener => "Stereo Widener",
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
            PluginKind::Chorus => "chorus",
            PluginKind::Flanger => "flanger",
            PluginKind::Phaser => "phaser",
            PluginKind::Bitcrusher => "bitcrusher",
            PluginKind::Tremolo => "tremolo",
            PluginKind::Widener => "widener",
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
            PluginKind::Chorus => CHORUS,
            PluginKind::Flanger => FLANGER,
            PluginKind::Phaser => PHASER,
            PluginKind::Bitcrusher => BITCRUSHER,
            PluginKind::Tremolo => TREMOLO,
            PluginKind::Widener => WIDENER,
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
    /// Sampler: path of the audio file.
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
