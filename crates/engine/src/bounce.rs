//! Turning what plays into audio that can be arranged: rendering a pattern to a file and placing
//! it as an audio clip. Also project templates and the project's own notes.

use std::path::{Path, PathBuf};

use loopcraft_audio::PlayMode;
use loopcraft_audiofile::{WavFormat, encode_wav};
use loopcraft_project::{Clip, ClipSource, Project};
use serde_json::{Value, json};

use crate::commands::{Command, cmd, fits_track, flag, index, missing, no_history, num, text, tick};
use crate::jobs::{self, RenderJob, Source};
use crate::{Error, PROJECT_EXTENSION, Result, Session, autosave};

pub const COMMANDS: &[Command] = &[
    cmd(
        "pattern.quickRender",
        "Quick render as audio clip",
        "Patterns/Quick render as audio clip",
        "",
        "pattern?, tick? (where the clip goes; 0), background?",
        |s, p| render(s, p, "pattern.quickRender", false),
    ),
    cmd(
        "pattern.render",
        "Render as audio clip",
        "Patterns/Render as audio clip",
        "Ctrl+Alt+C",
        "pattern?, tick?, sample_rate?, tail? (seconds), background? (true answers at once with {job}: see job.list)",
        |s, p| render(s, p, "pattern.render", false),
    ),
    cmd("pattern.renderAndReplace", "Render and replace", "Patterns/Render and replace", "Ctrl+Alt+R", "pattern?, sample_rate?, tail?, background?", |s, p| {
        render(s, p, "pattern.renderAndReplace", true)
    }),
    cmd(
        "playlist.consolidate",
        "Consolidate clips to audio",
        "",
        "",
        "clips (indexes) or track, start, end (ticks: the track's clips in that time); effects? (false leaves the mixer tracks' effects out of the audio), sample_rate?, background?",
        consolidate,
    ),
    cmd("options.projectInfo", "Project info", "", "", "author?, genre?, comments?", project_info),
    cmd("file.saveAsTemplate", "Save as template…", "File/Save as template…", "", "name", save_template),
    cmd("file.exportData", "Project data files…", "File/Export/Project data files…", "", "path (folder the project's samples are copied into)", export_data),
    cmd("tools.purgeAudioClips", "Purge unused audio clips", "Tools/Purge unused audio clips", "", "", purge_audio),
    cmd("help.diagnostics", "Diagnostics", "Help/Diagnostics", "", "", diagnostics),
    cmd("view.closePlugins", "Close all plugin windows", "View/Close all plugin windows", "Alt+F12", "", |s, _| {
        crate::views::ask(s, crate::views::Arrange::ClosePlugins)
    }),
    cmd("view.arrange", "Dock all windows", "View/Dock all windows", "Ctrl+Shift+H", "", |s, _| {
        // Every window back in its place on the desk, the tool windows closed. What the editors
        // are set to (the snap, the piano roll's switches) is no window: it stays.
        let (browser, theme, snap) = (s.view.browser, s.view.theme, s.view.snap);
        let piano = crate::pianoroll::State { dialog: None, ..s.view.piano.clone() };
        s.view = crate::View { browser, theme, snap, piano, ..crate::View::default() };
        Ok(json!({"dock_all": true}))
    }),
    no_history(cmd("file.templates", "List templates", "", "", "", |_, _| Ok(json!(crate::templates::names())))),
];

/// Runs another registered command inside this one, so both land in one undo step.
pub(crate) fn sub(s: &mut Session, id: &str, p: &Value) -> Result<Value> {
    let command = crate::COMMANDS.iter().find(|c| c.id == id).ok_or_else(|| Error::UnknownCommand(id.to_string()))?;
    (command.run)(s, p)
}

fn safe_name(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '_' }).take(60).collect();
    if cleaned.trim().is_empty() { "Untitled".into() } else { cleaned.trim().to_string() }
}

/// `recordings` beside the project file, or in the user data folder for a project never saved.
fn renders_dir(s: &Session) -> Result<PathBuf> {
    let base = match &s.path {
        Some(path) => Path::new(path).parent().map(Path::to_path_buf),
        None => autosave::data_dir(),
    };
    base.map(|dir| dir.join("recordings")).ok_or_else(|| Error::Io("no folder to keep rendered audio in: save the project first".into()))
}

/// Renders one pattern through the whole mix (so effects are in it), writes it as a WAV and
/// places it as an audio clip. With `replace`, every playlist clip of the pattern becomes a clip
/// of the audio instead. `id` is the command this runs as: a render in the background runs it
/// again to place the audio.
fn render(s: &mut Session, p: &Value, id: &'static str, replace: bool) -> Result<Value> {
    let pattern = index(p, "pattern", s.pattern)?;
    let name = s.project.patterns.get(pattern).ok_or_else(|| missing("pattern", pattern))?.name.clone();
    let made = jobs::run(s, p, format!("Render {name}"), Some(id), |s| {
        let sample_rate = rate(p);
        let tail = num(p, "tail").unwrap_or(2.0).clamp(0.0, 60.0) as f32;
        let seconds = loopcraft_audio::ticks_to_secs(&s.project, s.project.pattern_len(pattern));
        crate::package::check_length(s, seconds, sample_rate)?;
        let project = (*s.project).clone();
        Ok(RenderJob::audio(Source { project, bank: s.bank(), sample_rate, mode: PlayMode::Pattern(pattern), span: None, tail, seconds }))
    })?;
    let Some(audio) = made.audio else { return Ok(made.value) };
    if audio.peak() < 1e-5 {
        return Err(Error::BadParam(format!("pattern '{name}' is silent: there is nothing to render")));
    }
    let dir = renders_dir(s)?;
    let io = |at: &Path, e: std::io::Error| Error::Io(format!("{}: {e}", at.display()));
    std::fs::create_dir_all(&dir).map_err(|e| io(&dir, e))?;
    let stem = safe_name(&name);
    let file = (1..10_000)
        .map(|n| dir.join(if n == 1 { format!("{stem}.wav") } else { format!("{stem} {n}.wav") }))
        .find(|f| !f.exists())
        .ok_or_else(|| Error::Io(format!("{}: no free file name", dir.display())))?;
    let path = file.to_str().ok_or_else(|| Error::Io(format!("{}: the path is not valid Unicode", file.display())))?.to_string();
    let wav = encode_wav(&audio, WavFormat::Pcm24);
    s.add_sample(&path, audio);

    let placed = sub(s, "record.import", &json!({"path": path, "tick": tick(p, "tick").unwrap_or(0)}))?;
    let mut replaced = 0;
    if replace {
        let channel = placed["channel"]
            .as_u64()
            .and_then(|i| s.project.channels.get(i as usize))
            .map(|c| c.id)
            .ok_or_else(|| Error::Io("the rendered channel went missing".into()))?;
        let extra = placed["clip"].as_u64().map(|i| i as usize);
        let (was, audio) = (ClipSource::Pattern { index: pattern }, ClipSource::Audio { channel });
        // The clips become audio where they lie, which a track locked to the pattern does not take.
        for clip in s.project.clips.iter().filter(|c| c.source == was) {
            fits_track(&s.project, clip.track, &audio)?;
        }
        let project = s.edit();
        for clip in &mut project.clips {
            if clip.source == was {
                clip.source = audio.clone();
                replaced += 1;
            }
        }
        // The clips that were the pattern now play the audio; the one placed for it is surplus.
        if replaced > 0
            && let Some(extra) = extra.filter(|i| *i < project.clips.len())
        {
            project.clips.remove(extra);
        }
    }
    // Written last: a render that is turned away leaves no file behind.
    std::fs::write(&file, wav).map_err(|e| io(&file, e))?;
    Ok(json!({"path": path, "channel": placed["channel"], "replaced": replaced}))
}

fn rate(p: &Value) -> u32 {
    num(p, "sample_rate").unwrap_or(44100.0).clamp(8000.0, 384_000.0) as u32
}

/// Bounce in place: renders clips of the playlist (pattern and audio clips, through their
/// channels and the mixer; the master track's effects and level are left out, since the audio
/// plays through them again) to a file in the recordings folder and puts one audio clip in their
/// place, as one undo step. With `effects` off the mixer tracks' effects and levels are left out
/// too, and the audio is routed to the track its clips played through, so they still apply.
///
/// In the background the clips are replaced when the render is done. Were they moved, changed or
/// removed in the meantime, the audio is kept and the playlist left as it is.
fn consolidate(s: &mut Session, p: &Value) -> Result<Value> {
    let sounds = |clip: &Clip| !matches!(clip.source, ClipSource::Automation { .. });
    // The clips as they were when the render began, when this places what a job rendered.
    let chosen: Vec<Clip> = match p.get("expect") {
        Some(expect) => serde_json::from_value(expect.clone()).map_err(|e| Error::BadParam(format!("'expect': {e}")))?,
        None if p.get("clips").is_some() => {
            crate::arrange::clip_list(s, p)?.into_iter().filter_map(|i| s.project.clips.get(i)).filter(|c| sounds(c)).cloned().collect()
        }
        None => {
            let (track, span) = (index(p, "track", 0)?, tick(p, "start").zip(tick(p, "end")).filter(|(start, end)| end > start));
            let (start, end) = span.ok_or_else(|| Error::BadParam("give 'clips', or 'track' with 'start' and 'end' (ticks)".into()))?;
            s.project.clips.iter().filter(|c| c.track == track && c.start < end && c.end() > start && sounds(c)).cloned().collect()
        }
    };
    let span = chosen.iter().map(|c| c.start).min().zip(chosen.iter().map(Clip::end).max());
    let (start, end) = span.ok_or_else(|| Error::BadParam("there are no pattern or audio clips there to consolidate".into()))?;
    let track = chosen.iter().map(|c| c.track).min().unwrap_or(0);
    let effects = flag(p, "effects").unwrap_or(true);
    let mut params = p.clone();
    params["expect"] = json!(chosen);
    let label = format!("Consolidate {} clip{}", chosen.len(), if chosen.len() == 1 { "" } else { "s" });
    let made = jobs::run(s, &params, label, Some("playlist.consolidate"), |s| {
        let sample_rate = rate(p);
        let seconds = loopcraft_audio::song_secs(&s.project, f64::from(end)) - loopcraft_audio::song_secs(&s.project, f64::from(start));
        crate::package::check_length(s, seconds, sample_rate)?;
        let mut project = (*s.project).clone();
        // Only the chosen clips sound; automation plays on as it does in the song.
        project.clips.retain(|clip| !sounds(clip) || chosen.contains(clip));
        for (i, insert) in project.mixer.iter_mut().enumerate() {
            if i == 0 || !effects {
                insert.effects.clear();
                (insert.volume, insert.pan) = (1.0, 0.0);
            }
        }
        Ok(RenderJob::audio(Source { project, bank: s.bank(), sample_rate, mode: PlayMode::Song, span: Some(Some((start, end))), tail: 0.0, seconds }))
    })?;
    let Some(audio) = made.audio else { return Ok(made.value) };
    if audio.peak() < 1e-5 {
        return Err(Error::BadParam("the clips are silent: there is nothing to consolidate".into()));
    }
    // Where each chosen clip is now; `None` when one is no longer what and where it was.
    let places = chosen.iter().map(|clip| s.project.clips.iter().position(|now| now == clip)).collect::<Option<Vec<usize>>>();
    if places.is_some() {
        fits_track(&s.project, track, &ClipSource::Audio { channel: u32::MAX })?;
    }
    let path = s.keep_wav(&audio, |n| format!("Consolidated {n}.wav"))?;
    let Some(mut places) = places else {
        let warning = format!("The clips changed while they were rendered: the playlist is left as it is, and the audio is kept in {path}");
        return Ok(json!({"path": path, "replaced": 0, "warning": warning}));
    };
    // Dry audio goes back through the mixer track its clips played through, when that is one track.
    let channels = |clip: &Clip| match &clip.source {
        ClipSource::Pattern { index } => s.project.patterns.get(*index).map_or(Vec::new(), |pattern| pattern.notes.keys().copied().collect()),
        ClipSource::Audio { channel } => vec![*channel],
        ClipSource::Automation { .. } => Vec::new(),
    };
    let mut inserts: Vec<usize> = chosen.iter().flat_map(channels).filter_map(|id| s.project.channels.iter().find(|c| c.id == id)).map(|c| c.insert).collect();
    inserts.sort_unstable();
    inserts.dedup();
    let route = inserts.first().copied().filter(|_| !effects && inserts.len() == 1);
    s.add_sample(&path, audio);
    let placed = sub(s, "record.import", &json!({"path": path, "tick": start, "track": track}))?;
    let project = s.edit();
    if let Some(clip) = placed["clip"].as_u64().and_then(|i| project.clips.get_mut(i as usize)) {
        clip.len = (end - start).max(1);
    }
    if let Some((channel, insert)) = placed["channel"].as_u64().and_then(|i| project.channels.get_mut(i as usize)).zip(route) {
        channel.insert = insert;
    }
    // The new clip is the last one, so the places of the old ones still hold.
    places.sort_unstable();
    places.dedup();
    let mut place = 0;
    project.clips.retain(|_| {
        place += 1;
        !places.contains(&(place - 1))
    });
    Ok(json!({"path": path, "channel": placed["channel"], "clip": project.clips.len().saturating_sub(1), "track": track, "replaced": places.len()}))
}

/// Copies every sample the project uses into `path`, for handing the project to someone else
/// by hand. Two different files with one name get a number.
fn export_data(s: &mut Session, p: &Value) -> Result<Value> {
    let dir = PathBuf::from(crate::commands::path_of(p)?);
    std::fs::create_dir_all(&dir).map_err(|e| Error::Io(format!("{}: {e}", dir.display())))?;
    let (mut copied, mut missing_files) = (Vec::new(), Vec::new());
    let mut sources: Vec<&str> = s.project.channels.iter().map(|c| c.plugin.sample.as_str()).filter(|p| !p.is_empty()).collect();
    sources.sort_unstable();
    sources.dedup();
    for source in sources {
        let name = Path::new(source).file_name().and_then(|n| n.to_str()).unwrap_or("sample.wav");
        let target = (1..1000).map(|n| if n == 1 { dir.join(name) } else { dir.join(format!("{n}_{name}")) }).find(|t| !t.exists());
        // (Only a file is copied: a device of that name would never end.)
        match target.filter(|_| Path::new(source).is_file()).map(|t| std::fs::copy(source, &t).map(|_| t)) {
            Some(Ok(t)) => copied.push(t.to_string_lossy().into_owned()),
            _ => missing_files.push(source.to_string()),
        }
    }
    Ok(json!({"copied": copied, "missing": missing_files}))
}

/// Removes sampler channels that nothing plays: no notes in any pattern and no audio clip.
fn purge_audio(s: &mut Session, _: &Value) -> Result<Value> {
    let project = &s.project;
    let unused: Vec<u32> = project
        .channels
        .iter()
        .filter(|c| c.plugin.kind == loopcraft_project::PluginKind::Sampler)
        .filter(|c| !project.patterns.iter().any(|pat| pat.notes.get(&c.id).is_some_and(|n| !n.is_empty())))
        .filter(|c| !project.clips.iter().any(|clip| clip.source == ClipSource::Audio { channel: c.id }))
        .map(|c| c.id)
        .collect();
    crate::commands::remove_channels(s, &unused);
    Ok(json!({"removed": unused.len()}))
}

fn diagnostics(s: &mut Session, _: &Value) -> Result<Value> {
    let (sample_rate, voices, playing) = s.with_renderer(|r| (r.sample_rate(), r.voice_count(), r.playing));
    let project = &s.project;
    Ok(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "audio": {"sample_rate": sample_rate, "voices": voices, "playing": playing},
        "project": {"channels": project.channels.len(), "patterns": project.patterns.len(), "clips": project.clips.len(), "notes": project.patterns.iter().flat_map(|p| p.notes.values()).map(Vec::len).sum::<usize>(), "effects": project.mixer.iter().map(|m| m.effects.len()).sum::<usize>()},
        "commands": crate::COMMANDS.len(),
        "data_folder": autosave::data_dir().map(|d| d.to_string_lossy().into_owned()),
    }))
}

fn project_info(s: &mut Session, p: &Value) -> Result<Value> {
    let info = &mut s.edit().info;
    for (key, field, limit) in [("author", &mut info.author, 120), ("genre", &mut info.genre, 60), ("comments", &mut info.comments, 4000)] {
        if let Some(value) = text(p, key) {
            *field = value.chars().take(limit).collect();
        }
    }
    Ok(json!(&s.project.info))
}

fn templates_dir() -> Option<PathBuf> {
    Some(autosave::data_dir()?.join("templates"))
}

/// The names of the user's templates.
pub fn templates() -> Vec<String> {
    let mut names: Vec<String> = templates_dir()
        .and_then(|dir| std::fs::read_dir(dir).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            (path.extension().and_then(|e| e.to_str()) == Some(PROJECT_EXTENSION))
                .then(|| path.file_stem().and_then(|n| n.to_str()).map(str::to_string))
                .flatten()
        })
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

/// A user template by name, if there is one.
pub fn template(name: &str) -> Option<Project> {
    serde_json::from_slice(&crate::read_file(templates_dir()?.join(format!("{}.{PROJECT_EXTENSION}", safe_name(name)))).ok()?).ok()
}

fn save_template(s: &mut Session, p: &Value) -> Result<Value> {
    let name = safe_name(text(p, "name").filter(|n| !n.trim().is_empty()).ok_or_else(|| Error::BadParam("'name' is required".into()))?);
    let dir = templates_dir().ok_or_else(|| Error::Io("no user data folder to keep templates in".into()))?;
    let file = dir.join(format!("{name}.{PROJECT_EXTENSION}"));
    let io = |e: std::io::Error| Error::Io(format!("{}: {e}", file.display()));
    std::fs::create_dir_all(&dir).map_err(io)?;
    std::fs::write(&file, serde_json::to_vec_pretty(&*s.project).map_err(|e| Error::Io(e.to_string()))?).map_err(io)?;
    Ok(json!({"template": name}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved_session(name: &str) -> (Session, PathBuf) {
        let dir = std::env::temp_dir().join(format!("loopcraft-bounce-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        (Session { path: Some(dir.join("song.loopproj").to_str().unwrap().to_string()), ..Session::default() }, dir)
    }

    #[test]
    fn a_pattern_renders_to_an_audio_clip_and_can_replace_its_clips() {
        let (mut s, dir) = saved_session("render");
        assert!(s.execute("pattern.quickRender", &json!({})).is_err(), "a silent pattern is not rendered");
        for step in [0, 4, 8, 12] {
            s.execute("channel.step", &json!({"channel": 0, "step": step})).unwrap();
        }
        s.execute("playlist.addClip", &json!({"start": 0})).unwrap();
        s.execute("playlist.addClip", &json!({"start": 384})).unwrap();
        let undo_before = s.history().0.len();

        let out = s.execute("pattern.quickRender", &json!({"tick": 768, "sample_rate": 8000, "tail": 0.1})).unwrap();
        assert!(out["path"].as_str().unwrap().ends_with("Pattern 1.wav"));
        assert_eq!(s.project.clips.len(), 3);
        assert_eq!(s.project.clips[2].start, 768);
        assert_eq!(s.history().0.len(), undo_before + 1, "one undo step for channel and clip together");

        // A track locked to the pattern does not take the audio in its place; nothing is written.
        s.execute("playlist.track", &json!({"track": 0, "locked": true})).unwrap();
        let refused = s.execute("pattern.renderAndReplace", &json!({"sample_rate": 8000, "tail": 0.1})).unwrap_err();
        assert!(refused.to_string().contains("locked to its content") && s.project.clips.len() == 3, "{refused}");
        s.execute("playlist.track", &json!({"track": 0, "locked": false})).unwrap();

        let out = s.execute("pattern.renderAndReplace", &json!({"sample_rate": 8000, "tail": 0.1})).unwrap();
        assert_eq!(out["replaced"], 2);
        assert!(out["path"].as_str().unwrap().ends_with("Pattern 1 2.wav"), "an earlier render is never overwritten");
        assert!(s.project.clips.iter().all(|c| matches!(c.source, ClipSource::Audio { .. })));
        assert_eq!(s.project.clips.len(), 3);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.project.clips.iter().filter(|c| c.source == ClipSource::Pattern { index: 0 }).count(), 2);
        assert!(s.execute("pattern.render", &json!({"pattern": 9})).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn housekeeping_commands() {
        let (mut s, dir) = saved_session("housekeeping");
        s.execute("channel.step", &json!({"channel": 0, "step": 0})).unwrap();
        s.execute("pattern.quickRender", &json!({"sample_rate": 8000, "tail": 0.1})).unwrap();
        let out = s.execute("file.exportData", &json!({"path": dir.join("data").to_str().unwrap()})).unwrap();
        assert_eq!((out["copied"].as_array().unwrap().len(), out["missing"].as_array().unwrap().len()), (1, 0));
        assert_eq!(s.execute("tools.purgeAudioClips", &json!({})).unwrap()["removed"], 0, "the render is on the playlist");
        s.execute("playlist.removeClip", &json!({"clip": 0})).unwrap();
        assert_eq!(s.execute("tools.purgeAudioClips", &json!({})).unwrap()["removed"], 1);
        assert_eq!(s.project.channels.len(), 4);
        let d = s.execute("help.diagnostics", &json!({})).unwrap();
        assert_eq!((d["project"]["channels"].as_u64(), d["project"]["notes"].as_u64()), (Some(4), Some(1)));
        s.view.mixer = false;
        s.execute("view.arrange", &json!({})).unwrap();
        assert!(s.view.mixer && s.view.playlist);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn templates_and_project_info() {
        let mut s = Session::default();
        s.execute("transport.tempo", &json!({"bpm": 87})).unwrap();
        let info = s.execute("options.projectInfo", &json!({"author": "Ada", "comments": "x".repeat(9000)})).unwrap();
        assert_eq!((info["author"].as_str(), info["comments"].as_str().map(str::len)), (Some("Ada"), Some(4000)));
        let name = format!("Slow jam {}", std::process::id());
        assert_eq!(s.execute("file.saveAsTemplate", &json!({"name": format!("{name}/..")})).unwrap()["template"], format!("{name}___"));
        s.execute("file.saveAsTemplate", &json!({"name": name})).unwrap();
        assert!(templates().contains(&name));
        assert_eq!(template(&name).unwrap().tempo, 87.0);
        let mut fresh = Session::default();
        fresh.execute("file.newFromTemplate", &json!({"template": name})).unwrap();
        assert_eq!((fresh.project.tempo, fresh.project.info.author.as_str(), fresh.path.is_none()), (87.0, "Ada", true));
        assert!(fresh.execute("file.newFromTemplate", &json!({"template": "no such template"})).is_err());
        assert!(s.execute("file.saveAsTemplate", &json!({"name": "  "})).is_err());
    }
}
