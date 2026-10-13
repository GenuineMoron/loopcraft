use super::*;
use loopcraft_project::{Channel, Clip, EffectSlot, Note, Plugin, PluginKind, STEP};

fn bank() -> Arc<SampleBank> {
    Arc::new(SampleBank::new())
}

fn kick_pattern() -> Project {
    let mut p = Project::default();
    let id = p.channels[0].id;
    p.patterns[0].notes.insert(id, (0..4).map(|b| Note { start: b * 4 * STEP, ..Note::default() }).collect());
    p
}

fn energy(buf: &AudioBuffer, from: f64, to: f64) -> f32 {
    let sr = f64::from(buf.sample_rate);
    buf.channels[0][(from * sr) as usize..(to * sr) as usize].iter().map(|s| s * s).sum()
}

#[test]
fn four_on_the_floor_lands_on_the_beats() {
    let mut p = kick_pattern();
    p.tempo = 120.0;
    let out = render_offline(Arc::new(p), bank(), 44100, PlayMode::Pattern(0), 2.0);
    assert!(out.frames() >= 88200, "one bar at 120 bpm is two seconds");
    for beat in 0..4 {
        let t = f64::from(beat) * 0.5;
        assert!(energy(&out, t, t + 0.05) > 1.0, "kick on beat {beat}");
        assert!(energy(&out, t + 0.4, t + 0.45) * 10.0 < energy(&out, t, t + 0.05), "decayed before the next beat");
    }
    assert!(out.peak() <= 1.0);
}

#[test]
fn mute_solo_and_empty_song_are_silent_or_finite() {
    let mut p = kick_pattern();
    p.channels[0].muted = true;
    assert_eq!(render_offline(Arc::new(p.clone()), bank(), 22050, PlayMode::Pattern(0), 1.0).peak(), 0.0);
    p.channels[0].muted = false;
    p.mixer[1].muted = true;
    assert_eq!(render_offline(Arc::new(p.clone()), bank(), 22050, PlayMode::Pattern(0), 1.0).peak(), 0.0);
    assert_eq!(render_offline(Arc::new(p), bank(), 22050, PlayMode::Song, 1.0).frames(), 0);
}

#[test]
fn song_mode_plays_clips_at_their_position_with_offset() {
    let mut p = kick_pattern();
    p.tempo = 120.0;
    // Second half of the pattern (beats 3 and 4), placed at bar 2.
    p.clips.push(Clip { track: 0, start: 384, len: 192, offset: 192, source: ClipSource::Pattern { index: 0 }, muted: false });
    let out = render_offline(Arc::new(p), bank(), 44100, PlayMode::Song, 0.5);
    assert!(energy(&out, 0.0, 1.9) == 0.0, "nothing before the clip");
    assert!(energy(&out, 2.0, 2.05) > 1.0 && energy(&out, 2.5, 2.55) > 1.0);
}

#[test]
fn every_generator_and_effect_renders_finite_audio() {
    for kind in PluginKind::ALL.iter().filter(|k| k.is_generator() && **k != PluginKind::Sampler) {
        let mut p = Project::default();
        let ch = p.add_channel(Channel { plugin: Plugin::new(*kind), insert: 1, ..Channel::default() });
        let id = p.channels[ch].id;
        p.patterns[0].notes.insert(id, vec![Note { len: 96, ..Note::default() }]);
        p.mixer[1].effects =
            PluginKind::ALL.iter().filter(|k| !k.is_generator()).map(|k| EffectSlot { plugin: Plugin::new(*k), ..EffectSlot::default() }).collect();
        let out = render_offline(Arc::new(p), bank(), 44100, PlayMode::Pattern(0), 1.0);
        assert!(out.peak() > 0.01, "{kind:?} makes sound");
        assert!(out.channels.iter().flatten().all(|s| s.is_finite()));
    }
}

#[test]
fn sampler_plays_audio_clips_and_resumes_mid_clip() {
    let mut p = Project::default();
    let mut plugin = Plugin::new(PluginKind::Sampler);
    plugin.sample = "ramp".into();
    let ch = p.add_channel(Channel { plugin, volume: 1.0, ..Channel::default() });
    let id = p.channels[ch].id;
    p.tempo = 60.0;
    p.clips.push(Clip { track: 0, start: 0, len: 96 * 4, offset: 0, source: ClipSource::Audio { channel: id }, muted: false });
    let mut b = SampleBank::new();
    b.insert("ramp".into(), Arc::new(AudioBuffer { sample_rate: 8000, channels: vec![(0..32000).map(|i| i as f32 / 64000.0).collect()] }));
    let b = Arc::new(b);
    let out = render_offline(Arc::new(p.clone()), b.clone(), 8000, PlayMode::Song, 0.0);
    assert!((out.channels[0][16000] - 0.25).abs() < 0.01, "{} {:?}", out.frames(), &out.channels[0][15998..16003]);

    let mut r = Renderer::new(Arc::new(p), b, 8000.0);
    r.mode = PlayMode::Song;
    r.seek(96.0 * 2.0);
    r.play();
    let mut block = [0.0f32; 1600];
    r.render(&mut block);
    assert!((block[1598] - 0.2624).abs() < 0.01, "resumed two seconds in: {}", block[1598]);
}

#[test]
fn held_notes_sound_until_released_and_stop_rewinds() {
    let mut p = Project::default();
    let ch = p.add_channel(Channel { plugin: Plugin::new(PluginKind::TripleOsc), ..Channel::default() });
    let mut r = Renderer::new(Arc::new(p), bank(), 44100.0);
    r.note_on(ch, 60, 1.0);
    r.note_on(99, 60, 1.0);
    let mut block = vec![0.0f32; 8820];
    r.render(&mut block);
    assert!(block.iter().any(|s| s.abs() > 0.05) && r.voice_count() == 1);
    assert!(r.peaks[0][0] > 0.05);
    r.note_off(ch, 60);
    for _ in 0..10 {
        r.render(&mut block);
    }
    assert_eq!(r.voice_count(), 0);
    r.play();
    r.render(&mut block);
    assert!(r.pos_ticks() > 0.0);
    r.stop();
    assert!(!r.playing && r.pos_ticks() == 0.0);
}

#[test]
fn pattern_mode_loops() {
    let mut r = Renderer::new(Arc::new(kick_pattern()), bank(), 8000.0);
    r.play();
    let mut block = vec![0.0f32; 16000];
    for _ in 0..5 {
        r.render(&mut block);
    }
    assert!(r.playing && r.pos_ticks() < 384.0);
}

#[test]
fn metronome_clicks_on_beats_but_stays_out_of_the_meters() {
    let p = Project { tempo: 120.0, ..Project::default() };
    let mut r = Renderer::new(Arc::new(p), bank(), 8000.0);
    r.metronome = true;
    r.play();
    let mut block = vec![0.0f32; 16000];
    r.render(&mut block);
    let energy = |from: usize, to: usize| block[from * 2..to * 2].iter().map(|s| s * s).sum::<f32>();
    assert!(energy(0, 200) > 0.5 && energy(4000, 4200) > 0.5, "clicks at 0 s and 0.5 s");
    assert!(energy(2000, 3900) < 1e-6, "silence between beats");
    assert_eq!(r.peaks[0], [0.0, 0.0]);
}

#[test]
fn swing_delays_the_off_beat_sixteenths() {
    let onset = |swing: f32| {
        let mut p = Project { tempo: 120.0, swing, ..Project::default() };
        let id = p.channels[0].id;
        p.patterns[0].notes.insert(id, vec![Note { start: STEP, ..Note::default() }]);
        let out = render_offline(Arc::new(p), bank(), 8000, PlayMode::Pattern(0), 0.2);
        out.channels[0].iter().position(|s| s.abs() > 0.01).unwrap()
    };
    // One step at 120 bpm is 125 ms; full swing adds a third of that.
    assert!((onset(0.0) as i64 - 1000).abs() < 12, "{}", onset(0.0));
    assert!((onset(1.0) as i64 - 1333).abs() < 12, "{}", onset(1.0));
}

#[test]
fn automation_clips_drive_their_target_only_while_they_last() {
    use loopcraft_project::{AutoPoint, AutomationClip, Target};
    let mut p = Project { tempo: 120.0, ..Project::default() };
    let ch = p.add_channel(Channel { plugin: Plugin::new(PluginKind::TripleOsc), insert: 1, volume: 1.0, ..Channel::default() });
    let id = p.channels[ch].id;
    p.patterns[0].notes.insert(id, vec![Note { len: 384 * 3, ..Note::default() }]);
    p.clips.push(Clip { track: 0, start: 0, len: 384 * 3, offset: 0, source: ClipSource::Pattern { index: 0 }, muted: false });
    // Bar 2 only: the insert fades from unity to silence across it.
    p.automation.push(AutomationClip {
        target: Target::InsertVolume { insert: 1 },
        points: vec![AutoPoint { tick: 0, value: 0.8 }, AutoPoint { tick: 384, value: 0.0 }],
        ..AutomationClip::default()
    });
    p.clips.push(Clip { track: 1, start: 384, len: 384, offset: 0, source: ClipSource::Automation { index: 0 }, muted: false });
    let out = render_offline(Arc::new(p), bank(), 8000, PlayMode::Song, 0.0);
    let level = |secs: f64| energy(&out, secs, secs + 0.2);
    assert!(level(1.0) > 1.0, "bar 1 plays at the stored volume");
    assert!(level(2.1) > level(3.0) * 4.0, "bar 2 fades");
    assert!(level(3.7) < level(1.0) * 0.01, "nearly silent at the end of the fade: {} vs {}", level(3.7), level(1.0));
    assert!(level(4.5) > level(1.0) * 0.5, "bar 3: the clip is over and the stored volume is back");
}

/// The kick pattern with the kick on `insert`, which leaves the master route and sends to `to`.
fn sent(insert: usize, to: &[(usize, f32)]) -> Project {
    use loopcraft_project::Send;
    let mut p = kick_pattern();
    p.channels[0].insert = insert;
    p.mixer[insert].to_master = false;
    p.mixer[insert].sends = to.iter().map(|&(to, level)| Send { to, level }).collect();
    p
}

fn pattern(p: &Project) -> AudioBuffer {
    render_offline(Arc::new(p.clone()), bank(), 22050, PlayMode::Pattern(0), 0.5)
}

#[test]
fn sends_route_through_the_destination_and_leaving_the_master_is_silent() {
    let direct = pattern(&kick_pattern());
    assert_eq!(pattern(&sent(1, &[])).peak(), 0.0, "off the master with no sends");

    let mut p = sent(1, &[(5, 1.0)]);
    assert_eq!(pattern(&p).channels, direct.channels, "a full-level send is the same signal");
    p.mixer[1].sends[0].level = 0.5;
    assert!((pattern(&p).peak() - direct.peak() * 0.5).abs() < 1e-4);
    p.mixer[5].effects = vec![EffectSlot { plugin: Plugin::new(PluginKind::Distortion), ..EffectSlot::default() }];
    let through = pattern(&p);
    assert!(through.peak() > 0.01 && through.channels != direct.channels, "the destination's effects are heard");
    p.mixer[5].muted = true;
    assert_eq!(pattern(&p).peak(), 0.0, "the destination's fader is in the path");
}

#[test]
fn send_chains_render_in_dependency_order() {
    let direct = pattern(&kick_pattern());
    // Against the index order: 3 → 2 → 1 → master.
    let mut p = sent(3, &[(2, 1.0)]);
    p.mixer[2] = sent(2, &[(1, 1.0)]).mixer[2].clone();
    assert_eq!(pattern(&p).channels, direct.channels);
    p.mixer[1].to_master = false;
    assert_eq!(pattern(&p).peak(), 0.0);
}

#[test]
fn feedback_loops_and_stale_sends_in_a_file_render_finite_audio() {
    // 1 → 2 → 3 → 1, a send to itself, one past the end and one with a broken level.
    let mut p = sent(1, &[(2, 1.0), (1, 1.0), (999, 1.0), (4, f32::NAN)]);
    p.mixer[2] = sent(2, &[(3, 1.0)]).mixer[2].clone();
    p.mixer[3] = sent(3, &[(1, 1.0)]).mixer[3].clone();
    p.mixer[3].to_master = true;
    let out = pattern(&p);
    assert!(out.peak() > 0.01 && out.peak() <= 1.0, "the loop is broken, the rest still plays");
    assert!(out.channels.iter().flatten().all(|s| s.is_finite()));
    // Inserts can vanish under a playing renderer.
    p.mixer.truncate(2);
    assert!(pattern(&p).channels.iter().flatten().all(|s| s.is_finite()));
}

#[test]
fn a_loop_region_wraps_the_playhead_and_retriggers_its_start() {
    let mut p = kick_pattern();
    p.tempo = 120.0;
    // Kicks in bar 2 and bar 4 only: silence at 4 s can only be bar 3, a kick there only bar 2 again.
    for start in [384, 1152] {
        p.clips.push(Clip { track: 0, start, len: 384, offset: 0, source: ClipSource::Pattern { index: 0 }, muted: false });
    }
    let project = Arc::new(p);
    let mut r = Renderer::new(project.clone(), bank(), 44100.0);
    r.mode = PlayMode::Song;
    r.set_loop(Some((384, 768)));
    r.play();
    let (mut left, mut block) = (Vec::new(), vec![0.0f32; 4410 * 2]);
    for _ in 0..90 {
        r.render(&mut block);
        assert!(r.playing && r.pos_ticks() < 768.5, "the playhead stays inside the loop: {}", r.pos_ticks());
        left.extend(block.chunks_exact(2).map(|f| f[0]));
    }
    let energy = |secs: f64| left[(secs * 44100.0) as usize..((secs + 0.05) * 44100.0) as usize].iter().map(|s| s * s).sum::<f32>();
    assert_eq!(energy(0.5), 0.0, "bar 1 is empty");
    for pass in [2.0, 4.0, 6.0, 8.0] {
        assert!(energy(pass) > 1.0, "the kick at the loop start sounds at {pass} s");
    }
    // An empty or backwards range is no loop; pattern mode and offline export ignore the region.
    r.set_loop(Some((768, 768)));
    assert_eq!(r.wrap(), (0.0, Some(1536.0)));
    r.set_loop(Some((384, 768)));
    r.mode = PlayMode::Pattern(0);
    assert_eq!(r.wrap(), (0.0, Some(384.0)));
    let whole = render_offline(project, bank(), 8000, PlayMode::Song, 0.0).frames();
    assert!((64000..64000 + 1024).contains(&whole), "export plays the four bars through once: {whole}");
}
