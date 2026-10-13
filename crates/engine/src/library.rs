//! The file library behind the browser: folders the user has added, listed on demand, with
//! audio files auditioned straight to the output (never through the mix).

use std::path::Path;

use serde_json::{Value, json};

use crate::commands::{Command, cmd, path_of};
use crate::{Error, Result, Session, autosave};

pub const COMMANDS: &[Command] = &[
    cmd("browser.addFolder", "Add folder to browser", "", "", "path", add_folder),
    cmd("browser.removeFolder", "Remove folder from browser", "", "", "path", remove_folder),
    cmd("browser.folders", "List browser folders", "", "", "", |_, _| Ok(json!(folders()))),
    cmd("browser.list", "List a folder", "", "", "path", list),
    cmd("browser.preview", "Preview audio file", "", "", "path", preview),
    cmd("browser.stopPreview", "Stop preview", "", "", "", |s, _| {
        s.with_renderer(|r| r.preview(None));
        Ok(Value::Null)
    }),
];

/// Entries returned for one folder; a bigger folder is cut off there and says so.
const MAX_ENTRIES: usize = 2000;
/// Longest file auditioned whole (decoded size is what costs, not seconds).
const MAX_PREVIEW_BYTES: u64 = 200 * 1024 * 1024;

fn store() -> Option<std::path::PathBuf> {
    Some(autosave::data_dir()?.join("library.json"))
}

/// The list as last read or written, so asking for it every frame costs a clone, not a file read.
static FOLDERS: std::sync::Mutex<Option<Vec<String>>> = std::sync::Mutex::new(None);

/// The folders the user added, in the order they added them.
pub fn folders() -> Vec<String> {
    FOLDERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get_or_insert_with(|| store().and_then(|p| std::fs::read(p).ok()).and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default())
        .clone()
}

fn save(list: &[String]) -> Result<()> {
    let path = store().ok_or_else(|| Error::Io("no user data folder to remember browser folders in".into()))?;
    let io = |e: std::io::Error| Error::Io(format!("{}: {e}", path.display()));
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    std::fs::write(&path, serde_json::to_vec_pretty(list).map_err(|e| Error::Io(e.to_string()))?).map_err(io)?;
    *FOLDERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(list.to_vec());
    Ok(())
}

fn add_folder(_: &mut Session, p: &Value) -> Result<Value> {
    let path = path_of(p)?;
    if !Path::new(path).is_dir() {
        return Err(Error::NotFound(format!("folder {path}")));
    }
    let mut list = folders();
    if !list.iter().any(|f| f == path) {
        list.push(path.to_string());
        save(&list)?;
    }
    Ok(json!(list))
}

fn remove_folder(_: &mut Session, p: &Value) -> Result<Value> {
    let path = path_of(p)?;
    let mut list = folders();
    list.retain(|f| f != path);
    save(&list)?;
    Ok(json!(list))
}

/// What a file is to LoopCraft, by extension.
pub fn kind_of(path: &Path) -> &'static str {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        e if loopcraft_audiofile::EXTENSIONS.contains(&e) => "audio",
        "mid" | "midi" => "midi",
        e if e == crate::PROJECT_EXTENSION => "project",
        _ => "other",
    }
}

fn list(_: &mut Session, p: &Value) -> Result<Value> {
    let path = path_of(p)?;
    let mut entries: Vec<(bool, String, String, &'static str)> = std::fs::read_dir(path)
        .map_err(|e| Error::Io(format!("{path}: {e}")))?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let full = entry.path();
            let dir = full.is_dir();
            // Hidden entries and files LoopCraft can do nothing with stay out of the way.
            let kind = if dir { "folder" } else { kind_of(&full) };
            (!name.starts_with('.') && kind != "other").then(|| (dir, name, full.to_string_lossy().into_owned(), kind))
        })
        .collect();
    entries.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase())));
    let truncated = entries.len() > MAX_ENTRIES;
    entries.truncate(MAX_ENTRIES);
    Ok(json!({
        "entries": entries.into_iter().map(|(_, name, path, kind)| json!({"name": name, "path": path, "kind": kind})).collect::<Vec<_>>(),
        "truncated": truncated,
    }))
}

fn preview(s: &mut Session, p: &Value) -> Result<Value> {
    let path = path_of(p)?;
    let size = std::fs::metadata(path).map_err(|e| Error::Io(format!("{path}: {e}")))?.len();
    if size > MAX_PREVIEW_BYTES {
        return Err(Error::BadParam(format!("{path} is too large to preview ({} MB)", size / (1024 * 1024))));
    }
    let ext = Path::new(path).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    let bytes = std::fs::read(path).map_err(|e| Error::Io(format!("{path}: {e}")))?;
    let audio = loopcraft_audiofile::decode(bytes, ext.as_deref()).map_err(|e| Error::Io(format!("{path}: {e}")))?;
    let seconds = audio.frames() as f64 / f64::from(audio.sample_rate.max(1));
    let info = json!({"seconds": seconds, "sample_rate": audio.sample_rate, "channels": audio.channels.len()});
    s.with_renderer(|r| r.preview(Some(std::sync::Arc::new(audio))));
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_list_and_preview() {
        let dir = std::env::temp_dir().join(format!("loopcraft-library-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Drums")).unwrap();
        let tone = loopcraft_dsp::AudioBuffer { sample_rate: 8000, channels: vec![(0..4000).map(|i| (i as f32 * 0.3).sin() * 0.5).collect()] };
        std::fs::write(dir.join("b tone.wav"), loopcraft_audiofile::encode_wav(&tone, loopcraft_audiofile::WavFormat::Pcm16)).unwrap();
        std::fs::write(dir.join("A song.mid"), b"MThd").unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        std::fs::write(dir.join(".hidden.wav"), b"x").unwrap();
        let path = dir.to_str().unwrap();

        let mut s = Session::default();
        let listed = s.execute("browser.list", &json!({"path": path})).unwrap();
        let names: Vec<_> =
            listed["entries"].as_array().unwrap().iter().map(|e| (e["name"].as_str().unwrap().to_string(), e["kind"].as_str().unwrap().to_string())).collect();
        assert_eq!(names, [("Drums".into(), "folder".into()), ("A song.mid".into(), "midi".into()), ("b tone.wav".into(), "audio".into())]);

        let info = s.execute("browser.preview", &json!({"path": dir.join("b tone.wav").to_str().unwrap()})).unwrap();
        assert_eq!(info["seconds"], 0.5);
        let mut block = vec![0.0f32; 2000];
        s.with_renderer(|r| r.render(&mut block));
        assert!(block.iter().any(|x| x.abs() > 0.05), "the preview is audible while the transport is stopped");
        assert_eq!(s.with_renderer(|r| r.peaks[0]), [0.0, 0.0], "and stays out of the mix");
        s.execute("browser.stopPreview", &json!({})).unwrap();
        s.with_renderer(|r| r.render(&mut block));
        assert!(block.iter().all(|x| *x == 0.0));

        assert!(s.execute("browser.addFolder", &json!({"path": path})).unwrap().as_array().unwrap().iter().any(|f| f == path));
        assert!(folders().iter().any(|f| f == path));
        assert!(!s.execute("browser.removeFolder", &json!({"path": path})).unwrap().as_array().unwrap().iter().any(|f| f == path));
        for (id, bad) in [
            ("browser.addFolder", json!({"path": dir.join("nope").to_str().unwrap()})),
            ("browser.list", json!({"path": dir.join("nope").to_str().unwrap()})),
            ("browser.preview", json!({"path": dir.join("A song.mid").to_str().unwrap()})),
            ("browser.preview", json!({})),
        ] {
            assert!(s.execute(id, &bad).is_err(), "{id} {bad}");
        }
        assert!(!s.can_undo(), "browsing is not an edit");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
