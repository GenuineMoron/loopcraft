//! Turning what plays into audio that can be arranged: rendering a pattern to a file and placing
//! it as an audio clip. Also project templates and the project's own notes.

use std::path::{Path, PathBuf};

use loopcraft_audio::{PlayMode, render_offline};
use loopcraft_audiofile::{WavFormat, encode_wav};
use loopcraft_project::{ClipSource, Project};
use serde_json::{Value, json};

use crate::commands::{Command, cmd, index, missing, no_history, num, text, tick};
use crate::{Error, PROJECT_EXTENSION, Result, Session, autosave};

pub const COMMANDS: &[Command] = &[
    cmd("pattern.quickRender", "Quick render as audio clip", "Patterns/Quick render as audio clip", "", "pattern?, tick? (where the clip goes; 0)", |s, p| {
        render(s, p, false)
    }),
    cmd("pattern.render", "Render as audio clip", "Patterns/Render as audio clip", "Ctrl+Alt+C", "pattern?, tick?, sample_rate?, tail? (seconds)", |s, p| {
        render(s, p, false)
    }),
    cmd("pattern.renderAndReplace", "Render and replace", "Patterns/Render and replace", "Ctrl+Alt+R", "pattern?, sample_rate?, tail?", |s, p| {
        render(s, p, true)
    }),
    cmd("options.projectInfo", "Project info", "", "", "author?, genre?, comments?", project_info),
    cmd("file.saveAsTemplate", "Save as template…", "File/Save as template…", "", "name", save_template),
    no_history(cmd("file.templates", "List templates", "", "", "", |_, _| Ok(json!(templates())))),
];

/// Runs another registered command inside this one, so both land in one undo step.
fn sub(s: &mut Session, id: &str, p: &Value) -> Result<Value> {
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
/// of the audio instead.
fn render(s: &mut Session, p: &Value, replace: bool) -> Result<Value> {
    let pattern = index(p, "pattern", s.pattern)?;
    let name = s.project.patterns.get(pattern).ok_or_else(|| missing("pattern", pattern))?.name.clone();
    let rate = num(p, "sample_rate").unwrap_or(44100.0).clamp(8000.0, 384_000.0) as u32;
    let tail = num(p, "tail").unwrap_or(2.0).clamp(0.0, 60.0) as f32;
    let audio = render_offline(s.project.clone(), s.bank(), rate, PlayMode::Pattern(pattern), tail);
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
    std::fs::write(&file, encode_wav(&audio, WavFormat::Pcm24)).map_err(|e| io(&file, e))?;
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
        let project = s.edit();
        for clip in &mut project.clips {
            if clip.source == (ClipSource::Pattern { index: pattern }) {
                clip.source = ClipSource::Audio { channel };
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
    Ok(json!({"path": path, "channel": placed["channel"], "replaced": replaced}))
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
    serde_json::from_slice(&std::fs::read(templates_dir()?.join(format!("{}.{PROJECT_EXTENSION}", safe_name(name)))).ok()?).ok()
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
