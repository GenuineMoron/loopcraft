//! Mixer insert effects: per-slot state kept across blocks, rebuilt when the slot list changes.

use loopcraft_dsp::{Biquad, BiquadKind, Compressor, DelayLine, Reverb, Svf, db_to_gain, svf_g};
use loopcraft_project::{EffectSlot, PluginKind};

use crate::cutoff_hz;

enum State {
    Reverb(Box<Reverb>),
    Delay(Box<[DelayLine; 2]>),
    Eq([[Biquad; 3]; 2]),
    Dynamics(Compressor),
    Filter([Svf; 2]),
    Stateless,
}

#[derive(Default)]
pub(crate) struct FxChain {
    slots: Vec<(PluginKind, State)>,
    sample_rate: f32,
}

/// Longest delay time kept in memory, in seconds.
const MAX_DELAY_SECS: f32 = 8.0;

impl FxChain {
    fn sync(&mut self, effects: &[EffectSlot], sr: f32) {
        if self.sample_rate == sr && self.slots.len() == effects.len() && self.slots.iter().zip(effects).all(|(s, e)| s.0 == e.plugin.kind) {
            return;
        }
        self.sample_rate = sr;
        self.slots = effects
            .iter()
            .map(|e| {
                let state = match e.plugin.kind {
                    PluginKind::Reverb => State::Reverb(Box::new(Reverb::new(sr))),
                    PluginKind::Delay => {
                        let n = (sr * MAX_DELAY_SECS) as usize;
                        State::Delay(Box::new([DelayLine::new(n), DelayLine::new(n)]))
                    }
                    PluginKind::Eq => State::Eq(Default::default()),
                    PluginKind::Compressor | PluginKind::Limiter => State::Dynamics(Compressor::default()),
                    PluginKind::Filter => State::Filter(Default::default()),
                    _ => State::Stateless,
                };
                (e.plugin.kind, state)
            })
            .collect();
    }

    pub fn process(&mut self, effects: &[EffectSlot], l: &mut [f32], r: &mut [f32], sr: f32, tempo: f32) {
        self.sync(effects, sr);
        for ((kind, state), slot) in self.slots.iter_mut().zip(effects) {
            if !slot.enabled {
                continue;
            }
            let p = |i: usize| slot.plugin.get(i);
            let mix = slot.mix.clamp(0.0, 1.0);
            // Each arm maps a dry stereo frame to its processed frame.
            let mut run = |f: &mut dyn FnMut(f32, f32) -> (f32, f32)| {
                for (l, r) in l.iter_mut().zip(r.iter_mut()) {
                    let (a, b) = f(*l, *r);
                    *l += (a - *l) * mix;
                    *r += (b - *r) * mix;
                }
            };
            match (kind, state) {
                (PluginKind::Reverb, State::Reverb(rv)) => {
                    let (size, damp, wet, dry) = (p(0), p(1), p(2), p(3));
                    run(&mut |l, r| {
                        let (a, b) = rv.process(l, r, size, damp);
                        (l * dry + a * wet, r * dry + b * wet)
                    });
                }
                (PluginKind::Delay, State::Delay(lines)) => {
                    let samples = (p(0) * 60.0 / tempo.clamp(10.0, 999.0) * sr).min(sr * MAX_DELAY_SECS - 2.0);
                    let (feedback, wet, ping_pong) = (p(1), p(2), p(3) >= 0.5);
                    let [dl, dr] = lines.as_mut();
                    run(&mut |l, r| {
                        let (a, b) = (dl.read(samples), dr.read(samples));
                        if ping_pong {
                            dl.write((l + r) * 0.5 + b * feedback);
                            dr.write(a * feedback);
                        } else {
                            dl.write(l + a * feedback);
                            dr.write(r + b * feedback);
                        }
                        (l + a * wet, r + b * wet)
                    });
                }
                (PluginKind::Eq, State::Eq(bands)) => {
                    for side in bands.iter_mut() {
                        side[0].set(BiquadKind::LowShelf, 120.0, 0.7, p(0), sr);
                        side[1].set(BiquadKind::Peak, p(2), 0.9, p(1), sr);
                        side[2].set(BiquadKind::HighShelf, 8000.0, 0.7, p(3), sr);
                    }
                    let [bl, br] = bands;
                    run(&mut |l, r| (bl.iter_mut().fold(l, |x, b| b.process(x)), br.iter_mut().fold(r, |x, b| b.process(x))));
                }
                (PluginKind::Compressor, State::Dynamics(c)) => {
                    let makeup = db_to_gain(p(4));
                    run(&mut |l, r| {
                        let g = c.gain(l, r, p(0), p(1), p(2) / 1000.0, p(3) / 1000.0, sr) * makeup;
                        (l * g, r * g)
                    });
                }
                (PluginKind::Limiter, State::Dynamics(c)) => {
                    let (pre, ceiling) = (db_to_gain(p(0)), db_to_gain(p(1)));
                    run(&mut |l, r| {
                        let (l, r) = (l * pre, r * pre);
                        let g = c.gain(l, r, p(1), 100.0, 0.0005, p(2) / 1000.0, sr);
                        ((l * g).clamp(-ceiling, ceiling), (r * g).clamp(-ceiling, ceiling))
                    });
                }
                (PluginKind::Filter, State::Filter(svfs)) => {
                    let (mode, g, k) = (p(0) as usize, svf_g(cutoff_hz(p(1)), sr), 2.0 - 1.9 * p(2));
                    let pick = |(lo, band, hi): (f32, f32, f32)| [lo, hi, band].get(mode).copied().unwrap_or(lo);
                    let [left, right] = svfs;
                    run(&mut |l, r| (pick(left.process(l, g, k)), pick(right.process(r, g, k))));
                }
                (PluginKind::Distortion, _) => {
                    let (drive, level) = (1.0 + p(0) * 24.0, p(1));
                    run(&mut |l, r| ((l * drive).tanh() * level, (r * drive).tanh() * level));
                }
                _ => {}
            }
        }
    }
}
