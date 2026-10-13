//! Audio recording: a captured take becomes a WAV file, a sampler channel and a playlist clip.
//!
//! Round-trip latency. The host reads the playhead when its input stream is running, so a take is
//! placed where the song was when capture began. Nothing else is compensated: the app knows
//! neither the output device's latency (what the performer hears is behind the playhead) nor the
//! input device's, so a take played to the song lands late by their sum; nudge the clip by hand.
//! For the same reason nothing is trimmed from the head of a take: without those numbers, silence
//! there cannot be told from latency, and trimming would move the audio against the song.

use std::path::{Path, PathBuf};

use loopcraft_audiofile::{WavFormat, encode_wav};
use loopcraft_dsp::AudioBuffer;
use loopcraft_project::sampler;
use serde_json::{Value, json};

use crate::commands::{CORE, Command, cmd, flag, free_track, index, path_of, tick};
use crate::{Error, Result, Session};

pub const COMMANDS: &[Command] = &[
    cmd("options.recordAudio", "Record audio input", "Options/Record audio input", "", "on? (toggles when omitted)", |s, p| {
        s.record_audio = flag(p, "on").unwrap_or(!s.record_audio);
        Ok(json!({"on": s.record_audio}))
    }),
    cmd("record.import", "Place an audio file as a take", "", "", "path, tick? (0), track? (the first one with no clips)", record_import),
];

/// Files of one name kept in one recordings folder.
const MAX_TAKES: u32 = 9999;

/// Runs a core command as part of this one, inside its undo step.
pub(crate) fn core(s: &mut Session, id: &str, p: &Value) -> Result<Value> {
    let command = CORE.iter().find(|c| c.id == id).ok_or_else(|| Error::UnknownCommand(id.to_string()))?;
    (command.run)(s, p)
}

/// A sampler channel playing the file from start to end (one-shot off: the clip's length rules)
/// and an audio clip of it in the playlist. The file is used where it is.
fn record_import(s: &mut Session, p: &Value) -> Result<Value> {
    let path = path_of(p)?;
    let name = Path::new(path).file_stem().and_then(|n| n.to_str()).unwrap_or("Take");
    let added = core(s, "channel.add", &json!({"kind": "sampler", "sample": path, "name": name}))?;
    if s.sample(path).is_none() {
        let why = added["warnings"].as_array().and_then(|w| w.iter().filter_map(Value::as_str).find(|w| w.starts_with(path)));
        return Err(Error::Io(why.map_or_else(|| format!("{path}: not a readable audio file"), str::to_string)));
    }
    let channel = s.channel;
    if let Some(ch) = s.edit().channels.get_mut(channel) {
        ch.plugin.set(sampler::ONE_SHOT, 0.0);
    }
    // With every track in use the take shares the first one that is not locked.
    let track = index(p, "track", free_track(&s.project))?;
    let clip = core(s, "playlist.addClip", &json!({"audio": channel, "track": track, "start": tick(p, "tick").unwrap_or(0)}))?;
    Ok(json!({"channel": channel, "clip": clip["clip"], "track": track, "path": path}))
}

impl Session {
    /// Where takes are written: `recordings` beside the project file, or in the user data folder
    /// while the project has never been saved.
    fn recordings_dir(&self) -> Result<PathBuf> {
        let base = match &self.path {
            Some(path) => Path::new(path).parent().map(Path::to_path_buf),
            None => crate::autosave::data_dir(),
        };
        base.map(|dir| dir.join("recordings")).ok_or_else(|| Error::Io("no folder to keep recordings in: save the project first".into()))
    }

    /// Keeps a recorded take: writes it as `Take <n>.wav` (24-bit), then adds its channel and its
    /// playlist clip at `start_tick` as one undo step. Undo leaves the file on disk.
    pub fn commit_take(&mut self, mut audio: AudioBuffer, start_tick: u32) -> Result<Value> {
        if audio.frames() == 0 || audio.sample_rate == 0 {
            return Err(Error::BadParam("the take is empty: nothing was recorded".into()));
        }
        // What plays now is what the file will play: PCM clips at full scale, and a broken driver's
        // NaN is silence.
        for s in audio.channels.iter_mut().flatten() {
            *s = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
        }
        let path = self.keep_wav(&audio, |n| format!("Take {n}.wav"))?;
        // Saves decoding it again, and replaces audio the bank may still hold under a reused name.
        self.add_sample(&path, audio);
        self.execute("record.import", &json!({"path": path, "tick": start_tick}))
    }

    /// Writes `audio` as a new 24-bit WAV in the recordings folder and returns its path. The file
    /// is the first of `name(1)`, `name(2)`… that is not there yet: never over an earlier one.
    pub(crate) fn keep_wav(&self, audio: &AudioBuffer, name: impl Fn(u32) -> String) -> Result<String> {
        let dir = self.recordings_dir()?;
        let io = |at: &Path, e: std::io::Error| Error::Io(format!("{}: {e}", at.display()));
        std::fs::create_dir_all(&dir).map_err(|e| io(&dir, e))?;
        let file =
            (1..=MAX_TAKES).map(|n| dir.join(name(n))).find(|f| !f.exists()).ok_or_else(|| Error::Io(format!("{}: no free file name", dir.display())))?;
        let path = file.to_str().ok_or_else(|| Error::Io(format!("{}: the path is not valid Unicode", file.display())))?.to_string();
        if let Err(e) = std::fs::write(&file, encode_wav(audio, WavFormat::Pcm24)) {
            // A full disk leaves no half-written file behind.
            let _ = std::fs::remove_file(&file);
            return Err(io(&file, e));
        }
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use loopcraft_project::{ClipSource, PluginKind};

    use super::*;

    /// A session whose project is "saved" in its own temporary folder.
    fn session(name: &str) -> (Session, PathBuf) {
        let dir = std::env::temp_dir().join(format!("loopcraft-recording-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        (Session { path: Some(dir.join("song.loopproj").to_str().unwrap().to_string()), ..Session::default() }, dir)
    }

    fn sine(frames: usize) -> AudioBuffer {
        let wave = |phase: f32| (0..frames).map(|i| (i as f32 * 0.05 + phase).sin() * 0.5).collect();
        AudioBuffer { sample_rate: 48000, channels: vec![wave(0.0), wave(1.0)] }
    }

    #[test]
    fn a_take_becomes_a_file_a_channel_and_a_clip_in_one_undo_step() {
        let (mut s, dir) = session("take");
        s.execute("playlist.addClip", &json!({"track": 0, "start": 0})).unwrap();
        let (channels, clips) = (s.project.channels.len(), s.project.clips.len());
        let mut audio = sine(48000);
        audio.channels[0][10] = f32::NAN;
        audio.channels[1][10] = 2.0;

        let out = s.commit_take(audio.clone(), 384).unwrap();
        let ch = s.project.channels.last().unwrap();
        assert_eq!((s.project.channels.len(), ch.name.as_str(), ch.plugin.kind), (channels + 1, "Take 1", PluginKind::Sampler));
        assert_eq!(ch.plugin.get(sampler::ONE_SHOT), 0.0);
        assert_eq!(out["path"], ch.plugin.sample.as_str());
        let clip = s.project.clips.last().unwrap();
        let second = (1.0 / loopcraft_audio::ticks_to_secs(&s.project, 1)).ceil() as u32;
        assert_eq!((clip.track, clip.start, clip.len), (1, 384, second), "on the first track with no clips, one second long");
        assert_eq!(clip.source, ClipSource::Audio { channel: ch.id });

        // The file holds the take, with the unplayable samples made safe.
        let file = dir.join("recordings").join("Take 1.wav");
        assert_eq!(file.to_str().unwrap(), ch.plugin.sample);
        let disk = loopcraft_audiofile::decode(std::fs::read(&file).unwrap(), Some("wav")).unwrap();
        assert_eq!((disk.sample_rate, disk.channels.len(), disk.frames()), (48000, 2, 48000));
        audio.channels[0][10] = 0.0;
        audio.channels[1][10] = 1.0;
        for (a, b) in disk.channels.iter().flatten().zip(audio.channels.iter().flatten()) {
            assert!((a - b).abs() < 1e-6, "{a} != {b}");
        }
        assert_eq!(s.sample(&ch.plugin.sample).unwrap().channels, audio.channels);

        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!((s.project.channels.len(), s.project.clips.len()), (channels, clips), "one undo removes the channel and the clip");
        assert!(file.exists(), "undo keeps the recording");
        assert_eq!(s.commit_take(sine(100), 0).unwrap()["path"], dir.join("recordings").join("Take 2.wav").to_str().unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_empty_take_is_an_error_and_changes_nothing() {
        let (mut s, dir) = session("empty");
        let before = s.project.clone();
        for empty in
            [AudioBuffer::default(), AudioBuffer { sample_rate: 48000, channels: vec![Vec::new()] }, AudioBuffer { sample_rate: 0, channels: vec![vec![0.1]] }]
        {
            assert!(s.commit_take(empty, 0).is_err());
        }
        assert!(std::sync::Arc::ptr_eq(&before, &s.project) && !s.can_undo() && !dir.exists());
    }

    #[test]
    fn a_file_is_placed_as_a_take_and_the_option_toggles() {
        let (mut s, dir) = session("import");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("vocal.wav");
        std::fs::write(&file, encode_wav(&sine(4800), WavFormat::Pcm24)).unwrap();
        let (path, channels) = (file.to_str().unwrap(), s.project.channels.len());

        let out = s.execute("record.import", &json!({"path": path, "tick": 96, "track": 3})).unwrap();
        let (ch, clip) = (s.project.channels.last().unwrap(), s.project.clips.last().unwrap());
        assert_eq!((ch.name.as_str(), ch.plugin.sample.as_str(), clip.track, clip.start), ("vocal", path, 3, 96));
        assert_eq!(out["channel"], channels);
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(s.project.channels.len() == channels && s.project.clips.is_empty());
        // A take that is given no track passes over a locked one, and one named is turned away.
        s.execute("playlist.track", &json!({"track": 0, "locked": true})).unwrap();
        assert_eq!(s.execute("record.import", &json!({"path": path})).unwrap()["track"], 1);
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(s.execute("record.import", &json!({"path": path, "track": 0})).unwrap_err().to_string().contains("locked to its content"));
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(s.project.channels.len() == channels && s.project.clips.is_empty() && !s.project.tracks[0].locked);

        std::fs::write(dir.join("noise.wav"), b"not audio").unwrap();
        for bad in [json!({}), json!({"path": dir.join("missing.wav")}), json!({"path": dir.join("noise.wav")}), json!({"path": path, "track": 9999})] {
            assert!(s.execute("record.import", &bad).is_err(), "{bad}");
            assert_eq!(s.project.channels.len(), channels, "a failed import leaves the project alone");
        }

        assert!(!s.record_audio);
        assert_eq!(s.execute("options.recordAudio", &json!({})).unwrap()["on"], true);
        assert_eq!(s.inspect()["options"]["record_audio"], true);
        assert_eq!(s.execute("options.recordAudio", &json!({"on": false})).unwrap()["on"], false);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_unsaved_project_records_into_the_user_data_folder() {
        assert!(Session::default().recordings_dir().unwrap().ends_with("recordings"));
    }
}
