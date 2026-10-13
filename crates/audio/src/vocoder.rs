//! The Vocoder and the Vowel Filter: two banks of band-pass filters.
//!
//! The Vocoder is a channel vocoder (Dudley's, as every textbook on speech coding has it): the
//! insert's own sound, the modulator, is split into bands and the level of each is followed; the
//! carrier is split the same way and each of its bands is played at the level the modulator has
//! there. The carrier is what the insert's sidechain bus brings in, or a saw or noise of its own
//! while that bus is silent. The Vowel Filter is three band-passes on the formants of a vowel,
//! moved between the vowels by hand, an LFO or the level of the sound.

use std::f32::consts::{SQRT_2, TAU};

use loopcraft_dsp::{Noise, Osc, Svf, Wave, note_hz, svf_g};
use loopcraft_project::{Plugin, formant as vw, vocoder as vc};

use crate::fx::SILENT;
use crate::more::Ctx;

const MAX_BANDS: usize = 24;
/// The centres of the lowest and the highest band, in Hz.
const SPAN: (f32, f32) = (100.0, 8000.0);
/// What makes up for a carrier having less in a band than the modulator had, times the square
/// root of the number of bands (narrower bands hold less each): about an even level in and out.
const MAKEUP: f32 = 4.0;
/// Where the modulator's top end, passed on as it is, starts.
const HIGHS_HZ: f32 = 6000.0;

/// A band-pass of two sections in a row: twice as steep as one, at unity in the middle of the band.
#[derive(Clone, Copy, Default)]
struct Band([Svf; 2]);

impl Band {
    fn process(&mut self, x: f32, g: f32, k: f32) -> f32 {
        let once = self.0[0].process(x, g, k).1 * k;
        self.0[1].process(once, g, k).1 * k
    }
}

/// One step of a follower whose two rates are worked out once a block.
fn toward(env: f32, target: f32, rise: f32, fall: f32) -> f32 {
    let next = env + (target - env) * if target > env { rise } else { fall };
    if next.is_finite() { next } else { 0.0 }
}

/// What [`toward`] moves by in a frame to get there in about `secs`.
fn rate(secs: f32, sr: f32) -> f32 {
    1.0 - (-1.0 / (secs.max(0.0001) * sr)).exp()
}

#[derive(Default)]
pub(crate) struct Vocoder {
    /// The modulator's bands and the level followed in each.
    analysis: [Band; MAX_BANDS],
    levels: [f32; MAX_BANDS],
    /// The carrier's bands, per side.
    synthesis: [[Band; MAX_BANDS]; 2],
    highs: [Svf; 2],
    saws: [Osc; 2],
    noise: Noise,
    /// How much of the carrier is the sidechain bus (1) and how much the one of its own (0).
    keyed: f32,
}

impl Vocoder {
    pub fn process(&mut self, p: &Plugin, l: &mut [f32], r: &mut [f32], ctx: &Ctx) {
        let sr = ctx.sr;
        let count = vc::COUNTS.get(p.get(vc::BANDS) as usize).copied().unwrap_or(16).min(MAX_BANDS);
        let ratio = (SPAN.1 / SPAN.0).powf(1.0 / (count - 1).max(1) as f32);
        // Bands as wide as they are apart.
        let k = (ratio - 1.0) / ratio.sqrt();
        let shift = 2f32.powf(p.get(vc::FORMANT) / 12.0);
        let mut tuned = [(0.0f32, 0.0f32); MAX_BANDS];
        for (n, (measured, played)) in tuned.iter_mut().take(count).enumerate() {
            let hz = SPAN.0 * ratio.powi(n as i32);
            (*measured, *played) = (svf_g(hz, sr), svf_g(hz * shift, sr));
        }
        let (rise, fall) = (rate(p.get(vc::ATTACK) / 1000.0, sr), rate(p.get(vc::RELEASE) / 1000.0, sr));
        let (noisy, inc) = (p.get(vc::CARRIER) >= 0.5, note_hz(p.get(vc::PITCH)) / sr);
        let (through, wet, top) = (p.get(vc::HIGH_PASS), p.get(vc::MIX), svf_g(HIGHS_HZ, sr));
        let makeup = MAKEUP * (count as f32).sqrt();
        let [key_l, key_r] = ctx.key;
        // A bus with sound on it is the carrier; the switch between the two is a short fade.
        let bus = if key_l.iter().chain(key_r).any(|x| x.abs() > SILENT) { 1.0 } else { 0.0 };
        let turn = rate(0.005, sr);
        ctx.run(l, r, |i, a, b| {
            self.keyed += (bus - self.keyed) * turn;
            let own = if noisy {
                self.noise.next() * 0.5
            } else {
                // Two saws a few cents apart: a carrier with every harmonic and a little movement.
                (self.saws[0].next(Wave::Saw, inc * 0.998) + self.saws[1].next(Wave::Saw, inc * 1.002)) * 0.4
            };
            let key = |side: &Vec<f32>| side.get(i).copied().filter(|x| x.is_finite()).unwrap_or(0.0);
            let carrier = [key(key_l), key(key_r)].map(|x| x * self.keyed + own * (1.0 - self.keyed));
            let modulator = (a + b) * 0.5;
            let mut out = [0.0f32; 2];
            for (n, (measured, played)) in tuned.iter().take(count).enumerate() {
                let (Some(band), Some(level)) = (self.analysis.get_mut(n), self.levels.get_mut(n)) else { break };
                *level = toward(*level, band.process(modulator, *measured, k).abs(), rise, fall);
                for ((out, bands), x) in out.iter_mut().zip(&mut self.synthesis).zip(carrier) {
                    if let Some(band) = bands.get_mut(n) {
                        *out += band.process(x, *played, k) * *level;
                    }
                }
            }
            let [x, y] = out;
            let (x, y) = (x * makeup + self.highs[0].process(a, top, SQRT_2).2 * through, y * makeup + self.highs[1].process(b, top, SQRT_2).2 * through);
            (a + (x - a) * wet, b + (y - b) * wet)
        });
    }
}

/// The widest (no resonance) and narrowest (full resonance) the Vowel Filter's bands get, as Q.
const VOWEL_Q: (f32, f32) = (2.0, 20.0);
/// The level of the three formants: the higher ones are weaker in a voice.
const FORMANT_LEVELS: [f32; 3] = [1.0, 0.6, 0.35];
/// Frames between two updates of where the bands are.
const CONTROL: u8 = 16;

#[derive(Default)]
pub(crate) struct Vowel {
    bands: [[Svf; 3]; 2],
    tuned: [f32; 3],
    tick: u8,
    /// The LFO's phase in cycles, and the level of the sound as the envelope follower has it.
    phase: f32,
    level: f32,
}

/// The three formants at `vowel` (0..4: A, E, I, O, U), each a blend of its two neighbours' by ratio.
pub(crate) fn formants(vowel: f32) -> [f32; 3] {
    let at = vowel.clamp(0.0, (vw::VOWELS.len() - 1) as f32);
    let (from, share) = ((at as usize).min(vw::VOWELS.len() - 2), at - (at as usize).min(vw::VOWELS.len() - 2) as f32);
    let (Some(a), Some(b)) = (vw::VOWELS.get(from), vw::VOWELS.get(from + 1)) else { return [500.0, 1500.0, 2500.0] };
    std::array::from_fn(|n| a[n] * (b[n] / a[n]).powf(share))
}

impl Vowel {
    pub fn process(&mut self, p: &Plugin, l: &mut [f32], r: &mut [f32], ctx: &Ctx) {
        let sr = ctx.sr;
        let (vowel, resonance, wet) = (p.get(vw::VOWEL), p.get(vw::RESONANCE), p.get(vw::MIX));
        let (lfo, sweep, follow) = (p.get(vw::LFO_RATE) / sr, p.get(vw::LFO_AMOUNT) * 2.0, p.get(vw::ENV_AMOUNT) * 4.0);
        let k = 1.0 / (VOWEL_Q.0 + resonance * (VOWEL_Q.1 - VOWEL_Q.0));
        let (rise, fall) = (rate(0.005, sr), rate(0.15, sr));
        // A narrow band lets less of a broad sound through: made up for, roughly.
        let makeup = 2.0 + 2.0 * resonance;
        ctx.run(l, r, |_, a, b| {
            self.phase = (self.phase + lfo).fract();
            self.level = toward(self.level, a.abs().max(b.abs()), rise, fall);
            if self.tick == 0 {
                let moved = vowel + sweep * (self.phase * TAU).sin() + follow * self.level.min(1.0);
                self.tuned = formants(moved).map(|hz| svf_g(hz, sr));
            }
            self.tick = (self.tick + 1) % CONTROL;
            let mut out = [a, b];
            for (x, bands) in out.iter_mut().zip(&mut self.bands) {
                let dry = *x;
                *x = 0.0;
                for ((band, g), level) in bands.iter_mut().zip(self.tuned).zip(FORMANT_LEVELS) {
                    *x += band.process(dry, g, k).1 * k * level;
                }
                *x *= makeup;
            }
            (a + (out[0] - a) * wet, b + (out[1] - b) * wet)
        });
    }
}
