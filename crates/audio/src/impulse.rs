//! The Convolution Reverb's impulse responses. None is a recording: each is synthesised from the
//! effect's parameters, the same every time. A room, a hall and a plate are noise under a decay
//! envelope (the diffuse tail, after Moorer, "About this reverberation business", CMJ 3, 1979)
//! with a handful of early reflections ahead of it; a spring is a pulse going round a loop of
//! all-pass filters, which smear it a little more on every trip. A low-pass that closes as the
//! tail goes on stands for the air and the walls taking the highs first.
//!
//! Making a response ready takes a transform per 512 taps, so the renderer never does it: whoever
//! owns the renderer has them made ([`Impulses::build`]; the session on its worker, an offline
//! render before its first block) and hands them over, and until they arrive a reverb plays the
//! nearest response there is, or nothing but the dry signal.
//!
//! A reverb goes over to a new response in a short fade, and lets go of the old one as it ends:
//! the last few responses replaced are kept here for that long, so that the audio thread is not
//! the one to free them.
//!
//! The responses follow what the project stores. An automation clip on the space, size or decay
//! cannot have them remade block by block: while one plays, the stored values are heard.

use std::f32::consts::TAU;
use std::sync::Arc;

use loopcraft_dsp::{Impulse, Noise};
use loopcraft_project::{Plugin, PluginKind, Project, convolution as cv};

/// What sets one space apart from another.
struct Space {
    /// The early reflections: how many, and when the last one arrives at full size, in seconds.
    early: usize,
    spread: f32,
    /// How long the tail takes to build up at full size, in seconds.
    build: f32,
    /// The low-pass on the response: where it starts and where it has closed to by the end, in Hz.
    bright: f32,
    dark: f32,
    /// The high-pass on the response, in Hz.
    low: f32,
    /// For a spring, the seconds a pulse takes round it at full size; 0 for a space of air.
    spring: f32,
}

/// Room, hall, plate, spring.
const SPACES: [Space; 4] = [
    Space { early: 12, spread: 0.04, build: 0.004, bright: 12000.0, dark: 3000.0, low: 120.0, spring: 0.0 },
    Space { early: 8, spread: 0.11, build: 0.05, bright: 9000.0, dark: 1500.0, low: 80.0, spring: 0.0 },
    Space { early: 0, spread: 0.0, build: 0.002, bright: 16000.0, dark: 5000.0, low: 200.0, spring: 0.0 },
    Space { early: 0, spread: 0.0, build: 0.0, bright: 5500.0, dark: 3000.0, low: 150.0, spring: 0.06 },
];

/// The level of the first early reflection over that of a sample of the tail.
const EARLY: f32 = 5.0;
/// The all-passes in a spring's loop at 44.1 kHz, and their coefficient.
const SPRING_STAGES: f32 = 120.0;
const SPRING_COEF: f32 = 0.6;

/// What a response is made from: the space, its size (0..1) and its decay in seconds.
pub(crate) type Key = (usize, f32, f32);

fn key(p: &Plugin) -> Option<Key> {
    (p.kind == PluginKind::Convolution).then(|| (p.get(cv::IMPULSE) as usize, p.get(cv::SIZE), p.get(cv::DECAY)))
}

/// The responses `project` plays.
fn wanted(project: &Project) -> impl Iterator<Item = Key> {
    project.mixer.iter().flat_map(|insert| &insert.effects).filter_map(|slot| key(&slot.plugin))
}

/// A pulse going round a loop of `period` samples: every trip takes `gain` off its level and puts
/// it through the all-passes once more, which hold the high frequencies back longer.
fn spring(out: &mut [f32], period: f32, gain: f32, stages: usize) {
    let mut line = vec![0.0f32; (period as usize).max(2)];
    let mut stages = vec![0.0f32; stages];
    let mut at = 0;
    for (i, s) in out.iter_mut().enumerate() {
        let mut x = line.get(at).copied().unwrap_or(0.0) + if i == 0 { 1.0 } else { 0.0 };
        for z in &mut stages {
            let y = SPRING_COEF * x + *z;
            *z = x - SPRING_COEF * y;
            x = y;
        }
        *s = x;
        if let Some(kept) = line.get_mut(at) {
            *kept = x * gain;
        }
        at = (at + 1) % line.len();
    }
}

/// One side's response at `rate`, `decay` seconds long and of unit energy: noise comes out of
/// the reverb as loud as it went in, whatever the space.
pub(crate) fn taps((space, size, decay): Key, rate: f32, side: usize) -> Vec<f32> {
    let Some(shape) = SPACES.get(space) else { return Vec::new() };
    // The parameters arrive clamped; a response is not left to rely on it.
    let within = |x: f32, lo: f32, hi: f32| if x.is_finite() { x.clamp(lo, hi) } else { lo };
    let frames = within(decay, 0.05, cv::MAX_DECAY) * rate;
    let scale = 0.4 + 1.6 * within(size, 0.0, 1.0);
    // Each side has its own noise, which is what makes the reverb wide.
    let mut noise = Noise(0x5EED + (space * 2 + side) as u32 * 7919);
    let mut out = vec![0.0f32; (frames as usize).max(1)];
    if shape.spring > 0.0 {
        // The sides are two springs of slightly different length.
        let period = shape.spring * scale * (1.0 + 0.07 * side as f32) * rate;
        spring(&mut out, period, 10f32.powf(-3.0 * period / frames), ((SPRING_STAGES * rate / 44100.0) as usize).clamp(1, 1000));
    } else {
        // The tail builds up, then falls by 60 dB over its length.
        let (fall, rise) = ((-6.908 / frames).exp(), (-1.0 / (shape.build * scale * rate)).exp());
        let (mut level, mut gap) = (1.0, 1.0);
        for s in &mut out {
            *s = noise.next() * level * (1.0 - gap);
            level *= fall;
            gap *= rise;
        }
        // The early reflections come closer together at first, each weaker than the one before.
        for n in 0..shape.early {
            let at = shape.spread * scale * ((n as f32 + 1.0 + 0.4 * noise.next()) / shape.early as f32).powf(1.3);
            let gain = EARLY * 0.85f32.powi(n as i32) * if noise.next() < 0.0 { -1.0 } else { 1.0 };
            if let Some(s) = out.get_mut((at * rate) as usize) {
                *s += gain;
            }
        }
    }
    let (mut hz, closing) = (shape.bright, (shape.dark / shape.bright).powf(1.0 / frames.max(1.0)));
    let rumble = 1.0 - (-TAU * shape.low / rate).exp();
    let (mut smooth, mut below) = (0.0f32, 0.0f32);
    for s in &mut out {
        smooth += (*s - smooth) * (1.0 - (-TAU * hz / rate).exp());
        below += (smooth - below) * rumble;
        *s = smooth - below;
        hz *= closing;
    }
    let energy = out.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>().sqrt() as f32;
    let gain = if energy.is_finite() && energy > 0.0 { 1.0 / energy } else { 0.0 };
    for s in &mut out {
        *s *= gain;
    }
    out
}

#[derive(Clone)]
struct Entry {
    key: Key,
    /// Left and right.
    sides: Arc<[Impulse; 2]>,
}

/// How many replaced responses are kept: more than are made while one fade lasts.
const KEPT: usize = 8;

/// The impulse responses of a project's convolution reverbs, made for one sample rate.
#[derive(Default)]
pub struct Impulses {
    rate: f32,
    made: Vec<Entry>,
    /// The responses last replaced, newest first: a reverb may still be fading out of one.
    replaced: Vec<Entry>,
}

impl Impulses {
    /// The sample rate these were made for.
    pub fn rate(&self) -> f32 {
        self.rate
    }

    /// Whether these are exactly the responses `project` plays: nothing to make and nothing to drop.
    pub fn fits(&self, project: &Project) -> bool {
        wanted(project).all(|key| self.made.iter().any(|e| e.key == key)) && self.made.iter().all(|e| wanted(project).any(|key| key == e.key))
    }

    /// The responses `project` plays at `rate`: those of `old` that still serve, the others made
    /// here. This is the slow part, so never call it holding the renderer lock.
    pub fn build(project: &Project, rate: f32, old: &Impulses) -> Impulses {
        let mut made: Vec<Entry> = Vec::new();
        for key in wanted(project) {
            if made.iter().any(|e| e.key == key) {
                continue;
            }
            let kept = old.made.iter().find(|e| old.rate == rate && e.key == key).cloned();
            made.push(kept.unwrap_or_else(|| Entry { key, sides: Arc::new([0, 1].map(|side| Impulse::new(&taps(key, rate, side)))) }));
        }
        let gone = old.made.iter().chain(&old.replaced).filter(|e| old.rate == rate && !made.iter().any(|kept| kept.key == e.key));
        let replaced = gone.take(KEPT).cloned().collect();
        Impulses { rate, made, replaced }
    }

    /// The response `plugin` plays: while that one is still being made, the nearest there is, of
    /// its own space if any.
    pub(crate) fn get(&self, plugin: &Plugin) -> Option<&Arc<[Impulse; 2]>> {
        let (space, size, decay) = key(plugin)?;
        let off = |e: &Entry| (e.key.1 - size).abs() + (e.key.2 - decay).abs() + if e.key.0 == space { 0.0 } else { 100.0 };
        self.made.iter().min_by(|a, b| off(a).total_cmp(&off(b))).map(|e| &e.sides)
    }
}
