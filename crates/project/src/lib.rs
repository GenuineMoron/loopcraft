//! The LoopCraft document: pure serde data, no behaviour beyond small queries. Time is in ticks
//! ([`PPQ`] per quarter note). Instruments and effects are [`Plugin`]s: a kind plus a flat list of
//! parameters described by a static table, so the UI, automation, the CLI and MCP can address
//! every knob of every plugin the same way.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

mod plugins;
mod settings;
pub use plugins::{
    ParamDesc, Plugin, PluginKind, additive, analyser, auto_pan, bass_line, convolution, drum, drum_machine, freq_shifter, imager, multiband, osc3,
    parametric_eq, pitch_shifter, sampler, slicer, soundfont, wavetable,
};
pub use settings::{ARPS, ChannelSettings, DIVISIONS, Setting, division};

/// Ticks per quarter note.
pub const PPQ: u32 = 96;
/// One step-sequencer step (a sixteenth note).
pub const STEP: u32 = PPQ / 4;
/// The key a step-sequencer step plays (C5 in LoopCraft's octave numbering, MIDI 60).
pub const ROOT_KEY: u8 = 60;
/// The tempo range in BPM: what the transport takes, and what a tempo automation curve spans.
pub const TEMPO_RANGE: (f32, f32) = (10.0, 522.0);
pub type Tick = u32;
pub type Rgb = [u8; 3];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub start: Tick,
    pub len: Tick,
    pub key: u8,
    /// 0..1
    pub vel: f32,
    /// -1..1
    pub pan: f32,
    /// Fine pitch in cents, -100..100.
    pub fine: f32,
    /// A muted note stays in the pattern but makes no sound.
    pub muted: bool,
    /// A slide note starts no sound of its own: it glides the notes its channel is holding to
    /// its key over its length.
    pub slide: bool,
}

impl Default for Note {
    fn default() -> Self {
        Note { start: 0, len: STEP, key: ROOT_KEY, vel: 0.78, pan: 0.0, fine: 0.0, muted: false, slide: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Channel {
    /// Stable id: patterns key their notes by it, so channels can be reordered and removed.
    pub id: u32,
    pub name: String,
    pub color: Rgb,
    pub plugin: Plugin,
    /// Linear gain, 0..1.
    pub volume: f32,
    pub pan: f32,
    /// Semitones.
    pub pitch: f32,
    pub muted: bool,
    pub solo: bool,
    /// Mixer insert this channel feeds (0 = master).
    pub insert: usize,
    /// What the channel does to its notes before its instrument plays them.
    pub settings: ChannelSettings,
    /// The rack group the channel is filed under; empty is unsorted.
    pub group: String,
}

impl Default for Channel {
    fn default() -> Self {
        Channel {
            id: 0,
            name: "Sampler".into(),
            color: [92, 104, 114],
            plugin: Plugin::new(PluginKind::Sampler),
            volume: 0.78,
            pan: 0.0,
            pitch: 0.0,
            muted: false,
            solo: false,
            insert: 0,
            settings: ChannelSettings::default(),
            group: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pattern {
    pub name: String,
    pub color: Rgb,
    /// Notes per channel id.
    pub notes: BTreeMap<u32, Vec<Note>>,
    /// The length in bars the pattern is set to; 0 follows the notes (see [`Project::pattern_len`]).
    pub bars: u32,
}

impl Default for Pattern {
    fn default() -> Self {
        Pattern { name: "Pattern 1".into(), color: [72, 128, 150], notes: BTreeMap::new(), bars: 0 }
    }
}

impl Pattern {
    /// End of the last note.
    pub fn end(&self) -> Tick {
        self.notes.values().flatten().map(|n| n.start.saturating_add(n.len)).max().unwrap_or(0)
    }

    pub fn step_on(&self, channel: u32, step: u32) -> bool {
        self.notes.get(&channel).is_some_and(|ns| ns.iter().any(|n| n.start == step.saturating_mul(STEP)))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ClipSource {
    Pattern {
        index: usize,
    },
    /// An audio clip plays a Sampler channel's sample at its natural pitch.
    Audio {
        channel: u32,
    },
    /// Plays an automation clip: its curve drives its target while the clip lasts.
    Automation {
        index: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub track: usize,
    pub start: Tick,
    pub len: Tick,
    /// Where inside the source the clip starts (left-trimmed clips).
    #[serde(default)]
    pub offset: Tick,
    pub source: ClipSource,
    #[serde(default)]
    pub muted: bool,
    /// Clips that share a group (0 is none) are selected, moved, muted and deleted as one.
    #[serde(default)]
    pub group: u32,
    /// Audio clips only: how the clip plays its sample.
    #[serde(flatten)]
    pub audio: AudioProps,
}

/// What an audio clip does to the sample it plays; a pattern or automation clip keeps the defaults.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioProps {
    /// Decibels on top of the channel's level.
    pub gain: f32,
    /// The fades at the clip's two ends, in ticks.
    pub fade_in: Tick,
    pub fade_out: Tick,
    /// Plays the sample backwards.
    pub reversed: bool,
}

/// Who made the project and what they want remembered about it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectInfo {
    pub author: String,
    pub genre: String,
    pub comments: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub tick: Tick,
    pub name: String,
}

/// What an automation clip drives. Curve values are 0..1 and map onto the target's own range.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Target {
    ChannelVolume {
        channel: u32,
    },
    ChannelPan {
        channel: u32,
    },
    InsertVolume {
        insert: usize,
    },
    InsertPan {
        insert: usize,
    },
    /// The dry/wet mix of an effect slot.
    EffectMix {
        insert: usize,
        slot: usize,
    },
    EffectParam {
        insert: usize,
        slot: usize,
        param: usize,
    },
    /// A parameter of a channel's instrument. Notes take the value as they start.
    ChannelParam {
        channel: u32,
        param: usize,
    },
    /// The project tempo, across [`TEMPO_RANGE`]. Stretched sampler audio keeps to the stored tempo.
    Tempo,
}

impl Target {
    /// The tempo in BPM a curve value (0..1) of a [`Target::Tempo`] clip stands for.
    pub fn tempo(value: f32) -> f32 {
        TEMPO_RANGE.0 + value.clamp(0.0, 1.0) * (TEMPO_RANGE.1 - TEMPO_RANGE.0)
    }
}

/// The controller number a [`ControllerLink`] uses for the pitch-bend wheel (above the 0..=127 of control changes).
pub const PITCH_BEND: u8 = 128;

/// A hardware controller driving a parameter: the control change `cc` (or [`PITCH_BEND`]) on MIDI
/// channel `channel` (0..=15) moves `target` across its range.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ControllerLink {
    pub channel: u8,
    pub cc: u8,
    pub target: Target,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutoPoint {
    pub tick: Tick,
    /// 0..1
    pub value: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutomationClip {
    pub name: String,
    pub color: Rgb,
    pub target: Target,
    /// Sorted by tick; straight lines between points, flat before the first and after the last.
    pub points: Vec<AutoPoint>,
}

impl Default for AutomationClip {
    fn default() -> Self {
        AutomationClip { name: "Automation".into(), color: [206, 150, 84], target: Target::InsertVolume { insert: 0 }, points: Vec::new() }
    }
}

impl AutomationClip {
    /// The curve's value at `tick`; `None` for a clip without points.
    pub fn value_at(&self, tick: f64) -> Option<f32> {
        let after = self.points.iter().position(|p| f64::from(p.tick) > tick);
        let (a, b) = match after {
            Some(0) => return self.points.first().map(|p| p.value),
            None => return self.points.last().map(|p| p.value),
            Some(i) => (self.points.get(i - 1)?, self.points.get(i)?),
        };
        let span = f64::from(b.tick - a.tick).max(1.0);
        Some(a.value + (b.value - a.value) * ((tick - f64::from(a.tick)) / span) as f32)
    }

    pub fn end(&self) -> Tick {
        self.points.last().map_or(0, |p| p.tick)
    }
}

impl Project {
    /// Writes an automation value (0..1) onto its target, in the target's own units.
    pub fn apply_automation(&mut self, target: &Target, value: f32) {
        let v = value.clamp(0.0, 1.0);
        let set = |plugin: &mut Plugin, param: usize| {
            if let Some(d) = plugin.kind.params().get(param) {
                plugin.set(param, d.min + v * (d.max - d.min));
            }
        };
        match *target {
            Target::ChannelVolume { channel } => {
                if let Some(c) = self.channels.iter_mut().find(|c| c.id == channel) {
                    c.volume = v;
                }
            }
            Target::ChannelPan { channel } => {
                if let Some(c) = self.channels.iter_mut().find(|c| c.id == channel) {
                    c.pan = v * 2.0 - 1.0;
                }
            }
            Target::InsertVolume { insert } => {
                // The fader law: 0.8 of the travel is unity.
                if let Some(i) = self.mixer.get_mut(insert) {
                    i.volume = (v / 0.8).powi(2);
                }
            }
            Target::InsertPan { insert } => {
                if let Some(i) = self.mixer.get_mut(insert) {
                    i.pan = v * 2.0 - 1.0;
                }
            }
            Target::EffectMix { insert, slot } => {
                if let Some(fx) = self.mixer.get_mut(insert).and_then(|i| i.effects.get_mut(slot)) {
                    fx.mix = v;
                }
            }
            Target::EffectParam { insert, slot, param } => {
                if let Some(fx) = self.mixer.get_mut(insert).and_then(|i| i.effects.get_mut(slot)) {
                    set(&mut fx.plugin, param);
                }
            }
            Target::ChannelParam { channel, param } => {
                if let Some(c) = self.channels.iter_mut().find(|c| c.id == channel) {
                    set(&mut c.plugin, param);
                }
            }
            Target::Tempo => self.tempo = Target::tempo(v),
        }
    }
}

impl Clip {
    pub fn end(&self) -> Tick {
        self.start.saturating_add(self.len)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub name: String,
    pub color: Rgb,
    pub muted: bool,
    /// Locked to its content: the track takes only clips of the patterns, audio and automation
    /// it already holds.
    pub locked: bool,
    /// How tall the playlist draws it.
    pub height: TrackHeight,
}

impl Default for Track {
    fn default() -> Self {
        Track { name: String::new(), color: [86, 98, 108], muted: false, locked: false, height: TrackHeight::Normal }
    }
}

/// The three heights of a playlist track.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackHeight {
    Small,
    #[default]
    Normal,
    Large,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EffectSlot {
    pub plugin: Plugin,
    pub enabled: bool,
    /// Dry/wet of the whole slot, 0..1.
    pub mix: f32,
    /// Smart disable: the effect is left out of the render while it has nothing to work on and
    /// its tail has rung out, and is back with the first sound that reaches it.
    pub smart_disable: bool,
}

impl Default for EffectSlot {
    fn default() -> Self {
        EffectSlot { plugin: Plugin::new(PluginKind::Reverb), enabled: true, mix: 1.0, smart_disable: false }
    }
}

/// Routes an insert's post-fader signal into another insert.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Send {
    pub to: usize,
    /// Linear gain, 0..1.
    pub level: f32,
    /// Feeds the destination's sidechain bus (what a keyed compressor listens to) instead of its audio.
    pub sidechain: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Insert {
    pub name: String,
    pub color: Rgb,
    /// Linear gain; 1.0 = 0 dB.
    pub volume: f32,
    pub pan: f32,
    pub muted: bool,
    pub solo: bool,
    pub effects: Vec<EffectSlot>,
    /// Whether the insert feeds the master (ignored on the master itself).
    pub to_master: bool,
    pub sends: Vec<Send>,
}

impl Default for Insert {
    fn default() -> Self {
        Insert {
            name: String::new(),
            color: [86, 98, 108],
            volume: 1.0,
            pan: 0.0,
            muted: false,
            solo: false,
            effects: Vec::new(),
            to_master: true,
            sends: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub title: String,
    pub tempo: f32,
    /// 0..1: how late every second sixteenth plays (1 = a full triplet shuffle).
    pub swing: f32,
    /// The time signature: `beats_per_bar` beats, each the note value `beat_unit` names (4 = a quarter).
    pub beats_per_bar: u32,
    pub beat_unit: u32,
    pub channels: Vec<Channel>,
    pub patterns: Vec<Pattern>,
    pub tracks: Vec<Track>,
    pub clips: Vec<Clip>,
    pub automation: Vec<AutomationClip>,
    /// Named positions on the song's time line, sorted by tick.
    pub markers: Vec<Marker>,
    pub info: ProjectInfo,
    /// Insert 0 is the master.
    pub mixer: Vec<Insert>,
    /// MIDI remote control: which controller moves which parameter. Kept with the project, as the
    /// targets are its channels and mixer tracks.
    pub controllers: Vec<ControllerLink>,
}

/// The note values a beat can be: whole, half, quarter, eighth, sixteenth.
pub const BEAT_UNITS: [u32; 5] = [1, 2, 4, 8, 16];
pub const DEFAULT_TRACKS: usize = 30;
/// The most bars a pattern can be set to.
pub const MAX_PATTERN_BARS: u32 = 64;
pub const DEFAULT_INSERTS: usize = 21;

impl Default for Project {
    /// The new-project template: a four-piece drum rack, one empty pattern.
    fn default() -> Self {
        let mut p = Project {
            title: String::new(),
            tempo: 130.0,
            swing: 0.0,
            beats_per_bar: 4,
            beat_unit: 4,
            channels: Vec::new(),
            patterns: vec![Pattern::default()],
            tracks: vec![Track::default(); DEFAULT_TRACKS],
            clips: Vec::new(),
            automation: Vec::new(),
            markers: Vec::new(),
            info: ProjectInfo::default(),
            mixer: vec![Insert::default(); DEFAULT_INSERTS],
            controllers: Vec::new(),
        };
        for (i, (name, kind)) in [("Kick", 0.0), ("Clap", 2.0), ("Hat", 3.0), ("Snare", 1.0)].into_iter().enumerate() {
            let mut plugin = Plugin::new(PluginKind::DrumSynth);
            plugin.set(drum::KIND, kind);
            p.add_channel(Channel { name: name.into(), plugin, insert: i + 1, ..Channel::default() });
        }
        p
    }
}

impl Project {
    /// One beat of the time signature in ticks. A `beat_unit` that is no note value counts as a quarter.
    pub fn beat_ticks(&self) -> Tick {
        PPQ * 4 / if BEAT_UNITS.contains(&self.beat_unit) { self.beat_unit } else { 4 }
    }

    /// One bar in ticks: everything that counts, draws or snaps to bars asks here.
    pub fn bar_ticks(&self) -> Tick {
        self.beat_ticks() * self.beats_per_bar.clamp(1, 32)
    }

    /// Appends a channel under a fresh id and returns its index.
    pub fn add_channel(&mut self, mut channel: Channel) -> usize {
        channel.id = self.channels.iter().map(|c| c.id).max().map_or(1, |m| m.saturating_add(1));
        self.channels.push(channel);
        self.channels.len() - 1
    }

    /// Playback length of a pattern: the bars it is set to, else its notes rounded up to whole
    /// bars, at least one bar. A set length wins over the notes: the pattern loops there, the rack
    /// shows that many steps and a new playlist clip is that long. Notes past it stay in the
    /// pattern (the piano roll still shows them) and the loop never reaches them.
    pub fn pattern_len(&self, index: usize) -> Tick {
        let bar = self.bar_ticks();
        let pattern = self.patterns.get(index);
        let bars = pattern.map_or(0, |p| p.bars).min(MAX_PATTERN_BARS);
        let bars = if bars > 0 { bars } else { pattern.map_or(0, Pattern::end).div_ceil(bar).max(1) };
        bars.saturating_mul(bar)
    }

    /// End of the last playlist clip.
    pub fn song_len(&self) -> Tick {
        self.clips.iter().map(Clip::end).max().unwrap_or(0)
    }

    /// Whether a channel is audible given every channel's mute and solo state.
    pub fn channel_audible(&self, index: usize) -> bool {
        let any_solo = self.channels.iter().any(|c| c.solo);
        self.channels.get(index).is_some_and(|c| if any_solo { c.solo } else { !c.muted })
    }

    pub fn insert_audible(&self, index: usize) -> bool {
        let any_solo = self.mixer.iter().skip(1).any(|i| i.solo);
        self.mixer.get(index).is_some_and(|i| !i.muted && (index == 0 || !any_solo || i.solo))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_project_round_trips_through_json() {
        let p = Project::default();
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), p);
        assert_eq!(p.channels.iter().map(|c| c.id).collect::<Vec<_>>(), [1, 2, 3, 4]);
    }

    #[test]
    fn missing_and_unknown_fields_load_with_defaults() {
        let p: Project = serde_json::from_str(r#"{"tempo": 90, "future_field": 1, "channels": [{"name": "X"}]}"#).unwrap();
        assert_eq!(p.tempo, 90.0);
        assert_eq!(p.channels[0].volume, 0.78);
        assert_eq!(p.mixer.len(), DEFAULT_INSERTS);
    }

    #[test]
    fn automation_reaches_the_tempo_and_instrument_parameters() {
        let mut p = Project::default();
        p.apply_automation(&Target::Tempo, 0.5);
        p.apply_automation(&Target::ChannelParam { channel: 1, param: drum::DECAY }, 9.0);
        // A channel or a parameter that is not there changes nothing.
        p.apply_automation(&Target::ChannelParam { channel: 99, param: 0 }, 1.0);
        p.apply_automation(&Target::ChannelParam { channel: 1, param: 99 }, 1.0);
        let decay = PluginKind::DrumSynth.params()[drum::DECAY];
        assert_eq!((p.tempo, p.channels[0].plugin.get(drum::DECAY)), (266.0, decay.max));
        let clip = AutomationClip { target: Target::ChannelParam { channel: 1, param: 2 }, ..AutomationClip::default() };
        let json = serde_json::to_string(&(&clip, Target::Tempo)).unwrap();
        assert!(json.contains(r#"{"type":"channel-param","channel":1,"param":2}"#) && json.contains(r#"{"type":"tempo"}"#), "{json}");
        assert_eq!(serde_json::from_str::<(AutomationClip, Target)>(&json).unwrap(), (clip, Target::Tempo));
    }

    #[test]
    fn pattern_length_rounds_up_to_bars() {
        let mut p = Project::default();
        assert_eq!(p.pattern_len(0), 384);
        assert_eq!(p.pattern_len(99), 384);
        p.patterns[0].notes.insert(1, vec![Note { start: 380, len: 24, ..Note::default() }]);
        assert_eq!(p.pattern_len(0), 768);
        // A set length wins either way, and a file's nonsense is capped.
        for (bars, len) in [(1, 384), (4, 1536), (u32::MAX, MAX_PATTERN_BARS * 384)] {
            p.patterns[0].bars = bars;
            assert_eq!(p.pattern_len(0), len);
        }
        assert_eq!(serde_json::from_str::<Pattern>(r#"{"name": "Old"}"#).unwrap().bars, 0);
        assert!(!p.patterns[0].step_on(1, 0) && !p.patterns[0].step_on(9, 0));
    }

    #[test]
    fn solo_overrides_mute() {
        let mut p = Project::default();
        p.channels[0].muted = true;
        assert!(!p.channel_audible(0) && p.channel_audible(1));
        p.channels[0].solo = true;
        assert!(p.channel_audible(0) && !p.channel_audible(1));
        p.mixer[2].solo = true;
        assert!(p.insert_audible(0) && p.insert_audible(2) && !p.insert_audible(1) && !p.insert_audible(999));
    }

    #[test]
    fn plugin_params_clamp_and_default() {
        let mut pl = Plugin::new(PluginKind::Reverb);
        assert!(pl.set_by_id("wet", 7.0));
        assert_eq!(pl.get(pl.kind.param_index("wet").unwrap()), 1.0);
        assert!(!pl.set_by_id("nope", 1.0));
        pl.params.clear();
        assert_eq!(pl.get(0), PluginKind::Reverb.params()[0].default);
        assert_eq!(pl.get(999), 0.0);
        for kind in PluginKind::ALL {
            assert!(!kind.params().is_empty() && !kind.label().is_empty());
            assert_eq!(Plugin::new(*kind).params.len(), kind.params().len());
        }
    }
}
