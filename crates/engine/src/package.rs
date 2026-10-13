//! Lossless export and self-contained project packages. A package is a `.zip` holding
//! `project.loopproj` plus every sampler sample under `samples/`, with the sample paths in the
//! packaged project pointing at those entries, so it opens on a machine that has none of the
//! original files.

use std::path::Path;

use loopcraft_audio::{PlayMode, render_offline};
use loopcraft_audiofile::{WavFormat, encode_flac, encode_wav, zip};
use loopcraft_project::{Plugin, PluginKind, Project};
use serde_json::{Value, json};

use crate::commands::{Command, cmd, no_history, num, path_of, text};
use crate::{Error, Result, Session};

pub const COMMANDS: &[Command] = &[
    cmd("file.exportFlac", "FLAC file…", "File/Export/FLAC file…", "", "path, bits? (16|24), sample_rate?, mode? (song|pattern), tail? (seconds)", export_flac),
    cmd("file.exportZip", "Zipped loop package…", "File/Export/Zipped loop package…", "", "path", export_zip),
    no_history(cmd("file.openZip", "Open zipped loop package…", "File/Open zipped loop package…", "", "path", open_zip)),
];

/// The project inside a package (`project.` + [`crate::PROJECT_EXTENSION`]).
const PROJECT_ENTRY: &str = "project.loopproj";
/// Where a package keeps its samples. Only entries below it are ever unpacked.
const SAMPLES: &str = "samples/";

fn export_flac(s: &mut Session, p: &Value) -> Result<Value> {
    let path = path_of(p)?;
    let bits = match num(p, "bits") {
        None => 24,
        Some(b) if b == 16.0 || b == 24.0 => b as u8,
        Some(_) => return Err(Error::BadParam("'bits' must be 16 or 24".into())),
    };
    // The same defaults and limits as `file.export`.
    let rate = num(p, "sample_rate").unwrap_or(44100.0).clamp(8000.0, 384_000.0) as u32;
    let mode = match text(p, "mode") {
        Some("song") => PlayMode::Song,
        Some("pattern") => PlayMode::Pattern(s.pattern),
        None if s.project.clips.is_empty() => PlayMode::Pattern(s.pattern),
        None => PlayMode::Song,
        Some(m) => return Err(Error::BadParam(format!("mode '{m}' is not song or pattern"))),
    };
    let tail = num(p, "tail").unwrap_or(4.0).clamp(0.0, 60.0) as f32;
    let audio = render_offline(s.project.clone(), s.bank(), rate, mode, tail);
    std::fs::write(path, encode_flac(&audio, bits)).map_err(|e| Error::Io(format!("{path}: {e}")))?;
    Ok(json!({"path": path, "frames": audio.frames(), "seconds": audio.frames() as f64 / f64::from(rate), "peak": audio.peak()}))
}

fn samplers(project: &mut Project) -> impl Iterator<Item = &mut Plugin> {
    project.channels.iter_mut().map(|c| &mut c.plugin).filter(|p| p.kind == PluginKind::Sampler && !p.sample.is_empty())
}

fn export_zip(s: &mut Session, p: &Value) -> Result<Value> {
    let mut path = path_of(p)?.to_string();
    if Path::new(&path).extension().is_none() {
        path += ".zip";
    }
    let mut project = (*s.project).clone();
    let mut entries: Vec<(String, Vec<u8>)> = vec![(PROJECT_ENTRY.to_string(), Vec::new())];
    // original path → packaged name: a sample several channels share is packed once.
    let mut packed = std::collections::HashMap::<String, String>::new();
    let mut warnings = Vec::new();
    for plugin in samplers(&mut project) {
        if let Some(name) = packed.get(&plugin.sample) {
            plugin.sample.clone_from(name);
            continue;
        }
        // File names come from the user's disk: keep only what every file system and unzipper accepts.
        let mut file: String = Path::new(&plugin.sample)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("sample")
            .chars()
            .map(|c| if c.is_alphanumeric() || " -_.".contains(c) { c } else { '_' })
            .collect();
        // The file as it is on disk. A sample that only lives in memory (the web app), or whose
        // file has gone since it was loaded, is written as a float WAV, which loses nothing.
        let bytes = match (std::fs::read(&plugin.sample), s.sample(&plugin.sample)) {
            (Ok(bytes), _) => bytes,
            (Err(_), Some(audio)) => {
                file += ".wav";
                encode_wav(audio, WavFormat::Float32)
            }
            (Err(e), None) => {
                warnings.push(format!("{}: {e} (left out of the package)", plugin.sample));
                continue;
            }
        };
        let mut name = format!("{SAMPLES}{file}");
        let mut copy = 1;
        while entries.iter().any(|(used, _)| *used == name) {
            copy += 1;
            name = format!("{SAMPLES}{copy}_{file}");
        }
        entries.push((name.clone(), bytes));
        packed.insert(std::mem::replace(&mut plugin.sample, name.clone()), name);
    }
    if let Some((_, json)) = entries.first_mut() {
        *json = serde_json::to_vec_pretty(&project).map_err(|e| Error::Io(e.to_string()))?;
    }
    let bytes = zip::write(&entries).map_err(|e| Error::Io(format!("{path}: {e}")))?;
    // Write beside the target, then rename: a failed export never truncates an existing package.
    let tmp = format!("{path}.tmp");
    std::fs::write(&tmp, &bytes).and_then(|()| std::fs::rename(&tmp, &path)).map_err(|e| Error::Io(format!("{path}: {e}")))?;
    Ok(json!({"path": path, "samples": entries.len() - 1, "bytes": bytes.len(), "warnings": warnings}))
}

fn open_zip(s: &mut Session, p: &Value) -> Result<Value> {
    let path = path_of(p)?;
    let io = |e: &dyn std::fmt::Display| Error::Io(format!("{path}: {e}"));
    let bytes = std::fs::read(path).map_err(|e| io(&e))?;
    // The reader rejects archives with entry names that are not plain relative paths.
    let entries = zip::read(&bytes).map_err(|e| io(&e))?;
    let json =
        entries.iter().find(|(name, _)| name == PROJECT_ENTRY).ok_or_else(|| io(&format_args!("not a LoopCraft package (no {PROJECT_ENTRY} inside)")))?.1;
    let mut project: Project = serde_json::from_slice(json).map_err(|e| io(&format_args!("the packaged project is damaged: {e}")))?;
    let stem = Path::new(path).file_stem().and_then(|n| n.to_str()).unwrap_or("package");
    let folder = Path::new(path).with_file_name(format!("{stem}_unpacked"));
    let mut unpacked = 0;
    for (name, data) in entries.iter().filter(|(name, _)| name.starts_with(SAMPLES)) {
        // Nothing but samples the project uses is written, and only below `folder`.
        let target = folder.join(name);
        let mut users = samplers(&mut project).filter(|plugin| plugin.sample == *name).peekable();
        if users.peek().is_none() {
            continue;
        }
        target
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&target, data))
            .map_err(|e| io(&format_args!("cannot unpack {name}: {e}")))?;
        users.for_each(|plugin| plugin.sample = target.to_string_lossy().into_owned());
        unpacked += 1;
    }
    // Save asks for a place: the package itself is not a project file to overwrite.
    let warnings = s.replace_project(project, None);
    Ok(json!({"folder": folder.to_string_lossy(), "samples": unpacked, "warnings": warnings}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use loopcraft_dsp::AudioBuffer;
    use loopcraft_project::Channel;

    fn run(s: &mut Session, id: &str, p: Value) -> Value {
        s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("loopcraft-package-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn tone(hz: f32) -> AudioBuffer {
        AudioBuffer { sample_rate: 22050, channels: vec![(0..4000).map(|i| (i as f32 * hz * std::f32::consts::TAU / 22050.0).sin() * 0.5).collect()] }
    }

    fn sampler(s: &mut Session, sample: &str, step: u32) {
        let added = run(s, "channel.add", json!({"kind": "sampler", "sample": sample}));
        assert_eq!(added["warnings"], json!([]));
        run(s, "channel.step", json!({"channel": added["channel"], "step": step}));
    }

    fn render(s: &Session) -> AudioBuffer {
        render_offline(s.project.clone(), s.bank(), 22050, PlayMode::Pattern(0), 0.5)
    }

    #[test]
    fn a_package_round_trips_the_project_and_its_samples() {
        let dir = temp("round-trip");
        // Two different files with the same name, one of them used twice, and a sample that only lives in memory.
        for (folder, hz) in [("a", 220.0), ("b", 330.0)] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
            std::fs::write(dir.join(folder).join("tone.wav"), encode_wav(&tone(hz), WavFormat::Pcm16)).unwrap();
        }
        let (a, b) = (dir.join("a").join("tone.wav"), dir.join("b").join("tone.wav"));
        let mut s = Session::default();
        s.add_sample("memory: only?", tone(440.0));
        for (sample, step) in [(a.to_str().unwrap(), 0), (b.to_str().unwrap(), 4), (a.to_str().unwrap(), 8), ("memory: only?", 12)] {
            sampler(&mut s, sample, step);
        }
        run(&mut s, "channel.step", json!({"channel": 0, "step": 2}));
        let (before, revision) = (s.project.clone(), s.revision);

        let out = run(&mut s, "file.exportZip", json!({"path": dir.join("song").to_str().unwrap()}));
        let zip_path = out["path"].as_str().unwrap();
        assert!(zip_path.ends_with("song.zip") && out["samples"] == 3 && out["warnings"] == json!([]), "{out}");
        assert!(*s.project == *before && s.revision == revision, "exporting changes nothing");
        // The package is self-describing: relative sample names inside the packaged project.
        let bytes = std::fs::read(zip_path).unwrap();
        let entries = zip::read(&bytes).unwrap();
        let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["project.loopproj", "samples/tone.wav", "samples/2_tone.wav", "samples/memory_ only_.wav"]);
        let packaged: Project = serde_json::from_slice(entries[0].1).unwrap();
        let paths = |p: &Project| p.channels.iter().map(|c| c.plugin.sample.clone()).filter(|s| !s.is_empty()).collect::<Vec<_>>();
        assert_eq!(paths(&packaged), ["samples/tone.wav", "samples/2_tone.wav", "samples/tone.wav", "samples/memory_ only_.wav"]);

        // Opening works without the original files.
        std::fs::remove_dir_all(dir.join("a")).unwrap();
        std::fs::remove_dir_all(dir.join("b")).unwrap();
        let mut t = Session::default();
        let opened = run(&mut t, "file.openZip", json!({"path": zip_path}));
        assert!(opened["samples"] == 3 && opened["warnings"] == json!([]), "{opened}");
        let folder = dir.join("song_unpacked");
        assert_eq!(opened["folder"], folder.to_str().unwrap());
        assert!(t.path.is_none() && !t.dirty && !t.can_undo());
        for path in paths(&t.project) {
            assert!(Path::new(&path).starts_with(folder.join("samples")) && Path::new(&path).is_file(), "{path}");
        }
        let without_paths = |p: &Project| {
            let mut p = p.clone();
            samplers(&mut p).for_each(|plugin| plugin.sample.clear());
            p
        };
        assert_eq!(without_paths(&t.project), without_paths(&before));
        let (original, reopened) = (render(&s), render(&t));
        assert!(original.peak() > 0.1 && original == reopened, "the audio is identical");

        // A sample that can't be found is reported and left out; the rest still exports.
        let missing = dir.join("missing.wav");
        assert_eq!(run(&mut t, "channel.add", json!({"kind": "sampler", "sample": missing.to_str().unwrap()}))["warnings"].as_array().unwrap().len(), 1);
        let out = run(&mut t, "file.exportZip", json!({"path": dir.join("again.zip").to_str().unwrap()}));
        assert!(out["samples"] == 3 && out["warnings"].as_array().unwrap().len() == 1, "{out}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn malformed_and_hostile_packages_are_errors_and_write_nothing() {
        let dir = temp("hostile").join("inner");
        std::fs::create_dir_all(&dir).unwrap();
        let project = |sample: &str| {
            let mut p = Project::default();
            p.add_channel(Channel { plugin: Plugin { sample: sample.to_string(), ..Plugin::new(PluginKind::Sampler) }, ..Channel::default() });
            serde_json::to_vec(&p).unwrap()
        };
        let package = |sample: &str| zip::write(&[(PROJECT_ENTRY, project(sample)), (sample, encode_wav(&tone(220.0), WavFormat::Pcm16))]).unwrap();
        let open = |s: &mut Session, name: &str, bytes: &[u8]| {
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            s.execute("file.openZip", &json!({"path": path.to_str().unwrap()}))
        };
        let good = package("samples/a.wav");
        let mut corrupt = good.clone();
        let at = corrupt.windows(4).position(|w| w == b"RIFF").unwrap();
        corrupt[at + 60] ^= 1;
        let absolute = dir.join("evil.wav");
        let cases = [
            ("garbage", vec![0x42; 5000]),
            ("empty", Vec::new()),
            ("truncated", good[..good.len() / 2].to_vec()),
            ("cut short", good[..good.len() - 1].to_vec()),
            ("checksum", corrupt),
            ("no project", zip::write(&[("samples/a.wav", b"x")]).unwrap()),
            ("not json", zip::write(&[(PROJECT_ENTRY, b"{ not json")]).unwrap()),
            ("parent", package("../evil.wav")),
            ("nested parent", package("samples/../../evil.wav")),
            ("backslash", package("samples\\..\\..\\evil.wav")),
            ("drive", package("C:/evil.wav")),
            ("absolute", package(absolute.to_str().unwrap())),
            ("rooted", package("/evil.wav")),
        ];
        let mut s = Session::default();
        run(&mut s, "channel.step", json!({"step": 3}));
        let before = s.project.clone();
        for (name, bytes) in &cases {
            assert!(open(&mut s, &format!("{name}.zip"), bytes).is_err(), "{name}");
            assert!(*s.project == *before && s.can_undo(), "{name}: a failed open keeps the open project");
        }
        assert!(s.execute("file.openZip", &json!({"path": dir.join("nowhere.zip").to_str().unwrap()})).is_err());
        assert!(s.execute("file.openZip", &json!({})).is_err());
        // Nothing was unpacked, inside or outside the folder.
        let files = |d: &Path| std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert!(files(&dir).iter().all(|f| f.ends_with(".zip")), "{:?}", files(&dir));
        assert_eq!(files(dir.parent().unwrap()), ["inner"]);

        // Entries outside samples/ are never unpacked, even when the project asks for them.
        let odd = open(&mut s, "odd.zip", &package("other/a.wav")).unwrap();
        assert!(odd["samples"] == 0 && odd["warnings"].as_array().unwrap().len() == 1 && !dir.join("odd_unpacked").exists(), "{odd}");
        let fine = open(&mut s, "fine.zip", &good).unwrap();
        assert!(fine["samples"] == 1 && fine["warnings"] == json!([]) && dir.join("fine_unpacked").join("samples").join("a.wav").is_file(), "{fine}");
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn flac_export_matches_the_wav_export() {
        let dir = temp("flac");
        let mut s = Session::default();
        run(&mut s, "file.openDemo", json!({}));
        let at = |name: &str| dir.join(name).to_str().unwrap().to_string();
        let params = |name: &str, bits: Option<u32>| json!({"path": at(name), "mode": "pattern", "bits": bits, "sample_rate": 22050, "tail": 0.5});
        let decode = |name: &str| loopcraft_audiofile::decode(std::fs::read(at(name)).unwrap(), name.rsplit('.').next()).unwrap();
        let wav = run(&mut s, "file.export", params("p.wav", Some(16)));
        let flac = run(&mut s, "file.exportFlac", params("p.flac", Some(16)));
        assert!(flac["peak"].as_f64().unwrap() > 0.05 && flac["frames"] == wav["frames"] && flac["seconds"] == wav["seconds"], "{flac}");
        let (w, f) = (decode("p.wav"), decode("p.flac"));
        assert_eq!((f.sample_rate, f.channels.len(), f.frames() as u64), (22050, 2, wav["frames"].as_u64().unwrap()));
        assert!(w == f, "lossless: the same samples as the 16-bit WAV");
        assert!(std::fs::metadata(at("p.flac")).unwrap().len() * 10 < std::fs::metadata(at("p.wav")).unwrap().len() * 8);
        // 24 bits by default; other depths are refused.
        run(&mut s, "file.exportFlac", params("deep.flac", None));
        let deep = std::fs::read(at("deep.flac")).unwrap();
        assert_eq!((decode("deep.flac").frames(), (deep[20] & 1) << 4 | deep[21] >> 4), (w.frames(), 23), "bits per sample, minus one, in STREAMINFO");
        for bits in [32, 12, 0] {
            assert!(s.execute("file.exportFlac", &params("bad.flac", Some(bits))).is_err());
        }
        assert!(s.execute("file.exportFlac", &json!({"path": at("bad.flac"), "mode": "sideways"})).is_err() && !Path::new(&at("bad.flac")).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
