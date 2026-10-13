//! One sounding note of a generator plugin.

use std::f32::consts::TAU;
use std::sync::Arc;

use loopcraft_dsp::{Adsr, AudioBuffer, Env, Noise, Osc, Svf, Wave, note_hz, svf_g};
use loopcraft_project::{Channel, PluginKind, drum, osc3, sampler};

use crate::{SampleBank, cutoff_hz, key_ratio};

enum Source {
    Osc3 {
        oscs: [(Osc, Wave, f32, f32); 3],
        filter: Option<(Svf, f32, f32)>,
    },
    Drum {
        kind: usize,
        t: f32,
        phase: f32,
        noise: Noise,
        svf: Svf,
        ratio: f32,
        decay: f32,
        tone: f32,
    },
    Sample {
        buf: Arc<AudioBuffer>,
        pos: f64,
        step: f64,
    },
    Pluck {
        line: Vec<f32>,
        idx: usize,
        feedback: f32,
        damp: f32,
        last: f32,
    },
    /// Two-operator FM: phases and increments of carrier and modulator.
    Fm {
        carrier: f32,
        modulator: f32,
        inc: f32,
        ratio: f32,
        amount: f32,
    },
    /// Seven detuned saws through a low-pass.
    SuperSaw {
        oscs: [(Osc, f32); 7],
        filter: (Svf, f32, f32),
    },
}

pub(crate) struct Voice {
    pub channel: usize,
    pub key: u8,
    pub vel: f32,
    pub pan: f32,
    /// Frames to wait before the note starts.
    pub delay: usize,
    /// Frames until note-off; infinite for held notes.
    pub gate: f64,
    env: Option<Env>,
    /// Fast fade-out (transport stop): current gain and its per-sample decrement.
    fade: Option<(f32, f32)>,
    sample_rate: f32,
    src: Source,
}

impl Voice {
    pub fn new(
        channel: usize,
        ch: &Channel,
        bank: &SampleBank,
        sr: f32,
        key: u8,
        vel: f32,
        pan: f32,
        delay: usize,
        gate: f64,
        skip_secs: f64,
    ) -> Option<Voice> {
        let p = &ch.plugin;
        let semis = f32::from(key) + ch.pitch;
        let adsr =
            |a: usize, d: usize, s: usize, r: usize| Some(Env::new(Adsr { attack: p.get(a), decay: p.get(d), sustain: p.get(s), release: p.get(r) }, sr));
        let (src, env) = match p.kind {
            PluginKind::TripleOsc => {
                let osc = |i: usize| {
                    let base = i * osc3::OSC_STRIDE;
                    let hz = note_hz(semis + p.get(base + osc3::COARSE) + p.get(base + osc3::FINE) / 100.0);
                    (Osc::with_phase(i as f32 * 0.31), Wave::from_index(p.get(base + osc3::WAVE) as usize), hz / sr, p.get(base + osc3::LEVEL))
                };
                let cutoff = p.get(osc3::CUTOFF);
                let filter = (cutoff < 0.995).then(|| (Svf::default(), svf_g(cutoff_hz(cutoff), sr), 2.0 - 1.9 * p.get(osc3::RESONANCE)));
                (Source::Osc3 { oscs: [osc(0), osc(1), osc(2)], filter }, adsr(osc3::ATTACK, osc3::DECAY, osc3::SUSTAIN, osc3::RELEASE))
            }
            PluginKind::DrumSynth => (
                Source::Drum {
                    kind: p.get(drum::KIND) as usize,
                    t: 0.0,
                    phase: 0.0,
                    noise: Noise::default(),
                    svf: Svf::default(),
                    ratio: key_ratio(semis - 60.0 + p.get(drum::TUNE)),
                    decay: p.get(drum::DECAY).max(0.05),
                    tone: p.get(drum::TONE),
                },
                None,
            ),
            PluginKind::Sampler => {
                let buf = bank.get(&p.sample)?.clone();
                let step = f64::from(buf.sample_rate) / f64::from(sr) * f64::from(key_ratio(semis - p.get(sampler::ROOT)));
                // One-shots ignore note length; audio clips and held notes follow the gate.
                let one_shot = p.get(sampler::ONE_SHOT) >= 0.5 && gate.is_finite() && gate < f64::from(sr) && skip_secs == 0.0;
                let env = if one_shot { None } else { adsr(sampler::ATTACK, sampler::DECAY, sampler::SUSTAIN, sampler::RELEASE) };
                (Source::Sample { pos: skip_secs.max(0.0) * f64::from(buf.sample_rate), buf, step }, env)
            }
            PluginKind::Pluck => {
                let len = ((sr / note_hz(semis).max(20.0)) as usize).clamp(2, 8192);
                let mut noise = Noise(u32::from(key) * 7919 + 1);
                let line = (0..len).map(|_| noise.next()).collect();
                let env = Env::new(Adsr { attack: 0.0, decay: 1.0, sustain: 1.0, release: 0.08 + p.get(0) * 1.5 }, sr);
                (Source::Pluck { line, idx: 0, feedback: 0.985 + p.get(0) * 0.0145, damp: 0.1 + p.get(1) * 0.8, last: 0.0 }, Some(env))
            }
            PluginKind::Fm => (Source::Fm { carrier: 0.0, modulator: 0.0, inc: note_hz(semis) / sr, ratio: p.get(0), amount: p.get(1) }, adsr(2, 3, 4, 5)),
            PluginKind::SuperSaw => {
                const SPREAD: [f32; 7] = [-0.11, -0.063, -0.02, 0.0, 0.02, 0.063, 0.11];
                let base = note_hz(semis) / sr;
                let oscs = std::array::from_fn(|i| (Osc::with_phase(i as f32 * 0.137), base * (1.0 + SPREAD[i] * p.get(0) * 0.5)));
                (Source::SuperSaw { oscs, filter: (Svf::default(), svf_g(cutoff_hz(p.get(1)), sr), 2.0 - 1.9 * p.get(2)) }, adsr(3, 4, 5, 6))
            }
            _ => return None,
        };
        Some(Voice { channel, key, vel: vel.clamp(0.0, 1.5), pan, delay, gate, env, fade: None, sample_rate: sr, src })
    }

    /// Note-off. `fast` also fades sources that ignore the gate (drums, one-shots) within 5 ms.
    pub fn release(&mut self, fast: bool) {
        self.gate = 0.0;
        if fast && self.fade.is_none() {
            self.fade = Some((1.0, 1.0 / (0.005 * self.sample_rate)));
        }
    }

    pub fn next(&mut self) -> Option<(f32, f32)> {
        let (mut l, mut r) = self.src.next(self.sample_rate)?;
        if let Some(env) = &mut self.env {
            if self.gate <= 0.0 {
                env.release();
            }
            self.gate -= 1.0;
            let e = env.next();
            if env.done() {
                return None;
            }
            l *= e;
            r *= e;
        }
        if let Some((gain, dec)) = &mut self.fade {
            *gain -= *dec;
            if *gain <= 0.0 {
                return None;
            }
            l *= *gain;
            r *= *gain;
        }
        Some((l, r))
    }
}

impl Source {
    fn next(&mut self, sr: f32) -> Option<(f32, f32)> {
        let mono = match self {
            Source::Osc3 { oscs, filter } => {
                let mut x = oscs.iter_mut().map(|(osc, wave, inc, level)| osc.next(*wave, *inc) * *level).sum::<f32>() * 0.4;
                if let Some((svf, g, k)) = filter {
                    x = svf.process(x, *g, *k).0;
                }
                x
            }
            Source::Drum { kind, t, phase, noise, svf, ratio, decay, tone } => {
                let (time, d) = (*t, *decay);
                *t += 1.0 / sr;
                let mut sine = |hz: f32| {
                    *phase = (*phase + hz * *ratio / sr).fract();
                    (*phase * TAU).sin()
                };
                // (sample, amplitude-envelope rate): the voice ends once the envelope is inaudible.
                let (x, rate) = match *kind {
                    0 => (sine(48.0 + 180.0 * (-time * 38.0).exp()) * (-time * 6.0 / d).exp() + noise.next() * (-time * 400.0).exp() * 0.4 * *tone, 6.0),
                    1 => {
                        let body = sine(190.0 + 80.0 * (-time * 40.0).exp()) * (-time * 22.0 / d).exp() * 0.6;
                        let snares = svf.process(noise.next(), svf_g(1500.0 + *tone * 3000.0, sr), 1.2).2 * (-time * 16.0 / d).exp() * 0.8;
                        (body + snares, 16.0)
                    }
                    2 => {
                        let env = if time < 0.03 { (-(time % 0.011) * 300.0).exp() } else { (-(time - 0.03) * 28.0 / d).exp() };
                        (svf.process(noise.next(), svf_g((900.0 + *tone * 600.0) * *ratio, sr), 0.7).1 * env * 0.9, 28.0)
                    }
                    3 | 4 => {
                        let rate = if *kind == 3 { 70.0 } else { 9.0 };
                        (svf.process(noise.next(), svf_g((6000.0 + *tone * 4000.0) * *ratio, sr), 1.0).2 * (-time * rate / d).exp() * 0.5, rate)
                    }
                    _ => (sine(110.0 + 90.0 * (-time * 20.0).exp()) * (-time * 7.0 / d).exp(), 7.0),
                };
                if time * rate / d > 8.0 {
                    return None;
                }
                x
            }
            Source::Sample { buf, pos, step } => {
                if *pos >= buf.frames() as f64 {
                    return None;
                }
                let frame = buf.frame_at(*pos);
                *pos += *step;
                return Some(frame);
            }
            Source::Fm { carrier, modulator, inc, ratio, amount } => {
                *modulator = (*modulator + *inc * *ratio).fract();
                *carrier = (*carrier + *inc).fract();
                ((*carrier * TAU + *amount * (*modulator * TAU).sin()).sin()) * 0.5
            }
            Source::SuperSaw { oscs, filter } => {
                let x = oscs.iter_mut().map(|(osc, inc)| osc.next(Wave::Saw, *inc)).sum::<f32>() * 0.16;
                filter.0.process(x, filter.1, filter.2).0
            }
            Source::Pluck { line, idx, feedback, damp, last } => {
                let n = line.len();
                let cur = line.get(*idx).copied().unwrap_or(0.0);
                let next = line.get((*idx + 1) % n).copied().unwrap_or(0.0);
                *last = ((cur + next) * 0.5) * (1.0 - *damp * 0.5) + *last * (*damp * 0.5);
                if let Some(s) = line.get_mut(*idx) {
                    *s = *last * *feedback;
                }
                *idx = (*idx + 1) % n;
                cur
            }
        };
        Some((mono, mono))
    }
}
