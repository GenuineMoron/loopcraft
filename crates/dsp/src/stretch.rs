//! Offline time-stretching by WSOLA (waveform-similarity overlap-add; Verhelst and Roelands, "An
//! overlap-add technique based on waveform similarity", ICASSP 1993). Hann-windowed grains are laid
//! down one hop apart; each is read from near where the ratio puts it in the input, nudged to where
//! the input best continues the grain before it, so periods stay whole and the pitch stays put.

use crate::AudioBuffer;

/// Ratios beyond this (or below its inverse) are clamped; a ratio that is not a number is 1.
pub const MAX_RATIO: f64 = 16.0;
/// The longest result, as the decoder caps the longest file.
const MAX_FRAMES: usize = 1 << 28;
/// Half a grain, in seconds: long enough to hold a period of a bass note.
const HOP_SECS: f64 = 0.02;
/// The first pass of the similarity search looks at every `COARSE`th offset and sample.
const COARSE: usize = 4;

/// `input` made `ratio` times as long at the same pitch.
pub fn stretch(input: &AudioBuffer, ratio: f64) -> AudioBuffer {
    let ratio = if ratio.is_finite() { ratio.clamp(1.0 / MAX_RATIO, MAX_RATIO) } else { 1.0 };
    let frames = input.frames();
    let len = ((frames as f64 * ratio).round() as usize).min(MAX_FRAMES);
    // A whole number of coarse steps, so that the search always tries the unmoved grain.
    let hop = ((f64::from(input.sample_rate) * HOP_SECS) as usize).clamp(64, 4096) / (2 * COARSE) * (2 * COARSE);
    let (step, reach) = (hop as i64, (hop / 2) as i64);
    let window: Vec<f32> = (0..2 * hop).map(|i| 0.5 - 0.5 * (std::f32::consts::PI * i as f32 / hop as f32).cos()).collect();

    // The search listens to all channels at once and moves them together.
    let mono: Vec<f32> = (0..frames).map(|i| input.channels.iter().filter_map(|c| c.get(i)).sum()).collect();
    let at = |i: i64| usize::try_from(i).ok().and_then(|i| mono.get(i)).copied().unwrap_or(0.0);
    let unlike = |a: i64, b: i64, every: usize| (0..step).step_by(every).map(|i| (at(a + i) - at(b + i)).powi(2)).sum::<f32>();

    let mut out = vec![vec![0.0f32; len]; input.channels.len()];
    // The first grain is centred on the first frame, so the result starts as the input does.
    let mut read = -step;
    for grain in 0..=len.div_ceil(hop) {
        let write = (grain as i64 - 1) * step;
        if grain > 0 {
            // Where the last grain would carry on, and where the ratio says this one belongs.
            let (natural, nominal) = (read + step, (write as f64 / ratio).round() as i64);
            // The offset in `range` whose hop is most like the natural one; the smallest of equals.
            let best = |range: std::ops::RangeInclusive<i64>, every: usize| {
                let scored = range.step_by(every).map(|offset| (unlike(nominal + offset, natural, every), offset));
                scored.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.abs().cmp(&b.1.abs()))).map_or(0, |(_, offset)| offset)
            };
            let near = best(-reach..=reach, COARSE);
            read = nominal + best(near - (COARSE as i64 - 1)..=near + (COARSE as i64 - 1), 1);
        }
        for (source, mixed) in input.channels.iter().zip(&mut out) {
            for (i, gain) in (0..).zip(&window) {
                let (Ok(from), Ok(to)) = (usize::try_from(read + i), usize::try_from(write + i)) else { continue };
                if let (Some(s), Some(m)) = (source.get(from), mixed.get_mut(to)) {
                    *m += s * gain;
                }
            }
        }
    }
    AudioBuffer { sample_rate: input.sample_rate, channels: out }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 8000;

    fn sine(hz: f32, frames: usize) -> AudioBuffer {
        let wave = |phase: f32| (0..frames).map(|i| (i as f32 * hz * std::f32::consts::TAU / RATE as f32 + phase).sin() * 0.5).collect();
        AudioBuffer { sample_rate: RATE, channels: vec![wave(0.0), wave(1.0)] }
    }

    /// The frequency of the middle half of the left side, from its rising zero crossings.
    fn pitch(buf: &AudioBuffer) -> f32 {
        let middle = &buf.channels[0][buf.frames() / 4..buf.frames() * 3 / 4];
        middle.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32 * RATE as f32 / middle.len() as f32
    }

    #[test]
    fn stretching_changes_the_length_and_keeps_the_pitch() {
        let input = sine(440.0, 8000);
        for ratio in [0.5, 0.8, 1.25, 2.0] {
            let out = stretch(&input, ratio);
            assert_eq!((out.sample_rate, out.channels.len(), out.frames()), (RATE, 2, (8000.0 * ratio) as usize), "ratio {ratio}");
            assert!((pitch(&out) / 440.0 - 1.0).abs() < 0.02, "ratio {ratio} plays {} Hz", pitch(&out));
            // No holes and no pile-ups where the grains meet.
            let level = |from: usize| out.channels[1][from..from + 400].iter().map(|s| s * s).sum::<f32>() / 400.0;
            for from in (400..out.frames() - 800).step_by(400) {
                assert!((0.08..0.18).contains(&level(from)), "ratio {ratio}: mean square {} at {from}", level(from));
            }
            assert!(out.peak() < 0.75);
        }
    }

    #[test]
    fn a_ratio_of_one_changes_nothing() {
        let input = sine(313.0, 3000);
        let out = stretch(&input, 1.0);
        assert_eq!(out.frames(), 3000);
        for (a, b) in out.channels.iter().flatten().zip(input.channels.iter().flatten()) {
            assert!((a - b).abs() < 1e-5, "{a} != {b}");
        }
    }

    #[test]
    fn broken_buffers_and_absurd_ratios_are_survived() {
        let ragged = AudioBuffer { sample_rate: 0, channels: vec![vec![0.5; 300], vec![f32::NAN; 7], Vec::new()] };
        for input in [
            AudioBuffer::default(),
            AudioBuffer { sample_rate: RATE, channels: vec![Vec::new()] },
            AudioBuffer { sample_rate: RATE, channels: vec![vec![1.0]] },
            ragged,
        ] {
            for ratio in [0.0, -3.0, 1e-9, 1.0, 1e9, f64::NAN, f64::INFINITY] {
                let out = stretch(&input, ratio);
                assert_eq!(out.channels.len(), input.channels.len());
                assert!(out.frames() <= input.frames() * MAX_RATIO as usize, "ratio {ratio}");
            }
        }
        assert_eq!(stretch(&sine(440.0, 1600), 1e9).frames(), 1600 * MAX_RATIO as usize);
        assert_eq!(stretch(&sine(440.0, 1600), 0.0).frames(), 1600 / MAX_RATIO as usize);
    }
}
