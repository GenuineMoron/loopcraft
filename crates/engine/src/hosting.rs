//! Installed plugins in a project: adding one as a channel's instrument or as a mixer effect,
//! naming the plugins the host found, and keeping each loaded copy's state with the project when
//! it is saved. Loading them, and showing their own editors, is the host's
//! ([`loopcraft_audio::hosted`], the desktop app).

use std::sync::{Arc, Mutex, PoisonError};

use loopcraft_project::{Channel, EffectSlot, Format, Hosted, MAX_EFFECTS, Plugin};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::commands::{Command, cmd, index, insert_mut, missing};
use crate::{Error, Result, Session};

pub const COMMANDS: &[Command] = &[
    cmd(
        "plugin.addInstalled",
        "Add installed plugin",
        "",
        "",
        "plugin ({format, path, id} of one `plugin.installed` lists, or its place there), insert? (an effect goes on this mixer track; the selected one when omitted)",
        add_installed,
    ),
    cmd("plugin.installed", "Installed plugins", "", "", "", installed),
];

/// An installed plugin as the host found it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    pub format: Format,
    pub path: String,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub vendor: String,
    /// An instrument (it plays notes); else an effect.
    pub instrument: bool,
}

/// What the host found when it last looked, for every session of the process: the desktop app
/// hands it over ([`set_installed`]); a build without a host finds nothing.
static INSTALLED: Mutex<Vec<Found>> = Mutex::new(Vec::new());

/// Hands over the installed plugins the host found.
pub fn set_installed(found: Vec<Found>) {
    *INSTALLED.lock().unwrap_or_else(PoisonError::into_inner) = found;
}

pub fn installed_plugins() -> Vec<Found> {
    INSTALLED.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

fn installed(_: &mut Session, _: &Value) -> Result<Value> {
    serde_json::to_value(installed_plugins()).map_err(|e| Error::Io(e.to_string()))
}

/// The installed plugin `plugin` names: one the host found, by its place in the list or by its
/// format, path and id.
fn found(p: &Value) -> Result<Found> {
    let list = installed_plugins();
    let named = p.get("plugin").ok_or_else(|| Error::BadParam("'plugin' is required".into()))?;
    match named.as_u64() {
        Some(i) => list.get(i as usize).cloned().ok_or_else(|| missing("installed plugin", i as usize)),
        None => {
            let wanted: Found = serde_json::from_value(
                json!({"instrument": false, "name": "", "format": named.get("format"), "path": named.get("path"), "id": named.get("id")}),
            )
            .map_err(|e| Error::BadParam(format!("'plugin' must name a format, path and id: {e}")))?;
            let same = |f: &&Found| f.format == wanted.format && f.path == wanted.path && f.id == wanted.id;
            list.iter().find(same).cloned().ok_or_else(|| Error::BadParam(format!("no installed plugin {} in {}", wanted.id, wanted.path)))
        }
    }
}

/// Adds the installed plugin `plugin` names: an instrument as a new channel (selected), an
/// effect on the mixer track `insert`.
fn add_installed(s: &mut Session, p: &Value) -> Result<Value> {
    let found = found(p)?;
    let uid = s.project.fresh_uid();
    let hosted = Hosted { format: found.format, path: found.path, id: found.id, name: found.name.clone(), vendor: found.vendor, state: String::new(), uid };
    let plugin = Plugin::of_hosted(hosted, found.instrument);
    if found.instrument {
        let name = found.name.chars().take(64).collect();
        let i = s.edit().add_channel(Channel { name, plugin, ..Channel::default() });
        s.channel = i;
        return Ok(json!({"channel": i, "id": s.project.channels.get(i).map(|c| c.id), "uid": uid}));
    }
    let insert = index(p, "insert", s.insert)?;
    let effects = &mut insert_mut(s, p)?.effects;
    if effects.len() >= MAX_EFFECTS {
        return Err(Error::BadParam(format!("a mixer track holds at most {MAX_EFFECTS} effects")));
    }
    effects.push(EffectSlot { plugin, ..EffectSlot::default() });
    Ok(json!({"insert": insert, "slot": effects.len() - 1, "uid": uid}))
}

/// Writes the state each loaded copy has now into the project, so that what is written to disk
/// is what is heard. No undo step: the plugins' own editors changed it, not a command.
pub(crate) fn store_states(s: &mut Session) {
    if s.project.hosted().next().is_none() {
        return;
    }
    let hosts = s.with_renderer(|r| r.hosts());
    let mut project = (*s.project).clone();
    if hosts.store(&mut project) > 0 {
        s.project = Arc::new(project);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loopcraft_project::PluginKind;

    fn found(id: &str, instrument: bool) -> Found {
        Found { format: Format::Clap, path: "c:/plugins/maker.clap".into(), id: id.into(), name: id.to_uppercase(), vendor: "Maker".into(), instrument }
    }

    /// The same list for every test: they share the process's.
    fn install() {
        set_installed(vec![found("synth", true), found("verb", false)]);
    }

    #[test]
    fn an_installed_instrument_becomes_a_channel_and_an_effect_a_slot_each_with_a_uid_of_its_own() {
        install();
        let mut s = Session::default();
        let added = s.execute("plugin.addInstalled", &json!({"plugin": 0})).unwrap();
        let channel = &s.project.channels[added["channel"].as_u64().unwrap() as usize];
        assert_eq!((channel.plugin.kind, channel.name.as_str(), channel.plugin.name()), (PluginKind::HostedInstrument, "SYNTH", "SYNTH"));
        let named = json!({"plugin": {"format": "clap", "path": "c:/plugins/maker.clap", "id": "verb"}, "insert": 1});
        let slot = s.execute("plugin.addInstalled", &named).unwrap();
        assert_eq!(slot["slot"], 0);
        assert_eq!(s.project.mixer[1].effects[0].plugin.kind, PluginKind::HostedEffect);
        assert_ne!(added["uid"], slot["uid"]);
        assert!(s.execute("plugin.addInstalled", &json!({"plugin": 9})).is_err());
        assert!(s.execute("plugin.addInstalled", &json!({"plugin": {"format": "vst3", "path": "x", "id": "verb"}})).is_err());
        assert_eq!(s.execute("plugin.installed", &json!({})).unwrap().as_array().unwrap().len(), 2);
        // Undo takes it away again, like any other edit.
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(s.project.mixer[1].effects.is_empty());
    }

    #[test]
    fn a_copied_channel_gets_a_copy_of_its_own() {
        install();
        let mut s = Session::default();
        let added = s.execute("plugin.addInstalled", &json!({"plugin": 0})).unwrap();
        s.execute("channel.clone", &json!({"channel": added["channel"]})).unwrap();
        assert!(s.project.uids_given(), "{:?}", s.project.hosted().map(|h| h.uid).collect::<Vec<_>>());
        assert_eq!(s.project.hosted().count(), 2);
    }
}
