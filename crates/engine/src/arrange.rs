//! Arrangement commands: working on playlist clips as blocks of song, time markers, and tidying
//! the channel list.

use loopcraft_project::{Clip, ClipSource, Marker};
use serde_json::{Value, json};

use crate::commands::{Command, cmd, index, missing, need, notes_mut, num, text, tick};
use crate::{Error, Result, Session};

pub const COMMANDS: &[Command] = &[
    cmd("playlist.duplicateClip", "Duplicate clip", "", "", "clip (the copy follows it on the same track)", duplicate_clip),
    cmd("playlist.sliceClip", "Slice clip", "", "", "clip, tick (song position inside the clip)", slice_clip),
    cmd("playlist.insertSpace", "Insert space", "", "", "tick, len (everything from tick on moves later)", |s, p| shift(s, p, true)),
    cmd("playlist.deleteSpace", "Delete space", "", "", "tick, len (clips starting in the range go; later ones move earlier)", |s, p| shift(s, p, false)),
    cmd("marker.add", "Add time marker", "", "Alt+T", "tick? (the playhead when omitted), name?", marker_add),
    cmd("marker.set", "Change time marker", "", "", "marker, name?, tick?", marker_set),
    cmd("marker.remove", "Delete time marker", "", "", "marker", marker_remove),
    cmd("transport.toMarker", "Jump to marker", "", "", "delta (1 = next, -1 = previous)", to_marker),
    cmd("channel.moveUp", "Move channel up", "", "Alt+ArrowUp", "channel?", |s, p| nudge_channel(s, p, true)),
    cmd("channel.moveDown", "Move channel down", "", "Alt+ArrowDown", "channel?", |s, p| nudge_channel(s, p, false)),
    cmd("channel.fillSteps", "Fill steps", "", "", "channel?, pattern?, every (steps: 2, 4, 8…), offset? (steps)", fill_steps),
    cmd("channel.routeToFree", "Route to free mixer track", "", "", "channel?", route_to_free),
    cmd("options.project", "Project settings", "", "", "title?, beats_per_bar? (1–32)", project_settings),
    cmd("view.tempoTapper", "Tap tempo", "View/Tap tempo", "Ctrl+Shift+T", "seconds (a clock reading; tap again within two seconds)", tap_tempo),
    cmd("view.undoHistory", "Undo history", "View/Undo history", "", "", |s, _| {
        // The history is a folder of the browser's project tree.
        s.view.browser = true;
        Ok(Value::Null)
    }),
    cmd("edit.history", "Undo history", "", "", "", |s, _| {
        let (undo, redo) = s.history();
        Ok(json!({"undo": undo, "redo": redo}))
    }),
    cmd("channel.selectUnused", "Select unused channels", "Tools/Select unused channels", "", "", select_unused),
];

fn clip_at(s: &Session, p: &Value) -> Result<(usize, Clip)> {
    let i = need(p, "clip")? as usize;
    s.project.clips.get(i).cloned().map(|c| (i, c)).ok_or_else(|| missing("clip", i))
}

fn duplicate_clip(s: &mut Session, p: &Value) -> Result<Value> {
    let (_, clip) = clip_at(s, p)?;
    let clips = &mut s.edit().clips;
    clips.push(Clip { start: clip.end(), ..clip });
    Ok(json!({"clip": clips.len() - 1}))
}

fn slice_clip(s: &mut Session, p: &Value) -> Result<Value> {
    let (i, clip) = clip_at(s, p)?;
    let at = tick(p, "tick").ok_or_else(|| Error::BadParam("'tick' is required".into()))?;
    if at <= clip.start || at >= clip.end() {
        return Err(Error::BadParam(format!("tick {at} is not inside the clip ({}–{})", clip.start, clip.end())));
    }
    let head = at - clip.start;
    let clips = &mut s.edit().clips;
    if let Some(first) = clips.get_mut(i) {
        first.len = head;
    }
    // The second half starts where the first stopped, in the source as well as in the song.
    clips.push(Clip { start: at, len: clip.len - head, offset: clip.offset.saturating_add(head), ..clip });
    Ok(json!({"clip": clips.len() - 1}))
}

fn shift(s: &mut Session, p: &Value, insert: bool) -> Result<Value> {
    let from = tick(p, "tick").ok_or_else(|| Error::BadParam("'tick' is required".into()))?;
    let len = tick(p, "len").filter(|l| *l > 0).ok_or_else(|| Error::BadParam("'len' (ticks, more than 0) is required".into()))?;
    let project = s.edit();
    if !insert {
        project.clips.retain(|c| c.start < from || c.start >= from.saturating_add(len));
        project.markers.retain(|m| m.tick < from || m.tick >= from.saturating_add(len));
    }
    let moved = |t: &mut u32| {
        if *t >= from {
            *t = if insert { t.saturating_add(len) } else { t.saturating_sub(len) };
        }
    };
    project.clips.iter_mut().for_each(|c| moved(&mut c.start));
    project.markers.iter_mut().for_each(|m| moved(&mut m.tick));
    Ok(Value::Null)
}

fn marker_add(s: &mut Session, p: &Value) -> Result<Value> {
    let at = tick(p, "tick").unwrap_or_else(|| s.with_renderer(|r| r.pos_ticks()) as u32);
    let markers = &mut s.edit().markers;
    let name = text(p, "name").map_or_else(|| format!("Marker {}", markers.len() + 1), |n| n.chars().take(64).collect());
    markers.push(Marker { tick: at, name });
    markers.sort_by_key(|m| m.tick);
    Ok(json!({"marker": markers.iter().position(|m| m.tick == at)}))
}

fn marker_set(s: &mut Session, p: &Value) -> Result<Value> {
    let i = need(p, "marker")? as usize;
    let markers = &mut s.edit().markers;
    let marker = markers.get_mut(i).ok_or_else(|| missing("marker", i))?;
    if let Some(name) = text(p, "name") {
        marker.name = name.chars().take(64).collect();
    }
    if let Some(at) = tick(p, "tick") {
        marker.tick = at;
    }
    markers.sort_by_key(|m| m.tick);
    Ok(Value::Null)
}

fn marker_remove(s: &mut Session, p: &Value) -> Result<Value> {
    let i = need(p, "marker")? as usize;
    let markers = &mut s.edit().markers;
    if i >= markers.len() {
        return Err(missing("marker", i));
    }
    markers.remove(i);
    Ok(Value::Null)
}

fn to_marker(s: &mut Session, p: &Value) -> Result<Value> {
    let forward = need(p, "delta")? >= 0.0;
    let pos = s.with_renderer(|r| r.pos_ticks());
    let ticks = s.project.markers.iter().map(|m| f64::from(m.tick));
    let target = if forward { ticks.filter(|t| *t > pos + 0.5).reduce(f64::min) } else { ticks.filter(|t| *t < pos - 0.5).reduce(f64::max) };
    let Some(target) = target else { return Err(Error::NotFound(format!("no marker {} the playhead", if forward { "after" } else { "before" }))) };
    s.with_renderer(|r| r.seek(target));
    Ok(json!({"tick": target}))
}

fn nudge_channel(s: &mut Session, p: &Value, up: bool) -> Result<Value> {
    let i = index(p, "channel", s.channel)?;
    let len = s.project.channels.len();
    let to = if up { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < len) };
    let Some(to) = to.filter(|_| i < len) else { return Err(Error::BadParam("the channel is already at that end of the rack".into())) };
    s.edit().channels.swap(i, to);
    s.channel = to;
    Ok(json!({"channel": to}))
}

/// Replaces the channel's steps in the first bar with one every `every` steps.
fn fill_steps(s: &mut Session, p: &Value) -> Result<Value> {
    let every = need(p, "every")?.clamp(1.0, 64.0) as u32;
    let offset = num(p, "offset").unwrap_or(0.0).clamp(0.0, 63.0) as u32;
    let steps = s.project.bar_ticks() / loopcraft_project::STEP;
    let notes = notes_mut(s, p)?;
    notes.retain(|n| n.start >= steps * loopcraft_project::STEP);
    notes.extend((offset..steps).step_by(every as usize).map(|step| loopcraft_project::Note { start: step * loopcraft_project::STEP, ..Default::default() }));
    Ok(json!({"steps": (offset..steps).step_by(every as usize).count()}))
}

/// Sends the channel to the first mixer track nothing else feeds and names the track after it.
fn route_to_free(s: &mut Session, p: &Value) -> Result<Value> {
    let i = index(p, "channel", s.channel)?;
    let project = s.edit();
    let used: Vec<usize> = project.channels.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, c)| c.insert).collect();
    let free = (1..project.mixer.len()).find(|m| !used.contains(m)).ok_or_else(|| Error::BadParam("every mixer track is in use".into()))?;
    let channel = project.channels.get_mut(i).ok_or_else(|| missing("channel", i))?;
    channel.insert = free;
    let (name, color) = (channel.name.clone(), channel.color);
    if let Some(track) = project.mixer.get_mut(free) {
        track.name = name;
        track.color = color;
    }
    s.insert = free;
    Ok(json!({"insert": free}))
}

fn project_settings(s: &mut Session, p: &Value) -> Result<Value> {
    let project = s.edit();
    if let Some(title) = text(p, "title") {
        project.title = title.chars().take(120).collect();
    }
    if let Some(beats) = num(p, "beats_per_bar") {
        project.beats_per_bar = beats.clamp(1.0, 32.0) as u32;
    }
    Ok(json!({"title": project.title, "beats_per_bar": project.beats_per_bar}))
}

/// One tap. From the second tap of a run on, the tempo follows the average gap between taps.
fn tap_tempo(s: &mut Session, p: &Value) -> Result<Value> {
    let now = need(p, "seconds")?;
    if s.taps.last().is_some_and(|last| now - last > 2.0 || now < *last) {
        s.taps.clear();
    }
    s.taps.push(now);
    // The last eight taps: enough to steady the hand, few enough to follow a change.
    let keep = s.taps.len().saturating_sub(8);
    s.taps.drain(..keep);
    let (Some(first), Some(last)) = (s.taps.first(), s.taps.last()) else { return Ok(Value::Null) };
    if s.taps.len() < 2 || last <= first {
        return Ok(json!({"taps": s.taps.len()}));
    }
    let bpm = (60.0 * (s.taps.len() - 1) as f64 / (last - first)).clamp(10.0, 522.0);
    s.edit().tempo = (bpm * 10.0).round() as f32 / 10.0;
    Ok(json!({"taps": s.taps.len(), "bpm": s.project.tempo}))
}

/// Channels with no notes in any pattern and no audio clip: selects the first and lists them all.
fn select_unused(s: &mut Session, _: &Value) -> Result<Value> {
    let project = &s.project;
    let unused: Vec<usize> = project
        .channels
        .iter()
        .enumerate()
        .filter(|(_, ch)| {
            let notes = project.patterns.iter().any(|p| p.notes.get(&ch.id).is_some_and(|n| !n.is_empty()));
            let audio = project.clips.iter().any(|c| c.source == ClipSource::Audio { channel: ch.id });
            !notes && !audio
        })
        .map(|(i, _)| i)
        .collect();
    if let Some(first) = unused.first() {
        s.channel = *first;
    }
    Ok(json!({"channels": unused}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut Session, id: &str, p: Value) -> Value {
        s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
    }

    #[test]
    fn clips_duplicate_slice_and_shift() {
        let mut s = Session::default();
        run(&mut s, "playlist.addClip", json!({"start": 384, "len": 768}));
        assert_eq!(run(&mut s, "playlist.duplicateClip", json!({"clip": 0}))["clip"], 1);
        assert_eq!(s.project.clips[1].start, 1152);
        assert_eq!(run(&mut s, "playlist.sliceClip", json!({"clip": 0, "tick": 576}))["clip"], 2);
        let spans: Vec<_> = s.project.clips.iter().map(|c| (c.start, c.len, c.offset)).collect();
        assert_eq!(spans, [(384, 192, 0), (1152, 768, 0), (576, 576, 192)]);
        for bad in [json!({"clip": 0, "tick": 384}), json!({"clip": 0, "tick": 9999}), json!({"clip": 9, "tick": 400}), json!({"clip": 0})] {
            assert!(s.execute("playlist.sliceClip", &bad).is_err(), "{bad}");
        }
        run(&mut s, "marker.add", json!({"tick": 1152, "name": "Drop"}));
        run(&mut s, "playlist.insertSpace", json!({"tick": 576, "len": 384}));
        assert_eq!(s.project.clips.iter().map(|c| c.start).collect::<Vec<_>>(), [384, 1536, 960]);
        assert_eq!(s.project.markers[0].tick, 1536);
        run(&mut s, "playlist.deleteSpace", json!({"tick": 900, "len": 200}));
        assert_eq!(s.project.clips.iter().map(|c| c.start).collect::<Vec<_>>(), [384, 1336]);
        assert!(s.execute("playlist.insertSpace", &json!({"tick": 0, "len": 0})).is_err());
    }

    #[test]
    fn markers_sort_rename_and_guide_the_playhead() {
        let mut s = Session::default();
        run(&mut s, "marker.add", json!({"tick": 768}));
        assert_eq!(run(&mut s, "marker.add", json!({"tick": 384, "name": "Verse"}))["marker"], 0);
        run(&mut s, "marker.set", json!({"marker": 1, "name": "Chorus"}));
        assert_eq!(s.project.markers.iter().map(|m| (m.tick, m.name.as_str())).collect::<Vec<_>>(), [(384, "Verse"), (768, "Chorus")]);
        assert_eq!(run(&mut s, "transport.toMarker", json!({"delta": 1}))["tick"], 384.0);
        assert_eq!(run(&mut s, "transport.toMarker", json!({"delta": 1}))["tick"], 768.0);
        assert!(s.execute("transport.toMarker", &json!({"delta": 1})).is_err());
        assert_eq!(run(&mut s, "transport.toMarker", json!({"delta": -1}))["tick"], 384.0);
        run(&mut s, "marker.remove", json!({"marker": 0}));
        assert!(s.execute("marker.remove", &json!({"marker": 5})).is_err());
        assert_eq!(s.project.markers.len(), 1);
    }

    #[test]
    fn rack_housekeeping() {
        let mut s = Session::default();
        assert_eq!(run(&mut s, "channel.moveDown", json!({"channel": 0}))["channel"], 1);
        assert_eq!(s.project.channels[1].name, "Kick");
        assert!(s.execute("channel.moveDown", &json!({"channel": 3})).is_err() && s.execute("channel.moveUp", &json!({"channel": 0})).is_err());
        run(&mut s, "channel.moveUp", json!({}));
        run(&mut s, "note.add", json!({"channel": 0, "start": 500, "key": 60}));
        assert_eq!(run(&mut s, "channel.fillSteps", json!({"channel": 0, "every": 4}))["steps"], 4);
        let starts: Vec<u32> = s.project.patterns[0].notes[&1].iter().map(|n| n.start).collect();
        assert_eq!(starts, [500, 0, 96, 192, 288], "notes beyond the first bar are kept");
        assert_eq!(run(&mut s, "channel.fillSteps", json!({"channel": 0, "every": 8, "offset": 2}))["steps"], 2);
        let extra = run(&mut s, "channel.add", json!({"kind": "pluck", "name": "Harp"}))["channel"].as_u64().unwrap();
        assert_eq!(run(&mut s, "channel.routeToFree", json!({"channel": extra}))["insert"], 5);
        assert_eq!((s.project.mixer[5].name.as_str(), s.insert), ("Harp", 5));
    }

    #[test]
    fn tapping_sets_the_tempo_and_project_settings_clamp() {
        let mut s = Session::default();
        assert_eq!(run(&mut s, "view.tempoTapper", json!({"seconds": 10.0}))["taps"], 1);
        for t in [10.5, 11.0, 11.5] {
            run(&mut s, "view.tempoTapper", json!({"seconds": t}));
        }
        assert_eq!(s.project.tempo, 120.0);
        assert_eq!(run(&mut s, "view.tempoTapper", json!({"seconds": 30.0}))["taps"], 1, "a long pause starts a new run");
        assert_eq!(s.project.tempo, 120.0);
        assert!(s.execute("view.tempoTapper", &json!({})).is_err());
        let out = run(&mut s, "options.project", json!({"title": "Night Drive", "beats_per_bar": 99}));
        assert_eq!((out["title"].as_str(), out["beats_per_bar"].as_u64()), (Some("Night Drive"), Some(32)));
        run(&mut s, "options.project", json!({"beats_per_bar": 3}));
        assert_eq!(s.project.bar_ticks(), 288);
    }

    #[test]
    fn unused_channels_are_found() {
        let mut s = Session::default();
        run(&mut s, "channel.step", json!({"channel": 1, "step": 0}));
        assert_eq!(run(&mut s, "channel.selectUnused", json!({}))["channels"], json!([0, 2, 3]));
        assert_eq!(s.channel, 0);
    }
}
