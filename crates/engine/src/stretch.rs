//! Fitting sampler audio to the project tempo: a sample's own tempo is worked out from its length
//! and the number of bars it holds, and the sampler's stretch then makes it follow the project's.

use loopcraft_audio::ticks_to_secs;
use loopcraft_project::{PPQ, PluginKind, sampler};
use serde_json::{Value, json};

use crate::commands::{Command, channel_mut, cmd, index, missing, num};
use crate::{Error, Result, Session};

pub const COMMANDS: &[Command] = &[
    cmd("sampler.fitToTempo", "Fit sample to tempo", "", "", "channel? (selected), bars? (the nearest power of two)", |s, p| set_tempo(s, p, true)),
    cmd("sampler.detectTempo", "Detect sample tempo", "", "", "channel? (selected), bars? (the nearest power of two)", |s, p| set_tempo(s, p, false)),
];

/// The slowest tempo a sample is given: the slowest a project plays at.
const MIN_TEMPO: f64 = 10.0;

/// Sets the sampler's tempo to the one at which its play region is `bars` bars long, and with
/// `stretch` turns its stretch on.
fn set_tempo(s: &mut Session, p: &Value, stretch: bool) -> Result<Value> {
    let i = index(p, "channel", s.channel)?;
    let plugin = &s.project.channels.get(i).ok_or_else(|| missing("channel", i))?.plugin;
    let audio = s.sample(&plugin.sample).filter(|_| plugin.kind == PluginKind::Sampler);
    let audio = audio.ok_or_else(|| Error::BadParam(format!("channel {i} is not a sampler with a loaded sample")))?;
    let ((start, end), _) = sampler::regions(plugin);
    let secs = f64::from(end - start) * audio.frames() as f64 / f64::from(audio.sample_rate);
    if !(secs.is_finite() && secs > 0.0) {
        return Err(Error::BadParam(format!("the sample of channel {i} is empty")));
    }
    let bar = s.project.bar_ticks();
    let bars = match num(p, "bars") {
        Some(bars) if bars.is_finite() && bars > 0.0 => bars,
        Some(_) => return Err(Error::BadParam("'bars' must be above 0".into())),
        // The power of two nearest to the bars it takes at the project tempo.
        None => 2f64.powf((secs / ticks_to_secs(&s.project, bar)).log2().round()),
    };
    let bpm = bars * f64::from(bar) / f64::from(PPQ) * 60.0 / secs;
    let max = f64::from(plugin.kind.params().get(sampler::TEMPO).map_or(0.0, |d| d.max));
    if !(MIN_TEMPO..=max).contains(&bpm) {
        return Err(Error::BadParam(format!("{bars} bars in {secs:.2} s is {bpm:.0} BPM, outside {MIN_TEMPO}–{max}")));
    }
    let plugin = &mut channel_mut(s, p)?.plugin;
    plugin.set(sampler::TEMPO, bpm as f32);
    if stretch {
        plugin.set(sampler::STRETCH, 1.0);
    }
    Ok(json!({"channel": i, "bars": bars, "bpm": plugin.get(sampler::TEMPO), "stretch": plugin.get(sampler::STRETCH) >= 0.5}))
}

#[cfg(test)]
mod tests {
    use loopcraft_dsp::AudioBuffer;

    use super::*;

    /// A session at 130 BPM whose selected channel is a sampler holding `secs` seconds of audio.
    fn session(secs: f32) -> Session {
        let mut s = Session::default();
        s.add_sample("loop", AudioBuffer { sample_rate: 8000, channels: vec![vec![0.25; (secs * 8000.0) as usize]] });
        s.execute("channel.add", &json!({"kind": "sampler", "sample": "loop"})).unwrap();
        s
    }

    fn params(s: &Session) -> (f32, f32) {
        let plugin = &s.project.channels[s.channel].plugin;
        (plugin.get(sampler::TEMPO), plugin.get(sampler::STRETCH))
    }

    #[test]
    fn a_sample_is_fitted_to_the_bars_it_most_likely_holds() {
        // Four seconds are 2.17 bars at 130 BPM: two bars, so the loop was played at 120.
        let mut s = session(4.0);
        let out = s.execute("sampler.fitToTempo", &json!({})).unwrap();
        assert_eq!((out["bars"].as_f64(), out["bpm"].as_f64(), out["stretch"].as_bool()), (Some(2.0), Some(120.0), Some(true)));
        assert_eq!(params(&s), (120.0, 1.0));
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(params(&s), (0.0, 0.0), "one undo step");

        assert_eq!(s.execute("sampler.fitToTempo", &json!({"bars": 4})).unwrap()["bpm"], 240.0);
        assert_eq!(s.execute("sampler.fitToTempo", &json!({"bars": 0.5, "channel": s.channel})).unwrap()["bpm"], 30.0);
        // Half of the sample is half as many bars.
        s.execute("channel.param", &json!({"param": "end", "value": 0.5})).unwrap();
        assert_eq!(s.execute("sampler.fitToTempo", &json!({})).unwrap()["bars"], 1.0);
        assert_eq!(params(&s), (120.0, 1.0));
        // Three-four time has three beats to the bar.
        std::sync::Arc::make_mut(&mut s.project).beats_per_bar = 3;
        assert_eq!(s.execute("sampler.fitToTempo", &json!({"bars": 2})).unwrap()["bpm"], 180.0);
    }

    #[test]
    fn detecting_the_tempo_leaves_the_stretch_as_it_is() {
        let mut s = session(0.5);
        let out = s.execute("sampler.detectTempo", &json!({})).unwrap();
        assert_eq!((out["bars"].as_f64(), out["stretch"].as_bool(), params(&s)), (Some(0.25), Some(false), (120.0, 0.0)));
        s.execute("sampler.fitToTempo", &json!({})).unwrap();
        assert_eq!(s.execute("sampler.detectTempo", &json!({"bars": 0.5})).unwrap()["stretch"], true);
        assert_eq!(params(&s), (240.0, 1.0));
    }

    #[test]
    fn what_cannot_be_fitted_is_an_error_and_changes_nothing() {
        let mut s = session(4.0);
        s.add_sample("silent", AudioBuffer { sample_rate: 0, channels: vec![vec![0.0; 8]] });
        s.add_sample("empty", AudioBuffer::default());
        for sample in ["silent", "empty", "missing"] {
            s.execute("channel.add", &json!({"kind": "sampler", "sample": sample})).unwrap();
        }
        let (before, sampler) = (s.project.clone(), s.channel - 3);
        for bad in [
            json!({"channel": 0}),
            json!({"channel": 99}),
            json!({"channel": -1}),
            json!({"channel": sampler + 1}),
            json!({"channel": sampler + 2}),
            json!({"channel": sampler + 3}),
            json!({"channel": sampler, "bars": 0}),
            json!({"channel": sampler, "bars": -2}),
            json!({"channel": sampler, "bars": 1e300}),
            json!({"channel": sampler, "bars": 0.01}),
            json!({"channel": sampler, "bars": 64}),
        ] {
            for id in ["sampler.fitToTempo", "sampler.detectTempo"] {
                assert!(s.execute(id, &bad).is_err(), "{id} {bad}");
            }
        }
        assert!(std::sync::Arc::ptr_eq(&before, &s.project));
    }
}
