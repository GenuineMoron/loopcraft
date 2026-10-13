//! Sampler audio that follows the project tempo. A sampler with stretch on plays a copy of its
//! sample made as long as the same beats take at the project tempo, pitch-shifted (if asked) by
//! stretching it further by the pitch factor and reading it that much faster. Stretching is slow,
//! so the renderer never does it: whoever owns the renderer makes the copies ([`Stretched::build`];
//! the session does it on a worker, an offline render before its first block) and hands them over,
//! and until they arrive the renderer plays the nearest copy it has.
//!
//! The copies follow the tempo stored in the project. A tempo automation clip changes how fast the
//! song runs, not the copies (they cannot be remade block by block), so stretched audio keeps the
//! stored tempo's length while one plays.

use std::sync::Arc;

use loopcraft_dsp::AudioBuffer;
use loopcraft_project::{Plugin, PluginKind, Project, sampler};

use crate::{SampleBank, key_ratio, sane_tempo};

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

/// The copies `project` plays: the sample each is made from and its time and pitch factors.
fn wanted<'a>(project: &'a Project, bank: &'a SampleBank) -> impl Iterator<Item = (&'a Arc<AudioBuffer>, f64, f64)> {
    let tempo = sane_tempo(project.tempo);
    project
        .channels
        .iter()
        .filter_map(move |ch| factors(&ch.plugin, tempo).zip(bank.get(&ch.plugin.sample)).map(|((time, pitch), source)| (source, time, pitch)))
}

#[derive(Clone)]
struct Entry {
    source: Arc<AudioBuffer>,
    time: f64,
    pitch: f64,
    audio: Arc<AudioBuffer>,
}

impl Entry {
    fn is(&self, source: &Arc<AudioBuffer>, time: f64, pitch: f64) -> bool {
        Arc::ptr_eq(&self.source, source) && self.time == time && self.pitch == pitch
    }
}

/// The stretched copies of a project's samples, by sample, length and pitch.
#[derive(Default)]
pub struct Stretched(Vec<Entry>);

impl Stretched {
    /// Whether these are exactly the copies `project` plays: nothing to make and nothing to drop.
    pub fn fits(&self, project: &Project, bank: &SampleBank) -> bool {
        wanted(project, bank).all(|(source, time, pitch)| self.0.iter().any(|e| e.is(source, time, pitch)))
            && self.0.iter().all(|e| wanted(project, bank).any(|(source, time, pitch)| e.is(source, time, pitch)))
    }

    /// The copies `project` plays: those of `old` that still serve, the others made here. This is
    /// the slow part (seconds for a long sample), so never call it holding the renderer lock.
    pub fn build(project: &Project, bank: &SampleBank, old: &Stretched) -> Stretched {
        let mut made = Stretched::default();
        for (source, time, pitch) in wanted(project, bank) {
            if made.0.iter().any(|e| e.is(source, time, pitch)) {
                continue;
            }
            let entry = old.0.iter().find(|e| e.is(source, time, pitch)).cloned().unwrap_or_else(|| {
                let mut audio = loopcraft_dsp::stretch(source, time * pitch);
                // Read `pitch` times as fast: that is the resampling, done by the voice as it plays.
                audio.sample_rate = (f64::from(audio.sample_rate) * pitch).round() as u32;
                Entry { source: source.clone(), time, pitch, audio: Arc::new(audio) }
            });
            made.0.push(entry);
        }
        made
    }

    /// The copy `plugin` plays at `tempo`: while that one is still being made, the nearest in
    /// length and pitch made from the same sample; `None` when the sample plays as it is.
    pub(crate) fn get(&self, plugin: &Plugin, bank: &SampleBank, tempo: f32) -> Option<&Arc<AudioBuffer>> {
        let ((time, pitch), source) = factors(plugin, tempo).zip(bank.get(&plugin.sample))?;
        let off = |e: &Entry| (e.time - time).abs() + (e.pitch - pitch).abs();
        self.0.iter().filter(|e| Arc::ptr_eq(&e.source, source)).min_by(|a, b| off(a).total_cmp(&off(b))).map(|e| &e.audio)
    }
}
