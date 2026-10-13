use super::*;
use loopcraft_project::{ClipSource, STEP};

fn run(s: &mut Session, id: &str, p: Value) -> Value {
    s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

#[test]
fn command_ids_are_unique_and_documented() {
    let mut ids: Vec<_> = COMMANDS.iter().map(|c| c.id).collect();
    ids.sort_unstable();
    let n = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), n);
    assert!(COMMANDS.iter().all(|c| !c.label.is_empty() && c.id.contains('.')));
}

#[test]
fn steps_toggle_and_undo_redo() {
    let mut s = Session::default();
    assert_eq!(run(&mut s, "channel.step", json!({"step": 4}))["on"], true);
    assert!(s.project.patterns[0].step_on(1, 4) && s.dirty && s.can_undo());
    assert_eq!(run(&mut s, "channel.step", json!({"step": 4}))["on"], false);
    run(&mut s, "edit.undo", json!({}));
    assert!(s.project.patterns[0].step_on(1, 4));
    run(&mut s, "edit.undo", json!({}));
    assert!(!s.project.patterns[0].step_on(1, 4) && !s.can_undo());
    assert_eq!(run(&mut s, "edit.undo", json!({}))["changed"], false);
    run(&mut s, "edit.redo", json!({}));
    assert!(s.project.patterns[0].step_on(1, 4));
}

#[test]
fn failed_commands_change_nothing_and_never_panic() {
    let mut s = Session::default();
    let before = s.project.clone();
    for (id, p) in [
        ("nope.nope", json!({})),
        ("channel.set", json!({"channel": 99, "volume": 0.1})),
        ("channel.set", json!({"channel": -1})),
        ("channel.set", json!({"color": "red"})),
        ("channel.set", json!({"insert": 999})),
        ("channel.param", json!({"param": "bogus", "value": 1})),
        ("channel.param", json!({"param": 0})),
        ("channel.add", json!({"kind": "reverb"})),
        ("mixer.addEffect", json!({"kind": "sampler"})),
        ("mixer.effect", json!({"slot": 0})),
        ("note.add", json!({"key": 60})),
        ("note.remove", json!({"index": 0})),
        ("playlist.addClip", json!({"start": 0, "pattern": 7})),
        ("playlist.addClip", json!({"start": 0, "audio": 0})),
        ("playlist.setClip", json!({"clip": 0})),
        ("pattern.select", json!({"pattern": 5})),
        ("file.open", json!({"path": "/definitely/not/here.loopproj"})),
        ("file.save", json!({})),
        ("file.export", json!({"path": "x.wav", "bits": 12})),
        ("transport.tempo", json!({})),
        ("channel.step", json!("not an object")),
    ] {
        assert!(s.execute(id, &p).is_err(), "{id} {p} should fail");
    }
    assert!(Arc::ptr_eq(&before, &s.project) && !s.can_undo() && !s.dirty);
}

#[test]
fn values_are_clamped() {
    let mut s = Session::default();
    run(&mut s, "transport.tempo", json!({"bpm": 9999}));
    run(&mut s, "channel.set", json!({"volume": 7, "pan": -9, "name": "x".repeat(500)}));
    run(&mut s, "note.add", json!({"start": 1e30, "key": 900, "vel": 3, "len": 0}));
    let ch = &s.project.channels[0];
    assert_eq!((s.project.tempo, ch.volume, ch.pan, ch.name.len()), (522.0, 1.0, -1.0, 64));
    let n = &s.project.patterns[0].notes[&1][0];
    assert_eq!((n.key, n.vel, n.len), (127, 1.0, 1));
}

#[test]
fn drags_merge_into_one_undo_step() {
    let mut s = Session::default();
    for v in [0.1, 0.2, 0.3] {
        run(&mut s, "channel.set", json!({"volume": v, "drag": "vol0"}));
    }
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(s.project.channels[0].volume, 0.78);
    assert!(!s.can_undo());
}

#[test]
fn removing_channels_and_patterns_keeps_references_valid() {
    let mut s = Session::default();
    run(&mut s, "channel.step", json!({"channel": 1, "step": 0}));
    run(&mut s, "pattern.add", json!({}));
    run(&mut s, "playlist.addClip", json!({"start": 0, "pattern": 0}));
    run(&mut s, "playlist.addClip", json!({"start": 384, "pattern": 1, "track": 1}));
    assert_eq!(run(&mut s, "channel.clone", json!({"channel": 1}))["channel"], 2);
    let clone_id = s.project.channels[2].id;
    assert!(s.project.patterns[0].step_on(clone_id, 0));
    run(&mut s, "channel.remove", json!({"channel": 1}));
    assert!(!s.project.patterns[0].notes.contains_key(&2));
    run(&mut s, "pattern.remove", json!({"pattern": 0}));
    assert_eq!(s.project.clips.len(), 1);
    assert_eq!(s.project.clips[0].source, ClipSource::Pattern { index: 0 });
    run(&mut s, "pattern.remove", json!({}));
    assert_eq!(s.project.patterns.len(), 1);
    assert!(s.project.clips.is_empty() && s.pattern == 0);
}

#[test]
fn mixer_effects_and_plugin_params() {
    let mut s = Session::default();
    assert_eq!(run(&mut s, "mixer.addEffect", json!({"insert": 1, "kind": "delay"}))["slot"], 0);
    run(&mut s, "mixer.effect", json!({"insert": 1, "slot": 0, "param": "feedback", "value": 0.9, "mix": 0.5, "enabled": false}));
    let slot = &s.project.mixer[1].effects[0];
    assert_eq!((slot.plugin.get(1), slot.mix, slot.enabled), (0.9, 0.5, false));
    run(&mut s, "channel.param", json!({"param": "kind", "value": 4.4}));
    assert_eq!(s.project.channels[0].plugin.get(0), 4.0);
    run(&mut s, "mixer.removeEffect", json!({"insert": 1, "slot": 0}));
    assert!(s.project.mixer[1].effects.is_empty());
    for _ in 0..commands::MAX_EFFECTS {
        run(&mut s, "mixer.addEffect", json!({"kind": "reverb"}));
    }
    assert!(s.execute("mixer.addEffect", &json!({"kind": "reverb"})).is_err());
}

#[test]
fn save_open_export_round_trip() {
    let dir = std::env::temp_dir().join(format!("loopcraft-engine-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::default();
    run(&mut s, "file.openDemo", json!({}));
    let demo = s.project.clone();
    let saved = run(&mut s, "file.save", json!({"path": dir.join("demo").to_str().unwrap()}));
    let path = saved["path"].as_str().unwrap().to_string();
    assert!(path.ends_with(".loopproj") && !s.dirty);
    run(&mut s, "file.new", json!({}));
    assert_ne!(*s.project, *demo);
    run(&mut s, "file.open", json!({"path": path}));
    assert_eq!(*s.project, *demo);

    std::fs::write(dir.join("bad.loopproj"), b"{ not json").unwrap();
    assert!(s.execute("file.open", &json!({"path": dir.join("bad.loopproj").to_str().unwrap()})).is_err());
    assert_eq!(*s.project, *demo, "a failed open keeps the open project");

    let wav = dir.join("pattern.wav");
    let out = run(&mut s, "file.export", json!({"path": wav.to_str().unwrap(), "mode": "pattern", "bits": 16, "sample_rate": 22050, "tail": 0.5}));
    assert!(out["peak"].as_f64().unwrap() > 0.05);
    let audio = loopcraft_audiofile::decode(std::fs::read(&wav).unwrap(), Some("wav")).unwrap();
    assert_eq!(audio.frames() as u64, out["frames"].as_u64().unwrap());

    // The exported file is a sample the sampler can load back and place as an audio clip.
    let added = run(&mut s, "file.importSample", json!({"path": wav.to_str().unwrap()}));
    assert_eq!(added["warnings"].as_array().unwrap().len(), 0);
    let ch = added["channel"].as_u64().unwrap();
    assert_eq!(s.project.channels[ch as usize].name, "pattern");
    let clip = run(&mut s, "playlist.addClip", json!({"start": 0, "audio": ch, "track": 9}))["clip"].as_u64().unwrap() as usize;
    assert!(s.project.clips[clip].len >= 4 * 4 * STEP, "audio clip spans its sample: {}", s.project.clips[clip].len);
    assert!(run(&mut s, "channel.sample", json!({"path": "/missing.wav"}))["warnings"].as_array().unwrap().len() == 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn demo_song_renders_music() {
    let mut s = Session::default();
    run(&mut s, "file.openDemo", json!({}));
    assert_eq!(s.project.song_len(), 16 * 384);
    let audio = loopcraft_audio::render_offline(s.project.clone(), s.bank(), 22050, PlayMode::Song, 1.0);
    let secs = audio.frames() as f32 / 22050.0;
    assert!((30.0..33.0).contains(&secs), "{secs}");
    assert!(audio.peak() > 0.3 && audio.peak() <= 1.0);
}

#[test]
fn transport_and_inspect() {
    let mut s = Session::default();
    assert_eq!(run(&mut s, "transport.toggle", json!({}))["playing"], true);
    let mut block = [0.0f32; 4096];
    s.with_renderer(|r| r.render(&mut block));
    let state = s.inspect();
    assert_eq!(state["transport"]["playing"], true);
    assert!(state["transport"]["tick"].as_f64().unwrap() > 0.0);
    assert_eq!(state["project"]["channels"].as_array().unwrap().len(), 4);
    assert_eq!(run(&mut s, "transport.mode", json!({}))["mode"], "song");
    assert_eq!(run(&mut s, "transport.toggle", json!({}))["playing"], false);
    assert_eq!(run(&mut s, "view.pianoRoll", json!({}))["open"], true);
    assert_eq!(run(&mut s, "view.mixer", json!({"open": false}))["open"], false);
    run(&mut s, "channel.noteOn", json!({"key": 64}));
    run(&mut s, "channel.noteOff", json!({"key": 64}));
}
