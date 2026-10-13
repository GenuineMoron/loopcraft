//! Regression tests for fixes to what the renderer plays.

use super::tests_clipprops::song;
use super::*;
use loopcraft_project::AudioProps;

const RATE: usize = 8000;

/// A four-second ramp played by a clip that shows `len` ticks of it from `offset` on (a beat is a second).
fn trimmed(ramp: &[f32], offset: Tick, len: Tick, reversed: bool) -> Vec<f32> {
    let (mut project, bank) = song(ramp.to_vec(), AudioProps { reversed, ..AudioProps::default() });
    let clip = &mut Arc::make_mut(&mut project).clips[0];
    (clip.offset, clip.len) = (offset, len);
    render_offline(project, bank, RATE as u32, PlayMode::Song, 0.0).channels.swap_remove(0)
}

#[test]
fn a_trimmed_reversed_clip_plays_what_it_shows_backwards() {
    let ramp: Vec<f32> = (0..RATE * 4).map(|i| i as f32 / (RATE * 8) as f32).collect();
    let near = |what: &str, got: f32, want: f32| assert!((got - want).abs() < 1e-3, "{what}: {got} is not {want}");
    // The second and third second of the four: forwards from one second in, reversed back from three.
    let (forwards, backwards) = (trimmed(&ramp, PPQ, PPQ * 2, false), trimmed(&ramp, PPQ, PPQ * 2, true));
    let last = RATE * 3 - 1;
    // (Past the sampler envelope's half-millisecond attack.)
    for at in [8, 100, RATE, RATE * 2 - 100] {
        near("forwards", forwards[at], ramp[RATE + at]);
        near("backwards", backwards[at], ramp[last - at]);
    }
    // A clip that reaches past the end of the sample shows one second of it: that second plays
    // backwards from the clip's start, and then the clip is as silent as it is forwards.
    let (forwards, backwards) = (trimmed(&ramp, PPQ * 3, PPQ * 2, false), trimmed(&ramp, PPQ * 3, PPQ * 2, true));
    for at in [8, 100, RATE - 100] {
        near("forwards past the end", forwards[at], ramp[RATE * 3 + at]);
        near("backwards past the end", backwards[at], ramp[RATE * 4 - 1 - at]);
    }
    assert!(forwards[RATE + 400..].iter().chain(&backwards[RATE + 400..]).all(|s| s.abs() < 1e-3), "nothing plays past what the clip shows");
}
