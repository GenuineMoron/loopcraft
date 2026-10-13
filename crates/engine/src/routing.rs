//! Mixer routing: whether an insert feeds the master, and its sends into other inserts. A send
//! that would feed an insert back into itself, however indirectly, is refused. Also what is done to
//! a mixer track as a whole (moved, added, deleted, copied, saved to a file) and to the effects in
//! its slots. Inserts are addressed by index, so whatever moves them renumbers everything that
//! names one ([`renumber`]).

use loopcraft_project::{ClipSource, EffectSlot, Insert, Plugin, PluginKind, Send, Target};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::commands::{Command, MAX_EFFECTS, cmd, flag, index, insert_mut, missing, need, no_history, path_of, plugin_kind};
use crate::{Error, Result, Session};

pub use loopcraft_project::MAX_INSERTS;
/// File extension of a saved mixer track state (JSON inside).
pub const MIXER_STATE_EXTENSION: &str = "loopmix";

/// How wide the mixer draws its strips; `large` also gives the meters the room of the name plate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MixerLayout {
    #[default]
    Compact,
    Wide,
    Large,
}

pub const COMMANDS: &[Command] = &[
    cmd("mixer.route", "Route to master", "", "", "insert?, to_master", mixer_route),
    cmd("mixer.moveEffect", "Move effect", "", "", "insert?, slot, to (slot index)", move_effect),
    cmd("mixer.reset", "Reset mixer track", "", "", "insert?", reset_track),
    cmd("mixer.send", "Send to mixer track", "", "", "insert?, to, level (0–1; 0 removes the send)", mixer_send),
    cmd("mixer.routeTo", "Route to this track only", "", "", "insert?, to (0 is the master)", route_to),
    cmd(
        "mixer.sidechain",
        "Sidechain to mixer track",
        "",
        "",
        "insert? (or its older name, from), to, on? (toggles when left out; makes the send at level 1 if missing)",
        mixer_sidechain,
    ),
    cmd("mixer.soloOnly", "Solo this mixer track alone", "", "", "insert? (already the only solo: the solo goes)", solo_only),
    cmd("mixer.moveInsert", "Move mixer track", "", "", "insert?, to (index; the master stays first)", move_insert),
    cmd("mixer.addInsert", "Add mixer track", "", "", "after? (index; at the end when omitted)", add_insert),
    cmd(
        "mixer.removeInsert",
        "Delete mixer track",
        "",
        "",
        "insert? (its channels go to the master; sends to it, its automation clips and its controller links go)",
        remove_insert,
    ),
    cmd("mixer.duplicate", "Copy mixer track state", "", "", "insert?, to (takes the name, colour, level, pan and effects; keeps its own routing)", duplicate),
    no_history(cmd("mixer.saveState", "Save mixer track state…", "", "", "insert?, path (.loopmix: name, colour, level, pan and effects)", save_state)),
    cmd("mixer.loadState", "Load mixer track state…", "", "", "insert?, path (.loopmix; the track keeps its own routing)", load_state),
    cmd("mixer.replaceEffect", "Replace effect", "", "", "insert?, slot, kind (plugin id; the slot keeps its mix and switches)", replace_effect),
    no_history(cmd("mixer.copyEffect", "Copy effect", "", "", "insert?, slot", copy_effect)),
    cmd("mixer.pasteEffect", "Paste effect", "", "", "insert?, slot? (replaces that slot; a new slot at the end when omitted)", paste_effect),
    no_history(cmd("mixer.layout", "Mixer layout", "", "", "layout? (compact|wide|large; the next one when omitted)", layout)),
];

/// The source insert of a routing command: any insert but the master, which is the output.
fn source(s: &Session, p: &Value, key: &str) -> Result<usize> {
    match index(p, key, s.insert)? {
        0 => Err(Error::BadParam("the master is the output: it has no route or sends".into())),
        i => Ok(i),
    }
}

fn set_to_master(s: &mut Session, p: &Value, on: bool) -> Result<Value> {
    source(s, p, "insert")?;
    insert_mut(s, p)?.to_master = on;
    Ok(json!({"to_master": on}))
}

fn mixer_route(s: &mut Session, p: &Value) -> Result<Value> {
    let on = flag(p, "to_master").ok_or_else(|| Error::BadParam("'to_master' (true or false) is required".into()))?;
    set_to_master(s, p, on)
}

/// The inserts a signal passes from `from` to reach `goal` over the sends, both ends included.
fn path(mixer: &[Insert], from: usize, goal: usize) -> Option<Vec<usize>> {
    // Breadth-first; `via[i]` is the insert that led to `i`.
    let mut via = vec![usize::MAX; mixer.len()];
    let mut queue = vec![from];
    let mut at = 0;
    while let Some(&i) = queue.get(at) {
        at += 1;
        if i == goal {
            let mut route = vec![i];
            while let Some(&last) = route.last().filter(|&&last| last != from) {
                route.push(*via.get(last)?);
            }
            route.reverse();
            return Some(route);
        }
        for send in mixer.get(i).map_or(&[][..], |ins| &ins.sends) {
            if let Some(v) = via.get_mut(send.to).filter(|v| **v == usize::MAX && send.to != from) {
                *v = i;
                queue.push(send.to);
            }
        }
    }
    None
}

/// Changes `from`'s send to `to`, starting from the one that is there (a full-level audio send
/// when there is none); a level of zero removes it.
fn set_send(s: &mut Session, from: usize, to: usize, change: impl FnOnce(&mut Send)) -> Result<Value> {
    let mixer = &s.project.mixer;
    if to >= mixer.len() {
        return Err(missing("mixer track", to));
    }
    if to == from {
        return Err(Error::BadParam(format!("mixer track {from} can't send to itself")));
    }
    let mut send = mixer.get(from).and_then(|ins| ins.sends.iter().find(|send| send.to == to)).cloned().unwrap_or(Send { to, level: 1.0, sidechain: false });
    change(&mut send);
    if send.level > 0.0
        && let Some(back) = path(mixer, to, from)
    {
        let names: Vec<_> = std::iter::once(from).chain(back).map(|i| i.to_string()).collect();
        return Err(Error::BadParam(format!("sending mixer track {from} to {to} would make a feedback loop: {}", names.join(" > "))));
    }
    let sends = &mut s.edit().mixer.get_mut(from).ok_or_else(|| missing("mixer track", from))?.sends;
    let set = json!({"level": send.level, "sidechain": send.sidechain});
    // A send keeps its place among the others: what drives a send's level names it by that place.
    match sends.iter_mut().find(|old| old.to == to) {
        Some(old) => *old = send,
        None => sends.push(send),
    }
    keep_sends(s, from, |send| send.level > 0.0);
    Ok(set)
}

/// Drops the sends of insert `at` that `keep` turns away (it may change the ones it keeps). What
/// drove the level of a send that goes, goes with it; what drove a later one follows it up.
fn keep_sends(s: &mut Session, at: usize, mut keep: impl FnMut(&mut Send) -> bool) {
    let Some(sends) = s.project.mixer.get(at).map(|ins| ins.sends.clone()).filter(|sends| !sends.is_empty()) else { return };
    let mut kept = Vec::with_capacity(sends.len());
    let places: Vec<Option<usize>> = sends.into_iter().map(|mut send| keep(&mut send).then(|| (kept.len(), kept.push(send)).0)).collect();
    if s.project.mixer.get(at).is_some_and(|ins| ins.sends == kept) {
        return;
    }
    if let Some(ins) = s.edit().mixer.get_mut(at) {
        ins.sends = kept;
    }
    retarget(s, |target| match target {
        Target::SendLevel { insert, send } if *insert == at => places.get(*send).copied().flatten().map(|new| *send = new).is_some(),
        _ => true,
    });
}

fn mixer_send(s: &mut Session, p: &Value) -> Result<Value> {
    let from = source(s, p, "insert")?;
    need(p, "to")?;
    let to = index(p, "to", 0)?;
    let level = need(p, "level")?.clamp(0.0, 1.0) as f32;
    if to == 0 {
        // A send to the master is the master route.
        return set_to_master(s, p, level > 0.0);
    }
    set_send(s, from, to, |send| send.level = level)
}

/// Leaves `to` as the insert's only destination: the master route and every other send go.
fn route_to(s: &mut Session, p: &Value) -> Result<Value> {
    let from = source(s, p, "insert")?;
    need(p, "to")?;
    let to = index(p, "to", 0)?;
    if to > 0 {
        set_send(s, from, to, |send| *send = Send { to, level: 1.0, sidechain: false })?;
    }
    insert_mut(s, p)?.to_master = to == 0;
    keep_sends(s, from, |send| send.to == to);
    Ok(json!({"to": to}))
}

/// Switches whether `insert`'s send to `to` feeds the sidechain bus there instead of the audio.
fn mixer_sidechain(s: &mut Session, p: &Value) -> Result<Value> {
    // The source is `insert`, as in the other routing commands; `from` is what it was called first.
    let from = source(s, p, if p.get("insert").is_some() { "insert" } else { "from" })?;
    need(p, "to")?;
    let to = index(p, "to", 0)?;
    if to == 0 {
        return Err(Error::BadParam("the master has no sidechain input".into()));
    }
    let on = flag(p, "on");
    set_send(s, from, to, |send| {
        send.sidechain = on.unwrap_or(!send.sidechain);
        // A send a file left at no level would be removed again: connect it.
        if send.level.is_nan() || send.level <= 0.0 {
            send.level = 1.0;
        }
    })
}

/// Effects run top to bottom, so order is part of the sound. Automation clips and controller
/// links of the insert's effects follow them to their new slots.
fn move_effect(s: &mut Session, p: &Value) -> Result<Value> {
    let (from, to) = (need(p, "slot")? as usize, need(p, "to")? as usize);
    let at = index(p, "insert", s.insert)?;
    let effects = &mut insert_mut(s, p)?.effects;
    if from >= effects.len() {
        return Err(missing("effect slot", from));
    }
    let slot = effects.remove(from);
    let to = to.min(effects.len());
    effects.insert(to, slot);
    let mut order: Vec<usize> = (0..effects.len()).collect();
    order.remove(from);
    order.insert(to, from);
    reslot(s, at, |slot| order.iter().position(|old| *old == slot));
    Ok(serde_json::json!({"slot": to}))
}

/// Renumbers the effect slots of insert `at` in everything that names one: `to` says where a slot
/// went, `None` that its effect is gone, and what named it with it.
pub(crate) fn reslot(s: &mut Session, at: usize, to: impl Fn(usize) -> Option<usize>) {
    retarget(s, |target| match target {
        Target::EffectMix { insert, slot } | Target::EffectParam { insert, slot, .. } | Target::EffectEnabled { insert, slot } if *insert == at => {
            to(*slot).map(|new| *slot = new).is_some()
        }
        _ => true,
    });
}

/// The effect in `slot` of insert `at` is of kind `now` where it was of kind `was`: what drove a
/// parameter of the old one drives the parameter of that id of the new one, or goes.
fn rekind(s: &mut Session, at: (usize, usize), was: PluginKind, now: PluginKind) {
    retarget(s, |target| match target {
        Target::EffectParam { insert, slot, param } if (*insert, *slot) == at => {
            was.params().get(*param).and_then(|d| now.param_index(d.id)).map(|new| *param = new).is_some()
        }
        _ => true,
    });
}

/// The effect slot `slot` of the addressed insert.
fn slot_mut<'a>(s: &'a mut Session, p: &Value) -> Result<&'a mut EffectSlot> {
    let i = need(p, "slot")? as usize;
    insert_mut(s, p)?.effects.get_mut(i).ok_or_else(|| missing("effect slot", i))
}

/// The addressed slot, as (insert, slot).
fn slot_at(s: &Session, p: &Value) -> Result<(usize, usize)> {
    Ok((index(p, "insert", s.insert)?, need(p, "slot")? as usize))
}

fn replace_effect(s: &mut Session, p: &Value) -> Result<Value> {
    let (kind, at) = (plugin_kind(p, false)?, slot_at(s, p)?);
    let was = std::mem::replace(&mut slot_mut(s, p)?.plugin, Plugin::new(kind)).kind;
    rekind(s, at, was, kind);
    Ok(Value::Null)
}

fn copy_effect(s: &mut Session, p: &Value) -> Result<Value> {
    let (i, slot) = (index(p, "insert", s.insert)?, need(p, "slot")? as usize);
    let fx = s.project.mixer.get(i).ok_or_else(|| missing("mixer track", i))?.effects.get(slot).ok_or_else(|| missing("effect slot", slot))?;
    let kind = fx.plugin.kind.id();
    s.effect_clip = Some(fx.clone());
    Ok(json!({"kind": kind}))
}

fn paste_effect(s: &mut Session, p: &Value) -> Result<Value> {
    let fx = s.effect_clip.clone().ok_or_else(|| Error::BadParam("no effect has been copied (mixer.copyEffect)".into()))?;
    if p.get("slot").is_some_and(|slot| !slot.is_null()) {
        let (at, kind) = (slot_at(s, p)?, fx.plugin.kind);
        let was = std::mem::replace(slot_mut(s, p)?, fx).plugin.kind;
        rekind(s, at, was, kind);
        return Ok(json!({"slot": at.1}));
    }
    let effects = &mut insert_mut(s, p)?.effects;
    if effects.len() >= MAX_EFFECTS {
        return Err(Error::BadParam(format!("a mixer track holds at most {MAX_EFFECTS} effects")));
    }
    effects.push(fx);
    Ok(json!({"slot": effects.len() - 1}))
}

/// The addressed insert, which must be there and not be the master: the master is not moved,
/// deleted or soloed.
fn track(s: &Session, p: &Value) -> Result<usize> {
    match index(p, "insert", s.insert)? {
        0 => Err(Error::BadParam("the master stays as it is: it can't be moved, deleted or soloed".into())),
        i if i >= s.project.mixer.len() => Err(missing("mixer track", i)),
        i => Ok(i),
    }
}

fn solo_only(s: &mut Session, p: &Value) -> Result<Value> {
    let i = track(s, p)?;
    let alone = s.project.mixer.iter().enumerate().skip(1).all(|(n, ins)| ins.solo == (n == i));
    for (n, ins) in s.edit().mixer.iter_mut().enumerate() {
        ins.solo = !alone && n == i;
    }
    Ok(json!({"solo": !alone}))
}

/// The insert index inside `target`, when it names one.
fn target_insert(target: &mut Target) -> Option<&mut usize> {
    match target {
        Target::InsertVolume { insert }
        | Target::InsertPan { insert }
        | Target::EffectMix { insert, .. }
        | Target::EffectParam { insert, .. }
        | Target::SendLevel { insert, .. }
        | Target::EffectEnabled { insert, .. } => Some(insert),
        Target::ChannelVolume { .. }
        | Target::ChannelPan { .. }
        | Target::ChannelParam { .. }
        | Target::ChannelPitch { .. }
        | Target::ChannelSetting { .. }
        | Target::Tempo => None,
    }
}

/// Rebuilds the mixer as `order` lists it (each entry the present index of the insert that goes
/// there, `None` for a blank one) and renumbers everything that names an insert: channel routes,
/// sends and sidechains, automation targets, controller links and the selection. What named an
/// insert that is gone goes with it, except channels, which fall back to the master.
fn renumber(s: &mut Session, order: &[Option<usize>]) {
    let to = |old: usize| order.iter().position(|o| *o == Some(old));
    let project = s.edit();
    let old = std::mem::take(&mut project.mixer);
    project.mixer = order.iter().map(|o| o.and_then(|i| old.get(i).cloned()).unwrap_or_default()).collect();
    for ch in &mut project.channels {
        ch.insert = to(ch.insert).unwrap_or(0);
    }
    retarget(s, |target| target_insert(target).is_none_or(|i| to(*i).map(|new| *i = new).is_some()));
    // Sends to a track that is gone go, once what drives the sends names the tracks by their new places.
    for at in 0..order.len() {
        keep_sends(s, at, |send| to(send.to).map(|new| send.to = new).is_some());
    }
    s.insert = to(s.insert).unwrap_or(s.insert);
}

/// Passes everything that names an automation target through `keep`, which renumbers the target
/// in place or says that what it named is gone: then the controller link goes, the automation
/// clip with its playlist clips, and what the session remembered of it.
pub(crate) fn retarget(s: &mut Session, mut keep: impl FnMut(&mut Target) -> bool) {
    let project = s.edit();
    project.controllers.retain_mut(|link| keep(&mut link.target));
    // Automation clips are addressed by index too: the playlist follows the ones that stay.
    let mut kept = 0;
    let mut place = |a: &mut loopcraft_project::AutomationClip| {
        let place = keep(&mut a.target).then_some(kept);
        kept += usize::from(place.is_some());
        place
    };
    let places: Vec<Option<usize>> = project.automation.iter_mut().map(&mut place).collect();
    let mut stays = places.iter();
    project.automation.retain(|_| stays.next().is_some_and(Option::is_some));
    project.clips.retain_mut(|clip| match &mut clip.source {
        ClipSource::Automation { index } => places.get(*index).is_none_or(|place| place.map(|new| *index = new).is_some()),
        ClipSource::Pattern { .. } | ClipSource::Audio { .. } => true,
    });
    s.controllers.learning.retain_mut(&mut keep);
    s.controllers.last_tweaked = s.controllers.last_tweaked.take().and_then(|mut tweak| keep(&mut tweak.target).then_some(tweak));
}

fn move_insert(s: &mut Session, p: &Value) -> Result<Value> {
    let from = track(s, p)?;
    let to = (need(p, "to")? as usize).clamp(1, s.project.mixer.len().saturating_sub(1));
    let mut order: Vec<Option<usize>> = (0..s.project.mixer.len()).map(Some).collect();
    order.remove(from);
    order.insert(to, Some(from));
    renumber(s, &order);
    Ok(json!({"insert": to}))
}

fn add_insert(s: &mut Session, p: &Value) -> Result<Value> {
    let len = s.project.mixer.len();
    let after = index(p, "after", len.saturating_sub(1))?;
    if after >= len {
        return Err(missing("mixer track", after));
    }
    if len >= MAX_INSERTS {
        return Err(Error::BadParam(format!("a project holds at most {MAX_INSERTS} mixer tracks")));
    }
    let mut order: Vec<Option<usize>> = (0..len).map(Some).collect();
    order.insert(after + 1, None);
    renumber(s, &order);
    s.insert = after + 1;
    Ok(json!({"insert": after + 1}))
}

fn remove_insert(s: &mut Session, p: &Value) -> Result<Value> {
    let i = track(s, p)?;
    let order: Vec<Option<usize>> = (0..s.project.mixer.len()).filter(|n| *n != i).map(Some).collect();
    renumber(s, &order);
    Ok(json!({"inserts": order.len()}))
}

/// Gives `dst` the sound of `src`: its name, colour, level, pan and effects. `dst` keeps its own
/// routing, mute and solo. `src` may come from a file: its numbers are brought into range.
fn adopt(dst: &mut Insert, src: Insert) {
    let within = |v: f32, min: f32, max: f32, or: f32| if v.is_finite() { v.clamp(min, max) } else { or };
    dst.name = src.name.chars().take(64).collect();
    dst.color = src.color;
    dst.volume = within(src.volume, 0.0, 2.0, 1.0);
    dst.pan = within(src.pan, -1.0, 1.0, 0.0);
    dst.effects = src.effects.into_iter().take(MAX_EFFECTS).map(|fx| EffectSlot { mix: within(fx.mix, 0.0, 1.0, 1.0), ..fx }).collect();
}

fn duplicate(s: &mut Session, p: &Value) -> Result<Value> {
    let from = index(p, "insert", s.insert)?;
    need(p, "to")?;
    let to = index(p, "to", 0)?;
    let src = s.project.mixer.get(from).ok_or_else(|| missing("mixer track", from))?.clone();
    if to == from {
        return Err(Error::BadParam(format!("mixer track {from} is the one being copied")));
    }
    adopt(s.edit().mixer.get_mut(to).ok_or_else(|| missing("mixer track", to))?, src);
    reslot(s, to, |_| None);
    Ok(json!({"to": to}))
}

fn save_state(s: &mut Session, p: &Value) -> Result<Value> {
    let mut path = path_of(p)?.to_string();
    if std::path::Path::new(&path).extension().is_none() {
        path = format!("{path}.{MIXER_STATE_EXTENSION}");
    }
    let i = index(p, "insert", s.insert)?;
    let mut state = Insert::default();
    adopt(&mut state, s.project.mixer.get(i).ok_or_else(|| missing("mixer track", i))?.clone());
    let json = serde_json::to_vec_pretty(&state).map_err(|e| Error::Io(e.to_string()))?;
    // Beside the target, then renamed: a failed save never truncates the file that was there.
    let tmp = format!("{path}.tmp");
    std::fs::write(&tmp, json).and_then(|()| std::fs::rename(&tmp, &path)).map_err(|e| Error::Io(format!("{path}: {e}")))?;
    Ok(json!({"path": path}))
}

fn load_state(s: &mut Session, p: &Value) -> Result<Value> {
    let path = path_of(p)?;
    let not_a_state = |why: String| Error::Io(format!("{path} is not a mixer track state: {why}"));
    let bytes = crate::read_file(path).map_err(|e| Error::Io(format!("{path}: {e}")))?;
    let json: Value = serde_json::from_slice(&bytes).map_err(|e| not_a_state(e.to_string()))?;
    // Every field has a default, so any JSON object would load: a state is known by its effects.
    if !json.get("effects").is_some_and(Value::is_array) {
        return Err(not_a_state("it lists no effects".into()));
    }
    let state: Insert = serde_json::from_value(json).map_err(|e| not_a_state(e.to_string()))?;
    let effects = state.effects.len().min(MAX_EFFECTS);
    adopt(insert_mut(s, p)?, state);
    reslot(s, index(p, "insert", s.insert)?, |_| None);
    Ok(json!({"effects": effects}))
}

fn layout(s: &mut Session, p: &Value) -> Result<Value> {
    s.view.mixer_layout = match p.get("layout") {
        None | Some(Value::Null) => match s.view.mixer_layout {
            MixerLayout::Compact => MixerLayout::Wide,
            MixerLayout::Wide => MixerLayout::Large,
            MixerLayout::Large => MixerLayout::Compact,
        },
        Some(name) => serde_json::from_value(name.clone()).map_err(|_| Error::BadParam(format!("layout {name} is not compact, wide or large")))?,
    };
    Ok(json!({"layout": s.view.mixer_layout}))
}

/// Back to a blank strip: unity gain, centred, unmuted, no effects, routed to the master.
fn reset_track(s: &mut Session, p: &Value) -> Result<Value> {
    let at = index(p, "insert", s.insert)?;
    keep_sends(s, at, |_| false);
    *insert_mut(s, p)? = Default::default();
    reslot(s, at, |_| None);
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    #[test]
    fn effects_reorder_and_tracks_reset() {
        let mut s = crate::Session::default();
        for kind in ["reverb", "delay", "filter"] {
            s.execute("mixer.addEffect", &serde_json::json!({"insert": 2, "kind": kind})).unwrap();
        }
        assert_eq!(s.execute("mixer.moveEffect", &serde_json::json!({"insert": 2, "slot": 0, "to": 99})).unwrap()["slot"], 2);
        let kinds: Vec<_> = s.project.mixer[2].effects.iter().map(|e| e.plugin.kind.id()).collect();
        assert_eq!(kinds, ["delay", "filter", "reverb"]);
        assert!(s.execute("mixer.moveEffect", &serde_json::json!({"insert": 2, "slot": 7, "to": 0})).is_err());
        s.execute("mixer.set", &serde_json::json!({"insert": 2, "volume": 0.3, "name": "Bus"})).unwrap();
        s.execute("mixer.reset", &serde_json::json!({"insert": 2})).unwrap();
        assert_eq!(s.project.mixer[2], Default::default());
    }

    use super::*;

    fn send(s: &mut Session, insert: usize, to: usize, level: f64) -> Result<Value> {
        s.execute("mixer.send", &json!({"insert": insert, "to": to, "level": level}))
    }

    #[test]
    fn sends_are_set_replaced_and_removed() {
        let mut s = Session::default();
        send(&mut s, 1, 2, 0.5).unwrap();
        send(&mut s, 1, 2, 7.0).unwrap();
        assert_eq!(s.project.mixer[1].sends, [Send { to: 2, level: 1.0, sidechain: false }]);
        send(&mut s, 1, 2, 0.0).unwrap();
        assert!(s.project.mixer[1].sends.is_empty());
        // The selected insert is the default source; undo takes the send back.
        s.insert = 3;
        s.execute("mixer.send", &json!({"to": 4, "level": 1})).unwrap();
        assert_eq!(s.project.mixer[3].sends.len(), 1);
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(s.project.mixer[3].sends.is_empty());
    }

    #[test]
    fn the_master_route_is_a_flag_and_send_to_zero_sets_it() {
        let mut s = Session::default();
        assert!(s.project.mixer[1].to_master);
        s.execute("mixer.route", &json!({"insert": 1, "to_master": false})).unwrap();
        assert!(!s.project.mixer[1].to_master);
        send(&mut s, 1, 0, 0.3).unwrap();
        assert!(s.project.mixer[1].to_master && s.project.mixer[1].sends.is_empty());
        send(&mut s, 1, 0, 0.0).unwrap();
        assert!(!s.project.mixer[1].to_master);
    }

    #[test]
    fn loops_and_bad_targets_are_refused_and_change_nothing() {
        let mut s = Session::default();
        send(&mut s, 1, 2, 1.0).unwrap();
        send(&mut s, 2, 3, 1.0).unwrap();
        let before = s.project.clone();
        assert_eq!(send(&mut s, 3, 1, 1.0), Err(Error::BadParam("sending mixer track 3 to 1 would make a feedback loop: 3 > 1 > 2 > 3".into())));
        assert!(matches!(send(&mut s, 2, 1, 0.5), Err(Error::BadParam(m)) if m.ends_with("2 > 1 > 2")));
        assert!(matches!(send(&mut s, 1, 1, 1.0), Err(Error::BadParam(_))));
        assert!(matches!(send(&mut s, 0, 1, 1.0), Err(Error::BadParam(_))));
        assert!(matches!(send(&mut s, 1, 999, 1.0), Err(Error::NotFound(_))));
        assert!(matches!(send(&mut s, 999, 1, 1.0), Err(Error::NotFound(_))));
        assert!(s.execute("mixer.send", &json!({"insert": 1, "to": 2})).is_err());
        assert!(s.execute("mixer.route", &json!({"insert": 0, "to_master": false})).is_err());
        assert!(s.execute("mixer.route", &json!({"insert": 1})).is_err());
        assert_eq!(s.project, before);
        // Removing a send never needs the loop check, and a diamond is not a loop.
        send(&mut s, 1, 3, 1.0).unwrap();
        send(&mut s, 2, 3, 0.0).unwrap();
    }

    #[test]
    fn sidechain_makes_toggles_and_keeps_the_send() {
        let mut s = Session::default();
        let sidechain = |s: &mut Session, p: Value| s.execute("mixer.sidechain", &p);
        assert_eq!(sidechain(&mut s, json!({"insert": 1, "to": 2})).unwrap(), json!({"level": 1.0, "sidechain": true}));
        assert_eq!(s.inspect()["project"]["mixer"][1]["sends"], json!([{"to": 2, "level": 1.0, "sidechain": true}]));
        // The level command leaves the flag alone; the flag leaves the level alone.
        send(&mut s, 1, 2, 0.5).unwrap();
        assert_eq!(s.project.mixer[1].sends, [Send { to: 2, level: 0.5, sidechain: true }]);
        sidechain(&mut s, json!({"from": 1, "to": 2})).unwrap();
        // `insert` wins when both are given.
        sidechain(&mut s, json!({"insert": 1, "from": 3, "to": 2, "on": false})).unwrap();
        assert_eq!(s.project.mixer[1].sends, [Send { to: 2, level: 0.5, sidechain: false }]);
        // The selected insert is the default source; a sidechain is a dependency like any send.
        s.insert = 3;
        sidechain(&mut s, json!({"to": 1, "on": true})).unwrap();
        assert!(s.project.mixer[3].sends[0].sidechain);
        let before = s.project.clone();
        assert!(matches!(sidechain(&mut s, json!({"from": 2, "to": 3})), Err(Error::BadParam(m)) if m.ends_with("2 > 3 > 1 > 2")));
        for bad in [
            json!({"from": 1, "to": 0}),
            json!({"from": 0, "to": 1}),
            json!({"from": 1, "to": 1}),
            json!({"from": 1, "to": 999}),
            json!({"from": 1}),
            json!({"insert": 0, "from": 1, "to": 2}),
        ] {
            assert!(sidechain(&mut s, bad).is_err());
        }
        assert_eq!(s.project, before);
    }

    #[test]
    fn route_to_leaves_one_destination() {
        let mut s = Session::default();
        send(&mut s, 1, 2, 0.5).unwrap();
        s.execute("mixer.sidechain", &json!({"from": 1, "to": 3})).unwrap();
        s.execute("mixer.routeTo", &json!({"insert": 1, "to": 3})).unwrap();
        assert_eq!(s.project.mixer[1].sends, [Send { to: 3, level: 1.0, sidechain: false }]);
        assert!(!s.project.mixer[1].to_master);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.project.mixer[1].sends.len(), 2, "one undo step");
        s.execute("mixer.routeTo", &json!({"insert": 1, "to": 0})).unwrap();
        assert!(s.project.mixer[1].to_master && s.project.mixer[1].sends.is_empty());
        assert!(s.execute("mixer.routeTo", &json!({"insert": 1, "to": 1})).is_err());
        assert!(s.execute("mixer.routeTo", &json!({"insert": 1})).is_err());
    }

    #[test]
    fn moved_added_and_deleted_tracks_take_what_names_them_along() {
        use loopcraft_project::{ClipSource, ControllerLink, Target};
        let mut s = Session::default();
        let run = |s: &mut Session, id: &str, p: Value| s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
        // Insert 2 (the clap's) sends to 5 and keys 3; 4 sends to 2. It has automation and a controller.
        send(&mut s, 2, 5, 0.5).unwrap();
        run(&mut s, "mixer.sidechain", json!({"insert": 2, "to": 3}));
        send(&mut s, 4, 2, 1.0).unwrap();
        run(&mut s, "mixer.set", json!({"insert": 2, "name": "Clap"}));
        run(&mut s, "automation.add", json!({"target": {"type": "insert-pan", "insert": 4}, "place": true}));
        run(&mut s, "automation.add", json!({"target": {"type": "insert-volume", "insert": 2}, "place": true}));
        run(&mut s, "automation.add", json!({"target": {"type": "tempo"}, "place": true}));
        s.edit().controllers = vec![
            ControllerLink { channel: 0, cc: 7, target: Target::InsertVolume { insert: 2 } },
            ControllerLink { channel: 0, cc: 8, target: Target::ChannelPan { channel: 1 } },
        ];
        s.insert = 2;

        assert_eq!(run(&mut s, "mixer.moveInsert", json!({"to": 4})), json!({"insert": 4}));
        let p = &s.project;
        assert_eq!((p.mixer[4].name.as_str(), s.insert), ("Clap", 4));
        assert_eq!(p.channels.iter().map(|c| c.insert).collect::<Vec<_>>(), [1, 4, 2, 3], "the clap's channel follows; the two behind close up");
        assert_eq!(p.mixer[4].sends, [Send { to: 5, level: 0.5, sidechain: false }, Send { to: 2, level: 1.0, sidechain: true }]);
        assert_eq!(p.mixer[3].sends, [Send { to: 4, level: 1.0, sidechain: false }]);
        assert_eq!(p.automation[0].target, Target::InsertPan { insert: 3 });
        assert_eq!(p.automation[1].target, Target::InsertVolume { insert: 4 });
        assert_eq!(p.controllers[0].target, Target::InsertVolume { insert: 4 });
        // One undo step puts all of it back; the far end is the last track, and the master stays.
        run(&mut s, "edit.undo", json!({}));
        assert_eq!((s.project.mixer[2].name.as_str(), s.project.channels[1].insert), ("Clap", 2));
        run(&mut s, "edit.redo", json!({}));
        assert_eq!(run(&mut s, "mixer.moveInsert", json!({"insert": 1, "to": 999}))["insert"], s.project.mixer.len() - 1);
        let last = s.project.mixer.len() - 1;
        run(&mut s, "mixer.moveInsert", json!({"insert": last, "to": 0}));
        assert_eq!(s.project.channels[0].insert, 1, "to 0 is the first place after the master");
        for bad in [json!({"insert": 0, "to": 3}), json!({"insert": 999, "to": 3}), json!({"insert": 2})] {
            assert!(s.execute("mixer.moveInsert", &bad).is_err(), "{bad}");
        }

        // A new track pushes the later ones along and is selected.
        let len = s.project.mixer.len();
        assert_eq!(run(&mut s, "mixer.addInsert", json!({"after": 1})), json!({"insert": 2}));
        let p = &s.project;
        assert_eq!((p.mixer.len(), &p.mixer[2], s.insert, p.mixer[5].name.as_str()), (len + 1, &Insert::default(), 2, "Clap"));
        assert_eq!((p.channels[1].insert, &p.controllers[0].target, p.mixer[4].sends[0].to), (5, &Target::InsertVolume { insert: 5 }, 5));
        assert_eq!(run(&mut s, "mixer.addInsert", json!({}))["insert"], len + 1, "at the end by default");
        assert!(s.execute("mixer.addInsert", &json!({"after": 999})).is_err());

        // Deleting the clap's track: its channel plays on the master, the send into it, its
        // automation clip (with the playlist clip) and its controller link go; the rest closes up.
        s.insert = 5;
        run(&mut s, "mixer.removeInsert", json!({}));
        let p = &s.project;
        assert_eq!((p.mixer.len(), p.channels[1].insert, s.insert), (len + 1, 0, 5));
        assert!(p.mixer.iter().all(|ins| ins.name != "Clap") && p.mixer[4].sends.is_empty());
        assert_eq!(p.automation.iter().map(|a| &a.target).collect::<Vec<_>>(), [&Target::InsertPan { insert: 4 }, &Target::Tempo]);
        let placed: Vec<_> = p.clips.iter().map(|c| &c.source).collect();
        assert_eq!(placed, [&ClipSource::Automation { index: 0 }, &ClipSource::Automation { index: 1 }]);
        assert_eq!(p.controllers, [ControllerLink { channel: 0, cc: 8, target: Target::ChannelPan { channel: 1 } }]);
        run(&mut s, "edit.undo", json!({}));
        assert_eq!((s.project.automation.len(), s.project.clips.len(), s.project.controllers.len()), (3, 3, 2));
        assert!(s.execute("mixer.removeInsert", &json!({"insert": 0})).is_err() && s.execute("mixer.removeInsert", &json!({"insert": 999})).is_err());

        // There is a most, and a mixer can be emptied down to its master.
        while s.project.mixer.len() < MAX_INSERTS {
            run(&mut s, "mixer.addInsert", json!({}));
        }
        assert!(matches!(s.execute("mixer.addInsert", &json!({})), Err(Error::BadParam(m)) if m.contains("at most")));
        while s.project.mixer.len() > 1 {
            run(&mut s, "mixer.removeInsert", json!({"insert": 1}));
        }
        assert!(s.project.channels.iter().all(|c| c.insert == 0) && s.insert == 0);
        assert!(s.execute("mixer.removeInsert", &json!({})).is_err() && s.execute("mixer.moveInsert", &json!({"to": 1})).is_err());
    }

    #[test]
    fn a_track_state_is_copied_saved_and_loaded_without_its_routing() {
        let mut s = Session::default();
        let run = |s: &mut Session, id: &str, p: Value| s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
        run(&mut s, "mixer.set", json!({"insert": 1, "name": "Drums", "volume": 0.5, "pan": -0.25, "color": "#102030", "muted": true}));
        run(&mut s, "mixer.addEffect", json!({"insert": 1, "kind": "delay"}));
        run(&mut s, "mixer.effect", json!({"insert": 1, "slot": 0, "mix": 0.4, "param": "feedback", "value": 0.7}));
        send(&mut s, 1, 4, 1.0).unwrap();
        send(&mut s, 2, 3, 0.5).unwrap();
        run(&mut s, "mixer.route", json!({"insert": 2, "to_master": false}));

        run(&mut s, "mixer.duplicate", json!({"insert": 1, "to": 2}));
        let (from, to) = (&s.project.mixer[1], &s.project.mixer[2]);
        assert_eq!((&to.name, to.color, to.volume, to.pan, &to.effects), (&from.name, from.color, from.volume, from.pan, &from.effects));
        assert_eq!((to.muted, to.to_master, &to.sends), (false, false, &vec![Send { to: 3, level: 0.5, sidechain: false }]), "routing and mute are its own");
        for bad in [json!({"insert": 1, "to": 1}), json!({"insert": 1, "to": 999}), json!({"insert": 999, "to": 1}), json!({"insert": 1})] {
            assert!(s.execute("mixer.duplicate", &bad).is_err(), "{bad}");
        }

        let dir = std::env::temp_dir().join(format!("loopcraft-mixer-state-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let revision = s.revision;
        let saved = run(&mut s, "mixer.saveState", json!({"insert": 1, "path": dir.join("drums").to_str().unwrap()}));
        let path = saved["path"].as_str().unwrap().to_string();
        assert!(path.ends_with("drums.loopmix") && s.revision == revision, "saving changes nothing in the project");
        s.insert = 6;
        assert_eq!(run(&mut s, "mixer.loadState", json!({"path": path})), json!({"effects": 1}));
        let (from, to) = (&s.project.mixer[1], &s.project.mixer[6]);
        assert_eq!((&to.name, to.volume, &to.effects, to.muted, &to.sends), (&from.name, from.volume, &from.effects, false, &Vec::new()));
        run(&mut s, "edit.undo", json!({}));
        assert_eq!(s.project.mixer[6], Insert::default());

        // What a file says is brought into range; a file that is no state changes nothing.
        let wild = dir.join("wild.loopmix");
        let slots: Vec<_> = (0..40).map(|_| json!({"mix": 9.0})).collect();
        std::fs::write(&wild, json!({"volume": 1e9, "pan": -7, "name": "x".repeat(500), "effects": slots, "sends": [{"to": 6, "level": 1}]}).to_string())
            .unwrap();
        run(&mut s, "mixer.loadState", json!({"path": wild.to_str().unwrap()}));
        let ins = &s.project.mixer[6];
        assert_eq!((ins.volume, ins.pan, ins.name.len(), ins.effects.len(), ins.effects[0].mix, ins.sends.len()), (2.0, -1.0, 64, MAX_EFFECTS, 1.0, 0));
        let before = s.project.clone();
        for (name, text) in [("project.loopmix", r#"{"tempo": 120, "mixer": []}"#), ("list.loopmix", "[1, 2]"), ("torn.loopmix", r#"{"effects": [{"plu"#)] {
            std::fs::write(dir.join(name), text).unwrap();
            let loaded = s.execute("mixer.loadState", &json!({"path": dir.join(name).to_str().unwrap()}));
            assert!(matches!(&loaded, Err(Error::Io(m)) if m.contains("is not a mixer track state")), "{name}: {loaded:?}");
        }
        assert!(s.execute("mixer.loadState", &json!({"path": dir.join("none.loopmix").to_str().unwrap()})).is_err());
        assert!(s.execute("mixer.loadState", &json!({})).is_err() && s.execute("mixer.saveState", &json!({"insert": 999, "path": path})).is_err());
        assert_eq!(s.project, before);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn effects_are_replaced_copied_and_pasted_and_automation_follows_a_moved_one() {
        use loopcraft_project::Target;
        let mut s = Session::default();
        let run = |s: &mut Session, id: &str, p: Value| s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
        let kinds = |s: &Session, insert: usize| s.project.mixer[insert].effects.iter().map(|e| e.plugin.kind.id()).collect::<Vec<_>>();
        for kind in ["reverb", "delay", "filter"] {
            run(&mut s, "mixer.addEffect", json!({"insert": 2, "kind": kind}));
        }
        run(&mut s, "mixer.effect", json!({"insert": 2, "slot": 1, "mix": 0.3, "enabled": false, "param": "feedback", "value": 0.7}));
        run(&mut s, "automation.add", json!({"target": {"type": "effect-mix", "insert": 2, "slot": 1}}));
        run(&mut s, "automation.add", json!({"target": {"type": "effect-param", "insert": 2, "slot": 2, "param": 0}}));
        // Another track's slot of the same number stays where it is.
        s.edit().automation.push(loopcraft_project::AutomationClip { target: Target::EffectMix { insert: 3, slot: 1 }, ..Default::default() });
        run(&mut s, "mixer.moveEffect", json!({"insert": 2, "slot": 1, "to": 0}));
        let targets: Vec<_> = s.project.automation.iter().map(|a| a.target.clone()).collect();
        let moved = [Target::EffectMix { insert: 2, slot: 0 }, Target::EffectParam { insert: 2, slot: 2, param: 0 }, Target::EffectMix { insert: 3, slot: 1 }];
        assert_eq!(targets, moved);

        // Replacing keeps the slot's mix and switch; the plugin starts from its defaults.
        run(&mut s, "mixer.replaceEffect", json!({"insert": 2, "slot": 0, "kind": "chorus"}));
        let slot = &s.project.mixer[2].effects[0];
        assert_eq!((slot.plugin.clone(), slot.mix, slot.enabled), (Plugin::new(loopcraft_project::PluginKind::Chorus), 0.3, false));
        for bad in [json!({"insert": 2, "slot": 0, "kind": "pluck"}), json!({"insert": 2, "slot": 9, "kind": "delay"}), json!({"insert": 2, "slot": 0})] {
            assert!(s.execute("mixer.replaceEffect", &bad).is_err(), "{bad}");
        }

        // Nothing copied yet; then a copy is pasted over a slot, and into a new one elsewhere.
        assert!(s.execute("mixer.pasteEffect", &json!({"insert": 3})).is_err());
        let revision = s.revision;
        assert_eq!(run(&mut s, "mixer.copyEffect", json!({"insert": 2, "slot": 0})), json!({"kind": "chorus"}));
        assert_eq!(s.revision, revision, "copying changes nothing");
        assert_eq!(run(&mut s, "mixer.pasteEffect", json!({"insert": 2, "slot": 2})), json!({"slot": 2}));
        assert_eq!(run(&mut s, "mixer.pasteEffect", json!({"insert": 3})), json!({"slot": 0}));
        assert_eq!((kinds(&s, 2), kinds(&s, 3)), (vec!["chorus", "reverb", "chorus"], vec!["chorus"]));
        assert_eq!(s.project.mixer[3].effects[0], s.project.mixer[2].effects[0]);
        assert!(
            s.execute("mixer.pasteEffect", &json!({"insert": 3, "slot": 5})).is_err()
                && s.execute("mixer.copyEffect", &json!({"insert": 3, "slot": 5})).is_err()
        );
        for _ in 1..MAX_EFFECTS {
            run(&mut s, "mixer.pasteEffect", json!({"insert": 3}));
        }
        assert!(s.execute("mixer.pasteEffect", &json!({"insert": 3})).is_err(), "the track is full");
    }

    #[test]
    fn what_names_an_effect_or_a_channel_follows_it_or_goes_with_it() {
        use loopcraft_project::{ClipSource, ControllerLink, Target};
        let mut s = Session::default();
        let run = |s: &mut Session, id: &str, p: Value| s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
        for kind in ["reverb", "chorus", "filter"] {
            run(&mut s, "mixer.addEffect", json!({"insert": 2, "kind": kind}));
        }
        let mix = |slot: usize| Target::EffectMix { insert: 2, slot };
        let param = |slot: usize, param: usize| Target::EffectParam { insert: 2, slot, param };
        // The reverb's mix, the chorus's mix parameter (its third) and a parameter of the clap, each on the playlist.
        for target in [json!({"type": "effect-mix", "insert": 2, "slot": 0}), json!({"type": "effect-param", "insert": 2, "slot": 1, "param": 2})] {
            run(&mut s, "automation.add", json!({"target": target, "place": true}));
        }
        run(&mut s, "automation.add", json!({"target": {"type": "channel-param", "channel": 2, "param": 0}, "place": true}));
        let links = [param(0, 0), param(1, 0), mix(2), Target::EffectMix { insert: 3, slot: 1 }, Target::ChannelVolume { channel: 2 }];
        s.edit().controllers = links.into_iter().zip(1..).map(|(target, cc)| ControllerLink { channel: 0, cc, target }).collect();
        let automated = |s: &Session| s.project.automation.iter().map(|a| a.target.clone()).collect::<Vec<_>>();
        let linked = |s: &Session| s.project.controllers.iter().map(|link| (link.cc, link.target.clone())).collect::<Vec<_>>();
        let placed = |s: &Session| s.project.clips.iter().map(|c| c.source.clone()).collect::<Vec<_>>();
        let clap = Target::ChannelParam { channel: 2, param: 0 };

        // The reverb goes: what named it goes with it (and its clip), what named the two after it moves up.
        run(&mut s, "mixer.removeEffect", json!({"insert": 2, "slot": 0}));
        assert_eq!(automated(&s), [param(0, 2), clap.clone()]);
        assert_eq!(placed(&s), [ClipSource::Automation { index: 0 }, ClipSource::Automation { index: 1 }]);
        let elsewhere = (4, Target::EffectMix { insert: 3, slot: 1 });
        assert_eq!(linked(&s), [(2, param(0, 0)), (3, mix(1)), elsewhere.clone(), (5, Target::ChannelVolume { channel: 2 })]);
        run(&mut s, "edit.undo", json!({}));
        assert_eq!((automated(&s).len(), placed(&s).len(), linked(&s).len()), (3, 3, 5), "one undo step");
        run(&mut s, "edit.redo", json!({}));

        // A flanger for the chorus: its mix is the fourth parameter, its rate still the first.
        run(&mut s, "mixer.replaceEffect", json!({"insert": 2, "slot": 0, "kind": "flanger"}));
        assert_eq!((automated(&s)[0].clone(), linked(&s)[0].clone()), (param(0, 3), (2, param(0, 0))));
        // A reverb has neither: what drove them goes, and the link to the next slot's mix stays.
        run(&mut s, "mixer.copyEffect", json!({"insert": 2, "slot": 1}));
        run(&mut s, "mixer.replaceEffect", json!({"insert": 2, "slot": 0, "kind": "reverb"}));
        assert_eq!((automated(&s), placed(&s)), (vec![clap], vec![ClipSource::Automation { index: 0 }]));
        assert_eq!(linked(&s).len(), 3);
        // Pasting over a slot is replacing its plugin; resetting the track leaves none to name.
        s.edit().controllers.push(ControllerLink { channel: 0, cc: 9, target: param(0, 3) });
        run(&mut s, "mixer.pasteEffect", json!({"insert": 2, "slot": 0}));
        assert_eq!(linked(&s).len(), 3, "a filter has no dry level");
        run(&mut s, "mixer.reset", json!({"insert": 2}));
        assert_eq!(linked(&s), [elsewhere.clone(), (5, Target::ChannelVolume { channel: 2 })]);

        // The clap goes: its automation clip, that clip's place on the playlist and its controller link go too.
        run(&mut s, "channel.remove", json!({"channel": 1}));
        assert!(automated(&s).is_empty() && placed(&s).is_empty());
        assert_eq!(linked(&s), [elsewhere]);
        run(&mut s, "edit.undo", json!({}));
        assert_eq!((automated(&s).len(), placed(&s).len(), linked(&s).len()), (1, 1, 2), "one undo step");
    }

    #[test]
    fn solo_alone_and_the_layout() {
        let mut s = Session::default();
        let solos = |s: &Session| s.project.mixer.iter().enumerate().filter(|(_, ins)| ins.solo).map(|(i, _)| i).collect::<Vec<_>>();
        s.execute("mixer.set", &json!({"insert": 2, "solo": true})).unwrap();
        assert_eq!(s.execute("mixer.soloOnly", &json!({"insert": 3})).unwrap(), json!({"solo": true}));
        assert_eq!(solos(&s), [3]);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(solos(&s), [2], "one undo step");
        s.insert = 2;
        assert_eq!(s.execute("mixer.soloOnly", &json!({})).unwrap(), json!({"solo": false}));
        assert!(solos(&s).is_empty() && s.execute("mixer.soloOnly", &json!({"insert": 0})).is_err());

        let layout = |s: &mut Session, p: Value| s.execute("mixer.layout", &p).map(|out| out["layout"].clone());
        assert_eq!(s.inspect()["view"]["mixer_layout"], "compact");
        assert_eq!(
            (layout(&mut s, json!({})), layout(&mut s, json!({})), layout(&mut s, json!({}))),
            (Ok(json!("wide")), Ok(json!("large")), Ok(json!("compact")))
        );
        assert_eq!(layout(&mut s, json!({"layout": "large"})), Ok(json!("large")));
        assert!(layout(&mut s, json!({"layout": "huge"})).is_err() && s.view.mixer_layout == MixerLayout::Large);
    }

    #[test]
    fn a_loop_already_in_the_file_does_not_hang_the_check() {
        let mut s = Session::default();
        let mixer = &mut s.edit().mixer;
        mixer[1].sends = vec![Send { to: 2, level: 1.0, ..Send::default() }, Send { to: 999, level: 1.0, ..Send::default() }];
        mixer[2].sends = vec![Send { to: 1, level: 1.0, ..Send::default() }];
        send(&mut s, 3, 1, 1.0).unwrap();
        assert!(send(&mut s, 2, 3, 1.0).is_err());
    }
}
