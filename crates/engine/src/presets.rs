//! Plugin presets: named parameter sets for the built-in instruments and effects. Factory
//! presets are the tables below (original settings, tuned by ear); a preset only names the
//! parameters it changes, so it layers over the plugin's defaults.

use loopcraft_project::{Plugin, PluginKind};
use serde_json::{Value, json};

use crate::commands::{Command, cmd, index, missing, text};
use crate::{Error, Result, Session};

pub const COMMANDS: &[Command] = &[
    cmd("preset.list", "List presets", "", "", "kind? (plugin id; every kind when omitted)", list),
    cmd("preset.apply", "Load preset", "", "", "name, channel? — or — insert?, slot (an effect)", apply),
];

pub struct Preset {
    pub kind: PluginKind,
    pub name: &'static str,
    pub params: &'static [(&'static str, f32)],
}

const fn preset(kind: PluginKind, name: &'static str, params: &'static [(&'static str, f32)]) -> Preset {
    Preset { kind, name, params }
}

use PluginKind as K;

pub const FACTORY: &[Preset] = &[
    preset(
        K::TripleOsc,
        "Saw Bass",
        &[
            ("osc1_wave", 2.0),
            ("osc2_wave", 3.0),
            ("osc2_coarse", -12.0),
            ("osc2_level", 0.6),
            ("cutoff", 0.4),
            ("resonance", 0.3),
            ("decay", 0.25),
            ("sustain", 0.5),
            ("release", 0.08),
        ],
    ),
    preset(
        K::TripleOsc,
        "Sub Bass",
        &[("osc1_wave", 0.0), ("osc2_wave", 1.0), ("osc2_level", 0.2), ("osc2_fine", 0.0), ("cutoff", 0.5), ("sustain", 0.9), ("release", 0.1)],
    ),
    preset(
        K::TripleOsc,
        "Acid Line",
        &[("osc1_wave", 2.0), ("osc2_level", 0.0), ("cutoff", 0.36), ("resonance", 0.85), ("decay", 0.18), ("sustain", 0.2), ("release", 0.05)],
    ),
    preset(
        K::TripleOsc,
        "Square Lead",
        &[
            ("osc1_wave", 3.0),
            ("osc2_wave", 3.0),
            ("osc2_fine", 9.0),
            ("osc2_level", 0.5),
            ("cutoff", 0.75),
            ("resonance", 0.2),
            ("sustain", 0.6),
            ("release", 0.25),
        ],
    ),
    preset(
        K::TripleOsc,
        "Soft Pad",
        &[
            ("osc1_wave", 1.0),
            ("osc2_wave", 2.0),
            ("osc2_fine", 14.0),
            ("osc2_level", 0.35),
            ("osc3_wave", 0.0),
            ("osc3_level", 0.4),
            ("cutoff", 0.55),
            ("attack", 0.6),
            ("sustain", 0.85),
            ("release", 1.4),
        ],
    ),
    preset(
        K::TripleOsc,
        "Organ",
        &[
            ("osc1_wave", 0.0),
            ("osc2_wave", 0.0),
            ("osc2_coarse", 12.0),
            ("osc2_fine", 0.0),
            ("osc2_level", 0.5),
            ("osc3_wave", 0.0),
            ("osc3_coarse", 19.0),
            ("osc3_level", 0.3),
            ("sustain", 1.0),
            ("release", 0.06),
        ],
    ),
    preset(K::Fm, "Bell", &[("ratio", 3.5), ("amount", 3.0), ("attack", 0.002), ("decay", 1.6), ("sustain", 0.0), ("release", 1.2)]),
    preset(K::Fm, "Electric Piano", &[("ratio", 1.0), ("amount", 1.4), ("attack", 0.003), ("decay", 0.9), ("sustain", 0.25), ("release", 0.4)]),
    preset(K::Fm, "Metal Bass", &[("ratio", 0.5), ("amount", 5.5), ("attack", 0.002), ("decay", 0.3), ("sustain", 0.5), ("release", 0.1)]),
    preset(K::Fm, "Glass Pad", &[("ratio", 2.0), ("amount", 1.2), ("attack", 0.5), ("decay", 1.0), ("sustain", 0.8), ("release", 1.5)]),
    preset(K::SuperSaw, "Anthem Lead", &[("detune", 0.45), ("cutoff", 0.85), ("attack", 0.005), ("sustain", 0.8), ("release", 0.3)]),
    preset(K::SuperSaw, "Wide Pad", &[("detune", 0.7), ("cutoff", 0.6), ("attack", 0.5), ("sustain", 0.9), ("release", 1.6)]),
    preset(K::SuperSaw, "Pluck Stab", &[("detune", 0.3), ("cutoff", 0.7), ("attack", 0.002), ("decay", 0.22), ("sustain", 0.0), ("release", 0.2)]),
    preset(K::DrumSynth, "Deep Kick", &[("kind", 0.0), ("tune", -3.0), ("decay", 1.5), ("tone", 0.3)]),
    preset(K::DrumSynth, "Tight Kick", &[("kind", 0.0), ("tune", 2.0), ("decay", 0.5), ("tone", 0.7)]),
    preset(K::DrumSynth, "Snare", &[("kind", 1.0), ("decay", 1.0), ("tone", 0.5)]),
    preset(K::DrumSynth, "Clap", &[("kind", 2.0), ("decay", 1.0), ("tone", 0.5)]),
    preset(K::DrumSynth, "Closed Hat", &[("kind", 3.0), ("decay", 0.8), ("tone", 0.6)]),
    preset(K::DrumSynth, "Open Hat", &[("kind", 4.0), ("decay", 1.2), ("tone", 0.6)]),
    preset(K::DrumSynth, "Low Tom", &[("kind", 5.0), ("tune", -5.0), ("decay", 1.2)]),
    preset(K::Pluck, "Nylon", &[("decay", 0.6), ("damp", 0.55)]),
    preset(K::Pluck, "Steel", &[("decay", 0.85), ("damp", 0.15)]),
    preset(K::Pluck, "Muted", &[("decay", 0.2), ("damp", 0.8)]),
    preset(K::Reverb, "Small Room", &[("size", 0.25), ("damp", 0.6), ("wet", 0.18)]),
    preset(K::Reverb, "Hall", &[("size", 0.75), ("damp", 0.35), ("wet", 0.3)]),
    preset(K::Reverb, "Cathedral", &[("size", 0.97), ("damp", 0.15), ("wet", 0.45)]),
    preset(K::Delay, "Slapback", &[("time", 0.25), ("feedback", 0.1), ("wet", 0.3), ("ping_pong", 0.0)]),
    preset(K::Delay, "Dotted Eighth", &[("time", 0.75), ("feedback", 0.45), ("wet", 0.35), ("ping_pong", 0.0)]),
    preset(K::Delay, "Ping Pong", &[("time", 0.5), ("feedback", 0.55), ("wet", 0.4), ("ping_pong", 1.0)]),
    preset(K::Eq, "Low Cut", &[("low", -12.0)]),
    preset(K::Eq, "Air", &[("high", 6.0)]),
    preset(K::Eq, "Scoop", &[("low", 3.0), ("mid", -5.0), ("mid_freq", 600.0), ("high", 3.0)]),
    preset(K::Compressor, "Glue", &[("threshold", -14.0), ("ratio", 2.0), ("attack", 30.0), ("release", 250.0), ("makeup", 2.0)]),
    preset(K::Compressor, "Punch", &[("threshold", -20.0), ("ratio", 5.0), ("attack", 25.0), ("release", 90.0), ("makeup", 5.0)]),
    preset(K::Compressor, "Squash", &[("threshold", -32.0), ("ratio", 12.0), ("attack", 1.0), ("release", 60.0), ("makeup", 12.0)]),
    preset(K::Filter, "Telephone", &[("mode", 2.0), ("cutoff", 0.62), ("resonance", 0.3)]),
    preset(K::Filter, "Under Water", &[("mode", 0.0), ("cutoff", 0.38), ("resonance", 0.25)]),
    preset(K::Distortion, "Warm", &[("drive", 0.12), ("level", 0.9)]),
    preset(K::Distortion, "Fuzz", &[("drive", 0.8), ("level", 0.55)]),
    preset(K::Limiter, "Loud", &[("gain", 6.0), ("ceiling", -0.3), ("release", 80.0)]),
    preset(K::Chorus, "Shimmer", &[("rate", 0.4), ("depth", 0.7), ("mix", 0.5)]),
    preset(K::Flanger, "Jet", &[("rate", 0.12), ("depth", 0.9), ("feedback", 0.8), ("mix", 0.5)]),
    preset(K::Phaser, "Slow Sweep", &[("rate", 0.15), ("depth", 0.9), ("feedback", 0.6), ("mix", 0.5)]),
    preset(K::Bitcrusher, "Eight Bit", &[("bits", 8.0), ("downsample", 6.0)]),
    preset(K::Tremolo, "Auto Pan", &[("rate", 2.0), ("depth", 0.9), ("pan", 1.0)]),
    preset(K::Widener, "Mono", &[("width", 0.0)]),
];

/// The factory presets of one plugin kind.
pub fn of(kind: PluginKind) -> impl Iterator<Item = &'static Preset> {
    FACTORY.iter().filter(move |p| p.kind == kind)
}

fn list(_: &mut Session, p: &Value) -> Result<Value> {
    let kind = match text(p, "kind") {
        None => None,
        Some(id) => Some(PluginKind::from_id(id).ok_or_else(|| Error::BadParam(format!("unknown plugin kind '{id}'")))?),
    };
    Ok(FACTORY.iter().filter(|pr| kind.is_none_or(|k| k == pr.kind)).map(|pr| json!({"kind": pr.kind.id(), "name": pr.name})).collect())
}

/// Resets the plugin to its defaults (keeping a sampler's sample), then applies the preset.
fn load(plugin: &mut Plugin, name: &str) -> Result<()> {
    let preset = of(plugin.kind).find(|pr| pr.name.eq_ignore_ascii_case(name)).ok_or_else(|| {
        let known: Vec<_> = of(plugin.kind).map(|pr| pr.name).collect();
        Error::NotFound(format!("{} has no preset '{name}' (it has: {})", plugin.kind.label(), known.join(", ")))
    })?;
    let sample = std::mem::take(&mut plugin.sample);
    *plugin = Plugin::new(plugin.kind);
    plugin.sample = sample;
    for (id, value) in preset.params {
        plugin.set_by_id(id, *value);
    }
    Ok(())
}

fn apply(s: &mut Session, p: &Value) -> Result<Value> {
    let name = text(p, "name").ok_or_else(|| Error::BadParam("'name' is required".into()))?;
    if p.get("slot").is_some() {
        let (insert, slot) = (index(p, "insert", s.insert)?, index(p, "slot", 0)?);
        let fx =
            s.edit().mixer.get_mut(insert).ok_or_else(|| missing("mixer track", insert))?.effects.get_mut(slot).ok_or_else(|| missing("effect slot", slot))?;
        load(&mut fx.plugin, name)?;
    } else {
        let channel = index(p, "channel", s.channel)?;
        load(&mut s.edit().channels.get_mut(channel).ok_or_else(|| missing("channel", channel))?.plugin, name)?;
    }
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_factory_preset_names_real_parameters_in_range() {
        for pr in FACTORY {
            assert!(!pr.name.is_empty());
            for (id, value) in pr.params {
                let d = pr.kind.params().iter().find(|d| d.id == *id).unwrap_or_else(|| panic!("{} / {}: no parameter '{id}'", pr.kind.label(), pr.name));
                assert!(*value >= d.min && *value <= d.max, "{} / {}: {id} = {value} is outside {}..{}", pr.kind.label(), pr.name, d.min, d.max);
            }
        }
        let mut seen: Vec<_> = FACTORY.iter().map(|p| (p.kind.id(), p.name)).collect();
        seen.sort_unstable();
        let n = seen.len();
        seen.dedup();
        assert_eq!(seen.len(), n, "preset names are unique per plugin");
    }

    #[test]
    fn presets_apply_to_channels_and_effects() {
        let mut s = Session::default();
        s.execute("preset.apply", &json!({"channel": 0, "name": "open hat"})).unwrap();
        assert_eq!(s.project.channels[0].plugin.get(0), 4.0);
        s.execute("channel.param", &json!({"param": "tune", "value": 9})).unwrap();
        s.execute("preset.apply", &json!({"name": "Snare"})).unwrap();
        assert_eq!(s.project.channels[0].plugin.get(1), 0.0, "a preset starts from the defaults");
        s.execute("mixer.addEffect", &json!({"insert": 2, "kind": "delay"})).unwrap();
        s.execute("preset.apply", &json!({"insert": 2, "slot": 0, "name": "Slapback"})).unwrap();
        assert_eq!(s.project.mixer[2].effects[0].plugin.get(0), 0.25);
        let listed = s.execute("preset.list", &json!({"kind": "fm"})).unwrap();
        assert_eq!(listed.as_array().unwrap().len(), of(PluginKind::Fm).count());
        for bad in [json!({"name": "Hall"}), json!({"insert": 2, "slot": 3, "name": "Slapback"}), json!({}), json!({"channel": 99, "name": "Snare"})] {
            assert!(s.execute("preset.apply", &bad).is_err(), "{bad}");
        }
        assert!(s.execute("preset.list", &json!({"kind": "nope"})).is_err());
    }
}
