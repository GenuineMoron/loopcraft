//! Cutting a sample into slices: into equal parts, or at its transients. The transients come from
//! an energy onset detector: the level of the sample in short hops, the rise from one hop to the
//! next as the detection function, and its local maxima as the onsets (the energy-based detector
//! of Bello et al., "A Tutorial on Onset Detection in Music Signals", IEEE Trans. Speech and Audio
//! Processing 13(5), 2005).

use crate::AudioBuffer;

/// Where a transient starts, and how strong it is next to the strongest of its sample (0..1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Onset {
    pub frame: usize,
    pub strength: f32,
}

/// The length of a hop, in seconds.
const HOP_SECS: f32 = 0.005;
/// An onset is the strongest rise within this many hops on either side (50 ms).
const GAP: usize = 10;
/// Rises below this share of the strongest are noise, not onsets.
const FLOOR: f32 = 0.02;
/// An onset starts at the first frame this far up its hop's peak.
const ATTACK: f32 = 0.25;

/// The transients of `buf`, in order.
pub fn onsets(buf: &AudioBuffer) -> Vec<Onset> {
    let frames = buf.frames();
    let hop = ((buf.sample_rate as f32 * HOP_SECS) as usize).max(16);
    let amp = |frame: usize| buf.channels.iter().filter_map(|c| c.get(frame)).fold(0.0f32, |m, s| m.max(s.abs()));
    // The RMS level of every hop, over all channels.
    let level: Vec<f32> = (0..frames.div_ceil(hop))
        .map(|i| {
            let sum: f32 = buf.channels.iter().filter_map(|c| c.get(i * hop..((i + 1) * hop).min(frames))).flatten().map(|s| s * s).sum();
            if sum.is_finite() { (sum / hop as f32).sqrt() } else { 0.0 }
        })
        .collect();
    let at = |i: usize| level.get(i).copied().unwrap_or(0.0);
    let rise = |i: usize| at(i) - if i > 0 { at(i - 1) } else { 0.0 };
    let top = (0..level.len()).map(rise).fold(0.0, f32::max);
    let mut found = Vec::new();
    for i in 0..level.len() {
        let r = rise(i);
        // Of equal rises the first is the onset.
        if r > 0.0 && r >= top * FLOOR && (i.saturating_sub(GAP)..i).all(|j| rise(j) < r) && (i + 1..=i + GAP).all(|j| rise(j) <= r) {
            // The hop only says roughly where: the attack is where the sample first comes up.
            let (from, to) = (i.saturating_sub(1) * hop, ((i + 1) * hop).min(frames));
            let peak = (from..to).map(amp).fold(0.0, f32::max);
            found.push(Onset { frame: (from..to).find(|&f| amp(f) >= peak * ATTACK).unwrap_or(from), strength: r / top });
        }
    }
    found
}

/// How a sample is cut into slices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slicing<'a> {
    /// Into this many equal parts.
    Equal(usize),
    /// At the start of the sample and at every onset at least this strong.
    Onsets(&'a [Onset], f32),
}

impl Slicing<'_> {
    fn start(&self, frames: usize, index: usize) -> Option<usize> {
        match *self {
            Slicing::Equal(count) => (index < count).then(|| (index as u64 * frames as u64 / count as u64) as usize),
            Slicing::Onsets(..) if index == 0 => Some(0),
            Slicing::Onsets(onsets, floor) => onsets.iter().filter(|o| o.strength >= floor && o.frame > 0 && o.frame < frames).nth(index - 1).map(|o| o.frame),
        }
    }

    /// The frames of slice `index` of a sample `frames` long, end exclusive: it runs to the start
    /// of the next slice. `None` past the last slice, and for one too short to hold a frame.
    pub fn bounds(&self, frames: usize, index: usize) -> Option<(usize, usize)> {
        let from = self.start(frames, index)?;
        let to = self.start(frames, index.saturating_add(1)).unwrap_or(frames);
        (to > from).then_some((from, to))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decaying bursts at the given frames and levels, in a second of silence at 8 kHz.
    fn clicks(at: &[(usize, f32)]) -> AudioBuffer {
        let mut x = vec![0.0f32; 8000];
        for &(frame, level) in at {
            for (t, s) in x.iter_mut().skip(frame).take(120).enumerate() {
                *s += level * (-(t as f32) / 20.0).exp() * if t % 2 == 0 { 1.0 } else { -1.0 };
            }
        }
        AudioBuffer { sample_rate: 8000, channels: vec![x] }
    }

    #[test]
    fn a_click_train_is_found_click_by_click() {
        let train = [(1000, 1.0), (3010, 0.5), (4537, 1.0), (7000, 0.2)];
        let found = onsets(&clicks(&train));
        assert_eq!(found.iter().map(|o| o.frame).collect::<Vec<_>>(), train.map(|(frame, _)| frame));
        for (o, (_, level)) in found.iter().zip(train) {
            assert!((o.strength - level).abs() < 0.1, "{o:?} for a click at {level}");
        }
        // The sensitivity picks them by strength; the sample's start is always a slice.
        let frames = |floor: f32| (0..9).map_while(|i| Slicing::Onsets(&found, floor).bounds(8000, i)).collect::<Vec<_>>();
        assert_eq!(frames(0.0), [(0, 1000), (1000, 3010), (3010, 4537), (4537, 7000), (7000, 8000)]);
        assert_eq!(frames(0.4), [(0, 1000), (1000, 3010), (3010, 4537), (4537, 8000)]);
        assert_eq!(frames(0.9), [(0, 1000), (1000, 4537), (4537, 8000)]);
        assert_eq!(frames(2.0), [(0, 8000)]);
    }

    #[test]
    fn clicks_too_close_are_one_onset_and_a_click_on_a_tail_still_counts() {
        // 20 ms apart: one transient. On top of a held tone: still found, within a hop.
        let found = onsets(&clicks(&[(2000, 1.0), (2160, 0.9)]));
        assert_eq!(found.iter().map(|o| o.frame).collect::<Vec<_>>(), [2000]);
        let mut tone = clicks(&[(4000, 1.0)]);
        for (i, s) in tone.channels[0].iter_mut().enumerate() {
            *s += 0.2 * (i as f32 * 0.3).sin();
        }
        let found = onsets(&tone);
        assert!(found.iter().any(|o| o.strength > 0.9 && (3960..=4000).contains(&o.frame)), "{found:?}");
    }

    #[test]
    fn silence_stubs_and_ragged_input_have_no_onsets_and_never_panic() {
        assert!(onsets(&AudioBuffer::default()).is_empty());
        assert!(onsets(&AudioBuffer { sample_rate: 0, channels: vec![vec![0.0; 100]] }).is_empty());
        assert!(onsets(&AudioBuffer { sample_rate: 44100, channels: vec![vec![0.0; 5000], vec![]] }).is_empty());
        let _ = onsets(&AudioBuffer { sample_rate: 48000, channels: vec![vec![f32::NAN; 900], vec![1.0; 3]] });
        let _ = onsets(&AudioBuffer { sample_rate: u32::MAX, channels: vec![vec![1.0; 7]] });
    }

    #[test]
    fn equal_slices_cover_the_sample_without_gaps() {
        let parts = |count: usize, frames: usize| (0..70).map_while(|i| Slicing::Equal(count).bounds(frames, i)).collect::<Vec<_>>();
        assert_eq!(parts(4, 1000), [(0, 250), (250, 500), (500, 750), (750, 1000)]);
        assert_eq!(parts(3, 10), [(0, 3), (3, 6), (6, 10)]);
        assert_eq!(parts(1, 5), [(0, 5)]);
        assert!(parts(0, 100).is_empty() && parts(4, 0).is_empty());
        assert_eq!(Slicing::Equal(64).bounds(1 << 28, 63), Some((63 << 22, 1 << 28)), "no overflow on a long sample");
        assert_eq!(Slicing::Equal(8).bounds(4, usize::MAX), None);
    }
}
