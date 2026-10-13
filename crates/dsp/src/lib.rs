//! DSP primitives shared by LoopCraft's instruments and effects. Pure math, no allocation in
//! per-sample paths, no dependencies. Every algorithm here is a textbook one (polyBLEP oscillators,
//! TPT state-variable filter, Linkwitz-Riley crossover, RBJ biquads, Schroeder/Moorer reverb,
//! feed-forward compressor, WSOLA time-stretching, the radix-2 FFT, partitioned convolution, a
//! zero-delay-feedback ladder filter and an all-pass Hilbert pair).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::f32::consts::{PI, SQRT_2, TAU};

mod convolve;
pub mod edit;
mod fft;
mod slice;
mod soundfont;
mod stretch;

pub use convolve::{BLOCK, Convolver, Impulse};
pub use fft::Fft;
pub use slice::{Onset, Slicing, onsets};
pub use soundfont::{Preset, Region, SoundFont};
pub use stretch::{MAX_RATIO, Quality, stretch, warp};

/// Decoded audio: one `Vec<f32>` per channel, all the same length.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioBuffer {
    pub sample_rate: u32,
    pub channels: Vec<Vec<f32>>,
}

impl AudioBuffer {
    pub fn frames(&self) -> usize {
        self.channels.first().map_or(0, Vec::len)
    }

    /// Stereo frame at a fractional position (linear interpolation; mono is duplicated).
    pub fn frame_at(&self, pos: f64) -> (f32, f32) {
        let i = pos.max(0.0) as usize;
        let f = (pos - i as f64) as f32;
        let at = |c: &Vec<f32>| {
            let a = c.get(i).copied().unwrap_or(0.0);
            let b = c.get(i + 1).copied().unwrap_or(0.0);
            a + (b - a) * f
        };
        match (self.channels.first(), self.channels.get(1)) {
            (Some(l), Some(r)) => (at(l), at(r)),
            (Some(l), None) => {
                let v = at(l);
                (v, v)
            }
            _ => (0.0, 0.0),
        }
    }

    pub fn peak(&self) -> f32 {
        self.channels.iter().flatten().fold(0.0, |m, s| m.max(s.abs()))
    }
}

pub fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

pub fn gain_to_db(gain: f32) -> f32 {
    20.0 * gain.max(1e-9).log10()
}

/// Frequency of a (fractional) MIDI key; 69 = A4 = 440 Hz.
pub fn note_hz(key: f32) -> f32 {
    440.0 * 2f32.powf((key - 69.0) / 12.0)
}

/// Balance-style pan: centre leaves both sides at unity, hard left/right silences the other side.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let p = pan.clamp(-1.0, 1.0);
    (1.0 - p.max(0.0), 1.0 + p.min(0.0))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Wave {
    #[default]
    Sine,
    Triangle,
    Saw,
    Square,
    Noise,
}

impl Wave {
    pub fn from_index(i: usize) -> Self {
        [Wave::Sine, Wave::Triangle, Wave::Saw, Wave::Square, Wave::Noise].get(i).copied().unwrap_or_default()
    }
}

/// xorshift32 white noise in -1..1.
#[derive(Clone, Copy, Debug)]
pub struct Noise(pub u32);

impl Default for Noise {
    fn default() -> Self {
        Noise(0x9E37_79B9)
    }
}

impl Noise {
    pub fn next(&mut self) -> f32 {
        let mut x = self.0.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// Band-limited oscillator. `inc` is frequency / sample rate.
#[derive(Clone, Copy, Debug, Default)]
pub struct Osc {
    pub phase: f32,
    noise: Noise,
}

impl Osc {
    pub fn with_phase(phase: f32) -> Self {
        Osc { phase: phase.rem_euclid(1.0), noise: Noise((phase * 1e6) as u32 | 1) }
    }

    pub fn next(&mut self, wave: Wave, inc: f32) -> f32 {
        let inc = inc.clamp(0.0, 0.5);
        let t = self.phase;
        let out = match wave {
            Wave::Sine => (t * TAU).sin(),
            Wave::Triangle => 4.0 * (t - 0.5).abs() - 1.0,
            Wave::Saw => 2.0 * t - 1.0 - poly_blep(t, inc),
            Wave::Square => {
                let s = if t < 0.5 { 1.0 } else { -1.0 };
                s + poly_blep(t, inc) - poly_blep((t + 0.5).fract(), inc)
            }
            Wave::Noise => self.noise.next(),
        };
        self.phase = (t + inc).fract();
        out
    }
}

/// ADSR times in seconds, sustain 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adsr {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Attack,
    Decay,
    Release,
    Done,
}

/// Envelope generator: linear attack, exponential decay and release.
#[derive(Clone, Copy, Debug)]
pub struct Env {
    stage: Stage,
    level: f32,
    attack_inc: f32,
    decay_k: f32,
    release_k: f32,
    sustain: f32,
}

impl Env {
    pub fn new(p: Adsr, sample_rate: f32) -> Self {
        let k = |secs: f32| (-5.0 / (secs.max(0.001) * sample_rate)).exp();
        Env {
            stage: Stage::Attack,
            level: 0.0,
            attack_inc: 1.0 / (p.attack.max(0.0005) * sample_rate),
            decay_k: k(p.decay),
            release_k: k(p.release),
            sustain: p.sustain.clamp(0.0, 1.0),
        }
    }

    pub fn release(&mut self) {
        if self.stage != Stage::Done {
            self.stage = Stage::Release;
        }
    }

    pub fn done(&self) -> bool {
        self.stage == Stage::Done
    }

    pub fn next(&mut self) -> f32 {
        match self.stage {
            Stage::Attack => {
                self.level += self.attack_inc;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => self.level = self.sustain + (self.level - self.sustain) * self.decay_k,
            Stage::Release => {
                self.level *= self.release_k;
                if self.level < 1e-4 {
                    self.level = 0.0;
                    self.stage = Stage::Done;
                }
            }
            Stage::Done => {}
        }
        self.level
    }
}

/// Topology-preserving state-variable filter. Returns (low, band, high).
#[derive(Clone, Copy, Debug, Default)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
}

impl Svf {
    /// `g = svf_g(cutoff, sr)`, `k = 1/Q` (2 = no resonance, towards 0 = self-oscillation).
    pub fn process(&mut self, x: f32, g: f32, k: f32) -> (f32, f32, f32) {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        if !self.ic1.is_finite() || !self.ic2.is_finite() {
            *self = Svf::default();
        }
        (v2, v1, x - k * v1 - v2)
    }
}

pub fn svf_g(cutoff_hz: f32, sample_rate: f32) -> f32 {
    (PI * (cutoff_hz.clamp(10.0, sample_rate * 0.49) / sample_rate)).tan()
}

/// Fourth-order Linkwitz-Riley crossover: each half is two Butterworth sections in a row, which
/// leaves the halves in phase, so their sum is an all-pass (flat in level).
#[derive(Clone, Copy, Debug, Default)]
pub struct Crossover([Svf; 3]);

impl Crossover {
    /// Returns (low, high); `g = svf_g(crossover, sr)`.
    pub fn split(&mut self, x: f32, g: f32) -> (f32, f32) {
        let Crossover([first, low, high]) = self;
        let (lo, _, hi) = first.process(x, g, SQRT_2);
        (low.process(lo, g, SQRT_2).0, high.process(hi, g, SQRT_2).2)
    }
}

/// Four one-pole low-passes in a row with feedback around them: the ladder filter's shape, 24 dB
/// per octave with a resonance at the corner. The loop is solved without a delay in it
/// (Zavalishin, "The Art of VA Filter Design", ch. 5), and its input is rounded off, so the
/// resonance rings but never runs away: the output stays within ±1.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ladder([f32; 4]);

impl Ladder {
    /// `g = svf_g(cutoff, sr)`; `k` is the feedback, from 0 (none) to 4 (self-oscillation).
    pub fn process(&mut self, x: f32, g: f32, k: f32) -> f32 {
        let pole = g / (1.0 + g);
        let [a, b, c, d] = self.0;
        // What the four stages put out for no input: the part of the feedback already known.
        let held = (1.0 - pole) * (pole * pole * pole * a + pole * pole * b + pole * c + d);
        let mut y = ((x - k * held) / (1.0 + k * pole.powi(4))).tanh();
        for s in &mut self.0 {
            let v = (y - *s) * pole;
            y = v + *s;
            *s = y + v;
        }
        if !y.is_finite() {
            *self = Ladder::default();
            return 0.0;
        }
        y
    }
}

/// The squared coefficients of [`Hilbert`]'s two chains, four sections each.
const HILBERT: [[f32; 4]; 2] = [[0.479_400_87, 0.876_218_5, 0.976_597_6, 0.997_499_3], [0.161_758_5, 0.733_028_9, 0.945_349_7, 0.990_599_1]];

/// Two all-pass chains whose outputs stay a quarter cycle apart across the audible band: the
/// input as an analytic signal (in phase, in quadrature), which is what shifting every frequency
/// by the same number of Hz needs. Each section is `y[n] = c * (x[n] + y[n-2]) - x[n-2]`; the
/// coefficients are those of Olli Niemitalo's half-band design ("Hilbert transform", 2003), whose
/// first chain runs one sample late.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hilbert {
    /// Per chain, the last two samples of its input and of each section's output.
    taps: [[[f32; 2]; 5]; 2],
    late: f32,
}

impl Hilbert {
    /// Returns (in phase, in quadrature).
    pub fn process(&mut self, x: f32) -> (f32, f32) {
        let mut out = [0.0f32; 2];
        for ((taps, coefs), out) in self.taps.iter_mut().zip(&HILBERT).zip(&mut out) {
            let mut signal = x;
            for (stage, c) in coefs.iter().enumerate() {
                let y = c * (signal + taps[stage + 1][1]) - taps[stage][1];
                taps[stage] = [signal, taps[stage][0]];
                signal = y;
            }
            taps[4] = [signal, taps[4][0]];
            *out = signal;
        }
        if !(out[0].is_finite() && out[1].is_finite()) {
            *self = Hilbert::default();
            return (0.0, 0.0);
        }
        (std::mem::replace(&mut self.late, out[0]), out[1])
    }
}

/// RBJ cookbook biquad (transposed direct form II).
#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BiquadKind {
    LowShelf,
    Peak,
    HighShelf,
}

impl BiquadKind {
    /// Band `n` of a `count`-band equalizer: a shelf at each end, peaks between.
    pub fn eq_band(n: usize, count: usize) -> Self {
        match n {
            0 => BiquadKind::LowShelf,
            n if n + 1 >= count => BiquadKind::HighShelf,
            _ => BiquadKind::Peak,
        }
    }
}

impl Biquad {
    /// Gain in dB at `hz`: the transfer function evaluated on the unit circle, in double
    /// precision because numerator and denominator nearly cancel at low frequencies.
    pub fn magnitude_db(&self, hz: f32, sample_rate: f32) -> f32 {
        let w = std::f64::consts::TAU * f64::from(hz) / f64::from(sample_rate.max(1.0));
        let ((s1, c1), (s2, c2)) = (w.sin_cos(), (2.0 * w).sin_cos());
        let [b0, b1, b2, a1, a2] = [self.b0, self.b1, self.b2, self.a1, self.a2].map(f64::from);
        let power = |re: f64, im: f64| re * re + im * im;
        let ratio = power(b0 + b1 * c1 + b2 * c2, b1 * s1 + b2 * s2) / power(1.0 + a1 * c1 + a2 * c2, a1 * s1 + a2 * s2);
        if ratio.is_finite() { (10.0 * ratio.max(1e-18).log10()) as f32 } else { 0.0 }
    }

    pub fn set(&mut self, kind: BiquadKind, hz: f32, q: f32, gain_db: f32, sample_rate: f32) {
        let a = 10f32.powf(gain_db / 40.0);
        let w0 = TAU * hz.clamp(10.0, sample_rate * 0.49) / sample_rate;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * q.max(0.05));
        let (b0, b1, b2, a0, a1, a2) = match kind {
            BiquadKind::Peak => (1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a),
            BiquadKind::LowShelf | BiquadKind::HighShelf => {
                let s = 2.0 * a.sqrt() * alpha;
                let sign = if kind == BiquadKind::LowShelf { 1.0 } else { -1.0 };
                (
                    a * ((a + 1.0) - sign * (a - 1.0) * cos + s),
                    sign * 2.0 * a * ((a - 1.0) - sign * (a + 1.0) * cos),
                    a * ((a + 1.0) - sign * (a - 1.0) * cos - s),
                    (a + 1.0) + sign * (a - 1.0) * cos + s,
                    -sign * 2.0 * ((a - 1.0) + sign * (a + 1.0) * cos),
                    (a + 1.0) + sign * (a - 1.0) * cos - s,
                )
            }
        };
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        if !self.z1.is_finite() || !self.z2.is_finite() {
            self.z1 = 0.0;
            self.z2 = 0.0;
        }
        y
    }
}

/// Fixed-capacity delay line with fractional read.
#[derive(Clone, Debug)]
pub struct DelayLine {
    buf: Vec<f32>,
    write: usize,
}

impl DelayLine {
    pub fn new(max_samples: usize) -> Self {
        DelayLine { buf: vec![0.0; max_samples.max(2)], write: 0 }
    }

    pub fn read(&self, delay: f32) -> f32 {
        let n = self.buf.len();
        let d = delay.clamp(1.0, (n - 1) as f32);
        let pos = (self.write as f32 + n as f32 - d) % n as f32;
        let i = pos as usize % n;
        let f = pos.fract();
        let a = self.buf.get(i).copied().unwrap_or(0.0);
        let b = self.buf.get((i + 1) % n).copied().unwrap_or(0.0);
        a + (b - a) * f
    }

    /// What was written a whole number of samples ago: [`DelayLine::read`] without the arithmetic
    /// in between, for a caller that reads many.
    pub fn tap(&self, delay: usize) -> f32 {
        let n = self.buf.len();
        self.buf.get((self.write + n - delay.clamp(1, n - 1)) % n).copied().unwrap_or(0.0)
    }

    pub fn write(&mut self, x: f32) {
        let n = self.buf.len();
        if let Some(s) = self.buf.get_mut(self.write) {
            *s = if x.is_finite() { x } else { 0.0 };
        }
        self.write = (self.write + 1) % n;
    }
}

struct Comb {
    line: DelayLine,
    len: f32,
    store: f32,
}

impl Comb {
    fn process(&mut self, x: f32, feedback: f32, damp: f32) -> f32 {
        let y = self.line.read(self.len);
        self.store = y * (1.0 - damp) + self.store * damp;
        self.line.write(x + self.store * feedback);
        y
    }
}

struct Allpass {
    line: DelayLine,
    len: f32,
}

impl Allpass {
    fn process(&mut self, x: f32) -> f32 {
        let y = self.line.read(self.len);
        self.line.write(x + y * 0.5);
        y - x
    }
}

/// Stereo Schroeder/Moorer reverb: eight damped combs into four allpasses per side.
pub struct Reverb {
    combs: [Vec<Comb>; 2],
    allpasses: [Vec<Allpass>; 2],
}

impl Reverb {
    pub fn new(sample_rate: f32) -> Self {
        const COMBS: [f32; 8] = [1116.0, 1188.0, 1277.0, 1356.0, 1422.0, 1491.0, 1557.0, 1617.0];
        const ALLPASSES: [f32; 4] = [556.0, 441.0, 341.0, 225.0];
        let scale = sample_rate / 44100.0;
        let side = |spread: f32| {
            let len = |l: f32| (l + spread) * scale;
            (
                COMBS.iter().map(|&l| Comb { line: DelayLine::new(len(l) as usize + 4), len: len(l), store: 0.0 }).collect::<Vec<_>>(),
                ALLPASSES.iter().map(|&l| Allpass { line: DelayLine::new(len(l) as usize + 4), len: len(l) }).collect::<Vec<_>>(),
            )
        };
        let (cl, al) = side(0.0);
        let (cr, ar) = side(23.0);
        Reverb { combs: [cl, cr], allpasses: [al, ar] }
    }

    /// `size` and `damp` are 0..1. Returns the wet signal only.
    pub fn process(&mut self, l: f32, r: f32, size: f32, damp: f32) -> (f32, f32) {
        let input = (l + r) * 0.015;
        let feedback = 0.7 + size.clamp(0.0, 1.0) * 0.28;
        let damp = damp.clamp(0.0, 1.0) * 0.4;
        let mut out = [0.0f32; 2];
        for (side, o) in out.iter_mut().enumerate() {
            if let (Some(combs), Some(aps)) = (self.combs.get_mut(side), self.allpasses.get_mut(side)) {
                let mut acc = combs.iter_mut().map(|c| c.process(input, feedback, damp)).sum::<f32>();
                for ap in aps {
                    acc = ap.process(acc);
                }
                *o = acc;
            }
        }
        (out[0], out[1])
    }
}

/// One step of a one-pole follower: `env` moves towards `target`, over `rise_s` on the way up
/// and `fall_s` on the way down.
pub fn follow(env: f32, target: f32, rise_s: f32, fall_s: f32, sample_rate: f32) -> f32 {
    let secs = if target > env { rise_s } else { fall_s };
    let next = target + (env - target) * (-1.0 / (secs.max(0.0001) * sample_rate)).exp();
    if next.is_finite() { next } else { 0.0 }
}

/// Feed-forward peak compressor with a shared (linked) stereo detector.
#[derive(Clone, Copy, Debug, Default)]
pub struct Compressor {
    env: f32,
}

impl Compressor {
    /// Returns the gain to apply to both channels.
    pub fn gain(&mut self, l: f32, r: f32, threshold_db: f32, ratio: f32, attack_s: f32, release_s: f32, sample_rate: f32) -> f32 {
        self.env = follow(self.env, l.abs().max(r.abs()), attack_s, release_s, sample_rate);
        let over = gain_to_db(self.env) - threshold_db;
        if over <= 0.0 { 1.0 } else { db_to_gain(-over * (1.0 - 1.0 / ratio.max(1.0))) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_and_gain_conversions() {
        assert!((note_hz(69.0) - 440.0).abs() < 1e-3);
        assert!((note_hz(57.0) - 220.0).abs() < 1e-3);
        assert!((db_to_gain(-6.0206) - 0.5).abs() < 1e-3);
        assert!((gain_to_db(db_to_gain(-12.0)) + 12.0).abs() < 1e-3);
        assert_eq!(pan_gains(0.0), (1.0, 1.0));
        assert_eq!(pan_gains(1.0), (0.0, 1.0));
        assert_eq!(pan_gains(-1.0), (1.0, 0.0));
    }

    #[test]
    fn oscillators_stay_bounded_and_periodic() {
        for wave in [Wave::Sine, Wave::Triangle, Wave::Saw, Wave::Square, Wave::Noise] {
            let mut o = Osc::default();
            let peak = (0..4410).map(|_| o.next(wave, 440.0 / 44100.0).abs()).fold(0.0, f32::max);
            assert!(peak > 0.5 && peak < 1.3, "{wave:?} peak {peak}");
        }
        let mut o = Osc::default();
        let zero_crossings =
            (0..44100).map(|_| o.next(Wave::Sine, 100.0 / 44100.0)).collect::<Vec<_>>().windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        assert!((99..=101).contains(&zero_crossings));
    }

    #[test]
    fn envelope_reaches_sustain_then_finishes() {
        let mut e = Env::new(Adsr { attack: 0.01, decay: 0.05, sustain: 0.5, release: 0.05 }, 1000.0);
        let mut last = 0.0;
        for _ in 0..500 {
            last = e.next();
        }
        assert!((last - 0.5).abs() < 0.01);
        e.release();
        for _ in 0..500 {
            last = e.next();
        }
        assert_eq!(last, 0.0);
        assert!(e.done());
    }

    #[test]
    fn svf_lowpass_attenuates_highs() {
        let rms = |hz: f32| {
            let (mut f, mut o) = (Svf::default(), Osc::default());
            let g = svf_g(500.0, 44100.0);
            (0..8820).map(|_| f.process(o.next(Wave::Sine, hz / 44100.0), g, 1.4).0.powi(2)).sum::<f32>().sqrt()
        };
        assert!(rms(100.0) > rms(5000.0) * 20.0);
    }

    #[test]
    fn biquad_peak_boosts_its_band() {
        let mut b = Biquad::default();
        b.set(BiquadKind::Peak, 1000.0, 1.0, 12.0, 44100.0);
        let mut o = Osc::default();
        let peak = (0..8820).map(|_| b.process(o.next(Wave::Sine, 1000.0 / 44100.0)).abs()).skip(4000).fold(0.0, f32::max);
        assert!((peak - db_to_gain(12.0)).abs() < 0.2, "{peak}");
    }

    #[test]
    fn magnitude_response_matches_the_filter() {
        let sr = 48000.0;
        let band = |kind: BiquadKind, hz: f32, q: f32, db: f32| {
            let mut b = Biquad::default();
            b.set(kind, hz, q, db, sr);
            b
        };
        let peak = band(BiquadKind::Peak, 1000.0, 1.0, 6.0);
        assert!((peak.magnitude_db(1000.0, sr) - 6.0).abs() < 0.01, "{}", peak.magnitude_db(1000.0, sr));
        assert!(peak.magnitude_db(20.0, sr).abs() < 0.05 && peak.magnitude_db(20000.0, sr).abs() < 0.05);
        let cut = band(BiquadKind::Peak, 300.0, 2.0, -12.0);
        assert!((cut.magnitude_db(300.0, sr) + 12.0).abs() < 0.01);
        let low = band(BiquadKind::LowShelf, 200.0, 0.7, 6.0);
        assert!((low.magnitude_db(20.0, sr) - 6.0).abs() < 0.1 && low.magnitude_db(10000.0, sr).abs() < 0.05);
        assert!((low.magnitude_db(200.0, sr) - 3.0).abs() < 0.1, "a shelf is half-way at its corner");
        let high = band(BiquadKind::HighShelf, 5000.0, 0.7, -9.0);
        assert!((high.magnitude_db(20000.0, sr) + 9.0).abs() < 0.1 && high.magnitude_db(50.0, sr).abs() < 0.05);
        // What it reports is what the filter does to a sine.
        let (mut b, mut o) = (peak, Osc::default());
        let heard = (0..9600).map(|_| b.process(o.next(Wave::Sine, 1500.0 / sr)).abs()).skip(4800).fold(0.0, f32::max);
        assert!((gain_to_db(heard) - peak.magnitude_db(1500.0, sr)).abs() < 0.05);
        assert_eq!([0, 1, 3, 4].map(|n| BiquadKind::eq_band(n, 5)), [BiquadKind::LowShelf, BiquadKind::Peak, BiquadKind::Peak, BiquadKind::HighShelf]);
    }

    #[test]
    fn delay_reverb_and_compressor_behave() {
        let mut d = DelayLine::new(64);
        let out: Vec<f32> = (0..20)
            .map(|i| {
                let y = d.read(10.0);
                d.write(if i == 0 { 1.0 } else { 0.0 });
                y
            })
            .collect();
        assert_eq!(out.iter().position(|&v| v > 0.5), Some(10));

        let mut rv = Reverb::new(44100.0);
        let mut energy = 0.0;
        for i in 0..44100 {
            let (l, r) = rv.process(if i == 0 { 1.0 } else { 0.0 }, 0.0, 0.8, 0.2);
            assert!(l.is_finite() && r.is_finite());
            if i > 22050 {
                energy += l * l + r * r;
            }
        }
        assert!(energy > 0.0, "reverb has a tail");

        let mut c = Compressor::default();
        let mut g = 1.0;
        for _ in 0..4410 {
            g = c.gain(1.0, 1.0, -20.0, 4.0, 0.001, 0.1, 44100.0);
        }
        assert!((gain_to_db(g) + 15.0).abs() < 0.5, "{}", gain_to_db(g));
    }

    #[test]
    fn ladder_rolls_off_steeply_resonates_and_stays_bounded() {
        let sr = 44100.0;
        let peak = |hz: f32, k: f32, amp: f32| {
            let (mut f, mut o) = (Ladder::default(), Osc::default());
            (0..8820).map(|_| f.process(amp * o.next(Wave::Sine, hz / sr), svf_g(1000.0, sr), k).abs()).skip(4410).fold(0.0, f32::max)
        };
        assert!((gain_to_db(peak(100.0, 0.0, 0.1)) + 20.0).abs() < 0.5, "the pass band is left alone");
        let octave = gain_to_db(peak(4000.0, 0.0, 0.1)) - gain_to_db(peak(8000.0, 0.0, 0.1));
        assert!((octave - 24.0).abs() < 3.0, "four poles: {octave} dB per octave");
        assert!(peak(1000.0, 3.5, 0.01) > 4.0 * peak(1000.0, 0.0, 0.01), "feedback lifts the corner");
        for (k, amp) in [(4.0, 100.0), (40.0, 1.0), (f32::NAN, 1.0), (1.0, f32::INFINITY)] {
            assert!(peak(1000.0, k, amp) <= 1.0, "{k} {amp}");
        }
    }

    #[test]
    fn hilbert_outputs_are_a_quarter_cycle_apart_at_the_same_level() {
        let sr = 44100.0;
        for hz in [60.0, 440.0, 3000.0, 15000.0] {
            let (mut h, mut o) = (Hilbert::default(), Osc::default());
            // The envelope of the pair is flat for a steady sine only if the two are in quadrature.
            let envelope: Vec<f32> = (0..22050).map(|_| h.process(o.next(Wave::Sine, hz / sr))).skip(11025).map(|(i, q)| i.hypot(q)).collect();
            let (lo, hi) = envelope.iter().fold((f32::MAX, 0.0f32), |(lo, hi), e| (lo.min(*e), hi.max(*e)));
            assert!(lo > 0.98 && hi < 1.02, "{hz} Hz: {lo}..{hi}");
        }
        assert_eq!(Hilbert::default().process(f32::NAN), (0.0, 0.0));
    }

    #[test]
    fn buffer_interpolates_and_tolerates_out_of_range() {
        let b = AudioBuffer { sample_rate: 8, channels: vec![vec![0.0, 1.0]] };
        assert_eq!(b.frame_at(0.5), (0.5, 0.5));
        assert_eq!(b.frame_at(99.0), (0.0, 0.0));
        assert_eq!(AudioBuffer::default().frame_at(0.0), (0.0, 0.0));
    }
}
