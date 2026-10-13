//! Sampler audio that follows the project tempo. A sampler with stretch on plays a copy of its
//! sample made as long as the same beats take at the project tempo, pitch-shifted (if asked) by
//! stretching it further by the pitch factor and reading it that much faster. The copies are made
//! when the renderer is handed a project or a bank, never while it renders, and are kept for as
//! long as a channel still asks for the same sample, length and pitch.

use std::sync::Arc;

use loopcraft_dsp::AudioBuffer;
use loopcraft_project::{Plugin, PluginKind, Project, sampler};

use crate::{SampleBank, key_ratio};

/// The tempo the song plays at: the project's, kept in a range that playback survives.
pub(crate) fn tempo(project: &Project) -> f32 {
    if project.tempo.is_finite() { project.tempo.clamp(10.0, 999.0) } else { 130.0 }
}

/// How much longer and how much higher the plugin's sample is to play at `tempo`; `None` when it
/// plays as it is.
fn factors(p: &Plugin, tempo: f32) -> Option<(f64, f64)> {
    if p.kind != PluginKind::Sampler || p.get(sampler::STRETCH) < 0.5 {
        return None;
    }
    let own = p.get(sampler::TEMPO);
    let time = if own > 0.0 { f64::from(own) / f64::from(tempo) } else { 1.0 };
    let pitch = f64::from(key_ratio(p.get(sampler::PITCH)));
    (time != 1.0 || pitch != 1.0).then_some((time, pitch))
}

#[derive(Clone)]
struct Entry {
    source: Arc<AudioBuffer>,
    time: f64,
    pitch: f64,
    audio: Arc<AudioBuffer>,
}

/// The stretched copy each channel plays, by channel index.
#[derive(Default)]
pub(crate) struct Stretched(Vec<Option<Entry>>);

impl Stretched {
    /// Makes the copies `project` needs that are not here yet, and drops the others.
    /// shortcut: the caller holds the renderer lock, so a tempo change with long stretched samples
    /// stalls the output while they are remade; make them on a worker and swap them in if that is heard.
    pub fn rebuild(&mut self, project: &Project, bank: &SampleBank) {
        let (old, tempo) = (std::mem::take(&mut self.0), tempo(project));
        for ch in &project.channels {
            let entry = factors(&ch.plugin, tempo).zip(bank.get(&ch.plugin.sample)).map(|((time, pitch), source)| {
                let wanted = |e: &&Entry| Arc::ptr_eq(&e.source, source) && e.time == time && e.pitch == pitch;
                old.iter().chain(&self.0).flatten().find(wanted).cloned().unwrap_or_else(|| {
                    let mut audio = loopcraft_dsp::stretch(source, time * pitch);
                    // Read `pitch` times as fast: that is the resampling, done by the voice as it plays.
                    audio.sample_rate = (f64::from(audio.sample_rate) * pitch).round() as u32;
                    Entry { source: source.clone(), time, pitch, audio: Arc::new(audio) }
                })
            });
            self.0.push(entry);
        }
    }

    pub fn get(&self, channel: usize) -> Option<&Arc<AudioBuffer>> {
        self.0.get(channel).and_then(Option::as_ref).map(|e| &e.audio)
    }
}
