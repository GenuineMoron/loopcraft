//! Mixer routing: whether an insert feeds the master, and its sends into other inserts. A send
//! that would feed an insert back into itself, however indirectly, is refused.

use loopcraft_project::{Insert, Send};
use serde_json::{Value, json};

use crate::commands::{Command, cmd, flag, index, insert_mut, missing, need};
use crate::{Error, Result, Session};

pub const COMMANDS: &[Command] = &[
    cmd("mixer.route", "Route to master", "", "", "insert?, to_master", mixer_route),
    cmd("mixer.moveEffect", "Move effect", "", "", "insert?, slot, to (slot index)", move_effect),
    cmd("mixer.reset", "Reset mixer track", "", "", "insert?", reset_track),
    cmd("mixer.send", "Send to mixer track", "", "", "insert?, to, level (0–1; 0 removes the send)", mixer_send),
];

/// The source insert of a routing command: any insert but the master, which is the output.
fn source(s: &Session, p: &Value) -> Result<usize> {
    match index(p, "insert", s.insert)? {
        0 => Err(Error::BadParam("the master is the output: it has no route or sends".into())),
        i => Ok(i),
    }
}

fn set_to_master(s: &mut Session, p: &Value, on: bool) -> Result<Value> {
    source(s, p)?;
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

fn mixer_send(s: &mut Session, p: &Value) -> Result<Value> {
    let from = source(s, p)?;
    need(p, "to")?;
    let to = index(p, "to", 0)?;
    let level = need(p, "level")?.clamp(0.0, 1.0) as f32;
    if to == 0 {
        // A send to the master is the master route.
        return set_to_master(s, p, level > 0.0);
    }
    if to >= s.project.mixer.len() {
        return Err(missing("mixer track", to));
    }
    if to == from {
        return Err(Error::BadParam(format!("mixer track {from} can't send to itself")));
    }
    if level > 0.0
        && let Some(back) = path(&s.project.mixer, to, from)
    {
        let names: Vec<_> = std::iter::once(from).chain(back).map(|i| i.to_string()).collect();
        return Err(Error::BadParam(format!("sending mixer track {from} to {to} would make a feedback loop: {}", names.join(" → "))));
    }
    let sends = &mut insert_mut(s, p)?.sends;
    sends.retain(|send| send.to != to);
    if level > 0.0 {
        sends.push(Send { to, level });
    }
    Ok(json!({"level": level}))
}

/// Effects run top to bottom, so order is part of the sound.
fn move_effect(s: &mut Session, p: &Value) -> Result<Value> {
    let (from, to) = (need(p, "slot")? as usize, need(p, "to")? as usize);
    let effects = &mut insert_mut(s, p)?.effects;
    if from >= effects.len() {
        return Err(missing("effect slot", from));
    }
    let slot = effects.remove(from);
    let to = to.min(effects.len());
    effects.insert(to, slot);
    Ok(serde_json::json!({"slot": to}))
}

/// Back to a blank strip: unity gain, centred, unmuted, no effects, routed to the master.
fn reset_track(s: &mut Session, p: &Value) -> Result<Value> {
    *insert_mut(s, p)? = Default::default();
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
        assert_eq!(s.project.mixer[1].sends, [Send { to: 2, level: 1.0 }]);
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
        assert_eq!(send(&mut s, 3, 1, 1.0), Err(Error::BadParam("sending mixer track 3 to 1 would make a feedback loop: 3 → 1 → 2 → 3".into())));
        assert!(matches!(send(&mut s, 2, 1, 0.5), Err(Error::BadParam(m)) if m.ends_with("2 → 1 → 2")));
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
    fn a_loop_already_in_the_file_does_not_hang_the_check() {
        let mut s = Session::default();
        let mixer = &mut s.edit().mixer;
        mixer[1].sends = vec![Send { to: 2, level: 1.0 }, Send { to: 999, level: 1.0 }];
        mixer[2].sends = vec![Send { to: 1, level: 1.0 }];
        send(&mut s, 3, 1, 1.0).unwrap();
        assert!(send(&mut s, 2, 3, 1.0).is_err());
    }
}
