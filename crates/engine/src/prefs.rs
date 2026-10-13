//! Preferences: what LoopCraft remembers between runs (theme, options, audio devices, UI scale),
//! kept as JSON in the user's data folder, and the commands that read, change and reset them.
//!
//! The theme and the on/off options live in the [`Session`]; the rest has no place there (it
//! belongs to the machine, not to a session), so it is kept here, process-wide, the way the
//! browser's folder list is. Hosts watch [`revision`] to learn that something changed.

use std::sync::atomic::{AtomicU64, Ordering};

use loopcraft_project::Project;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::commands::{Command, cmd, text};
use crate::{Error, Result, Session, Theme, autosave};

pub const COMMANDS: &[Command] = &[
    cmd("options.get", "Read the preferences", "", "", "", |s, _| Ok(json!(s.prefs()))),
    cmd(
        "options.set",
        "Change preferences",
        "",
        "",
        "any of: theme (slate|dark|light), metronome, typing_keyboard, record_audio, output_device, input_device ('' = system default), \
         buffer_size (frames, 0 = device default), sample_rate (Hz, 0 = device default), ui_scale (0.5–2.5), autosave_secs (5–3600), default_tempo (10–522)",
        set,
    ),
    cmd("options.reset", "Reset preferences to defaults", "", "", "", |s, _| commit(s, Prefs::default())),
    cmd("options.audio", "Audio settings", "Options/Audio settings", "", "", |s, _| open(s, Tab::Audio)),
    cmd("options.general", "General settings", "Options/General settings", "", "", |s, _| open(s, Tab::General)),
    cmd("options.theme", "Theme settings", "Options/Theme settings", "", "theme? (slate|dark|light: also switches to it)", |s, p| {
        if let Some(theme) = text(p, "theme") {
            set(s, &json!({"theme": theme}))?;
        }
        open(s, Tab::Theme)
    }),
];

/// A page of the settings window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tab {
    Audio,
    General,
    Theme,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Audio, Tab::General, Tab::Theme];

    /// The tab's name in ids: `options.<id>` opens it.
    pub fn id(self) -> &'static str {
        match self {
            Tab::Audio => "audio",
            Tab::General => "general",
            Tab::Theme => "theme",
        }
    }
}

fn open(s: &mut Session, tab: Tab) -> Result<Value> {
    s.view.settings = Some(tab);
    Ok(json!({"settings": tab, "theme": s.view.theme}))
}

/// Everything remembered between runs. Missing fields take their defaults and unknown ones are
/// ignored, so files from older and newer versions both load.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub theme: Theme,
    pub metronome: bool,
    pub typing_keyboard: bool,
    /// With Record armed, Play also captures the audio input.
    pub record_audio: bool,
    /// Device names as the system reports them; empty is the system default.
    pub output_device: String,
    pub input_device: String,
    /// Requested output buffer in frames; 0 leaves it to the device.
    pub buffer_size: u32,
    /// Requested output rate in Hz; 0 leaves it to the device.
    pub sample_rate: u32,
    pub ui_scale: f64,
    /// Seconds between recovery copies of unsaved work.
    pub autosave_secs: u32,
    /// Tempo of new projects.
    pub default_tempo: f64,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            theme: Theme::default(),
            metronome: false,
            typing_keyboard: true,
            record_audio: false,
            output_device: String::new(),
            input_device: String::new(),
            buffer_size: 0,
            sample_rate: 0,
            ui_scale: 1.0,
            autosave_secs: 15,
            default_tempo: f64::from(Project::default().tempo),
        }
    }
}

/// Longest device name kept.
const MAX_NAME: usize = 256;

impl Prefs {
    /// Every number brought into the range the app can honour: a hand-edited or hostile file (or
    /// command) cannot ask for a zero-frame buffer or a 90x interface.
    pub fn clamped(mut self) -> Self {
        let or_default = |v: u32, min: u32, max: u32| if v == 0 { 0 } else { v.clamp(min, max) };
        let finite = |v: f64, fallback: f64, min: f64, max: f64| if v.is_finite() { v.clamp(min, max) } else { fallback };
        let defaults = Prefs::default();
        self.buffer_size = or_default(self.buffer_size, 16, 8192);
        self.sample_rate = or_default(self.sample_rate, 8000, 192_000);
        self.ui_scale = finite(self.ui_scale, defaults.ui_scale, 0.5, 2.5);
        self.autosave_secs = self.autosave_secs.clamp(5, 3600);
        self.default_tempo = finite(self.default_tempo, defaults.default_tempo, 10.0, 522.0);
        for name in [&mut self.output_device, &mut self.input_device] {
            if name.chars().count() > MAX_NAME {
                *name = name.chars().take(MAX_NAME).collect();
            }
        }
        self
    }
}

/// The preferences as last read or written, so asking costs a clone, not a file read.
static STORE: std::sync::Mutex<Option<Prefs>> = std::sync::Mutex::new(None);
static REVISION: AtomicU64 = AtomicU64::new(0);

fn file() -> Option<std::path::PathBuf> {
    Some(autosave::data_dir()?.join("prefs.json"))
}

/// Bumped whenever the preferences change: hosts compare it instead of the whole struct.
pub fn revision() -> u64 {
    REVISION.load(Ordering::Relaxed)
}

/// The saved preferences. A missing, unreadable or damaged file gives the defaults.
pub fn stored() -> Prefs {
    STORE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get_or_insert_with(|| {
            file().and_then(|path| std::fs::read(path).ok()).and_then(|bytes| serde_json::from_slice::<Prefs>(&bytes).ok()).unwrap_or_default().clamped()
        })
        .clone()
}

fn store(prefs: Option<Prefs>) {
    *STORE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = prefs;
    REVISION.fetch_add(1, Ordering::Relaxed);
}

/// Written beside its final name and renamed over it, so a crash mid-write leaves the old file.
fn save(prefs: &Prefs) -> Result<()> {
    let path = file().ok_or_else(|| Error::Io("no user data folder to keep preferences in".into()))?;
    let io = |e: std::io::Error| Error::Io(format!("{}: {e}", path.display()));
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_vec_pretty(prefs).map_err(|e| Error::Io(e.to_string()))?;
    std::fs::write(&tmp, json).and_then(|()| std::fs::rename(&tmp, &path)).map_err(io)
}

/// A new project as the user wants them to start.
pub(crate) fn new_project() -> Project {
    Project { tempo: stored().default_tempo as f32, ..Project::default() }
}

/// Applies and saves. Preferences that cannot be written (no data folder, a full disk) still
/// apply for this run; the result says why they will not be remembered.
fn commit(s: &mut Session, prefs: Prefs) -> Result<Value> {
    s.apply_prefs(&prefs);
    let mut out = json!(prefs);
    if let Err(e) = save(&prefs) {
        out["warning"] = json!(format!("not saved: {e}"));
    }
    Ok(out)
}

fn set(s: &mut Session, p: &Value) -> Result<Value> {
    let mut merged = json!(s.prefs());
    let (Some(fields), Some(given)) = (merged.as_object_mut(), p.as_object()) else {
        return Err(Error::BadParam("options.set takes an object of settings".into()));
    };
    let unknown: Vec<&str> = given.keys().map(String::as_str).filter(|key| !fields.contains_key(*key)).collect();
    if !unknown.is_empty() {
        let known: Vec<&str> = fields.keys().map(String::as_str).collect();
        return Err(Error::BadParam(format!("unknown setting {}; the settings are {}", unknown.join(", "), known.join(", "))));
    }
    fields.extend(given.clone());
    let prefs: Prefs = serde_json::from_value(merged).map_err(|e| Error::BadParam(e.to_string()))?;
    commit(s, prefs.clamped())
}

impl Session {
    /// The preferences as they stand: the saved ones, with this session's theme and options.
    pub fn prefs(&self) -> Prefs {
        Prefs { theme: self.view.theme, metronome: self.metronome, typing_keyboard: self.typing_keyboard, record_audio: self.record_audio, ..stored() }
    }

    /// Makes `prefs` current: the theme and options in this session, the rest for the host to
    /// pick up (see [`revision`]). Does not write the file.
    pub fn apply_prefs(&mut self, prefs: &Prefs) {
        self.view.theme = prefs.theme;
        self.metronome = prefs.metronome;
        self.typing_keyboard = prefs.typing_keyboard;
        self.record_audio = prefs.record_audio;
        store(Some(prefs.clone().clamped()));
        self.sync();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test: the preferences are process-global state.
    #[test]
    fn preferences_round_trip_clamp_and_survive_bad_input() {
        let path = file().unwrap();
        assert!(path.starts_with(std::env::temp_dir()), "tests never touch the real user folder");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let _ = std::fs::remove_file(&path);
        store(None);
        let mut s = Session::default();
        assert_eq!(s.execute("options.get", &json!({})).unwrap(), json!(Prefs::default()));

        // Round trip: set, read back, and a later run finds it on disk.
        let wanted = json!({
            "theme": "light", "metronome": true, "typing_keyboard": false, "record_audio": true, "output_device": "Speakers", "input_device": "Mic",
            "buffer_size": 256, "sample_rate": 44100, "ui_scale": 1.25, "autosave_secs": 60, "default_tempo": 96.0,
        });
        assert_eq!(s.execute("options.set", &wanted).unwrap(), wanted);
        assert_eq!(s.execute("options.get", &json!({})).unwrap(), wanted);
        assert!(s.metronome && !s.typing_keyboard && s.record_audio && s.view.theme == Theme::Light && s.with_renderer(|r| r.metronome));
        assert!(!s.can_undo() && !s.dirty, "preferences are not project edits");
        store(None);
        let mut next = Session::default();
        next.apply_prefs(&stored());
        assert_eq!(json!(next.prefs()), wanted);
        assert!(!path.with_extension("json.tmp").exists());
        // New projects start at the chosen tempo.
        next.execute("file.new", &json!({})).unwrap();
        assert_eq!(next.project.tempo, 96.0);
        next.execute("options.set", &json!({"default_tempo": Prefs::default().default_tempo})).unwrap();

        // The existing option commands and the preferences are one state.
        next.execute("options.metronome", &json!({"on": false})).unwrap();
        assert_eq!(next.execute("options.get", &json!({})).unwrap()["metronome"], false);

        // Clamping; 0 stays "device default".
        let before = revision();
        let out =
            next.execute("options.set", &json!({"buffer_size": 3, "sample_rate": 999_999, "ui_scale": 40, "autosave_secs": 0, "default_tempo": 5000})).unwrap();
        assert_eq!(
            (&out["buffer_size"], &out["sample_rate"], &out["ui_scale"], &out["autosave_secs"], &out["default_tempo"]),
            (&json!(16), &json!(192_000), &json!(2.5), &json!(5), &json!(522.0))
        );
        assert!(revision() > before);
        let out = next.execute("options.set", &json!({"buffer_size": 0, "sample_rate": 0, "output_device": "x".repeat(1000)})).unwrap();
        assert_eq!((&out["buffer_size"], &out["sample_rate"], out["output_device"].as_str().unwrap().len()), (&json!(0), &json!(0), MAX_NAME));

        // An unknown key or a wrong value is an error that names it, and changes nothing.
        let kept = next.prefs();
        for (bad, says) in [
            (json!({"volume": 1, "theme": "dark"}), "volume"),
            (json!({"theme": "neon"}), "neon"),
            (json!({"buffer_size": -4}), "-4"),
            (json!({"metronome": "yes"}), "yes"),
            (json!([1]), "object"),
        ] {
            let Err(Error::BadParam(why)) = next.execute("options.set", &bad) else { panic!("{bad} was accepted") };
            assert!(why.contains(says), "{why}");
            assert_eq!(next.prefs(), kept);
        }
        assert!(next.execute("options.theme", &json!({"theme": "neon"})).is_err() && next.view.settings.is_none());

        // The three settings commands open the window on their tab.
        for tab in Tab::ALL {
            assert_eq!(next.execute(&format!("options.{}", tab.id()), &json!({})).unwrap()["settings"], tab.id());
            assert_eq!((next.view.settings, &next.inspect()["view"]["settings"]), (Some(tab), &json!(tab.id())));
        }
        assert_eq!(next.execute("options.theme", &json!({"theme": "dark"})).unwrap()["theme"], "dark");
        assert_eq!(stored().theme, Theme::Dark);

        // Files from other versions load; a damaged one is ignored, not fatal.
        std::fs::write(&path, br#"{"theme": "light", "buffer_size": 1, "from_the_future": [1, 2]}"#).unwrap();
        store(None);
        assert_eq!(stored(), Prefs { theme: Theme::Light, buffer_size: 16, ..Prefs::default() });
        for damaged in [&b"{ damaged"[..], br#"{"theme": 7}"#, b""] {
            std::fs::write(&path, damaged).unwrap();
            store(None);
            assert_eq!(stored(), Prefs::default());
        }

        assert_eq!(next.execute("options.reset", &json!({})).unwrap(), json!(Prefs::default()));
        assert_eq!((next.view.theme, serde_json::from_slice::<Prefs>(&std::fs::read(&path).unwrap()).unwrap()), (Theme::Slate, Prefs::default()));
        std::fs::remove_file(&path).unwrap();
        store(None);
    }
}
