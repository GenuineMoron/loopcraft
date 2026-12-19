//! The settings window (Options ▸ Audio / MIDI / General / Theme settings and Keyboard shortcuts)
//! and the part of the app that follows the preferences: the autosave interval and, through the
//! hosts, the audio devices and MIDI input and output ports.
//!
//! The window owns no settings. Every control sends `options.set`, so a person, an agent and the
//! saved file all go through the same validation; what the engine then holds is applied here once
//! per change (see [`follow`]), whether it came from this window or from a command. Scale,
//! contrast and motion are read from the preferences by the root env each frame, not here: each
//! one not set (`null`) follows the system's own setting, as the framework reads it.

use std::cell::Cell;
use std::collections::BTreeSet;

use craft::audio::ui::meter::{LevelMeter, MeterZones};
use craft::behavior::{Axis, ColumnWidth, DragModifier, DragModifiers, EditEvent, MotionMode};
use craft::keymap::{CommandRef, Trigger};
use craft::menu::shortcuts::{BindingEdit, DialogState, Options, ShortcutsPage};
use craft::theme::Contrast;
use craft::theme::variant::Tone;
use craft::theme_store::ui::{ThemeChip, ThemeChipLook};
use craft::ui::buttons::{Button, ToggleButton};
use craft::ui::choice::{RadioGroup, Segmented, SegmentedLook, Switch, SwitchLook};
use craft::ui::contract::{Bind, Entry, LabelScheme, Pad, Props as _, Scroll, Show as _, ShowContainer as _, Sizing};
use craft::ui::display::{Shade, Text};
use craft::ui::form::{Field, FieldGroup};
use craft::ui::layout::{CellAlign, empty_cell};
use craft::ui::layout_components::{Grid, Row, Stack};
use craft::ui::pickers::{Select, SelectLook};
use craft::ui::runtime::env::{Env, Label, RootEnv, system_text_scale};
use craft::ui::style::{StyleCx, SurfaceKind};
use craft::ui::text::{NumberFace, NumberField};
use egui::Ui;
use loopcraft_engine::prefs::{self, Tab};
use loopcraft_engine::{COMMANDS, Theme};
use serde_json::{Value, json};

use crate::midi::{MidiEvent, MidiInputHost, MidiOutputHost};
use crate::theme as t;
use crate::{AudioSettingsHost, LoopcraftApp, control, scripts};

/// How long the test tone sounds, in seconds.
const TONE: f64 = 0.4;

pub(crate) struct State {
    host: Option<Box<dyn AudioSettingsHost>>,
    /// The preferences revision that has been applied; `None` applies them on the next frame.
    seen: Option<u64>,
    /// The audio settings last handed to the host, and what it opened (or why it could not).
    applied: Option<Value>,
    opened: Option<Result<String, String>>,
    /// Whether the host is currently opening an audio output in the background.
    opening: bool,
    midi: Option<Box<dyn MidiInputHost>>,
    /// The MIDI input ports last handed to the host to open.
    midi_applied: Option<BTreeSet<String>>,
    midi_out: Option<Box<dyn MidiOutputHost>>,
    /// The MIDI output port last handed to the host to open.
    midi_out_applied: Option<String>,
    /// Audio output, audio input, MIDI input and MIDI output names, listed when a device tab opens and on Rescan.
    devices: Option<[Vec<String>; 4]>,
    /// Seconds between recovery copies.
    pub autosave_secs: f64,
    /// The test tone that is sounding: when to end it, and its channel.
    tone: Option<(f64, usize)>,
    /// The Keyboard tab's search, scroll and the cell that is recording.
    shortcuts: DialogState,
    /// The number being scrubbed (keyed by its control) and the value it shows until the scrub
    /// lands; the setting is written once, when it does.
    number_preview: Option<(String, f64)>,
}

impl State {
    pub(crate) fn master_levels(&self) -> Option<[f32; 2]> {
        self.host.as_ref()?.master_levels().filter(|levels| levels.iter().all(|v| v.is_finite() && *v >= 0.0))
    }

    /// Follows the preferences from the next change on; what is saved is not applied (the
    /// snapshot harness and tests look the same on every machine).
    pub fn new() -> Self {
        State {
            host: None,
            seen: Some(prefs::revision()),
            applied: None,
            opened: None,
            opening: false,
            midi: None,
            midi_applied: None,
            midi_out: None,
            midi_out_applied: None,
            devices: None,
            autosave_secs: f64::from(prefs::Prefs::default().autosave_secs),
            tone: None,
            shortcuts: DialogState::default(),
            number_preview: None,
        }
    }

    /// For hosts with a real user: the saved preferences apply from the first frame, audio included.
    pub fn attach(&mut self, host: Box<dyn AudioSettingsHost>) {
        self.host = Some(host);
        self.seen = None;
    }

    /// The MIDI input ports the saved preferences switch on open from the first frame.
    pub fn attach_midi(&mut self, host: Box<dyn MidiInputHost>) {
        self.midi = Some(host);
        self.seen = None;
    }

    /// The MIDI output port the saved preferences name opens from the first frame.
    pub fn attach_midi_output(&mut self, host: Box<dyn MidiOutputHost>) {
        self.midi_out = Some(host);
        self.seen = None;
    }

    pub fn persistent(&self) -> bool {
        self.host.is_some()
    }

    /// How late what is played is heard, as far as the open output says.
    pub fn output_latency(&self) -> Option<crate::Latency> {
        self.host.as_ref().and_then(|host| host.latency())
    }

    /// What arrived on the MIDI inputs since the last frame.
    pub fn midi_events(&mut self) -> Vec<(std::sync::Arc<str>, MidiEvent)> {
        self.midi.as_mut().map(|host| host.poll()).unwrap_or_default()
    }

    /// Sends one message to the MIDI output port, where there is one.
    pub fn midi_send(&mut self, message: &[u8]) {
        if let Some(host) = self.midi_out.as_mut() {
            host.send(message);
        }
    }

    /// Tells the MIDI output where the transport is and what its sync sends.
    pub fn midi_cue(&mut self, cue: loopcraft_midi::sync::Cue) {
        if let Some(host) = self.midi_out.as_mut() {
            host.cue(cue);
        }
    }

    /// Lists the audio and MIDI devices again and reopens them.
    fn rescan(&mut self) {
        (self.devices, self.applied, self.opening, self.midi_applied, self.midi_out_applied, self.seen) = (None, None, false, None, None, None);
    }
}

/// Tone expiry, then once per prefs revision the autosave interval, the MIDI in and out opening
/// and the audio apply.
pub(crate) fn follow(app: &mut LoopcraftApp) {
    if let Some((_, channel)) = app.settings.tone.filter(|(until, _)| app.now >= *until) {
        app.settings.tone = None;
        app.exec("channel.noteOff", json!({"channel": channel, "key": loopcraft_project::ROOT_KEY}));
    }
    if let Some(opened) = app.settings.host.as_mut().and_then(|host| host.poll()) {
        if let Err(e) = &opened {
            // The app runs on, silent, and says why.
            app.status = format!("No audio: {e}");
        }
        app.settings.opening = false;
        app.settings.opened = Some(opened);
    }
    if app.session.view.settings.is_none() {
        // Listed again the next time the window opens: devices come and go.
        app.settings.devices = None;
    }
    let revision = prefs::revision();
    if app.settings.seen == Some(revision) {
        return;
    }
    app.settings.seen = Some(revision);
    let prefs = app.session.prefs();
    app.settings.autosave_secs = f64::from(prefs.autosave_secs);
    if app.settings.midi_applied.as_ref() != Some(&prefs.midi_inputs)
        && let Some(midi) = app.settings.midi.as_mut()
    {
        // A port that is switched on but not connected is no error: it is simply not heard.
        if let Err(e) = midi.open(&prefs.midi_inputs) {
            app.status = format!("MIDI input: {e}");
        }
        app.settings.midi_applied = Some(prefs.midi_inputs.clone());
    }
    if app.settings.midi_out_applied.as_ref() != Some(&prefs.midi_output_port)
        && let Some(midi) = app.settings.midi_out.as_mut()
    {
        if let Err(e) = midi.open(&prefs.midi_output_port) {
            app.status = format!("MIDI output: {e}");
        }
        app.settings.midi_out_applied = Some(prefs.midi_output_port.clone());
    }
    let audio = json!([prefs.output_device, prefs.input_device, prefs.buffer_size, prefs.sample_rate]);
    if app.settings.applied.as_ref() == Some(&audio) {
        return;
    }
    let Some(host) = app.settings.host.as_mut() else { return };
    app.settings.applied = Some(audio);
    match host.start_apply(&prefs) {
        Some(opened) => {
            if let Err(e) = &opened {
                // The app runs on, silent, and says why.
                app.status = format!("No audio: {e}");
            }
            app.settings.opening = false;
            app.settings.opened = Some(opened);
        }
        None => {
            app.settings.opening = true;
            app.settings.opened = None;
        }
    }
}

/// The footer's grid: Reset to defaults at the start, Close at the end.
static FOOT: [ColumnWidth; 2] = [ColumnWidth::fill(1.0), ColumnWidth::Content];

/// The Settings tool window while the view has it open: the tabbed page over a footer pinned to
/// the window's foot (Reset to defaults at the start, Close at the end), so a long page (the
/// Keyboard tab's every command) scrolls inside and never pushes the footer out of reach.
/// It opens first in the workspace's `middle` (production's first place).
pub(crate) fn show(app: &mut LoopcraftApp, ui: &mut Ui, middle: egui::Pos2) {
    if app.session.view.settings.is_none() {
        return;
    }
    let mut open = true;
    let (reset, close) = (Cell::new(false), Cell::new(false));
    let window = crate::widgets::tool_window("settings", "Settings", &mut open).first_place(middle, egui::Align2::CENTER_CENTER).footer(|ui, _| {
        Grid::new(&FOOT).fill_width().cells(CellAlign::Center).show(ui, |ui, _| {
            reset.set(
                reset.get()
                    | (Button::new("Reset to defaults").tooltip("Puts every setting back as it came").automation_key("settings.reset").show(ui).clicks > 0),
            );
            close.set(close.get() | (Button::new("Close").tooltip("Close the settings").automation_key("settings.close").show(ui).clicks > 0));
        });
    });
    let shown = window.show(ui, |ui, _| body(app, ui));
    open &= !app.escaped(ui.ctx(), shown.output.response.id);
    if reset.get() {
        app.exec("options.reset", json!({}));
    }
    if !open || close.get() {
        app.session.view.settings = None;
    }
}

/// The Settings tool-window body: the tabbed preferences page.
///
/// Controls act on what their output reports. A body can run twice in a pass (a measuring run,
/// then the real one), and only the real run senses input, so an action is taken once.
fn body(app: &mut LoopcraftApp, ui: &mut Ui) {
    let Some(tab) = app.session.view.settings else { return };
    // The tabs are a row of equal buttons across the window, the shown one lit, as production's
    // were; each is `settings.tab.<id>`.
    let tabs: Vec<Entry<Tab>> = Tab::ALL.into_iter().map(|tab| Entry::new(tab, caption(tab)).key(tab.id()).description(tab_hint(tab))).collect();
    let pressed = Segmented::new("Settings pages", Bind::given(tab), &tabs)
        .look(SegmentedLook::Buttons)
        .sizing(Sizing::FillWidth)
        .automation_key("settings.tab")
        .show(ui)
        .value()
        .copied();
    // The page sits below its tabs. Separate it from the wells inside it by fill alone,
    // keeping a distinct edge on the panel when high contrast is active.
    let page = if StyleCx::of_env(ui.ctx(), &Env::of(ui)).contrast() == Contrast::High { SurfaceKind::Sunken } else { SurfaceKind::Canvas };
    Stack::new().fill().surface(page).pad(Pad::Regular).label(caption(tab)).show(ui, |ui, _| {
        let current = json!(app.session.prefs());
        // A form page's labels stand in one column at the start, with no colon, and each control fills the rest.
        let form = |ui: &mut Ui, page: &mut dyn FnMut(&mut Ui)| {
            FieldGroup::new(caption(tab)).labels(LabelScheme::Inspector).show(ui, |ui, _| page(ui));
        };
        match tab {
            Tab::Audio => form(ui, &mut |ui| audio_page(app, ui, &current)),
            Tab::Midi => midi_page(app, ui, &current),
            Tab::General => form(ui, &mut |ui| general_page(app, ui, &current)),
            Tab::Keyboard => keyboard_page(app, ui),
            Tab::Theme => theme_page(app, ui),
        }
    });
    // The tab shown is the session's, so a press goes through the command.
    if let Some(other) = pressed.filter(|other| *other != tab) {
        app.exec(&format!("options.{}", other.id()), json!({}));
    }
}

/// The caption of a tab, in [`Tab::ALL`] order.
fn caption(tab: Tab) -> &'static str {
    match tab {
        Tab::Audio => "Audio",
        Tab::Midi => "MIDI",
        Tab::General => "General",
        Tab::Keyboard => "Keyboard",
        Tab::Theme => "Theme",
    }
}

/// What a tab's hint says.
fn tab_hint(tab: Tab) -> &'static str {
    match tab {
        Tab::Audio => "Audio settings",
        Tab::Midi => "MIDI settings",
        Tab::General => "General settings",
        Tab::Keyboard => "Keyboard settings",
        Tab::Theme => "Theme settings",
    }
}

/// The entries of a drop-down, keyed `0..n` so that the rows are `<id>.<n>`.
fn entries(options: &[(String, Value)]) -> Vec<Entry<Value>> {
    options.iter().enumerate().map(|(n, (name, value))| Entry::new(value.clone(), name.clone()).key(n.to_string())).collect()
}

/// Set choices apart from the sunken page. High contrast keeps the field's visible edge,
/// including when the operating system requested it.
fn select_look(ui: &Ui) -> SelectLook {
    if StyleCx::of_env(ui.ctx(), &Env::of(ui)).contrast() == Contrast::High { SelectLook::Field } else { SelectLook::Filled }
}

/// A drop-down that shows which of `options` is `value`; the one picked from it. A device that is
/// saved but not plugged in keeps its name on show.
fn select(ui: &mut Ui, id: &str, caption: &'static str, value: &Value, options: &[(String, Value)], hint: &'static str) -> Option<Value> {
    let entries = entries(options);
    let saved = value.as_str().unwrap_or("?");
    Select::new(caption, Bind::given(value.clone()), &entries)
        .look(select_look(ui))
        .unlisted_label(Label::from(format!("{saved} (not connected)")))
        .tooltip(hint)
        .automation_key(id.to_owned())
        .show(ui)
        .value()
        .cloned()
}

/// A captioned drop-down over the setting `key`: the picked choice is sent as `options.set`.
fn choice_row(
    app: &mut LoopcraftApp,
    ui: &mut Ui,
    id: &str,
    caption: &'static str,
    key: &str,
    current: &Value,
    options: &[(String, Value)],
    hint: &'static str,
) {
    let picked = Field::new(caption).show(ui, |ui, _| select(ui, id, caption, &current[key], options, hint)).inner.flatten();
    if let Some(option) = picked {
        app.exec("options.set", json!({key: option}));
    }
}

/// A lamp names itself even inside a row with several controls, where the field cannot label it.
fn switched(ui: &mut Ui, id: &str, label: impl Into<Label>, on: bool, hint: &'static str) -> bool {
    let switch = Switch::new(Bind::given(on)).look(SwitchLook::FieldLamp).label(label).tooltip(hint).automation_key(id.to_owned());
    switch.show(ui).value().is_some()
}

/// A captioned lamp over the boolean setting `key`.
fn lamp_row(app: &mut LoopcraftApp, ui: &mut Ui, id: &str, caption: &'static str, key: &str, current: &Value, hint: &'static str) {
    let on = current[key] == true;
    if Field::new(caption).show(ui, |ui, _| switched(ui, id, caption, on, hint)).inner.unwrap_or(false) {
        app.exec("options.set", json!({key: !on}));
    }
}

/// A captioned lamp over the setting `key`, which follows the system's own while it is not set
/// (`null`): the lamp shows `on`, what applies, and pressed sets the other. Beside it a second
/// lamp, `<id>.system`, hands the setting back to the system, or keeps what applies as set.
fn follow_row(app: &mut LoopcraftApp, ui: &mut Ui, id: &str, (key, caption): (&str, &'static str), current: &Value, on: bool, hint: &'static str) {
    let follows = current[key].is_null();
    let pressed = Field::new(caption)
        .show(ui, |ui, _| {
            Row::new()
                .show(ui, |ui, _| {
                    let lamp = switched(ui, id, caption, on, hint);
                    let told = format!("{caption} follows the system: as the operating system's own accessibility setting says, and whenever it changes");
                    // A lamp shows no text: its label is its name, which says whose it is.
                    let follow = Switch::new(Bind::given(follows))
                        .look(SwitchLook::FieldLamp)
                        .label(format!("Follow system for {}", caption.to_lowercase()))
                        .tooltip(told)
                        .automation_key(format!("{id}.system"))
                        .show(ui)
                        .value()
                        .is_some();
                    // Its state in words as well as in light.
                    let state = Text::new(if follows { "Follow system: on" } else { "Follow system: off" });
                    let state = if follows { state } else { state.shade(Shade::Muted) };
                    state.show(ui);
                    (lamp, follow)
                })
                .inner
        })
        .inner
        .flatten();
    let Some((lamp, follow)) = pressed else { return };
    if lamp {
        app.exec("options.set", json!({key: !on}));
    }
    if follow {
        app.exec("options.set", json!({key: if follows { json!(on) } else { Value::Null }}));
    }
}

/// A number in a display that is dragged up or down (Shift drags finely, an arrow key steps it):
/// in steps of `unit` between `min` and `max`, half a unit a point of travel. A running scrub
/// shows in `preview`; the value to write comes once, when the scrub or step lands, rounded to
/// `unit` and clamped. A press with no travel proposes nothing, so it writes nothing.
fn readout(
    preview: &mut Option<(String, f64)>,
    ui: &mut Ui,
    id: &str,
    caption: &'static str,
    stored: f64,
    (unit, min, max): (f64, f64, f64),
    show: &dyn Fn(f64) -> String,
    hint: &'static str,
) -> Option<f64> {
    let shown = preview.as_ref().filter(|(at, _)| at == id).map_or(stored, |(_, value)| *value);
    let out = NumberField::new(caption, Bind::given(Some(shown)))
        .face(NumberFace::Readout)
        .scrub_axis(Axis::Y)
        .range(min..=max)
        .step(unit)
        .scrub_step(unit * 0.5)
        .pointer_modifiers(DragModifiers::new(Some(DragModifier::Shift), None))
        .format(show)
        .tooltip(hint)
        .automation_key(id.to_owned())
        .show(ui);
    let events = &out.edit.events;
    if let Some(value) = events.committed().copied().flatten() {
        *preview = None;
        return Some(((value / unit).round() * unit).clamp(min, max));
    }
    if matches!(events.ended(), Some(EditEvent::Cancel { .. })) {
        *preview = None;
    } else if let Some(Some(value)) = events.value() {
        *preview = Some((id.to_owned(), *value));
    }
    None
}

fn numbers(values: &[u32], default: &str, unit: &str) -> Vec<(String, Value)> {
    values.iter().map(|v| (if *v == 0 { default.to_string() } else { format!("{v} {unit}") }, json!(v))).collect()
}

/// The choices of a device drop-down: `none` (what an empty name means), then the devices.
fn devices(none: &str, names: &[String]) -> Vec<(String, Value)> {
    std::iter::once((none.to_string(), json!(""))).chain(names.iter().map(|n| (n.clone(), json!(n)))).collect()
}

/// The device names (audio outputs, audio inputs, MIDI inputs, MIDI outputs), asked of the hosts
/// when a device tab opens and on Rescan.
fn listed(state: &mut State) -> &[Vec<String>; 4] {
    state.devices.get_or_insert_with(|| {
        let [outputs, inputs] = state.host.as_ref().map(|h| [h.outputs(), h.inputs()]).unwrap_or_default();
        let midi = [state.midi.as_ref().map(|m| m.ports()), state.midi_out.as_ref().map(|m| m.ports())].map(Option::unwrap_or_default);
        let [midi_inputs, midi_outputs] = midi;
        [outputs, inputs, midi_inputs, midi_outputs]
    })
}

/// The Rescan button of the device tabs: whether it was pressed.
fn rescan_button(ui: &mut Ui, id: &str) -> bool {
    Button::new("Rescan devices").tooltip("Lists the audio and MIDI devices again and reopens them").automation_key(id.to_owned()).show(ui).clicks > 0
}

/// Lists the devices again, the audio input among them.
fn relist(app: &mut LoopcraftApp) {
    app.settings.rescan();
    app.rec.seen = None;
}

fn audio_page(app: &mut LoopcraftApp, ui: &mut Ui, current: &Value) {
    let listed = listed(&mut app.settings);
    let (outputs, inputs) = (devices("System default", &listed[0]), devices("System default", &listed[1]));
    choice_row(app, ui, "settings.audio.output", "Output device", "output_device", current, &outputs, "The device LoopCraft plays through");
    choice_row(app, ui, "settings.audio.input", "Input device", "input_device", current, &inputs, "The device audio is recorded from");
    let sizes = numbers(&[0, 64, 128, 256, 512, 1024, 2048, 4096], "Device default", "frames");
    choice_row(app, ui, "settings.audio.buffer", "Buffer size", "buffer_size", current, &sizes, "Smaller is more immediate, larger is safer from crackle");
    let rates = numbers(&[0, 44100, 48000, 88200, 96000], "Device default", "Hz");
    choice_row(app, ui, "settings.audio.rate", "Sample rate", "sample_rate", current, &rates, "The rate asked of the device; it may offer only its own");

    opened(app, ui);
    // A version without an audio input (the web) has nothing to record or monitor.
    if app.recorder.is_some() {
        recording_rows(app, ui, current);
    }

    let sounding = app.settings.tone.is_some();
    let (tone, again) = Row::new()
        .fill_width()
        .show(ui, |ui, _| {
            let tone = ToggleButton::new("Test tone", Bind::given(sounding))
                .tooltip("Plays a short note on the selected channel")
                .automation_key("settings.audio.test")
                .show(ui)
                .value()
                .is_some();
            (tone, rescan_button(ui, "settings.audio.rescan"))
        })
        .inner
        .unwrap_or_default();
    if tone && !sounding {
        let channel = app.session.channel;
        if app.exec("channel.noteOn", json!({"channel": channel, "key": loopcraft_project::ROOT_KEY})).is_some() {
            app.settings.tone = Some((app.now + TONE, channel));
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(TONE));
        }
    }
    if again {
        relist(app);
    }
}

/// What is actually open, which is not always what was asked for; under it, the input.
fn opened(app: &LoopcraftApp, ui: &mut Ui) {
    let (text, tone) = match (&app.settings.host, &app.settings.opened) {
        (None, _) => ("This version of LoopCraft plays through the system's own output.\nAudio devices cannot be chosen here.".to_string(), None),
        (_, Some(Ok(opened))) => (opened.clone(), Some(Tone::Good)),
        (_, Some(Err(e))) => (format!("No audio\n{e}"), Some(Tone::Bad)),
        (_, None) if app.settings.opening => ("Opening audio output…".to_string(), None),
        (_, None) => ("The output is not open yet".to_string(), None),
    };
    let input = match (app.rec.input, app.recorder.is_some()) {
        (Some(input), _) if input.latency.rate == 0 => format!("Input: {} ch", input.channels),
        (Some(input), _) => format!("Input: {} ch, {} Hz, about {:.1} ms latency", input.channels, input.latency.rate, input.latency.secs() * 1000.0),
        (None, true) => "Input: none found".to_string(),
        (None, false) => String::new(),
    };
    Stack::new()
        .surface(SurfaceKind::Well)
        .pad(Pad::Control)
        .fill_width()
        .tooltip("The audio output that is open, and the input")
        .automation_key("settings.audio.opened")
        .show(ui, |ui, _| {
            for (n, line) in text.lines().take(3).enumerate() {
                let line = Text::new(line.to_owned());
                // The first line says how it went; the others are plain.
                let line = match (n, tone) {
                    (0, Some(tone)) => line.tone(tone),
                    (0, None) => line.shade(Shade::Muted),
                    _ => line,
                };
                line.show(ui);
            }
            if !input.is_empty() {
                Text::new(input.clone()).show(ui);
            }
        });
}

/// The recording rows of the Audio tab: which input channels a take is made of, the recording
/// offset and the measurement that finds it, and input monitoring with the input's meter.
fn recording_rows(app: &mut LoopcraftApp, ui: &mut Ui, current: &Value) {
    let stereo = current["input_stereo"] == true;
    let first = current["input_channel"].as_u64().unwrap_or(0) as usize;
    // Every channel the device has, and the chosen one though it has not: a saved choice stays on show.
    let count = app.rec.input.map_or(2, |input| usize::from(input.channels)).saturating_sub(usize::from(stereo)).max(first.saturating_add(1));
    let channels: Vec<(String, Value)> =
        (0..count).map(|n| (if stereo { format!("Channels {} + {}", n + 1, n + 2) } else { format!("Channel {}", n + 1) }, json!(n))).collect();
    let hint = "The input channel that is recorded and monitored";
    choice_row(app, ui, "settings.audio.channel", "Input channels", "input_channel", current, &channels, hint);
    let hint = "Record that channel and the next one as a stereo pair";
    lamp_row(app, ui, "settings.audio.stereo", "Stereo pair", "input_stereo", current, hint);
    let hint = "Keep a take of one channel as a mono file; off, as a stereo file with it on both sides";
    lamp_row(app, ui, "settings.audio.monoFiles", "Mono files", "mono_files", current, hint);

    // Listening for the sweep, then looking for it in what was heard (off the thread that draws).
    let (listening, finding) = (app.rec.measuring.is_some(), app.rec.analysis.is_some());
    let busy = listening || finding;
    let stored = current["record_offset_ms"].as_f64().unwrap_or_default();
    let preview = &mut app.settings.number_preview;
    let asked = Field::new("Recording offset")
        .show(ui, |ui, _| {
            Row::new()
                .show(ui, |ui, _| {
                    let hint = "Recording offset: takes are moved this much earlier on top of the latency the devices report. Drag up or down";
                    let range = (0.1, -prefs::MAX_OFFSET_MS, prefs::MAX_OFFSET_MS);
                    let offset = readout(preview, ui, "settings.audio.offset", "Recording offset", stored, range, &|ms| format!("{ms:+.1} ms"), hint);
                    let hint =
                        "Plays a short sweep through the output and listens for it on the input: join them with a cable, or hold the microphone to the speaker";
                    let caption = if busy { "Measuring…" } else { "Measure round trip" };
                    let measure = Button::new(caption).tooltip(hint).automation_key("settings.audio.measure").show(ui).clicks > 0;
                    (offset, measure)
                })
                .inner
        })
        .inner
        .flatten();
    if let Some((offset, measure)) = asked {
        if let Some(ms) = offset {
            app.exec("options.set", json!({"record_offset_ms": ms}));
        }
        if measure && !busy {
            app.measure_round_trip();
        }
    }

    // What the measurement found, and the offer to make the offset of it.
    let reported = crate::recording::reported(app) * 1000.0;
    let offered = match (listening, app.rec.measured.clone()) {
        (true, _) => {
            Text::new("Listening for the sweep…").tone(Tone::Accent).show(ui);
            None
        }
        _ if finding => {
            Text::new("Finding the sweep in what was heard…").tone(Tone::Accent).show(ui);
            None
        }
        (_, Some(Ok(found))) => {
            let found = found * 1000.0;
            let wanted = ((found - reported) * 10.0).round() / 10.0;
            let taken = Row::new()
                .fill_width()
                .show(ui, |ui, _| {
                    Text::new(format!("Round trip {found:.1} ms; {reported:.1} ms of it is reported")).tone(Tone::Good).show(ui);
                    let hint = "Sets the recording offset so that takes are moved earlier by the round trip that was measured";
                    Button::new(format!("Set offset to {wanted:+.1} ms")).tooltip(hint).automation_key("settings.audio.useMeasured").show(ui).clicks > 0
                })
                .inner
                .unwrap_or(false);
            taken.then_some(wanted)
        }
        (_, Some(Err(why))) => {
            Text::new(why).tone(Tone::Bad).show(ui);
            None
        }
        (_, None) => {
            Text::new(format!("Reported round trip: {reported:.1} ms. Measure it to find what is not reported.")).shade(Shade::Muted).show(ui);
            None
        }
    };
    if let Some(wanted) = offered {
        app.exec("options.set", json!({"record_offset_ms": wanted}));
        app.rec.measured = None;
    }

    let name = |i: usize, name: &str| {
        if i == 0 {
            "Master".to_string()
        } else if name.is_empty() {
            format!("Insert {i}")
        } else {
            name.to_string()
        }
    };
    let mut tracks: Vec<(String, Value)> = app.session.project.mixer.iter().enumerate().map(|(i, insert)| (name(i, &insert.name), json!(i))).collect();
    if let Some(gone) = current["monitor_track"].as_u64().filter(|track| *track as usize >= tracks.len()) {
        tracks.push((format!("Insert {gone} (not here: master)"), json!(gone)));
    }
    let monitored = app.session.monitor_input;
    let db = 20.0 * app.rec.level.max(1e-6).log10();
    // The clip latch is the recorder's (`recording::follow_input` sets it); a click on the meter's clip cell clears it.
    let clipped = &mut app.rec.clipped;
    let asked = Field::new("Monitor input")
        .show(ui, |ui, _| {
            Row::new()
                .show(ui, |ui, _| {
                    let hint =
                        "Monitor input: the live input is heard through the mixer track beside this. Use headphones: a microphone near the speakers feeds back";
                    let monitor = switched(ui, "settings.audio.monitor", "Monitor input", monitored, hint);
                    let hint = "The mixer track the monitored input plays through, effects and all";
                    let track = select(ui, "settings.audio.monitorTrack", "Monitor track", &current["monitor_track"], &tracks, hint);
                    LevelMeter::new("Input level", db)
                        .axis(Axis::X)
                        .range(-48.0..=6.0)
                        .zones(MeterZones::new(-10.2, 0.0))
                        .clip_latch(Bind::bound(&mut *clipped))
                        .tooltip("The input's level. The clip light is lit once the input has clipped: turn the input down. Click it to put it out")
                        .automation_key("settings.audio.level")
                        .show(ui);
                    (monitor, track)
                })
                .inner
        })
        .inner
        .flatten();
    if let Some((monitor, track)) = asked {
        if monitor {
            app.exec("options.monitorInput", json!({}));
        }
        if let Some(track) = track {
            app.exec("options.set", json!({"monitor_track": track}));
        }
    }
    // The meter moves while the input is open.
    if app.session.monitor_input || busy || app.capture_wanted {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    }
}

/// The MIDI input ports, each with its on/off light. A port that is switched on but not connected
/// stays listed, so that it can be switched off. Below them, the output port that notes and clock
/// are sent to (Options ▸ Enable MIDI output and Enable MIDI master sync).
fn midi_page(app: &mut LoopcraftApp, ui: &mut Ui, current: &Value) {
    let enabled: BTreeSet<&str> = current["midi_inputs"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let [_, _, connected, outputs] = listed(&mut app.settings).clone();
    let ports: Vec<(&str, bool)> = connected
        .iter()
        .map(|name| (name.as_str(), true))
        .chain(enabled.iter().filter(|name| !connected.iter().any(|c| c == *name)).map(|name| (*name, false)))
        .collect();
    let about = match (&app.settings.midi, ports.is_empty()) {
        (None, _) => "This version of LoopCraft has no MIDI input.",
        (_, true) => "No MIDI input ports found. Connect a keyboard, then rescan.",
        _ => "Input ports: the ones switched on play the selected channel",
    };
    Text::new(about).shade(Shade::Muted).show(ui);
    // The port names share a column. The heading and the velocity controls start together,
    // with the amount beside its curve. In a narrow room the grid stacks the two cells.
    const PORTS: [ColumnWidth; 2] = [ColumnWidth::fill(1.0), ColumnWidth::Content];
    Stack::new().scroll(Scroll::vertical()).fill().automation_key("settings.midi.list").show(ui, |ui, _| {
        if ports.is_empty() {
            return;
        }
        let choices = entries(&curves());
        Grid::new(&PORTS).fill_width().show(ui, |ui, _| {
            empty_cell(ui);
            Text::new("Velocity").shade(Shade::Muted).show(ui);
            for (n, &(name, connected)) in ports.iter().enumerate() {
                let on = enabled.contains(name);
                let velocity = prefs::velocity_of(name);
                let preview = &mut app.settings.number_preview;
                let listen = Row::new()
                    .fill_width()
                    .show(ui, |ui, _| {
                        let listen = switched(ui, &format!("settings.midi.{n}"), name.to_owned(), on, "Listen to this MIDI input port");
                        let caption = if connected { Text::new(name.to_owned()) } else { Text::new(format!("{name} (not connected)")).shade(Shade::Muted) };
                        caption.sizing(Sizing::FillWidth).show(ui);
                        listen
                    })
                    .inner
                    .unwrap_or(false);
                let asked = Row::new()
                    .wrap(true)
                    .show(ui, |ui, _| {
                        let hint =
                            "How hard this keyboard's notes play: Soft makes light touches louder, Hard asks for a firmer strike, Fixed plays every note alike";
                        let curve = Select::new("Velocity curve", Bind::given(json!(velocity.curve)), &choices)
                            .look(select_look(ui))
                            .sizing(Sizing::Content)
                            .tooltip(hint)
                            .automation_key(format!("settings.midi.{n}.curve"))
                            .show(ui)
                            .value()
                            .cloned();
                        let amount = (velocity.curve != prefs::VelocityCurve::Linear)
                            .then(|| {
                                let hint = "How far the curve bends, or the velocity Fixed plays at. Drag up or down";
                                let show = |amount: f64| format!("{:.0}%", amount * 100.0);
                                readout(preview, ui, &format!("settings.midi.{n}.amount"), "Velocity amount", velocity.amount, (0.01, 0.0, 1.0), &show, hint)
                            })
                            .flatten();
                        (curve, amount)
                    })
                    .inner;
                let (curve, amount) = asked.unwrap_or_default();
                if listen {
                    let wanted: Vec<&str> = enabled.iter().copied().filter(|other| *other != name).chain((!on).then_some(name)).collect();
                    app.exec("options.set", json!({"midi_inputs": wanted}));
                }
                if let Some(curve) = curve {
                    app.exec("options.velocity", json!({"port": name, "curve": curve}));
                }
                if let Some(amount) = amount {
                    app.exec("options.velocity", json!({"port": name, "amount": amount}));
                }
            }
        });
    });
    let outputs = devices("No MIDI output", &outputs);
    let (output, again) = Row::new()
        .fill_width()
        .show(ui, |ui, _| {
            let hint = "The MIDI output port: notes and clock go there when Options > Enable MIDI output and Enable MIDI master sync are on";
            let output = select(ui, "settings.midi.output", "MIDI output", &current["midi_output_port"], &outputs, hint);
            (output, rescan_button(ui, "settings.midi.rescan"))
        })
        .inner
        .unwrap_or_default();
    if let Some(port) = output {
        app.exec("options.set", json!({"midi_output_port": port}));
    }
    if again {
        relist(app);
    }
}

fn curves() -> [(String, Value); 4] {
    use prefs::VelocityCurve::*;
    [("Linear", Linear), ("Soft", Soft), ("Hard", Hard), ("Fixed", Fixed)].map(|(name, curve)| (name.to_string(), json!(curve)))
}

/// The engine stores keyboard combinations only. Reject unsupported triggers before a
/// recording can displace the shortcut already assigned to a command.
fn shortcut_text(trigger: &Trigger) -> Result<String, String> {
    let chord = trigger.single_chord().ok_or_else(|| "Choose a keyboard shortcut that uses a single press".to_string())?;
    let pressed = chord.to_egui_shortcut();
    // On macOS the engine spells Command as Ctrl and has no spelling for Control.
    if pressed.modifiers.ctrl {
        return Err("Control is not a shortcut modifier here; use ⌘".to_string());
    }
    Ok(control::format_shortcut(pressed.modifiers, pressed.logical_key))
}

/// Every command with its shortcut, then the user's scripts under Tools > Scripts (the keymap's
/// rows, [`scripts::defs`]). A cell records the next combination pressed; the page reports each
/// edit and the app applies it through `options.shortcut`, which also frees the combination from
/// the command or script that held it.
fn keyboard_page(app: &mut LoopcraftApp, ui: &mut Ui) {
    let options = Options::default().with(|o| {
        o.backspace_clears = true;
        // Tab, Shift+Tab and Escape take the keyboard off the piano roll's grid and the
        // playlist's: no command of either grid can have them, and the page says why.
        o.accept = Some(Box::new(|def, binding| {
            let shortcut = shortcut_text(&binding.trigger)?;
            let id = def.command.id.as_str();
            let playlist_grid = loopcraft_engine::COMMANDS.iter().any(|c| c.id == id && c.scope == loopcraft_engine::PLAYLIST_GRID);
            if !loopcraft_engine::gridkeys::on_grid(id) && !playlist_grid {
                return Ok(());
            }
            match loopcraft_engine::gridkeys::reserved(&shortcut) {
                Some(why) => Err(why.to_string()),
                None => Ok(()),
            }
        }));
    });
    // The page reads the app's keymap while its state is the app's too: the state is lent out for the pass.
    let mut state = std::mem::take(&mut app.settings.shortcuts);
    let out = ShortcutsPage::new(app.keymap()).options(&options).automation_key("settings.keyboard").show(ui, &mut state);
    app.settings.shortcuts = state;
    for edit in out.edits {
        let shortcut = match &edit.to {
            BindingEdit::Set { to, .. } => match shortcut_text(&to.trigger) {
                Ok(keys) => Some(keys),
                Err(why) => {
                    app.notice = why;
                    continue;
                }
            },
            // One shortcut a command: removing it and clearing the command both leave it with none.
            BindingEdit::Remove(_) | BindingEdit::Clear => Some(String::new()),
            BindingEdit::Default => None,
            _ => continue,
        };
        set_shortcut(app, &edit.command, shortcut);
    }
    if out.reset_all {
        app.exec("options.resetShortcuts", json!({}));
    }
}

/// Gives `command` (an engine command, or one of the user's scripts) the shortcut spelled `keys`
/// (`""` for none, `None` for its own: a script has none), and says in the notice what it was
/// taken from. (A combination refused, Tab on a piano roll grid command or a clipboard key for a
/// script, says why in the hint bar.)
fn set_shortcut(app: &mut LoopcraftApp, command: &CommandRef, keys: Option<String>) {
    let mut params = match scripts::named(command) {
        Some(name) => json!({"script": name}),
        None => json!({"command": command.id}),
    };
    if let Some(keys) = &keys {
        params["shortcut"] = json!(keys);
    }
    let Some(out) = app.exec("options.shortcut", params) else { return };
    let label = |id: &Value| COMMANDS.iter().find(|c| Some(c.id) == id.as_str()).map(|c| c.label);
    let commands = out["unbound"].as_array().into_iter().flatten().filter_map(label).map(str::to_string);
    let named = out["unbound_scripts"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|name| format!("the script {name}"));
    let labels: Vec<String> = commands.chain(named).collect();
    let mut said = Vec::new();
    if !labels.is_empty() {
        let keys = keys.unwrap_or_else(|| prefs::shortcut_of(&command.id));
        said.push(format!("{keys} was the shortcut of {}: it has none now", labels.join(", ")));
    }
    // A piano roll grid shortcut can also take a second combination of another grid command (a move's with Ctrl, Backspace, +).
    for shadow in out["shadowed"].as_array().into_iter().flatten() {
        if let (Some(combination), Some(name)) = (shadow["shortcut"].as_str(), label(&shadow["command"])) {
            said.push(format!("on the piano roll grid {combination} no longer runs {name}"));
        }
    }
    if !said.is_empty() {
        app.notice = said.join("; ");
    }
}

fn general_page(app: &mut LoopcraftApp, ui: &mut Ui, current: &Value) {
    // The last follows the system's text size (after the sizes, so that each keeps its row key).
    let system = system_text_scale(ui.ctx()).map_or(1.0, |scale| f64::from(scale).clamp(0.5, 2.5));
    let scales: Vec<(String, Value)> = [0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0]
        .iter()
        .map(|s| (format!("{:.0}%", s * 100.0), json!(s)))
        .chain(std::iter::once((format!("Follow system ({:.0}%)", system * 100.0), Value::Null)))
        .collect();
    let hint = "Interface scale: the size of everything on screen; Follow system takes the operating system's text size";
    choice_row(app, ui, "settings.general.scale", "Interface scale", "ui_scale", current, &scales, hint);
    let every: Vec<(String, Value)> =
        [5u32, 15, 30, 60, 120, 300].iter().map(|s| (if *s < 60 { format!("Every {s} seconds") } else { format!("Every {} min", s / 60) }, json!(s))).collect();
    choice_row(app, ui, "settings.general.autosave", "Recovery copy", "autosave_secs", current, &every, "How often unsaved work is copied for recovery");

    let stored = current["default_tempo"].as_f64().unwrap_or_default();
    let preview = &mut app.settings.number_preview;
    let tempo = Field::new("Tempo of new projects")
        .show(ui, |ui, _| {
            let hint = "Tempo of new projects: drag up or down";
            readout(preview, ui, "settings.general.tempo", "Tempo of new projects", stored, (1.0, 10.0, 522.0), &|tempo| format!("{tempo:.0} BPM"), hint)
        })
        .inner
        .flatten();
    if let Some(tempo) = tempo {
        app.exec("options.set", json!({"default_tempo": tempo}));
    }

    lamp_row(app, ui, "settings.general.typingKeyboard", "Typing keyboard", "typing_keyboard", current, "The computer keyboard plays the selected channel");
    lamp_row(app, ui, "settings.general.metronome", "Metronome", "metronome", current, "A click on every beat while playing");
    let hint = "When LoopCraft starts: open the project you last opened or saved, instead of a new one";
    lamp_row(app, ui, "settings.general.reopen", "Reopen last project", "reopen_last", current, hint);
    let hint = "When LoopCraft starts without a project: show the welcome window (Help > Welcome)";
    lamp_row(app, ui, "settings.general.welcome", "Welcome on start", "show_welcome", current, hint);
    let hint = "A double-click on a pattern opens the piano roll, even when the pattern is only steps (off: those open in the channel rack)";
    lamp_row(app, ui, "settings.general.alwaysPianoRoll", "Always open piano roll", "always_piano_roll", current, hint);
    // Each lamp shows what applies: what is set, else what the system says.
    let applied = t::root_env(&app.session.prefs(), RootEnv::new()).resolved(ui.ctx());
    let hint = "High contrast: stronger lettering and outlines around every control, in the theme you use";
    let high_contrast = applied.contrast == Contrast::High;
    follow_row(app, ui, "settings.general.highContrast", ("high_contrast", "High contrast"), current, high_contrast, hint);
    let hint = "Reduce motion: nothing fades or eases in, lists do not scroll smoothly, and the meters do not fall back slowly";
    let reduce_motion = applied.motion != MotionMode::Full;
    follow_row(app, ui, "settings.general.reduceMotion", ("reduce_motion", "Reduce motion"), current, reduce_motion, hint);
}

/// The three themes as miniatures, each in its own colours; the chosen one is outlined. A pick
/// goes to the preferences, and the root env takes the theme from there.
fn theme_page(app: &mut LoopcraftApp, ui: &mut Ui) {
    const THEMES: [(Theme, &str, &str); 3] = [(Theme::Charcoal, "charcoal", "Charcoal"), (Theme::Dark, "dark", "Dark"), (Theme::Light, "light", "Light")];
    let current = app.session.view.theme;
    let picked = RadioGroup::new("Theme", Bind::given(current))
        .show(ui, |ui, _| {
            Row::new().fill_width().show(ui, |ui, _| {
                for (theme, id, name) in THEMES {
                    // A theme whose file fails to parse has no def and no chip; the others still pick.
                    let Some((def, dark)) = t::def(theme) else { continue };
                    ThemeChip::new(def, dark)
                        .member(theme)
                        .look(ThemeChipLook::Sequencer)
                        .can_favorite(false)
                        .label(name)
                        .tooltip(format!("Use the {name} theme"))
                        .automation_key(format!("settings.theme.{id}"))
                        .show(ui);
                }
            });
        })
        .output
        .value()
        .copied();
    if let Some(theme) = picked.filter(|theme| *theme != current) {
        app.exec("options.set", json!({"theme": theme}));
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::rig::{Rig, sandbox};

    /// The control-channel key press of the shortcut spelled `keys`.
    fn stroke(keys: &str) -> Value {
        let parsed = control::parse_shortcut(keys).unwrap_or_else(|| panic!("{keys} is no shortcut"));
        json!({"key": parsed.logical_key.name(), "ctrl": parsed.modifiers.command, "shift": parsed.modifiers.shift, "alt": parsed.modifiers.alt})
    }

    #[test]
    fn midi_velocity_controls_line_up_across_port_names_and_leave_room_for_the_amount() {
        let dir = sandbox("midi-columns");
        let mut rig = Rig::with(loopcraft_engine::Session::default(), 0.01);
        rig.run("options.set", json!({"midi_inputs": ["Keyboard with a much longer name", "Pads"]}));
        rig.run("options.velocity", json!({"port": "Pads", "curve": "fixed", "amount": 0.75}));
        rig.run("options.midi", json!({}));
        let (first, second) = (rig.rect("settings.midi.0.curve"), rig.rect("settings.midi.1.curve"));
        let amount = rig.rect("settings.midi.1.amount");
        assert!((first.left() - second.left()).abs() < 1.0 && first.bottom() <= second.top(), "{first:?} and {second:?}");
        assert!(second.right() < amount.left() && rig.rect("settings").contains_rect(amount), "{second:?} beside {amount:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_keyboard_tab_lists_every_command_inside_the_window_and_keeps_its_footer_in_reach() {
        let mut rig = Rig::with(loopcraft_engine::Session::default(), 0.01);
        rig.run("options.keyboard", json!({}));
        rig.frames(4);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, rig.size());
        // The list of every command scrolls inside the page: the footer is not pushed off the screen.
        for id in ["settings.reset", "settings.close", "settings.tab.keyboard", "settings.keyboard.search"] {
            assert!(rig.has(id) && screen.contains_rect(rig.rect(id)), "{id} at {:?} in {screen:?}", rig.has(id).then(|| rig.rect(id)));
        }
        let (window, close) = (rig.rect("settings"), rig.rect("settings.close"));
        assert!(window.contains_rect(close), "Close at {close:?} is in the window {window:?}");
        // Close closes.
        rig.click("settings.close");
        assert_eq!(rig.app().session.view.settings, None);
    }

    #[test]
    fn shortcut_edits_do_not_convert_unsupported_gestures_into_single_presses() {
        use craft::keymap::{Button, Chord, Click, Mods};
        let chord = Chord::parse("Cmd+Shift+K").unwrap();
        assert_eq!(shortcut_text(&Trigger::single(chord)).unwrap(), "Ctrl+Shift+K");
        for gesture in [
            Trigger::hold(chord),
            Trigger::double(chord),
            Trigger::click(Click::new(Mods::SHIFT, Button::Primary)),
            Trigger::single(Chord::parse("Ctrl+Cmd+K").unwrap()),
        ] {
            assert!(shortcut_text(&gesture).is_err());
        }
    }

    #[test]
    fn a_shortcut_cell_takes_the_next_combination_without_running_anything() {
        use egui::Key;
        let dir = sandbox("keys");
        // The keys the preferences take are this keyboard's, each by the one name a cell writes, so
        // two spellings that differ are two different keys.
        let names: Vec<&str> = Key::ALL.iter().map(|key| key.name()).collect();
        assert_eq!(prefs::KEYS, names.as_slice());
        for name in prefs::KEYS {
            assert_eq!(Key::from_name(name).map(Key::name), Some(*name));
        }
        // The other names this keyboard knows a key by are read as that key, as it reads them.
        for (alias, key) in prefs::KEY_ALIASES {
            assert_eq!(Key::from_name(alias).map(Key::name), Some(*key), "{alias}");
        }
        let forms = |name: &str| {
            [name.to_lowercase(), name.to_uppercase(), format!("Key{name}"), format!("Digit{name}"), format!("Numpad{name}"), format!("Arrow{name}")]
        };
        for form in prefs::KEYS.iter().flat_map(|name| forms(name)) {
            assert_eq!(prefs::key_named(&form), Key::from_name(&form).map(Key::name), "{form}");
        }
        // What a cell would write is what the commands already say: conflicts are found by spelling.
        for c in COMMANDS.iter().filter(|c| !c.shortcut.is_empty()) {
            let parsed = control::parse_shortcut(c.shortcut).unwrap_or_else(|| panic!("{}: {} is no shortcut", c.id, c.shortcut));
            assert_eq!(control::format_shortcut(parsed.modifiers, parsed.logical_key), c.shortcut, "{}", c.id);
        }

        let mut rig = Rig::with(loopcraft_engine::Session::default(), 0.01);
        let switches = |rig: &Rig| (rig.app().session.typing_keyboard, rig.app().session.metronome);
        let before = switches(&rig);
        let old = prefs::shortcut_of("options.typingKeyboard");
        let label = COMMANDS.iter().find(|c| c.id == "options.typingKeyboard").map(|c| c.label).unwrap_or_default();
        assert!(!old.is_empty() && !label.is_empty());

        // The typing keyboard's combination, pressed into the metronome's cell, moves there, and
        // neither command runs.
        rig.run("options.keyboard", json!({}));
        rig.click("settings.keyboard.cell.options.metronome");
        let press = stroke(&old);
        rig.send("ui.key", press.clone());
        assert_eq!((prefs::shortcut_of("options.metronome"), prefs::shortcut_of("options.typingKeyboard")), (old.clone(), String::new()));
        assert_eq!(switches(&rig), before, "neither command ran");
        let notice = rig.app().notice.clone();
        assert!(notice.contains(&old) && notice.contains(label), "the notice names the shortcut and the command it was taken from: {notice}");

        // From then on the dispatcher follows it, and the metronome's old combination does nothing.
        rig.click("settings.close");
        rig.send("ui.key", press.clone());
        assert_eq!(switches(&rig), (before.0, !before.1));
        let own = COMMANDS.iter().find(|c| c.id == "options.metronome").map(|c| c.shortcut).unwrap_or_default();
        if control::parse_shortcut(own).is_some() {
            rig.send("ui.key", stroke(own));
            assert_eq!(switches(&rig), (before.0, !before.1), "the old combination is no one's");
        }

        // A bare key is a shortcut too, and does not play the typing keyboard on its way in.
        rig.run("options.keyboard", json!({}));
        rig.click("settings.keyboard.cell.transport.panic");
        rig.send("ui.key", json!({"key": "Z"}));
        assert_eq!(prefs::shortcut_of("transport.panic"), "Z");
        assert!(rig.app().held.is_empty() && rig.app().session.with_renderer(|r| r.voice_count()) == 0, "no note was played");

        // The rows of the tab narrowed to the one named `label`.
        let find = |rig: &mut Rig, label: &str| {
            rig.click("settings.keyboard.search");
            rig.send("ui.key", json!({"key": "A", "ctrl": true}));
            rig.text(label);
        };
        let label_of = |id: &str| COMMANDS.iter().find(|c| c.id == id).map(|c| c.label).unwrap_or_default();

        // A piano roll grid command: one of another grid command's second combinations moves to
        // it, and the notice says so; Tab stays the grid's own, so the shortcut stays.
        find(&mut rig, label_of("pianoRoll.addNote"));
        rig.click("settings.keyboard.cell.pianoRoll.addNote");
        rig.send("ui.key", stroke("Ctrl+Alt+Right"));
        assert_eq!(prefs::shortcut_of("pianoRoll.addNote"), "Ctrl+Alt+Right");
        let notice = rig.app().notice.clone();
        assert!(notice.contains("Ctrl+Alt+Right") && notice.contains(label_of("pianoRoll.moveRight")), "{notice}");
        rig.run("options.shortcut", json!({"command": "pianoRoll.addNote"}));
        find(&mut rig, label_of("pianoRoll.deleteNotes"));
        let own = prefs::shortcut_of("pianoRoll.deleteNotes");
        rig.click("settings.keyboard.cell.pianoRoll.deleteNotes");
        rig.key("Tab");
        assert_eq!(prefs::shortcut_of("pianoRoll.deleteNotes"), own, "Tab is refused");

        // A script's cell takes a combination the same way, from the command that had it, and
        // gives it up to a command the same way. A script saved meanwhile has its row once the tab opens.
        rig.run("script.save", json!({"name": "Faster", "text": "transport.tempo {\"bpm\": 150}"}));
        rig.click("settings.close");
        rig.run("options.keyboard", json!({}));
        find(&mut rig, "Faster");
        rig.click(&format!("settings.keyboard.cell.{}", scripts::command("Faster").key()));
        rig.send("ui.key", press.clone());
        assert!(rig.app().status.is_empty(), "{}", rig.app().status);
        assert_eq!((prefs::script_shortcut("Faster"), prefs::shortcut_of("options.metronome")), (old.clone(), String::new()));
        let notice = rig.app().notice.clone();
        assert!(notice.contains(&old) && notice.contains(label_of("options.metronome")), "{notice}");
        assert!(rig.app().session.project.tempo != 150.0, "nothing ran on the way in");
        find(&mut rig, label_of("options.metronome"));
        rig.click("settings.keyboard.cell.options.metronome");
        rig.send("ui.key", press);
        assert!(prefs::script_shortcuts().is_empty() && rig.app().notice.contains("the script Faster"), "{}", rig.app().notice);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// High contrast handed back to the system follows it; taken over again, it keeps what applied
    /// as set. The interface scale's list says it follows the system.
    #[test]
    fn a_setting_handed_back_to_the_system_follows_it_and_taken_over_keeps_what_applied() {
        let dir = sandbox("follow-system");
        let mut rig = Rig::with(loopcraft_engine::Session::default(), 0.01);
        rig.run("options.general", json!({}));
        let tree = rig.tree();
        for (key, caption) in [("settings.general.highContrast", "High contrast"), ("settings.general.reduceMotion", "Reduce motion")] {
            assert!(tree.find_key(key).into_iter().any(|node| tree.name_of(node).is_some_and(|name| name.starts_with(caption))), "{key}");
        }
        assert!(rig.value("settings.general.scale").is_some_and(|shown| shown.contains("Follow system")), "{:?}", rig.value("settings.general.scale"));
        rig.run("options.set", json!({"high_contrast": false}));
        rig.click("settings.general.highContrast.system");
        assert_eq!(prefs::stored().high_contrast, None, "handed back");
        rig.click("settings.general.highContrast.system");
        assert_eq!(prefs::stored().high_contrast, Some(false), "taken over as it stood");
        rig.run("options.set", json!({"high_contrast": null}));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two ports, "Keys" and "Pads"; a port delivers only while it is open.
    #[derive(Clone, Default)]
    struct Ports {
        open: Rc<RefCell<BTreeSet<String>>>,
        sent: Rc<RefCell<Vec<(&'static str, [u8; 3])>>>,
    }

    impl MidiInputHost for Ports {
        fn ports(&self) -> Vec<String> {
            vec!["Keys".into(), "Pads".into()]
        }

        fn open(&mut self, ports: &BTreeSet<String>) -> Result<(), String> {
            *self.open.borrow_mut() = ports.clone();
            if ports.contains("Busy") { Err("Busy: in use".into()) } else { Ok(()) }
        }

        fn poll(&mut self) -> Vec<(std::sync::Arc<str>, MidiEvent)> {
            let open = self.open.borrow();
            self.sent
                .borrow_mut()
                .drain(..)
                .filter(|(port, _)| open.contains(*port))
                .filter_map(|(port, message)| Some((port.into(), MidiEvent::parse(&message)?)))
                .collect()
        }
    }

    #[test]
    fn midi_notes_play_and_record_like_the_typing_keyboard_on_the_ports_switched_on() {
        let dir = sandbox("midi");
        let ports = Ports::default();
        let mut app = LoopcraftApp::new(loopcraft_engine::Session::default());
        app.attach_midi_input(Box::new(ports.clone()));
        let play = |app: &mut LoopcraftApp, port, message| {
            ports.sent.borrow_mut().push((port, message));
            app.midi_input();
        };
        let voices = |app: &LoopcraftApp| app.session.with_renderer(|r| r.voice_count());

        // Nothing is switched on yet. A saved port that is not connected is not an error.
        follow(&mut app);
        play(&mut app, "Keys", [0x90, 60, 100]);
        assert_eq!((voices(&app), ports.open.borrow().len()), (0, 0));
        app.exec("options.set", json!({"midi_inputs": ["Keys", "Unplugged"]}));
        follow(&mut app);
        assert!(app.status.is_empty() && ports.open.borrow().contains("Keys"));

        // The port that is on plays the selected channel; the other is not heard.
        play(&mut app, "Pads", [0x90, 64, 100]);
        assert_eq!(voices(&app), 0);
        play(&mut app, "Keys", [0x90, 60, 100]);
        play(&mut app, "Keys", [0xB0, 1, 64]);
        assert_eq!((voices(&app), app.held.len()), (1, 1));
        play(&mut app, "Keys", [0x80, 60, 0]);
        assert!(app.held.is_empty() && app.session.project.patterns[0].notes.is_empty(), "not recording: nothing written");

        // Record armed and the pattern playing: the note lands in it, as hard as it was struck.
        app.recording = true;
        app.transport = crate::Transport { playing: true, tick: 0.0 };
        play(&mut app, "Keys", [0x91, 62, 64]);
        app.transport.tick = 48.0;
        play(&mut app, "Keys", [0x91, 62, 0]);
        let notes: Vec<_> = app.session.project.patterns[0].notes.values().flatten().cloned().collect();
        assert_eq!(notes.len(), 1);
        assert_eq!((notes[0].key, notes[0].start, notes[0].len, notes[0].vel), (62, 0, 48, 64.0 / 127.0));

        // A port that will not open is a message; switched off, a port falls silent; Rescan opens again.
        app.exec("options.set", json!({"midi_inputs": ["Busy"]}));
        follow(&mut app);
        assert!(app.status.contains("MIDI input: Busy"), "{}", app.status);
        app.exec("options.set", json!({"midi_inputs": []}));
        follow(&mut app);
        play(&mut app, "Keys", [0x90, 65, 100]);
        assert!(app.held.is_empty() && ports.open.borrow().is_empty());
        app.exec("options.set", json!({"midi_inputs": ["Pads"]}));
        follow(&mut app);
        ports.open.borrow_mut().clear();
        app.settings.rescan();
        follow(&mut app);
        assert!(ports.open.borrow().contains("Pads") && listed(&mut app.settings)[2] == ["Keys", "Pads"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_keyboard_plays_like_an_instrument_its_pedal_wheel_and_pressure_and_its_curve() {
        let dir = sandbox("midi-play");
        let ports = Ports::default();
        let mut app = LoopcraftApp::new(loopcraft_engine::Session::default());
        app.attach_midi_input(Box::new(ports.clone()));
        let play = |app: &mut LoopcraftApp, port, message| {
            ports.sent.borrow_mut().push((port, message));
            app.midi_input();
        };
        let voices = |app: &LoopcraftApp| app.session.with_renderer(|r| r.voice_count());
        let notes = |app: &LoopcraftApp| app.session.project.patterns[0].notes.values().flatten().map(|n| (n.key, n.start, n.len, n.vel)).collect::<Vec<_>>();
        app.exec("options.set", json!({"midi_inputs": ["Keys", "Pads"]}));
        app.exec("options.velocity", json!({"port": "Pads", "curve": "fixed", "amount": 1.0}));
        follow(&mut app);
        app.recording = true;
        app.transport = crate::Transport { playing: true, tick: 0.0 };

        // The pedal (on any port) holds a key let go until it lifts, and the note is recorded that long.
        play(&mut app, "Pads", [0x90, 60, 10]);
        play(&mut app, "Keys", [0xB0, 64, 127]);
        app.transport.tick = 24.0;
        play(&mut app, "Pads", [0x80, 60, 0]);
        assert_eq!((voices(&app), app.held.len(), notes(&app).len()), (1, 1, 0), "still sounding");
        // A key struck again under the pedal ends the note it held and starts over; the typing keyboard is held too.
        app.transport.tick = 48.0;
        play(&mut app, "Keys", [0x90, 60, 127]);
        app.play(62, true, None);
        app.play(62, false, None);
        play(&mut app, "Keys", [0x80, 60, 0]);
        assert_eq!(notes(&app), [(60, 0, 48, 1.0)], "fixed at full, as Pads has it, though struck softly");
        assert_eq!(app.held.len(), 2);
        app.transport.tick = 96.0;
        play(&mut app, "Keys", [0xB0, 64, 0]);
        assert!(app.held.is_empty() && app.sustained.is_empty());
        let mut written = notes(&app);
        written.sort_by_key(|n| n.0);
        assert_eq!(written, [(60, 0, 48, 1.0), (60, 48, 48, 1.0), (62, 48, 48, 0.78)], "Keys plays as struck; the typing keyboard leaves it to the engine");
        app.recording = false;

        // The wheel bends the selected channel and lets it go when another is selected; pressure goes to it too.
        let last = |app: &LoopcraftApp| app.session.log().back().map(|line| (line.command.clone(), line.params.clone())).unwrap_or_default();
        play(&mut app, "Keys", [0xE0, 0x7F, 0x7F]);
        assert_eq!((app.bent, last(&app).0.as_str()), (Some((0, 0)), "channel.bend"));
        play(&mut app, "Keys", [0xA0, 60, 127]);
        assert_eq!(last(&app), ("channel.pressure".to_string(), json!({"channel": 0, "key": 60, "amount": 1.0, "drag": "pressure"}).to_string()));
        app.session.channel = 1;
        app.midi_input();
        assert_eq!((app.bent, last(&app)), (None, ("channel.bend".to_string(), json!({"channel": 0, "amount": 0}).to_string())));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_wheel_bends_held_voices_and_the_pedal_holds_them_unless_a_controller_link_takes_them() {
        use loopcraft_project::{PITCH_BEND, TEMPO_RANGE};
        let dir = sandbox("midi-bend");
        let ports = Ports::default();
        let mut app = LoopcraftApp::new(loopcraft_engine::Session::default());
        app.attach_midi_input(Box::new(ports.clone()));
        let play = |app: &mut LoopcraftApp, message| {
            ports.sent.borrow_mut().push(("Keys", message));
            app.midi_input();
        };
        // The pitch of what the renderer plays next, from the rising zero crossings of its left side.
        let hz = |app: &LoopcraftApp| {
            app.session.with_renderer(|r| {
                let mut out = vec![0.0; 44032];
                out.chunks_mut(512).for_each(|block| r.render(block));
                let left: Vec<f32> = out.iter().step_by(2).skip(2205).copied().collect();
                left.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32 * r.sample_rate() / left.len() as f32
            })
        };
        let near = |hz: f32, want: f32| (hz / want - 1.0).abs() < 0.03;
        app.exec("options.set", json!({"midi_inputs": ["Keys"]}));
        follow(&mut app);
        // A plain sine an octave either way of the wheel, selected.
        app.exec("channel.add", json!({"kind": "fm"}));
        let ch = app.session.channel;
        app.exec("channel.param", json!({"param": "amount", "value": 0.0}));
        app.exec("channel.settings", json!({"bend_range": 12}));

        play(&mut app, [0x90, 69, 127]);
        assert!(near(hz(&app), 440.0), "{}", hz(&app));
        play(&mut app, [0xE0, 0x7F, 0x7F]);
        assert!(near(hz(&app), 880.0), "all the way up bends the held voice the range: {}", hz(&app));
        play(&mut app, [0xE0, 0, 0x20]);
        assert!(near(hz(&app), 311.13), "half way down, six semitones: {}", hz(&app));

        // The pedal holds the key let go; lifted, it lets it go.
        play(&mut app, [0xB0, 64, 127]);
        play(&mut app, [0x80, 69, 0]);
        assert_eq!((app.held.len(), app.sustained.as_slice()), (1, &[69][..]));
        play(&mut app, [0xB0, 64, 0]);
        assert!(app.held.is_empty() && app.sustained.is_empty());

        // Linked while the wheel is bent and the pedal down, the wheel moves the tempo and the pedal the
        // channel's volume. Taking over, the wheel lets the bend go and the pedal what it held, recorded that long.
        app.recording = true;
        app.transport = crate::Transport { playing: true, tick: 0.0 };
        play(&mut app, [0x90, 69, 127]);
        play(&mut app, [0xB0, 64, 127]);
        app.transport.tick = 24.0;
        play(&mut app, [0x80, 69, 0]);
        app.exec("controller.link", json!({"target": {"type": "tempo"}, "cc": PITCH_BEND}));
        app.exec("controller.link", json!({"target": {"type": "channel-volume", "channel": ch + 1}, "cc": 64}));
        app.exec("options.midiRemote", json!({"on": true}));
        play(&mut app, [0xE0, 0x7F, 0x7F]);
        assert_eq!((app.session.project.tempo, app.bent), (TEMPO_RANGE.1, None));
        assert!(near(hz(&app), 440.0), "the held voice is back in the middle: {}", hz(&app));
        app.transport.tick = 48.0;
        play(&mut app, [0xB0, 64, 0]);
        assert!(app.session.project.channels[ch].volume == 0.0 && app.pedal.is_empty() && app.held.is_empty() && app.sustained.is_empty());
        let notes: Vec<_> = app.session.project.patterns[0].notes.values().flatten().map(|n| (n.key, n.start, n.len)).collect();
        assert_eq!(notes, [(69, 0, 48)], "held until the pedal came up");
        app.recording = false;
        hz(&app);
        play(&mut app, [0xB0, 64, 127]);
        play(&mut app, [0x90, 60, 127]);
        assert!(near(hz(&app), 261.63), "a new note is not bent: {}", hz(&app));
        play(&mut app, [0x80, 60, 0]);
        assert!(app.session.project.channels[ch].volume == 1.0 && app.pedal.is_empty() && app.held.is_empty(), "the key was let go, not held");

        // In one poll, a knob that a waiting link learns does not take the unlinked pedal and wheel after it.
        app.exec("controller.learn", json!({"target": {"type": "channel-pan", "channel": ch + 1}}));
        ports.sent.borrow_mut().extend([("Keys", [0xB0, 10, 0]), ("Keys", [0xB1, 64, 127]), ("Keys", [0xE1, 0x7F, 0x7F])]);
        app.midi_input();
        assert!(app.session.project.controllers.iter().any(|l| (l.channel, l.cc) == (0, 10)));
        assert_eq!((app.pedal.as_slice(), app.bent), (&[1][..], Some((ch, 1))));

        // The linked pedal and wheel on MIDI channel 1 move their parameters, and leave the unlinked
        // ones on channel 2 holding and bending.
        play(&mut app, [0x90, 62, 127]);
        play(&mut app, [0x80, 62, 0]);
        play(&mut app, [0xB0, 64, 0]);
        play(&mut app, [0xE0, 0, 0x40]);
        assert!(app.session.project.channels[ch].volume == 0.0 && app.session.project.tempo < TEMPO_RANGE.1);
        assert_eq!((app.pedal.as_slice(), app.sustained.as_slice(), app.bent), (&[1][..], &[62][..], Some((ch, 1))));

        // The pedal learns the volume it is linked to, and with multilink on, tweaked, the volume
        // waits for a controller again. In one poll the pedal moves it, a knob relearns it, and the
        // pedal after the knob plays.
        app.exec("controller.learn", json!({"target": {"type": "channel-volume", "channel": ch + 1}}));
        play(&mut app, [0xB0, 64, 127]);
        app.exec("options.multilink", json!({"on": true}));
        app.exec("channel.set", json!({"channel": ch, "volume": 0.5}));
        assert_eq!(app.session.controllers.learning.len(), 1);
        ports.sent.borrow_mut().extend([("Keys", [0xB0, 64, 0]), ("Keys", [0xB0, 11, 127]), ("Keys", [0xB0, 64, 127])]);
        app.midi_input();
        app.exec("options.multilink", json!({"on": false}));
        let linked: Vec<_> = app.session.project.controllers.iter().map(|l| (l.channel, l.cc)).collect();
        assert!(linked.contains(&(0, 11)) && !linked.contains(&(0, 64)), "{linked:?}");
        assert_eq!((app.pedal.as_slice(), app.session.project.channels[ch].volume), (&[1, 0][..], 1.0));
        // One pedal coming up leaves what the other still holds.
        play(&mut app, [0xB1, 64, 0]);
        assert_eq!((app.pedal.as_slice(), app.sustained.as_slice()), (&[0][..], &[62][..]));
        play(&mut app, [0xB0, 64, 0]);
        play(&mut app, [0xE1, 0, 0x40]);
        assert!(app.pedal.is_empty() && app.sustained.is_empty() && app.held.is_empty() && app.bent.is_none());

        // A parameter that waited but has left the project links nothing: the pedal it took still holds.
        let gone = serde_json::from_value(json!({"type": "channel-pan", "channel": 99})).unwrap_or(loopcraft_project::Target::Tempo);
        app.session.controllers.learning.push_back(gone);
        play(&mut app, [0xB2, 64, 127]);
        assert!(app.session.controllers.learning.is_empty() && !app.session.project.controllers.iter().any(|l| l.channel == 2));
        assert_eq!(app.pedal, [2]);
        play(&mut app, [0xB2, 64, 0]);
        // Remote control off, they play again.
        app.exec("options.midiRemote", json!({"on": false}));
        play(&mut app, [0xE0, 0x7F, 0x7F]);
        assert_eq!(app.bent, Some((ch, 0)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A host that notes which output it was asked for; the one called "gone" cannot be opened.
    struct Host(Rc<RefCell<Vec<String>>>);

    impl AudioSettingsHost for Host {
        fn outputs(&self) -> Vec<String> {
            vec!["Speakers".into()]
        }

        fn inputs(&self) -> Vec<String> {
            Vec::new()
        }

        fn apply(&mut self, prefs: &prefs::Prefs) -> Result<String, String> {
            self.0.borrow_mut().push(prefs.output_device.clone());
            if prefs.output_device == "gone" {
                Err("no such device".into())
            } else {
                Ok("Speakers
48000 Hz, 2 ch"
                    .into())
            }
        }
    }

    #[test]
    fn preferences_reach_the_host_once_per_change_and_a_failed_device_is_a_message() {
        let dir = sandbox("prefs");
        let calls = Rc::new(RefCell::new(Vec::new()));
        let mut app = LoopcraftApp::new(loopcraft_engine::Session::default());

        // Without a host nothing saved is applied, but a change still is.
        follow(&mut app);
        app.exec("options.set", json!({"autosave_secs": 60, "theme": "dark"}));
        follow(&mut app);
        assert_eq!((app.settings.autosave_secs, &app.settings.opened), (60.0, &None));

        // A host gets the saved settings on the first frame, then only what changes the audio.
        app = LoopcraftApp::new(loopcraft_engine::Session::default());
        app.attach_audio_settings(Box::new(Host(calls.clone())));
        assert_eq!(app.session.view.theme, Theme::Dark, "the saved theme is back");
        follow(&mut app);
        follow(&mut app);
        app.exec("options.set", json!({"metronome": true}));
        follow(&mut app);
        assert_eq!(
            (calls.borrow().as_slice(), &app.settings.opened),
            (
                &[String::new()][..],
                &Some(Ok("Speakers
48000 Hz, 2 ch"
                    .into()))
            )
        );

        app.exec("options.set", json!({"output_device": "gone"}));
        follow(&mut app);
        assert_eq!(calls.borrow().len(), 2);
        assert!(app.status.contains("No audio: no such device") && matches!(app.settings.opened, Some(Err(_))));

        // The test tone ends by itself.
        app.exec("channel.noteOn", json!({"key": loopcraft_project::ROOT_KEY}));
        app.settings.tone = Some((1.0, 0));
        app.now = 2.0;
        follow(&mut app);
        assert!(app.settings.tone.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn background_audio_open_reports_outcome_without_blocking_sync() {
        struct AsyncHost {
            pending: Rc<RefCell<Option<Result<String, String>>>>,
            starts: Rc<RefCell<usize>>,
        }

        impl AudioSettingsHost for AsyncHost {
            fn outputs(&self) -> Vec<String> {
                vec!["Speakers".into()]
            }

            fn inputs(&self) -> Vec<String> {
                Vec::new()
            }

            fn apply(&mut self, _: &prefs::Prefs) -> Result<String, String> {
                Err("follow must use non-blocking start_apply".into())
            }

            fn start_apply(&mut self, _: &prefs::Prefs) -> Option<Result<String, String>> {
                *self.starts.borrow_mut() += 1;
                None
            }

            fn poll(&mut self) -> Option<Result<String, String>> {
                self.pending.borrow_mut().take()
            }
        }

        let dir = sandbox("async_audio");
        let pending = Rc::new(RefCell::new(None));
        let starts = Rc::new(RefCell::new(0));
        let mut app = LoopcraftApp::new(loopcraft_engine::Session::default());
        app.attach_audio_settings(Box::new(AsyncHost { pending: pending.clone(), starts: starts.clone() }));

        // The first follow starts opening without blocking and leaves `opening` set.
        follow(&mut app);
        assert_eq!((*starts.borrow(), app.settings.opening, &app.settings.opened), (1, true, &None));

        // While the Audio tab is open and the output still opening, following again neither
        // restarts the open nor overwrites its state.
        app.session.view.settings = Some(Tab::Audio);
        follow(&mut app);
        follow(&mut app);
        assert_eq!((*starts.borrow(), app.settings.opening, &app.settings.opened), (1, true, &None));

        // Once the background open finishes, poll delivers the outcome even without a prefs change.
        *pending.borrow_mut() = Some(Ok("Speakers\n48000 Hz, 2 ch".into()));
        follow(&mut app);
        assert!(!app.settings.opening);
        assert_eq!(app.settings.opened, Some(Ok("Speakers\n48000 Hz, 2 ch".into())));

        // A failed background open sets the status message too.
        app.exec("options.set", json!({"output_device": "gone"}));
        follow(&mut app);
        assert_eq!((*starts.borrow(), app.settings.opening, &app.settings.opened), (2, true, &None));
        *pending.borrow_mut() = Some(Err("audio server busy".into()));
        follow(&mut app);
        assert!(!app.settings.opening);
        assert!(app.status.contains("No audio: audio server busy"));
        assert_eq!(app.settings.opened, Some(Err("audio server busy".into())));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
