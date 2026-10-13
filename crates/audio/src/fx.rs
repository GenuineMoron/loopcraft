//! Mixer insert effects: per-slot state kept across blocks, rebuilt when the slot list changes.

use loopcraft_dsp::{Biquad, BiquadKind, Compressor, DelayLine, Reverb, Svf, db_to_gain, svf_g};
use loopcraft_project::{EffectSlot, PluginKind, parametric_eq as peq};

use crate::cutoff_hz;

enum State {
    Reverb(Box<Reverb>),
    Delay(Box<[DelayLine; 2]>),
    Eq([[Biquad; 3]; 2]),
    ParametricEq([[Biquad; peq::BANDS]; 2]),
    Dynamics(Compressor),
    Filter([Svf; 2]),
    /// Chorus and flanger: a short modulated delay per side and the LFO phase.
    Modulated(Box<[DelayLine; 2]>, f32),
    /// Phaser: four first-order all-pass states per side, feedback memory and the LFO phase.
    Phaser([[f32; 4]; 2], [f32; 2], f32),
    /// Bitcrusher: the held sample per side and the hold counter.
    Crush([f32; 2], f32),
    /// Tremolo: the LFO phase.
    Lfo(f32),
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
                    PluginKind::ParametricEq => State::ParametricEq(Default::default()),
                    PluginKind::Compressor | PluginKind::Limiter => State::Dynamics(Compressor::default()),
                    PluginKind::Filter => State::Filter(Default::default()),
                    PluginKind::Chorus | PluginKind::Flanger => {
                        let n = (sr * 0.05) as usize + 8;
                        State::Modulated(Box::new([DelayLine::new(n), DelayLine::new(n)]), 0.0)
                    }
                    PluginKind::Phaser => State::Phaser(Default::default(), [0.0; 2], 0.0),
                    PluginKind::Bitcrusher => State::Crush([0.0; 2], 0.0),
                    PluginKind::Tremolo => State::Lfo(0.0),
                    _ => State::Stateless,
                };
                (e.plugin.kind, state)
            })
            .collect();
    }

    /// Runs the insert's effects over `l` and `r`; `key` is its sidechain bus.
    pub fn process(&mut self, effects: &[EffectSlot], l: &mut [f32], r: &mut [f32], key: &[Vec<f32>; 2], sr: f32, tempo: f32) {
        self.sync(effects, sr);
        for ((kind, state), slot) in self.slots.iter_mut().zip(effects) {
            let kind = *kind;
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
                (PluginKind::ParametricEq, State::ParametricEq(bands)) => {
                    for side in bands.iter_mut() {
                        for (n, band) in side.iter_mut().enumerate() {
                            band.set(BiquadKind::eq_band(n, peq::BANDS), p(peq::FREQ + n), p(peq::Q + n), p(peq::GAIN + n), sr);
                        }
                    }
                    let [bl, br] = bands;
                    run(&mut |l, r| (bl.iter_mut().fold(l, |x, b| b.process(x)), br.iter_mut().fold(r, |x, b| b.process(x))));
                }
                (PluginKind::Compressor, State::Dynamics(c)) => {
                    let makeup = db_to_gain(p(4));
                    // The detector hears the insert itself, or what the sidechain sends bring in.
                    let mut keyed = (p(5) >= 0.5).then(|| key[0].iter().zip(&key[1]));
                    run(&mut |l, r| {
                        let (a, b) = keyed.as_mut().map_or((l, r), |k| k.next().map_or((0.0, 0.0), |(a, b)| (*a, *b)));
                        let g = c.gain(a, b, p(0), p(1), p(2) / 1000.0, p(3) / 1000.0, sr) * makeup;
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
                (PluginKind::Chorus | PluginKind::Flanger, State::Modulated(lines, phase)) => {
                    // Chorus sweeps around 18 ms with no feedback; the flanger around 3 ms with it.
                    let flanger = kind == PluginKind::Flanger;
                    let (rate, depth, feedback, wet) = if flanger { (p(0), p(1), p(2), p(3)) } else { (p(0), p(1), 0.0, p(2)) };
                    let (centre, sweep) = if flanger { (0.003, 0.0025) } else { (0.018, 0.006) };
                    let [dl, dr] = lines.as_mut();
                    run(&mut |l, r| {
                        *phase = (*phase + rate / sr).fract();
                        let lfo = |offset: f32| ((*phase + offset) * std::f32::consts::TAU).sin();
                        let (a, b) = (dl.read((centre + sweep * depth * lfo(0.0)) * sr), dr.read((centre + sweep * depth * lfo(0.25)) * sr));
                        dl.write(l + a * feedback);
                        dr.write(r + b * feedback);
                        (l + (a - l) * wet, r + (b - r) * wet)
                    });
                }
                (PluginKind::Phaser, State::Phaser(stages, memory, phase)) => {
                    let (rate, depth, feedback, wet) = (p(0), p(1), p(2), p(3));
                    run(&mut |l, r| {
                        *phase = (*phase + rate / sr).fract();
                        // Sweep the all-pass corner between 300 Hz and 3 kHz.
                        let hz = 300.0 * 10f32.powf(depth * 0.5 * (1.0 + (*phase * std::f32::consts::TAU).sin()));
                        let t = (std::f32::consts::PI * hz / sr).tan();
                        let a = (t - 1.0) / (t + 1.0);
                        let mut out = [l, r];
                        for (side, x) in out.iter_mut().enumerate() {
                            let mut y = *x + memory[side] * feedback;
                            for z in stages[side].iter_mut() {
                                let v = a * y + *z;
                                *z = y - a * v;
                                y = v;
                            }
                            memory[side] = if y.is_finite() { y } else { 0.0 };
                            // Dry plus phase-shifted copy: the notches are where they cancel.
                            *x = (*x + y * wet) * (1.0 - wet * 0.25);
                        }
                        (out[0], out[1])
                    });
                }
                (PluginKind::Bitcrusher, State::Crush(held, count)) => {
                    let (levels, every) = (2f32.powf(p(0)) / 2.0, p(1));
                    run(&mut |l, r| {
                        *count += 1.0;
                        if *count >= every {
                            *count = 0.0;
                            *held = [(l * levels).round() / levels, (r * levels).round() / levels];
                        }
                        (held[0], held[1])
                    });
                }
                (PluginKind::Tremolo, State::Lfo(phase)) => {
                    let (rate, depth, pan) = (p(0), p(1), p(2) >= 0.5);
                    run(&mut |l, r| {
                        *phase = (*phase + rate / sr).fract();
                        let lfo = |offset: f32| 1.0 - depth * 0.5 * (1.0 + ((*phase + offset) * std::f32::consts::TAU).sin());
                        (l * lfo(0.0), r * lfo(if pan { 0.5 } else { 0.0 }))
                    });
                }
                (PluginKind::Widener, _) => {
                    let width = p(0);
                    run(&mut |l, r| {
                        let (mid, side) = ((l + r) * 0.5, (l - r) * 0.5 * width);
                        (mid + side, mid - side)
                    });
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
