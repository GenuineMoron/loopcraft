//! The audio editor and the properties of audio clips.
//!
//! The editor works on the sample of a sampler channel (or of one pad of a Drum Pads channel) and never on the user's file: every edit
//! (`loopcraft_dsp::edit`) writes a new WAV into the recordings folder, `<name> edit <n>.wav`,
//! and points the channel at it, as one undo step. Undo points the channel back; the files stay.
//! A clip's own gain, fades and direction are part of the clip, played by the renderer.
//!
//! shortcut: an edit needs a folder to write into, so the web app (no file system) cannot edit;
//! keep edits in the sample bank and in the project package when the web build wants them.

use std::path::Path;
use std::sync::Arc;

use loopcraft_audio::CLIP_GAIN_DB;
use loopcraft_dsp::AudioBuffer;
use loopcraft_dsp::edit::{self, Curve, Edit};
use loopcraft_project::{ClipSource, Plugin, PluginKind, drum_pads, sampler};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::commands::{Command, cmd, flag, index, missing, need, no_history, num, set_f32, text, tick};
use crate::{Error, Result, Session};

pub const COMMANDS: &[Command] = &[
    no_history(cmd(
        "audio.edit",
        "Edit sample",
        "",
        "",
        "channel? (a sampler channel with a sample, or a Drum Pads channel), pad? (of the Drum Pads, 0–15), open? (false closes the editor)",
        open,
    )),
    no_history(cmd("audio.select", "Select audio", "", "", "channel?, from?, to? (frames; neither clears the selection)", select)),
    no_history(cmd(
        "audio.preview",
        "Play the sample",
        "",
        "",
        "channel?, from?, to? (frames; the selection, else the whole file; from alone plays on to the end), stop?",
        preview,
    )),
    cmd(
        "audio.apply",
        "Edit audio",
        "",
        "",
        "channel?, pad?, op (trim|delete|silence|fadeIn|fadeOut|reverse|normalize|gain|removeDc|crossfadeLoop|mono), from?, to? (frames; the editor's selection, else the whole file), curve? (linear|equalPower), db? (normalize: the peak in dBFS, 0; gain: decibels), fade? (crossfadeLoop: frames crossed over, a tenth of the range); writes a new file and points the channel at it",
        apply,
    ),
    cmd("playlist.clipProps", "Audio clip properties", "", "", "clip (an audio clip), gain? (dB, -48–24), fade_in?, fade_out? (ticks), reversed?", clip_props),
];

/// The edits by the name `audio.apply` takes, each with its caption and what it does.
pub const OPS: &[(&str, &str, &str)] = &[
    ("trim", "Trim", "Keeps the selection and drops the rest"),
    ("delete", "Delete", "Cuts the selection out and closes the gap"),
    ("silence", "Silence", "Mutes the selection"),
    ("fadeIn", "Fade in", "Fades the selection in from nothing"),
    ("fadeOut", "Fade out", "Fades the selection out to nothing"),
    ("reverse", "Reverse", "Turns the selection around"),
    ("normalize", "Normalise", "Brings the selection's peak to the level chosen"),
    ("gain", "Gain", "Makes the selection louder or quieter by the decibels chosen"),
    ("removeDc", "Remove DC", "Centres the selection on zero"),
    ("crossfadeLoop", "Loop", "Crosses the selection's end over into its start and loops the sampler over it, seamlessly"),
    ("mono", "To mono", "Mixes the file's channels into one"),
];

/// The furthest gain and normalise go, in decibels.
const MAX_DB: f32 = 60.0;

/// The audio editor's window. Serde data, as the rest of [`crate::View`] is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// The id of the sampler channel the editor is open on; closed without one.
    pub channel: Option<u32>,
    /// The pad whose file it is open on, of a Drum Pads channel.
    pub pad: usize,
    /// The selected frames, start before end.
    pub selection: Option<(usize, usize)>,
    /// Frames to a pixel (0 fits the whole file into the window), and the first frame shown.
    pub zoom: f64,
    pub scroll: f64,
    /// The fade buttons fade along a quarter sine instead of a straight line.
    pub equal_power: bool,
    /// What the normalise and gain buttons are set to, in decibels.
    pub normalize_db: f32,
    pub gain_db: f32,
    /// The frame the audition under way started at.
    pub preview_from: usize,
}

impl Default for State {
    fn default() -> Self {
        State { channel: None, pad: 0, selection: None, zoom: 0.0, scroll: 0.0, equal_power: false, normalize_db: 0.0, gain_db: -3.0, preview_from: 0 }
    }
}

/// The file of `plugin` the editor works on: a sampler's sample, or that of pad `pad` of the Drum Pads.
pub fn file_of(plugin: &Plugin, pad: usize) -> Option<&str> {
    match plugin.kind {
        PluginKind::Sampler => Some(plugin.sample.as_str()),
        PluginKind::DrumPads => plugin.samples.get(pad).map(String::as_str),
        _ => None,
    }
}

/// The channel a command means, the pad of it (of the Drum Pads) and its audio: `channel` and
/// `pad`, else what the editor is open on, else the selected channel.
fn target(s: &Session, p: &Value) -> Result<(usize, usize, Arc<AudioBuffer>)> {
    let editor = &s.view.audio_editor;
    let open = editor.channel.and_then(|id| s.project.channels.iter().position(|c| c.id == id));
    let i = index(p, "channel", open.unwrap_or(s.channel))?;
    let pad = index(p, "pad", if open == Some(i) { editor.pad } else { 0 })?;
    let file = s.project.channels.get(i).and_then(|c| file_of(&c.plugin, pad)).ok_or_else(|| Error::NotFound(format!("sampler channel {i}")))?;
    let buf = s.sample(file).ok_or_else(|| Error::NotFound(format!("channel {i} has no sample loaded")))?;
    Ok((i, pad, buf.clone()))
}

/// The frames a command means: `from` and `to`, else the editor's selection when it is open on
/// channel `i`, else the whole file. In order and inside the file.
fn range(s: &Session, p: &Value, i: usize, frames: usize) -> (usize, usize) {
    let editor = &s.view.audio_editor;
    let (from, to) = editor.selection.filter(|_| editor.channel == s.project.channels.get(i).map(|c| c.id)).unwrap_or((0, frames));
    let frame = |key: &str, default: usize| num(p, key).map_or(default, |v| v.max(0.0) as usize).min(frames);
    let (from, to) = (frame("from", from), frame("to", to));
    (from.min(to), from.max(to))
}

fn open(s: &mut Session, p: &Value) -> Result<Value> {
    if flag(p, "open") == Some(false) {
        s.view.audio_editor.channel = None;
        s.with_renderer(|r| r.preview(None));
        return Ok(json!({"open": false}));
    }
    let (i, pad, _) = target(s, p)?;
    let id = s.project.channels.get(i).map(|c| c.id);
    let editor = &mut s.view.audio_editor;
    if (editor.channel, editor.pad) != (id, pad) {
        // Another sample: its own selection and view, the same settings.
        *editor = State { channel: id, pad, selection: None, zoom: 0.0, scroll: 0.0, ..editor.clone() };
    }
    Ok(json!({"open": true, "channel": i, "pad": pad}))
}

fn select(s: &mut Session, p: &Value) -> Result<Value> {
    let (i, _, buf) = target(s, p)?;
    let (from, to) = range(s, p, i, buf.frames());
    let chosen = (p.get("from").is_some() || p.get("to").is_some()) && from < to;
    s.view.audio_editor.selection = chosen.then_some((from, to));
    Ok(json!({"selection": s.view.audio_editor.selection}))
}

fn preview(s: &mut Session, p: &Value) -> Result<Value> {
    if flag(p, "stop") == Some(true) {
        s.with_renderer(|r| r.preview(None));
        return Ok(json!({"playing": false}));
    }
    let (i, _, buf) = target(s, p)?;
    let frames = buf.frames();
    let (from, to) = range(s, p, i, frames);
    let to = if to == from { frames } else { to };
    let audio = if (from, to) == (0, frames) { buf } else { Arc::new(edit::apply(&buf, Edit::Trim, from, to)) };
    s.view.audio_editor.preview_from = from;
    s.with_renderer(|r| r.preview(Some(audio)));
    Ok(json!({"playing": true, "from": from, "to": to}))
}

/// The name an edit of the file `sample` goes by, without its number: an edit of an edit keeps
/// the first name.
fn edit_stem(sample: &str) -> &str {
    let stem = Path::new(sample).file_stem().and_then(|n| n.to_str()).filter(|n| !n.is_empty()).unwrap_or("Sample");
    match stem.rsplit_once(" edit ") {
        Some((base, n)) if !base.is_empty() && n.parse::<u32>().is_ok() => base,
        _ => stem,
    }
}

fn apply(s: &mut Session, p: &Value) -> Result<Value> {
    let (i, pad, buf) = target(s, p)?;
    let frames = buf.frames();
    let (from, to) = range(s, p, i, frames);
    let op = text(p, "op").ok_or_else(|| Error::BadParam("'op' is required".into()))?;
    let curve = match text(p, "curve") {
        None | Some("linear") => Curve::Linear,
        Some("equalPower") => Curve::EqualPower,
        Some(other) => return Err(Error::BadParam(format!("curve '{other}' is neither linear nor equalPower"))),
    };
    let db = num(p, "db").map(|v| (v as f32).clamp(-MAX_DB, MAX_DB));
    let what = match op {
        "trim" => Edit::Trim,
        "delete" => Edit::Delete,
        "silence" => Edit::Silence,
        "fadeIn" => Edit::FadeIn(curve),
        "fadeOut" => Edit::FadeOut(curve),
        "reverse" => Edit::Reverse,
        "normalize" => Edit::Normalize(db.unwrap_or(0.0)),
        "gain" => Edit::Gain(db.ok_or_else(|| Error::BadParam("'db' (decibels) is required for gain".into()))?),
        "removeDc" => Edit::RemoveDc,
        "crossfadeLoop" => Edit::CrossfadeLoop(num(p, "fade").map_or((to - from) / 10, |v| v.max(0.0) as usize)),
        "mono" => Edit::Mono,
        other => {
            let known: Vec<&str> = OPS.iter().map(|op| op.0).collect();
            return Err(Error::BadParam(format!("op '{other}' is none of {}", known.join(", "))));
        }
    };
    if from == to && what != Edit::Mono {
        return Err(Error::BadParam("there is no audio in that range".into()));
    }
    let out = edit::apply(&buf, what, from, to);
    let left = out.frames();
    if left == 0 {
        return Err(Error::BadParam("that would leave no audio at all".into()));
    }
    let stem = edit_stem(s.project.channels.get(i).and_then(|c| file_of(&c.plugin, pad)).unwrap_or("")).to_string();
    let path = s.keep_wav(&out, |n| format!("{stem} edit {n}.wav"))?;
    s.add_sample(&path, out);
    let plugin = &mut s.edit().channels.get_mut(i).ok_or_else(|| missing("channel", i))?.plugin;
    let base = pad * drum_pads::STRIDE;
    let kit = plugin.set_pad(pad, &path);
    if !kit {
        plugin.sample.clone_from(&path);
    }
    let fraction = |frame: usize| frame as f32 / left as f32;
    let regions: &[(usize, f32)] = match what {
        // Where the regions were is not where they would be now: back to the whole file.
        _ if what.changes_length() && kit => &[(base + drum_pads::START, 0.0), (base + drum_pads::END, 1.0)],
        // (A pad plays its region once: there is no loop to set.)
        _ if kit => &[],
        _ if what.changes_length() => &[(sampler::START, 0.0), (sampler::END, 1.0), (sampler::LOOP_START, 0.0), (sampler::LOOP_END, 1.0)],
        Edit::CrossfadeLoop(want) => {
            &[(sampler::LOOP, 1.0), (sampler::LOOP_START, fraction(from + edit::loop_fade(from, to, want))), (sampler::LOOP_END, fraction(to))]
        }
        _ => &[],
    };
    for (param, value) in regions {
        plugin.set(*param, *value);
    }
    let editor = &mut s.view.audio_editor;
    if what.changes_length() {
        // What was selected is the whole file now, or gone.
        (editor.selection, editor.zoom, editor.scroll) = (None, 0.0, 0.0);
    }
    Ok(json!({"channel": i, "pad": pad, "path": path, "frames": left, "from": from, "to": to}))
}

fn clip_props(s: &mut Session, p: &Value) -> Result<Value> {
    let i = need(p, "clip")? as usize;
    let clip = s.project.clips.get(i).ok_or_else(|| missing("clip", i))?;
    if !matches!(clip.source, ClipSource::Audio { .. }) {
        return Err(Error::BadParam(format!("clip {i} is not an audio clip")));
    }
    let (mut audio, len) = (clip.audio, clip.len);
    set_f32(p, "gain", &mut audio.gain, CLIP_GAIN_DB.0, CLIP_GAIN_DB.1);
    for (key, fade) in [("fade_in", &mut audio.fade_in), ("fade_out", &mut audio.fade_out)] {
        if let Some(ticks) = tick(p, key) {
            *fade = ticks.min(len);
        }
    }
    audio.reversed = flag(p, "reversed").unwrap_or(audio.reversed);
    // Nothing new is no step to undo.
    if audio != clip.audio
        && let Some(clip) = s.edit().clips.get_mut(i)
    {
        clip.audio = audio;
    }
    Ok(json!({"clip": i, "audio": audio}))
}

#[cfg(test)]
mod tests {
    use loopcraft_project::{AudioProps, Channel, Plugin};

    use super::*;

    /// A session "saved" in its own temporary folder, with a sampler channel playing a stereo
    /// sample of a thousand frames that is no file.
    fn session(name: &str) -> (Session, std::path::PathBuf, usize) {
        let dir = std::env::temp_dir().join(format!("loopcraft-audioedit-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = Session { path: Some(dir.join("song.loopproj").to_str().unwrap().to_string()), ..Session::default() };
        let wave = |phase: f32| (0..1000).map(|i| (i as f32 * 0.05 + phase).sin() * 0.25).collect();
        s.add_sample("vocal.wav", AudioBuffer { sample_rate: 8000, channels: vec![wave(0.0), wave(1.0)] });
        let plugin = Plugin { sample: "vocal.wav".into(), ..Plugin::new(PluginKind::Sampler) };
        let i = s.edit().add_channel(Channel { plugin, ..Channel::default() });
        s.channel = i;
        (s, dir, i)
    }

    fn sample(s: &Session, i: usize) -> &str {
        &s.project.channels[i].plugin.sample
    }

    #[test]
    fn an_edit_writes_a_new_file_and_repoints_the_channel_in_one_undo_step() {
        let (mut s, dir, i) = session("apply");
        let original = s.sample("vocal.wav").unwrap().clone();
        let out = s.execute("audio.apply", &json!({"op": "reverse", "from": 100, "to": 300})).unwrap();
        let first = dir.join("recordings").join("vocal edit 1.wav");
        assert_eq!((out["path"].as_str(), out["frames"].as_u64(), sample(&s, i)), (first.to_str(), Some(1000), first.to_str().unwrap()));
        assert_eq!(s.history().0, ["Edit audio"]);
        // The file holds what plays, and what plays is the edit.
        let disk = loopcraft_audiofile::decode(std::fs::read(&first).unwrap(), Some("wav")).unwrap();
        let playing = s.sample(sample(&s, i)).unwrap().clone();
        assert_eq!((disk.frames(), disk.channels.len(), disk.sample_rate), (1000, 2, 8000));
        assert!(disk.channels.iter().flatten().zip(playing.channels.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-6));
        assert_eq!((playing.channels[0][100], playing.channels[0][99]), (original.channels[0][299], original.channels[0][99]));

        // An edit of the edit is the next number of the same name; nothing is written over.
        let second = s.execute("audio.apply", &json!({"op": "gain", "db": -6})).unwrap()["path"].as_str().unwrap().to_string();
        assert_eq!(second, dir.join("recordings").join("vocal edit 2.wav").to_str().unwrap());
        assert_eq!(std::fs::read(&first).unwrap().len(), std::fs::read(&second).unwrap().len());

        // Undo points the channel back, edit by edit, and leaves the files; redo needs no decoding.
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(sample(&s, i), first.to_str().unwrap());
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!((sample(&s, i), s.sample("vocal.wav").unwrap()), ("vocal.wav", &original));
        assert!(first.exists() && Path::new(&second).exists() && s.history().0.is_empty());
        s.execute("edit.redo", &json!({})).unwrap();
        assert!(s.sample(sample(&s, i)).is_some());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn edits_that_move_audio_reset_the_sampler_regions_and_the_loop_edit_sets_the_loop() {
        let (mut s, dir, i) = session("regions");
        for (param, value) in [("start", 0.2), ("end", 0.9), ("loop_start", 0.3), ("loop_end", 0.8), ("loop", 2.0)] {
            s.execute("channel.param", &json!({"channel": i, "param": param, "value": value})).unwrap();
        }
        let regions = |s: &Session| sampler::regions(&s.project.channels[i].plugin);
        // Edits in place leave the regions where they are.
        s.execute("audio.apply", &json!({"op": "silence", "from": 0, "to": 50})).unwrap();
        assert_eq!(regions(&s), ((0.2, 0.9), (0.3, 0.8)));

        let out = s.execute("audio.apply", &json!({"op": "trim", "from": 200, "to": 700})).unwrap();
        assert_eq!((out["frames"].as_u64(), s.sample(sample(&s, i)).unwrap().frames()), (Some(500), 500));
        assert_eq!(regions(&s), ((0.0, 1.0), (0.0, 1.0)), "back to the whole file");
        s.execute("audio.apply", &json!({"op": "delete", "from": 0, "to": 100})).unwrap();
        assert_eq!(s.sample(sample(&s, i)).unwrap().frames(), 400);

        // The loop edit: the sampler loops forwards from past the crossfade to the range's end.
        s.execute("audio.apply", &json!({"op": "crossfadeLoop", "from": 100, "to": 300, "fade": 40})).unwrap();
        let plugin = &s.project.channels[i].plugin;
        assert_eq!((plugin.get(sampler::LOOP), regions(&s).1), (1.0, (0.35, 0.75)));
        let mono = s.execute("audio.apply", &json!({"op": "mono"})).unwrap();
        assert_eq!((mono["frames"].as_u64(), s.sample(sample(&s, i)).unwrap().channels.len()), (Some(400), 1));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_edit_that_cannot_be_made_changes_nothing_and_writes_nothing() {
        let (mut s, dir, i) = session("errors");
        let before = s.project.clone();
        for bad in [
            json!({}),
            json!({"op": "polish"}),
            json!({"op": "gain"}),
            json!({"op": "fadeIn", "curve": "wobbly"}),
            json!({"op": "silence", "from": 40, "to": 40}),
            json!({"op": "delete"}),
            json!({"op": "trim", "channel": 0}),
            json!({"op": "trim", "channel": 99}),
        ] {
            assert!(s.execute("audio.apply", &bad).is_err(), "{bad}");
        }
        assert!(Arc::ptr_eq(&before, &s.project) && !s.can_undo() && !dir.exists());
        // A channel whose sample is not loaded has nothing to edit or to open.
        s.edit().channels[i].plugin.sample = "gone.wav".into();
        assert!(s.execute("audio.apply", &json!({"op": "reverse"})).is_err() && s.execute("audio.edit", &json!({})).is_err());
        assert_eq!(s.view.audio_editor, State::default());
    }

    #[test]
    fn the_editor_opens_on_a_sampler_and_its_selection_is_what_edits_and_auditions_take() {
        let (mut s, dir, i) = session("editor");
        let id = s.project.channels[i].id;
        s.channel = 0;
        assert!(s.execute("audio.edit", &json!({})).is_err(), "the selected channel is no sampler");
        assert_eq!(s.execute("audio.edit", &json!({"channel": i})).unwrap()["channel"], i);
        assert_eq!(s.inspect()["view"]["audio_editor"]["channel"], id);

        assert_eq!(s.execute("audio.select", &json!({"from": 600, "to": 200})).unwrap()["selection"], json!([200, 600]));
        assert_eq!(s.execute("audio.select", &json!({"to": 5000})).unwrap()["selection"], json!([200, 1000]));
        assert_eq!(s.execute("audio.preview", &json!({})).unwrap(), json!({"playing": true, "from": 200, "to": 1000}));
        assert_eq!((s.view.audio_editor.preview_from, s.with_renderer(|r| r.preview_pos())), (200, Some(0.0)));
        assert_eq!(s.execute("audio.preview", &json!({"stop": true})).unwrap()["playing"], false);
        assert_eq!(s.with_renderer(|r| r.preview_pos()), None);

        // With the editor open, its channel and its selection are what an edit means.
        let out = s.execute("audio.apply", &json!({"op": "trim"})).unwrap();
        assert_eq!((out["channel"].as_u64(), out["frames"].as_u64(), s.view.audio_editor.selection), (Some(i as u64), Some(800), None));
        assert_eq!(s.execute("audio.select", &json!({})).unwrap()["selection"], Value::Null);
        // Opening it on the channel it is on keeps the view; closing stops the audition.
        s.view.audio_editor.zoom = 4.0;
        s.execute("audio.edit", &json!({"channel": i})).unwrap();
        assert_eq!(s.view.audio_editor.zoom, 4.0);
        s.execute("audio.preview", &json!({"from": 10})).unwrap();
        assert_eq!(s.execute("audio.edit", &json!({"open": false})).unwrap()["open"], false);
        assert_eq!((s.view.audio_editor.channel, s.with_renderer(|r| r.preview_pos())), (None, None));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn clip_properties_are_set_held_to_their_ranges_and_undone() {
        let (mut s, _, i) = session("clips");
        s.execute("playlist.addClip", &json!({"audio": i, "track": 0, "start": 0, "len": 384})).unwrap();
        s.execute("playlist.addClip", &json!({"track": 1, "start": 0})).unwrap();
        let steps = s.history().0.len();

        let out = s.execute("playlist.clipProps", &json!({"clip": 0, "gain": -6, "fade_in": 48, "fade_out": 9999, "reversed": true})).unwrap();
        let set = AudioProps { gain: -6.0, fade_in: 48, fade_out: 384, reversed: true };
        assert_eq!((s.project.clips[0].audio, &out["audio"]), (set, &json!(set)));
        assert_eq!(s.inspect()["project"]["clips"][0]["fade_in"], 48, "the properties are the clip's own fields");
        // What is left out stays; a gain out of range is held to it; the same again is no undo step.
        s.execute("playlist.clipProps", &json!({"clip": 0, "gain": 500})).unwrap();
        assert_eq!(s.project.clips[0].audio, AudioProps { gain: CLIP_GAIN_DB.1, ..set });
        s.execute("playlist.clipProps", &json!({"clip": 0, "reversed": true})).unwrap();
        assert_eq!(s.history().0.len(), steps + 2);
        for bad in [json!({}), json!({"clip": 1, "gain": 1}), json!({"clip": 9, "gain": 1})] {
            assert!(s.execute("playlist.clipProps", &bad).is_err(), "{bad}");
        }

        // Each half of a sliced clip keeps the fade at its own outer end.
        s.execute("playlist.sliceClip", &json!({"clip": 0, "tick": 96})).unwrap();
        let halves = [s.project.clips[0].audio, s.project.clips[2].audio];
        assert_eq!(halves.map(|a| (a.fade_in, a.fade_out, a.reversed)), [(48, 0, true), (0, 384, true)]);
        for _ in 0..3 {
            s.execute("edit.undo", &json!({})).unwrap();
        }
        assert_eq!(s.project.clips[0].audio, AudioProps::default());
        // A project from before clips had properties loads with none.
        let old: loopcraft_project::Clip = serde_json::from_str(r#"{"track": 0, "start": 0, "len": 96, "source": {"type": "audio", "channel": 1}}"#).unwrap();
        assert_eq!(old.audio, AudioProps::default());
    }
}
