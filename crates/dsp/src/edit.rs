//! Sample editing: every edit is a pure function of the audio and a range of its frames, and
//! returns new audio. Nothing here is more than arithmetic on samples: gains, ramps (linear, or
//! the equal-power sine and cosine pair), a mean, a mirror, and a crossfade.

use std::f32::consts::FRAC_PI_2;

use crate::{AudioBuffer, db_to_gain};

/// The shape of a fade.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Curve {
    #[default]
    Linear,
    /// A quarter sine: two of them crossing keep the power of unrelated material steady.
    EqualPower,
}

impl Curve {
    /// The gain `t` (0..1) of the way through a fade in.
    pub fn gain(self, t: f32) -> f32 {
        match self {
            Curve::Linear => t,
            Curve::EqualPower => (t * FRAC_PI_2).sin(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    /// Keeps the range and drops the rest.
    Trim,
    /// Drops the range and closes the gap.
    Delete,
    Silence,
    FadeIn(Curve),
    FadeOut(Curve),
    Reverse,
    /// Scales the range so its peak is at this level in dBFS (at most 0).
    Normalize(f32),
    /// Decibels.
    Gain(f32),
    /// Takes each channel's mean out of the range.
    RemoveDc,
    /// Makes the range loop seamlessly: its last frames (this many, see [`loop_fade`]) cross over
    /// into its first ones, so the loop that starts after those ends where it starts.
    CrossfadeLoop(usize),
    /// Averages the channels of the whole file into one.
    Mono,
}

impl Edit {
    /// Whether the edit moves audio in time, so positions in the old file mean nothing in the new one.
    pub fn changes_length(self) -> bool {
        matches!(self, Edit::Trim | Edit::Delete)
    }
}

/// How many frames [`Edit::CrossfadeLoop`] crosses over when asked for `want` in a range of
/// `from..to`: at most half the range. The seamless loop is `from + loop_fade(..)..to`.
pub fn loop_fade(from: usize, to: usize, want: usize) -> usize {
    want.min(to.saturating_sub(from) / 2)
}

/// `buf` with `edit` applied to the frames `from..to` (held to the file, in either order). What
/// comes out is playable whatever went in: finite and within full scale.
pub fn apply(buf: &AudioBuffer, edit: Edit, from: usize, to: usize) -> AudioBuffer {
    let frames = buf.frames();
    let (from, to) = (from.min(to).min(frames), from.max(to).min(frames));
    let mut out = buf.clone();
    if edit == Edit::Mono {
        let count = buf.channels.len().max(1) as f32;
        out.channels = vec![(0..frames).map(|i| buf.channels.iter().filter_map(|c| c.get(i)).sum::<f32>() / count).collect()];
    }
    // One gain for all channels, so the stereo image stays.
    let peak = buf.channels.iter().filter_map(|c| c.get(from..to)).flatten().fold(0.0f32, |m, s| m.max(s.abs()));
    for channel in &mut out.channels {
        match edit {
            Edit::Trim => {
                channel.truncate(to);
                channel.drain(..from.min(channel.len()));
            }
            Edit::Delete => drop(channel.drain(from.min(channel.len())..to.min(channel.len()))),
            _ => {
                if let Some(span) = channel.get_mut(from..to) {
                    shape(span, edit, peak);
                }
            }
        }
    }
    for s in out.channels.iter_mut().flatten() {
        *s = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
    }
    out
}

/// The edits that leave every frame where it is, on one channel's range. `peak` is the range's
/// peak over all channels.
fn shape(span: &mut [f32], edit: Edit, peak: f32) {
    let scale = |span: &mut [f32], gain: f32| span.iter_mut().for_each(|s| *s *= gain);
    let last = span.len().saturating_sub(1).max(1) as f32;
    match edit {
        Edit::Silence => span.fill(0.0),
        Edit::Reverse => span.reverse(),
        Edit::Gain(db) => scale(span, db_to_gain(db)),
        Edit::Normalize(db) if peak > 0.0 => scale(span, db_to_gain(db.min(0.0)) / peak),
        Edit::FadeIn(curve) => span.iter_mut().enumerate().for_each(|(i, s)| *s *= curve.gain(i as f32 / last)),
        Edit::FadeOut(curve) => span.iter_mut().enumerate().for_each(|(i, s)| *s *= curve.gain(1.0 - i as f32 / last)),
        Edit::RemoveDc => {
            let mean = (span.iter().map(|s| f64::from(*s)).sum::<f64>() / span.len().max(1) as f64) as f32;
            span.iter_mut().for_each(|s| *s -= mean);
        }
        Edit::CrossfadeLoop(want) => {
            let fade = loop_fade(0, span.len(), want);
            let (head, tail) = span.split_at_mut(span.len() - fade);
            // The tail ends on the frame before the loop's first: `head[fade - 1]`.
            for (i, (end, start)) in tail.iter_mut().zip(head.iter()).enumerate() {
                let t = (i + 1) as f32 / fade as f32;
                *end = *end * Curve::EqualPower.gain(1.0 - t) + *start * Curve::EqualPower.gain(t);
            }
        }
        Edit::Trim | Edit::Delete | Edit::Mono | Edit::Normalize(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stereo(frames: usize) -> AudioBuffer {
        let wave = |phase: f32| (0..frames).map(|i| (i as f32 * 0.37 + phase).sin() * 0.5).collect();
        AudioBuffer { sample_rate: 8000, channels: vec![wave(0.0), wave(1.3)] }
    }

    #[test]
    fn trim_and_delete_keep_and_drop_the_range() {
        let buf = stereo(100);
        let kept = apply(&buf, Edit::Trim, 20, 50);
        let cut = apply(&buf, Edit::Delete, 20, 50);
        assert_eq!((kept.frames(), cut.frames(), kept.sample_rate), (30, 70, 8000));
        for c in 0..2 {
            assert_eq!(kept.channels[c][..], buf.channels[c][20..50]);
            assert_eq!((&cut.channels[c][..20], &cut.channels[c][20..]), (&buf.channels[c][..20], &buf.channels[c][50..]));
        }
        // A range given backwards or past the end is the range it covers; an empty one changes nothing.
        assert_eq!(apply(&buf, Edit::Trim, 500, 80).frames(), 20);
        assert_eq!(apply(&buf, Edit::Delete, 40, 40), buf);
        assert!(Edit::Trim.changes_length() && Edit::Delete.changes_length() && !Edit::Reverse.changes_length());
    }

    #[test]
    fn silence_reverse_and_gain_touch_only_the_range() {
        let buf = stereo(100);
        for edit in [Edit::Silence, Edit::Reverse, Edit::Gain(-6.0206)] {
            let out = apply(&buf, edit, 10, 60);
            assert_eq!(out.frames(), 100);
            for (was, now) in buf.channels.iter().zip(&out.channels) {
                assert_eq!((&was[..10], &was[60..]), (&now[..10], &now[60..]), "{edit:?}");
                for i in 10..60 {
                    let want = match edit {
                        Edit::Silence => 0.0,
                        Edit::Reverse => was[69 - i],
                        _ => was[i] * 0.5,
                    };
                    assert!((now[i] - want).abs() < 1e-4, "{edit:?} at {i}");
                }
            }
        }
        assert_eq!(apply(&apply(&buf, Edit::Reverse, 0, 100), Edit::Reverse, 0, 100), buf);
    }

    #[test]
    fn fades_ramp_from_and_to_nothing_on_either_curve() {
        let flat = AudioBuffer { sample_rate: 8000, channels: vec![vec![1.0; 101]] };
        let fade = |edit| apply(&flat, edit, 0, 101).channels.swap_remove(0);
        let (line, power) = (fade(Edit::FadeIn(Curve::Linear)), fade(Edit::FadeIn(Curve::EqualPower)));
        assert_eq!((line[0], line[100], power[0]), (0.0, 1.0, 0.0));
        assert!((line[50] - 0.5).abs() < 1e-6 && (power[50] - 0.5f32.sqrt()).abs() < 1e-5 && (power[100] - 1.0).abs() < 1e-6);
        assert!(line.windows(2).chain(power.windows(2)).all(|w| w[1] >= w[0]));
        for curve in [Curve::Linear, Curve::EqualPower] {
            let (up, mut down) = (fade(Edit::FadeIn(curve)), fade(Edit::FadeOut(curve)));
            down.reverse();
            assert!(up.iter().zip(&down).all(|(a, b)| (a - b).abs() < 1e-6), "a fade out is a fade in, mirrored");
        }
        // One frame fades without dividing by nothing.
        assert!(apply(&flat, Edit::FadeOut(Curve::Linear), 5, 6).channels[0][5].is_finite());
    }

    #[test]
    fn normalise_reaches_the_peak_asked_for_and_dc_removal_centres_the_range() {
        let quiet = apply(&stereo(400), Edit::Gain(-20.0), 0, 400);
        let full = apply(&quiet, Edit::Normalize(0.0), 0, 400);
        let lower = apply(&quiet, Edit::Normalize(-6.0206), 0, 400);
        assert!((full.peak() - 1.0).abs() < 1e-5 && (lower.peak() - 0.5).abs() < 1e-4, "{} {}", full.peak(), lower.peak());
        // Both channels by the same gain; a level above full scale is full scale; silence stays silent.
        let ratio = |c: usize| full.channels[c][7] / quiet.channels[c][7];
        assert!((ratio(0) - ratio(1)).abs() < 1e-3);
        assert!((apply(&quiet, Edit::Normalize(12.0), 0, 400).peak() - 1.0).abs() < 1e-5);
        let silent = AudioBuffer { sample_rate: 8000, channels: vec![vec![0.0; 50]] };
        assert_eq!(apply(&silent, Edit::Normalize(0.0), 0, 50), silent);

        let mut offset = stereo(800);
        offset.channels[0].iter_mut().for_each(|s| *s += 0.25);
        let centred = apply(&offset, Edit::RemoveDc, 0, 800);
        let mean = |c: &[f32]| c.iter().sum::<f32>() / c.len() as f32;
        assert!(mean(&offset.channels[0]) > 0.2 && mean(&centred.channels[0]).abs() < 1e-5 && mean(&centred.channels[1]).abs() < 1e-5);
    }

    #[test]
    fn a_crossfaded_range_loops_without_a_step() {
        // 10.3 periods in the range: the wave is nowhere near where it began when the range ends.
        let frames = 1000;
        let wave: Vec<f32> = (0..frames + 200).map(|i| (i as f32 * std::f32::consts::TAU * 10.3 / frames as f32).sin() * 0.8).collect();
        let buf = AudioBuffer { sample_rate: 8000, channels: vec![wave.clone()] };
        let (from, to) = (100, 100 + frames);
        let out = apply(&buf, Edit::CrossfadeLoop(200), from, to).channels.swap_remove(0);
        let start = from + loop_fade(from, to, 200);
        assert_eq!(start, 300);
        let natural = wave.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!((wave[to - 1] - wave[start]).abs() > 3.0 * natural, "untouched, the loop steps at its seam");
        assert!((out[to - 1] - out[start]).abs() <= natural * 1.01, "crossfaded, it does not: {}", (out[to - 1] - out[start]).abs());
        let step = out[from..to].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(step < natural * 2.5, "and the crossfade itself is smooth: {step}");
        assert_eq!((&out[..to - 200], &out[to..]), (&wave[..to - 200], &wave[to..]), "only the tail of the range changed");
        // More than half the range is half the range; no frames at all changes nothing.
        assert_eq!(loop_fade(0, 10, 99), 5);
        assert_eq!(apply(&buf, Edit::CrossfadeLoop(0), from, to), buf);
        assert_eq!(apply(&buf, Edit::CrossfadeLoop(50), 7, 7), buf);
    }

    #[test]
    fn mono_averages_the_channels_and_broken_audio_comes_out_playable() {
        let mut buf = stereo(64);
        let mono = apply(&buf, Edit::Mono, 3, 9);
        assert_eq!((mono.channels.len(), mono.frames()), (1, 64));
        assert!((mono.channels[0][20] - (buf.channels[0][20] + buf.channels[1][20]) / 2.0).abs() < 1e-6);
        assert_eq!(apply(&mono, Edit::Mono, 0, 64), mono);

        buf.channels[0][5] = f32::NAN;
        buf.channels[1].truncate(10);
        for edit in [Edit::Trim, Edit::Delete, Edit::Gain(60.0), Edit::Normalize(0.0), Edit::RemoveDc, Edit::CrossfadeLoop(9), Edit::Mono, Edit::Reverse] {
            let out = apply(&buf, edit, 2, 40);
            assert!(out.channels.iter().flatten().all(|s| s.is_finite() && s.abs() <= 1.0), "{edit:?}");
        }
        assert_eq!(apply(&AudioBuffer::default(), Edit::Trim, 0, 9), AudioBuffer::default());
    }
}
