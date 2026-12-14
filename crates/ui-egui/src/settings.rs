//! The settings window (Options ▸ Audio / MIDI / General / Theme settings and Keyboard shortcuts)
<<<<<<< HEAD
//! and the part of the app that follows the preferences: the autosave interval and, through the
//! hosts, the audio devices and MIDI input and output ports.
=======
//! and the part of the app that follows the preferences: UI scale, high contrast and reduce motion
//! (each as set, else as the system's own setting says), autosave interval and, through the hosts,
//! the audio devices and MIDI input ports.
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
//!
//! The window owns no settings. Every control sends `options.set`, so a person, an agent and the
//! saved file all go through the same validation; what the engine then holds is applied here once
//! per change (see [`follow`]), whether it came from this window or from a command. Scale,
//! contrast and motion are read from the preferences by the root env each frame, not here.

use std::collections::BTreeSet;

use craft::audio::ui::meter::{LevelMeter, MeterZones};
use craft::behavior::{Axis, DragModifier, DragModifiers, EditEvent};
use craft::menu::shortcuts::{BindingEdit, DialogState, Options, ShortcutsPage};
use craft::theme::variant::Tone;
use craft::theme_store::ui::{ThemeChip, ThemeChipLook};
use craft::ui::buttons::{Button, ToggleButton};
use craft::ui::choice::{RadioGroup, Switch, SwitchLook};
use craft::ui::contract::{Bind, Entry, Pad, Props as _, Scroll, Show as _, ShowContainer as _};
use craft::ui::display::{Shade, Text};
use craft::ui::form::Field;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::patterns::preferences::{PageSpec, PrefValue, PreferencesLayout, PreferencesModel, PreferencesPage, PreferencesState};
use craft::ui::pickers::{Select, SelectLook};
use craft::ui::runtime::env::Label;
use craft::ui::style::SurfaceKind;
use craft::ui::text::{NumberFace, NumberField};
use egui::Ui;
use loopcraft_engine::prefs::{self, Tab};
use loopcraft_engine::{COMMANDS, Theme};
use serde_json::{Value, json};

use crate::midi::{MidiEvent, MidiInputHost, MidiOutputHost};
use crate::theme as t;
<<<<<<< HEAD
use crate::{AudioSettingsHost, LoopcraftApp, control};
=======
use crate::widgets::{self, Icon, LINE, list, text_button};
use crate::{AudioSettingsHost, Bound, LoopcraftApp, SystemSettingsHost, SystemSight, control};
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4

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
    /// Where the system's accessibility settings come from, and what they last said.
    system_host: Option<Box<dyn SystemSettingsHost>>,
    system: SystemSight,
    /// The preferences revision, system settings and (where it carries the text size) window
    /// scale that interface scale, high contrast and reduce motion were last applied from; `None`
    /// applies them before the next frame is drawn.
    sight_seen: Option<(u64, SystemSight, Option<f32>)>,
    /// The window's own scale apart from the text size, where it carries that.
    window_scale: WindowScale,
    /// When (input time, seconds) the workspace began waiting for the system's first answer.
    system_wait: Option<f64>,
    /// The workspace has been drawn: the system's settings no longer hold it back.
    workspace_drawn: bool,
    /// Audio output, audio input, MIDI input and MIDI output names, listed when a device tab opens and on Rescan.
    devices: Option<[Vec<String>; 4]>,
<<<<<<< HEAD
=======
    /// The command or script whose shortcut cell is waiting for a key combination.
    capture: Option<Bound>,
    /// What the Keyboard tab's list is narrowed to.
    search: String,
    /// The user's scripts as the Keyboard tab lists them, and when they were read (see [`scripts`]).
    scripts: Option<(f64, Vec<String>)>,
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
    /// Seconds between recovery copies.
    pub autosave_secs: f64,
    /// The test tone that is sounding: when to end it, and its channel.
    tone: Option<(f64, usize)>,
    /// The tabbed page's state: which tab it shows is written from `view.settings` each pass.
    page: PreferencesState,
    /// The Keyboard tab's search, scroll and the cell that is recording.
    shortcuts: DialogState,
    /// The number being scrubbed (keyed by its control) and the value it shows until the scrub
    /// lands; the setting is written once, when it does.
    number_preview: Option<(String, f64)>,
}

impl State {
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
            system_host: None,
            system: SystemSight::default(),
            sight_seen: Some((prefs::revision(), SystemSight::default(), None)),
            window_scale: WindowScale::default(),
            system_wait: None,
            workspace_drawn: false,
            devices: None,
<<<<<<< HEAD
=======
            capture: None,
            search: String::new(),
            scripts: None,
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
            autosave_secs: f64::from(prefs::Prefs::default().autosave_secs),
            tone: None,
            page: PreferencesState::default(),
            shortcuts: DialogState::default(),
            number_preview: None,
        }
    }

    /// For hosts with a real user: the saved preferences apply from the first frame, audio included.
    pub fn attach(&mut self, host: Box<dyn AudioSettingsHost>) {
        self.host = Some(host);
        (self.seen, self.sight_seen) = (None, None);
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

    /// Interface scale, high contrast and reduce motion follow the system's settings from the
    /// first frame, where the user did not set them.
    pub fn attach_system(&mut self, host: Box<dyn SystemSettingsHost>) {
        self.system_host = Some(host);
        (self.seen, self.sight_seen) = (None, None);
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

<<<<<<< HEAD
/// Tone expiry, then once per prefs revision the autosave interval, the MIDI in and out opening
/// and the audio apply.
pub(crate) fn follow(app: &mut LoopcraftApp) {
=======
/// While a shortcut cell waits, the computer keyboard is its alone: the next combination is
/// bound, Esc backs out, Backspace or Delete leaves the command (or script) without a shortcut.
/// Returns whether a cell was waiting, so that nothing else acts on what was pressed.
pub fn capture(app: &mut LoopcraftApp, ctx: &egui::Context) -> bool {
    use egui::{Event, Key};
    if app.session.view.settings != Some(Tab::Keyboard) {
        // (And the tab reads the scripts afresh when it opens again.)
        (app.settings.capture, app.settings.scripts) = (None, None);
    }
    if app.settings.capture.is_none() {
        return false;
    }
    // A modifier going down on its own is the start of a combination, not one: wait for its key.
    let alone = [Key::ShiftLeft, Key::ShiftRight, Key::ControlLeft, Key::ControlRight, Key::AltLeft, Key::AltRight, Key::SuperLeft, Key::SuperRight];
    let (pressed, clipboard) = ctx.input_mut(|i| {
        let pressed = i.events.iter().find_map(|e| match e {
            // macOS's Control key has no spelling here (Ctrl is its Command key): wait for another.
            Event::Key { key, pressed: true, repeat: false, modifiers, .. } if !alone.contains(key) && (modifiers.command || !modifiers.ctrl) => {
                Some((*key, *modifiers))
            }
            _ => None,
        });
        // The desktop's window system hands its copy, cut and paste combinations (Ctrl+C,
        // Ctrl+Insert, …) over as what they do, the keys pressed lost: there is nothing to bind.
        let clipboard = i.events.iter().any(|e| matches!(e, Event::Copy | Event::Cut | Event::Paste(_)));
        i.events.retain(|e| !matches!(e, Event::Key { .. } | Event::Text(_) | Event::Copy | Event::Cut | Event::Paste(_)));
        (pressed, clipboard)
    });
    if pressed.is_none() && clipboard {
        // The cell keeps waiting for other keys, and nothing is bound or taken from anything.
        app.notice = "The system keeps its copy, cut and paste keys: press other keys (Esc cancels)".into();
        return true;
    }
    let Some((key, modifiers)) = pressed else { return true };
    let Some(target) = app.settings.capture.take() else { return true };
    let keys = match key {
        Key::Escape if !modifiers.any() => return true,
        Key::Backspace | Key::Delete if !modifiers.any() => String::new(),
        _ => control::format_shortcut(modifiers, key),
    };
    // (A combination refused, Tab on a piano roll grid command, says why in the hint bar.)
    let Some(out) = app.exec("options.shortcut", shortcut_params(&target, Some(&keys))) else { return true };
    let label = |id: &Value| COMMANDS.iter().find(|c| Some(c.id) == id.as_str()).map(|c| c.label);
    let commands = out["unbound"].as_array().into_iter().flatten().filter_map(label).map(str::to_string);
    let scripts = out["unbound_scripts"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|name| format!("the script {name}"));
    let labels: Vec<String> = commands.chain(scripts).collect();
    let mut said = Vec::new();
    if !labels.is_empty() {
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
    true
}

/// What `options.shortcut` is given to bind `keys` to `target`; left out, it gets its own back
/// (a script: none).
fn shortcut_params(target: &Bound, keys: Option<&str>) -> Value {
    let mut p = match target {
        Bound::Command(id) => json!({"command": id}),
        Bound::Script(name) => json!({"script": name}),
    };
    if let Some(keys) = keys {
        p["shortcut"] = json!(keys);
    }
    p
}

/// Interface scale, high contrast and reduce motion as they are applied.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sight {
    scale: f64,
    high_contrast: bool,
    reduce_motion: bool,
}

impl Sight {
    /// Each as the user set it in Settings; one left to the system as the system says, else as it
    /// comes (100%, off, off).
    fn of(prefs: &prefs::Prefs, system: SystemSight) -> Sight {
        let text_scale = system.text_scale.filter(|scale| scale.is_finite()).map(|scale| scale.clamp(0.5, 2.5));
        Sight {
            scale: prefs.ui_scale.or(text_scale).unwrap_or(1.0),
            high_contrast: prefs.high_contrast.or(system.high_contrast).unwrap_or(false),
            reduce_motion: prefs.reduce_motion.or(system.reduce_motion).unwrap_or(false),
        }
    }
}

/// Applies interface scale, high contrast and reduce motion as the preferences and the system's
/// settings have them now, when either changed. Called before anything of a frame is drawn, and
/// from [`LoopcraftApp::with_context`] before the first pass, so that what is known then (the
/// saved preferences, a browser's preferences) is how the first frame looks.
///
/// `initial` is for that call alone, before the host has measured the window for any pass: the
/// zoom is set outright, so the first input is measured at it. (Set the usual way, the first pass
/// would rescale the bounds of a pass before it, and there is none.) Otherwise a new zoom takes
/// from the next pass, and the answer is whether one was set: what is drawn in this pass is laid
/// out at the old one.
///
/// This is the one place the system's settings are asked for: the whole frame (the Settings
/// window included) is drawn from what they said as it began.
pub(crate) fn follow(app: &mut LoopcraftApp, ctx: &egui::Context, initial: bool) -> bool {
    if let Some(system) = app.settings.system_host.as_mut().and_then(|host| host.poll()) {
        app.settings.system = system;
    }
    apply_sight(app, ctx, initial)
}

/// The longest the workspace waits for the system's first answer before it is drawn without it,
/// in seconds: a reader that stalls must not hide it.
const FIRST_ANSWER_SECS: f64 = 1.0;

/// The workspace is not to be drawn in this pass, and a frame to draw it in is asked for. Until it
/// is first drawn: while the system's first answer is on its way (see [`awaiting_system`]), and
/// when that answer has just `rescaled` the interface, which takes from the next pass (this one was
/// measured for the old zoom). After, the scale is applied by discarding the pass ([`apply_sight`]).
pub(crate) fn hold_workspace(app: &mut LoopcraftApp, ctx: &egui::Context, rescaled: bool) -> bool {
    if app.settings.workspace_drawn {
        return false;
    }
    if awaiting_system(app, ctx) {
        return true;
    }
    if rescaled {
        ctx.request_repaint();
        return true;
    }
    app.settings.workspace_drawn = true;
    false
}

/// The system's first answer is on its way (see [`SystemSettingsHost::waiting`]), and has been for
/// less than [`FIRST_ANSWER_SECS`]. A frame is asked for when the wait is up; the answer wakes one
/// itself.
fn awaiting_system(app: &mut LoopcraftApp, ctx: &egui::Context) -> bool {
    if !app.settings.system_host.as_ref().is_some_and(|host| host.waiting()) {
        return false;
    }
    let now = ctx.input(|input| input.time);
    let left = *app.settings.system_wait.get_or_insert(now) + FIRST_ANSWER_SECS - now;
    if left <= 0.0 {
        return false;
    }
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
    true
}

/// [`follow`] without asking the system again: what the preferences changed to since.
fn apply_sight(app: &mut LoopcraftApp, ctx: &egui::Context, initial: bool) -> bool {
    let system = app.settings.system;
    // Where the window's scale carries the text size, it is part of what the zoom answers to.
    let native = ctx.native_pixels_per_point().filter(|_| system.text_scale_in_window);
    let now = (prefs::revision(), system, native);
    // (A window scale that may be a new base is looked at again until it settles.)
    if app.settings.sight_seen == Some(now) && app.settings.window_scale.candidate.is_none() {
        return false;
    }
    app.settings.sight_seen = Some(now);
    let prefs = app.session.prefs();
    let sight = Sight::of(&prefs, system);
    let reading = system.text_scale.filter(|scale| scale.is_finite() && *scale > 0.0).filter(|_| system.text_scale_in_window);
    let zoom = match reading {
        // The window is already scaled by the text size it carries: the zoom is the rest, so the
        // text size counts once and a scale set in Settings is the size seen, whichever of the
        // window and the settings hears of a change first.
        Some(reading) => {
            let time = ctx.input(|input| input.time);
            let carried = text_in_window(native, reading, time, &mut app.settings.window_scale);
            if let Some((_, since)) = app.settings.window_scale.candidate {
                // Settled without waiting for input.
                ctx.request_repaint_after(std::time::Duration::from_secs_f64((since + SETTLE_SECS - time).max(0.0)));
            }
            let target = if prefs.ui_scale.is_some() { sight.scale } else { carried.clamp(0.5, 2.5) };
            (target / carried) as f32
        }
        None => sight.scale as f32,
    };
    let rescaled = zoom != ctx.zoom_factor();
    if initial {
        ctx.options_mut(|options| options.zoom_factor = zoom);
    } else if rescaled {
        ctx.set_zoom_factor(zoom);
        // What this pass would draw is at the old zoom (and, when the window's scale just changed
        // under it, at a size nobody chose): it is drawn again at the new one before it is shown.
        ctx.request_discard("interface scale");
    }
    if (sight.high_contrast, sight.reduce_motion) != (t::high_contrast(), !t::eases()) {
        t::set_sight(sight.high_contrast, sight.reduce_motion);
        t::install(ctx);
        ctx.request_repaint();
    }
    rescaled && !initial
}

/// How long the window's scale may disagree with the settings before the disagreement is taken
/// for a new scale apart from text, in seconds: well past the time a settings reader takes to hear
/// of a change of the text size (the desktop app's reads every 3 s).
const SETTLE_SECS: f64 = 10.0;

/// The window's own scale apart from the text size, where it carries that (see
/// [`text_in_window`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct WindowScale {
    /// What it was when the window's scale and the settings last agreed.
    base: Option<f64>,
    /// Another whole base the window's scale has looked like, and since when (input time,
    /// seconds) it has looked like that one.
    candidate: Option<(f64, f64)>,
}

/// The text size the window's own scale carries this frame, where the window system puts it
/// there: `reading` is what the system's settings say, `native` the window's scale and `now` the
/// input time. The two hear of a change apart (the window from the window system at once, the
/// settings from a reader that polls), so the window's scale is what is drawn at: what it has over
/// its scale apart from text. That base is a whole number on these desktops, learnt when the two
/// agree. While they disagree it is kept, even where the window's scale is a whole other multiple
/// of the reading (the text size doubled, the reader not told yet), until the disagreement has
/// lasted [`SETTLE_SECS`]: then it is the display's scale that changed.
fn text_in_window(native: Option<f32>, reading: f64, now: f64, scale: &mut WindowScale) -> f64 {
    let Some(native) = native.map(f64::from).filter(|native| native.is_finite() && *native > 0.0) else {
        scale.candidate = None;
        return reading;
    };
    let whole = native / reading;
    let integral = whole.round() >= 1.0 && (whole - whole.round()).abs() < 0.02;
    match scale.base {
        Some(base) if (whole - base).abs() < 0.02 => {
            scale.candidate = None;
            reading
        }
        Some(base) if !integral => {
            scale.candidate = None;
            native / base
        }
        Some(base) => {
            let candidate = whole.round();
            // Timed from when this base first showed: another one starts the wait again.
            let since = match scale.candidate {
                Some((seen, since)) if seen == candidate => since,
                _ => now,
            };
            scale.candidate = Some((candidate, since));
            if now - since >= SETTLE_SECS {
                *scale = WindowScale { base: Some(candidate), candidate: None };
                reading
            } else {
                native / base
            }
        }
        None if integral => {
            scale.base = Some(whole.round());
            reading
        }
        None => reading,
    }
}

/// Applies the preferences when they have changed (interface scale, high contrast and reduce
/// motion through [`follow`]), and ends a test tone that has run its time.
fn sync(app: &mut LoopcraftApp, ctx: &egui::Context) {
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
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
<<<<<<< HEAD
    if app.session.view.settings.is_none() {
        // Listed again the next time the window opens: devices come and go.
        app.settings.devices = None;
    }
=======
    apply_sight(app, ctx, false);
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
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

/// The Settings tool-window body: the tabbed preferences page and the Reset/Close footer.
///
/// Controls act on what their output reports. A body can run twice in a pass (a measuring run,
/// then the real one), and only the real run senses input, so an action is taken once.
pub(crate) fn body(app: &mut LoopcraftApp, ui: &mut Ui) {
    let Some(tab) = app.session.view.settings else { return };
    // The page binds its state while the pages borrow the app: it is lent out for the pass.
    let mut state = std::mem::take(&mut app.settings.page);
    state.selected = tab.id().to_string();
    let _ = PreferencesPage::new(Bind::bound(&mut state)).layout(PreferencesLayout::Tabs).automation_key("settings").show(ui, &mut Pages(&mut *app));
    // A tab press lands in the bound state; the tab shown is the session's, so it goes through the command.
    let pressed = Tab::ALL.into_iter().find(|other| *other != tab && other.id() == state.selected);
    app.settings.page = state;
    if let Some(other) = pressed {
        app.exec(&format!("options.{}", other.id()), json!({}));
    }

    let (reset, close) = Row::new()
        .fill_width()
        .show(ui, |ui, _| {
            let reset = Button::new("Reset to defaults").tooltip("Puts every setting back as it came").automation_key("settings.reset").show(ui).clicks > 0;
            let close = Button::new("Close").tooltip("Close the settings").automation_key("settings.close").show(ui).clicks > 0;
            (reset, close)
        })
        .inner
        .unwrap_or_default();
    if reset {
        app.exec("options.reset", json!({}));
    }
    if close {
        app.session.view.settings = None;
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

/// The five pages over the app: each is drawn by the app, and each control sends its command.
struct Pages<'a>(&'a mut LoopcraftApp);

impl PreferencesModel for Pages<'_> {
    fn pages(&self) -> Vec<PageSpec<'_>> {
        Tab::ALL.into_iter().map(|tab| PageSpec::custom(tab.id(), caption(tab))).collect()
    }

    /// Every row is the app's own: nothing reaches the page's rows.
    fn set(&mut self, _: &str, _: PrefValue) {}

    fn custom_row(&mut self, _: &mut Ui, _: &str) -> bool {
        false
    }

    /// The edits go to the engine as commands; the page keeps no draft, so nothing changes in it.
    fn custom_page(&mut self, ui: &mut Ui, page: &str) -> bool {
        let Some(tab) = Tab::ALL.into_iter().find(|tab| tab.id() == page) else { return false };
        let current = json!(self.0.session.prefs());
        match tab {
            Tab::Audio => audio_page(self.0, ui, &current),
            Tab::Midi => midi_page(self.0, ui, &current),
            Tab::General => general_page(self.0, ui, &current),
            Tab::Keyboard => keyboard_page(self.0, ui),
            Tab::Theme => theme_page(self.0, ui),
        }
        false
    }

    /// Reset to defaults is the footer's, over every page at once.
    fn reset_page(&mut self, _: &str) {}
}

/// The entries of a drop-down, keyed `0..n` so that the rows are `<id>.<n>`.
fn entries(options: &[(String, Value)]) -> Vec<Entry<Value>> {
    options.iter().enumerate().map(|(n, (name, value))| Entry::new(value.clone(), name.clone()).key(n.to_string())).collect()
}

/// A drop-down that shows which of `options` is `value`; the one picked from it. A device that is
/// saved but not plugged in keeps its name on show.
fn select(ui: &mut Ui, id: &str, caption: &'static str, value: &Value, options: &[(String, Value)], hint: &'static str) -> Option<Value> {
    let entries = entries(options);
    let saved = value.as_str().unwrap_or("?");
    Select::new(caption, Bind::given(value.clone()), &entries)
        .look(SelectLook::Field)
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

<<<<<<< HEAD
/// A lamp switch showing `on`; whether it was pressed this pass.
fn switched(ui: &mut Ui, id: &str, label: Option<&'static str>, on: bool, hint: &'static str) -> bool {
    let switch = Switch::new(Bind::given(on)).look(SwitchLook::Lamp).tooltip(hint).automation_key(id.to_owned());
    let switch = match label {
        Some(label) => switch.label(label),
        None => switch,
    };
    switch.show(ui).value().is_some()
=======
/// A drop-down that shows which of `options` is `value`; the one picked from it.
fn pick(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, value: &Value, options: &[(String, Value)], hint: &str) -> Option<Value> {
    let resp = widgets::hit(app, ui, id, rect, Sense::click(), hint);
    let p = ui.painter();
    widgets::button_face(p, rect, &resp, t::BUTTON(), false);
    // A device that is saved but not plugged in keeps its name on show.
    let shown = options.iter().find(|o| &o.1 == value).map_or_else(|| format!("{} (not connected)", value.as_str().unwrap_or("?")), |o| o.0.clone());
    widgets::label(p, Rect::from_min_max(rect.min + vec2(8.0, 0.0), rect.max - vec2(20.0, 0.0)), &shown, 12.0, t::TEXT());
    // Told as what it is, with the choice it shows.
    widgets::access(app, ui, resp.id, |node| {
        node.set_role(egui::accesskit::Role::ComboBox);
        node.set_value(shown.as_str());
    });
    let tip = rect.right_center() - vec2(12.0, -2.5);
    p.add(egui::Shape::convex_polygon(vec![tip - vec2(4.0, 5.0), tip + vec2(4.0, -5.0), tip], t::TEXT_DIM(), egui::Stroke::NONE));
    let mut picked = None;
    egui::Popup::menu(&resp).show(|ui| {
        for (n, (name, option)) in options.iter().enumerate() {
            let item = widgets::menu_row(ui, widgets::MenuRow::new(name.as_str()).mark(widgets::Mark::Radio(option == value)), Sense::click());
            app.register(&format!("{id}.{n}"), item.rect);
            app.focus.entry(&item, name, crate::focus::Menu::Item);
            if item.clicked() {
                picked = Some(option.clone());
                ui.close();
            }
        }
    });
    picked
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
}

/// A captioned lamp over the boolean setting `key`.
fn lamp_row(app: &mut LoopcraftApp, ui: &mut Ui, id: &str, caption: &'static str, key: &str, current: &Value, hint: &'static str) {
    let on = current[key] == true;
    if Field::new(caption).show(ui, |ui, _| switched(ui, id, None, on, hint)).inner.unwrap_or(false) {
        app.exec("options.set", json!({key: !on}));
    }
}

<<<<<<< HEAD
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
        .format(|value| show(value))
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
=======
/// An on/off light over the setting `key` that can also follow the system's own (null): it shows
/// `on`, what applies; pressed, it sets the other. Beside it a second light, `<id>.system`, hands
/// the setting back to the system, or takes it over as it stands.
fn system_toggle(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, (key, name): (&str, &str), current: &Value, on: bool, hint: &str) {
    let lamp = Rect::from_min_size(rect.min, vec2(rect.height(), rect.height()));
    if widgets::led(app, ui, id, lamp, on, hint).clicked() {
        app.exec("options.set", json!({key: !on}));
    }
    let follows = current[key].is_null();
    let lamp = lamp.translate(vec2(56.0, 0.0));
    let hint = format!("{name} follows the system: as the operating system's own accessibility setting says, and whenever it changes");
    let resp = widgets::led(app, ui, &format!("{id}.system"), lamp, follows, &hint);
    // Told whose it is: every such light is "Follow system" on screen.
    widgets::access(app, ui, resp.id, |node| node.set_label(format!("Follow system for {}", name.to_lowercase())));
    if resp.clicked() {
        app.exec("options.set", json!({key: if follows { json!(on) } else { Value::Null }}));
    }
    // Its state in words as well as in light.
    let (state, colour) = if follows { ("Follow system: on", t::TEXT()) } else { ("Follow system: off", t::TEXT_DIM()) };
    widgets::label(ui.painter(), Rect::from_min_max(pos2(lamp.right() + 6.0, rect.top()), rect.max), state, 12.0, colour);
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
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
    let (stereo, first, mono) = (current["input_stereo"] == true, current["input_channel"].as_u64().unwrap_or(0) as usize, current["mono_files"] == true);
    // Every channel the device has, and the chosen one though it has not: a saved choice stays on show.
    let count = app.rec.input.map_or(2, |input| usize::from(input.channels)).saturating_sub(usize::from(stereo)).max(first + 1);
    let channels: Vec<(String, Value)> =
        (0..count).map(|n| (if stereo { format!("Channels {} + {}", n + 1, n + 2) } else { format!("Channel {}", n + 1) }, json!(n))).collect();
    let picked = Field::new("Input channels")
        .show(ui, |ui, _| {
            Row::new()
                .show(ui, |ui, _| {
                    let channel = select(
                        ui,
                        "settings.audio.channel",
                        "Input channel",
                        &current["input_channel"],
                        &channels,
                        "The input channel that is recorded and monitored",
                    );
                    let pair = switched(ui, "settings.audio.stereo", Some("Stereo pair"), stereo, "Record that channel and the next one as a stereo pair");
                    let hint = "Keep a take of one channel as a mono file; off, as a stereo file with it on both sides";
                    let files = switched(ui, "settings.audio.monoFiles", Some("Mono files"), mono, hint);
                    (channel, pair, files)
                })
                .inner
        })
        .inner
        .flatten();
    if let Some((channel, pair, files)) = picked {
        if let Some(channel) = channel {
            app.exec("options.set", json!({"input_channel": channel}));
        }
        if pair {
            app.exec("options.set", json!({"input_stereo": !stereo}));
        }
        if files {
            app.exec("options.set", json!({"mono_files": !mono}));
        }
    }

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
                    let monitor = switched(ui, "settings.audio.monitor", None, monitored, hint);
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
    if !ports.is_empty() {
        Text::new("Velocity").shade(Shade::Muted).show(ui);
    }
    Stack::new().scroll(Scroll::vertical()).fill().automation_key("settings.midi.list").show(ui, |ui, _| {
        for (n, &(name, connected)) in ports.iter().enumerate() {
            let on = enabled.contains(name);
            let velocity = prefs::velocity_of(name);
            let preview = &mut app.settings.number_preview;
            let asked = Row::new()
                .fill_width()
                .show(ui, |ui, _| {
                    let listen = switched(ui, &format!("settings.midi.{n}"), None, on, "Listen to this MIDI input port");
                    let caption = if connected { Text::new(name.to_owned()) } else { Text::new(format!("{name} (not connected)")).shade(Shade::Muted) };
                    caption.show(ui);
                    // How hard its notes play: a curve, and how far it bends (or the one velocity of Fixed).
                    let hint =
                        "How hard this keyboard's notes play: Soft makes light touches louder, Hard asks for a firmer strike, Fixed plays every note alike";
                    let curve = select(ui, &format!("settings.midi.{n}.curve"), "Velocity curve", &json!(velocity.curve), &curves(), hint);
                    let amount = (velocity.curve != prefs::VelocityCurve::Linear)
                        .then(|| {
                            let hint = "How far the curve bends, or the velocity Fixed plays at. Drag up or down";
                            let show = |amount: f64| format!("{:.0}%", amount * 100.0);
                            readout(preview, ui, &format!("settings.midi.{n}.amount"), "Velocity amount", velocity.amount, (0.01, 0.0, 1.0), &show, hint)
                        })
                        .flatten();
                    (listen, curve, amount)
                })
                .inner;
            let Some((listen, curve, amount)) = asked else { continue };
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

<<<<<<< HEAD
/// Every command with its shortcut. A cell records the next combination pressed; the page reports
/// each edit and the app applies it through `options.shortcut`, which also frees the combination
/// from the command that held it.
fn keyboard_page(app: &mut LoopcraftApp, ui: &mut Ui) {
    let options = Options::default().with(|o| o.backspace_clears = true);
    // The page reads the app's keymap while its state is the app's too: the state is lent out for the pass.
    let mut state = std::mem::take(&mut app.settings.shortcuts);
    let out = ShortcutsPage::new(app.keymap()).options(&options).automation_key("settings.keyboard").show(ui, &mut state);
    app.settings.shortcuts = state;
    for edit in out.edits {
        let shortcut = match &edit.to {
            BindingEdit::Set { to, .. } => {
                let pressed = to.trigger.chord.to_egui_shortcut();
                // macOS's Control key has no spelling here (Ctrl is its Command key): it binds nothing.
                if pressed.modifiers.ctrl && !pressed.modifiers.command {
                    app.notice = "Control is not a shortcut modifier here; use ⌘".to_string();
                    continue;
                }
                Some(control::format_shortcut(pressed.modifiers, pressed.logical_key))
            }
            // One shortcut a command: removing it and clearing the command both leave it with none.
            BindingEdit::Remove(_) | BindingEdit::Clear => Some(String::new()),
            BindingEdit::Default => None,
            _ => continue,
        };
        set_shortcut(app, &edit.command.id, shortcut);
    }
    if out.reset_all {
        app.exec("options.resetShortcuts", json!({}));
    }
}

/// Gives `command` the shortcut spelled `keys` (`""` for none, `None` for its own), and says in
/// the notice which commands it was taken from.
fn set_shortcut(app: &mut LoopcraftApp, command: &str, keys: Option<String>) {
    let params = match &keys {
        Some(keys) => json!({"command": command, "shortcut": keys}),
        None => json!({"command": command}),
    };
    let taken = app.exec("options.shortcut", params).map(|out| out["unbound"].clone());
    let labels: Vec<&str> =
        taken.iter().filter_map(Value::as_array).flatten().filter_map(|id| COMMANDS.iter().find(|c| Some(c.id) == id.as_str())).map(|c| c.label).collect();
    if !labels.is_empty() {
        let keys = keys.unwrap_or_else(|| prefs::shortcut_of(command));
        app.notice = format!("{keys} was the shortcut of {}: it has none now", labels.join(", "));
    }
}

fn general_page(app: &mut LoopcraftApp, ui: &mut Ui, current: &Value) {
    let scales: Vec<(String, Value)> = [0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0].iter().map(|s| (format!("{:.0}%", s * 100.0), json!(s))).collect();
    choice_row(app, ui, "settings.general.scale", "Interface scale", "ui_scale", current, &scales, "The size of everything on screen");
=======
/// Where the user's scripts are found, as the Keyboard tab shows it.
const SCRIPTS_PLACE: &str = "Tools > Scripts";
/// While the Keyboard tab is open, the most often it reads the scripts folder again, in seconds.
const SCRIPTS_EVERY: f64 = 1.0;

/// A line of the Keyboard tab: a command or one of the user's scripts, by its place in
/// [`COMMANDS`] or among the scripts listed. What it shows is made only for the lines in sight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Command(usize),
    Script(usize),
}

/// Every command, then the user's scripts (`names`), as the search has them.
fn rows(query: &str, names: &[String]) -> Vec<Row> {
    let has = |text: &str| query.is_empty() || text.as_bytes().windows(query.len()).any(|part| part.eq_ignore_ascii_case(query.as_bytes()));
    let commands = COMMANDS.iter().enumerate().filter(|(_, c)| has(c.label) || has(c.menu) || has(c.id)).map(|(n, _)| Row::Command(n));
    let every = has(SCRIPTS_PLACE);
    let scripts = names.iter().enumerate().filter(|(_, name)| every || has(name)).map(|(n, _)| Row::Script(n));
    commands.chain(scripts).collect()
}

/// What a line in sight shows and does.
struct Line<'a> {
    target: Bound,
    label: &'a str,
    /// Where it is found: its menu, or a command's id when it has none.
    place: std::borrow::Cow<'a, str>,
    /// What it is bound to now, and when nobody changed it.
    keys: String,
    own: &'static str,
    /// Its shortcut cell and its reset button. A script's name may hold dots, so what a control
    /// does comes before the name: `settings.keyboard.scripts.key.<name>`, `….reset.<name>`.
    cell: String,
    reset: String,
}

fn line(row: Row, names: &[String]) -> Option<Line<'_>> {
    Some(match row {
        Row::Command(n) => {
            let c = COMMANDS.get(n)?;
            Line {
                target: Bound::Command(c.id),
                label: c.label,
                // Commands without a menu item are told apart by their id.
                place: if c.menu.is_empty() { c.id.into() } else { c.menu.replace('/', " > ").into() },
                keys: prefs::shortcut_of(c.id),
                own: c.shortcut,
                cell: format!("settings.keyboard.{}", c.id),
                reset: format!("settings.keyboard.{}.reset", c.id),
            }
        }
        Row::Script(n) => {
            let name = names.get(n)?;
            Line {
                target: Bound::Script(name.clone()),
                label: name,
                place: SCRIPTS_PLACE.into(),
                keys: prefs::script_shortcut(name),
                own: "",
                // (No command's id starts with `scripts.`.)
                cell: format!("settings.keyboard.scripts.key.{name}"),
                reset: format!("settings.keyboard.scripts.reset.{name}"),
            }
        }
    })
}

/// The user's scripts as the Keyboard tab lists them, and when they were read: read as the tab
/// opens, and again at most every [`SCRIPTS_EVERY`] seconds while it is open.
fn scripts(app: &mut LoopcraftApp) -> (f64, Vec<String>) {
    match app.settings.scripts.take() {
        Some((at, names)) if (0.0..SCRIPTS_EVERY).contains(&(app.now - at)) => (at, names),
        _ => (app.now, all_scripts()),
    }
}

/// Every one of the user's scripts, however many (the menu lists so many; a key may be bound to
/// any), in the order the menu lists them. A folder that cannot be read through gives the menu's.
fn all_scripts() -> Vec<String> {
    let Some(all) = loopcraft_engine::scripts::all_names() else { return loopcraft_engine::scripts::names() };
    let mut names: Vec<String> = all.into_iter().collect();
    names.sort_by_key(|name| name.to_lowercase());
    names
}

/// Every command and every script of the user's with its shortcut. Clicking a shortcut makes it
/// wait for the next combination pressed (see [`capture`]).
fn keyboard(app: &mut LoopcraftApp, ui: &mut Ui, area: Rect) {
    let (head, rest) = area.split_top_bottom_at_y(area.top() + 24.0);
    let (field, all) = head.split_left_right_at_x(head.right() - 96.0);
    let edit = ui.put(field, egui::TextEdit::singleline(&mut app.settings.search).hint_text("Search commands and scripts").desired_width(field.width()));
    app.register("settings.keyboard.search", edit.rect);
    let hint = "Every command gets its own shortcut back, and your scripts none";
    if text_button(app, ui, "settings.keyboard.resetAll", all.with_min_x(all.left() + 6.0), "Reset all", false, hint) {
        app.exec("options.resetShortcuts", json!({}));
    }
    let (read, names) = scripts(app);
    let found = rows(app.settings.search.trim(), &names);
    list(app, ui, "settings.keyboard.list", rest.with_min_y(rest.top() + 6.0), found.len(), |app, ui, n, row| {
        let Some(c) = found.get(n).and_then(|found| line(*found, &names)) else { return };
        let p = ui.painter();
        let (text, right) = row.shrink2(vec2(0.0, 1.0)).split_left_right_at_x(row.right() - 142.0);
        let (name, path) = text.split_left_right_at_fraction(0.46);
        widgets::label(p, name.with_min_x(name.left() + 4.0).with_max_x(name.right() - 6.0), c.label, 12.0, t::TEXT());
        widgets::label(p, path.with_max_x(path.right() - 6.0), &c.place, 11.0, t::TEXT_DIM());

        let (cell, reset) = right.split_left_right_at_x(right.right() - 34.0);
        let keys = &c.keys;
        let waiting = app.settings.capture.as_ref() == Some(&c.target);
        let hint = "Click, then press the new keys. Esc cancels, Delete clears";
        let resp = widgets::hit(app, ui, &c.cell, cell, Sense::click(), hint);
        let (shown, color) = match (waiting, control::parse_shortcut(keys)) {
            (true, _) => ("Press the keys…", t::ACCENT()),
            (_, Some(_)) => (keys.as_str(), t::TEXT()),
            // Set from outside with a key this keyboard does not know.
            (_, None) => (keys.as_str(), t::RECORD()),
        };
        widgets::lcd(p, cell, shown, 11.5, color, Align2::CENTER_CENTER);
        // Told by what it binds, not by the hint every cell shares.
        widgets::access(app, ui, resp.id, |node| {
            node.set_label(format!("Shortcut of {}", c.label));
            node.set_description(hint);
            node.set_value(if waiting || !keys.is_empty() { shown } else { "None" });
        });
        if resp.clicked() {
            app.settings.capture = (!waiting).then(|| c.target.clone());
        }
        let reset = Rect::from_center_size(reset.center(), vec2(22.0, 20.0));
        let (hint, told) = match c.target {
            Bound::Command(_) => ("Back to this command's own shortcut", "Reset the shortcut of"),
            Bound::Script(_) => ("Leave this script without a shortcut", "Clear the shortcut of"),
        };
        if *keys != c.own {
            let resp = widgets::icon_button(app, ui, &c.reset, reset, Icon::Undo, false, t::TEXT(), hint);
            widgets::access(app, ui, resp.id, |node| node.set_label(format!("{told} {}", c.label)));
            if resp.clicked() {
                app.exec("options.shortcut", shortcut_params(&c.target, None));
            }
        }
    });
    app.settings.scripts = Some((read, names));
}

fn general(app: &mut LoopcraftApp, ui: &Ui, rows: &mut Rows, current: &Value) {
    // The last follows the system's text scale (after the sizes, so that each keeps its id: .7 is 200%).
    let system = Sight::of(&prefs::Prefs::default(), app.settings.system).scale;
    let scales: Vec<(String, Value)> = [0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0]
        .iter()
        .map(|s| (format!("{:.0}%", s * 100.0), json!(s)))
        .chain(std::iter::once((format!("Follow system ({:.0}%)", system * 100.0), Value::Null)))
        .collect();
    let hint = "Interface scale: the size of everything on screen; Follow system takes the operating system's text size";
    choice(app, ui, "settings.general.scale", rows.next(ui, "Interface scale"), "ui_scale", current, &scales, hint);
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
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
    let hint = "When LoopCraft starts without a project: show the welcome window (Help ▸ Welcome)";
<<<<<<< HEAD
    lamp_row(app, ui, "settings.general.welcome", "Welcome on start", "show_welcome", current, hint);
    let hint = "High contrast: stronger lettering and outlines around every control, in the theme you use";
    lamp_row(app, ui, "settings.general.highContrast", "High contrast", "high_contrast", current, hint);
    let hint = "Reduce motion: nothing fades or eases in, lists do not scroll smoothly, and the meters do not fall back slowly";
    lamp_row(app, ui, "settings.general.reduceMotion", "Reduce motion", "reduce_motion", current, hint);
=======
    toggle(app, ui, "settings.general.welcome", rows.next(ui, "Welcome on start"), "show_welcome", current, hint);
    let hint = "A double-click on a pattern opens the piano roll, even when the pattern is only steps (off: those open in the channel rack)";
    toggle(app, ui, "settings.general.alwaysPianoRoll", rows.next(ui, "Always open piano roll"), "always_piano_roll", current, hint);
    let hint = "High contrast: stronger lettering and outlines around every control, in the theme you use";
    let (high_contrast, reduce_motion) = (t::high_contrast(), !t::eases());
    let setting = ("high_contrast", "High contrast");
    system_toggle(app, ui, "settings.general.highContrast", rows.next(ui, setting.1), setting, current, high_contrast, hint);
    let hint = "Reduce motion: nothing fades or eases in, lists do not scroll smoothly, and the meters do not fall back slowly";
    let setting = ("reduce_motion", "Reduce motion");
    system_toggle(app, ui, "settings.general.reduceMotion", rows.next(ui, setting.1), setting, current, reduce_motion, hint);
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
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
<<<<<<< HEAD
    use crate::rig::{Rig, sandbox};
=======
    use crate::rig::sandbox;

    /// One frame of the keyboards in which `key` goes down and comes up again (else pressed once
    /// more it would be a repeat, which a shortcut cell does not take).
    fn press(app: &mut LoopcraftApp, ctx: &egui::Context, key: Key, modifiers: Modifiers) {
        let stroke = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
        frame(app, ctx, vec![Event::ModifiersChanged(modifiers), stroke(true), stroke(false)]);
    }

    /// One frame of the keyboards with `events`.
    fn frame(app: &mut LoopcraftApp, ctx: &egui::Context, events: Vec<Event>) {
        ctx.begin_pass(egui::RawInput { events, ..Default::default() });
        app.keyboards(ctx);
        // No renderer to hand the font atlas to.
        ctx.end_pass().textures_delta.clear();
    }
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4

    /// Lets go of `key`: pressed again, it is a new press, not a repeat.
    fn release(ctx: &egui::Context, key: Key) {
        let events = vec![Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE }];
        ctx.begin_pass(egui::RawInput { events, ..Default::default() });
        ctx.end_pass().textures_delta.clear();
    }

    #[test]
    fn a_shortcut_cell_takes_the_next_combination_without_running_anything() {
        let dir = sandbox("keys");
<<<<<<< HEAD
=======
        let ctx = egui::Context::default();
        let mut app = LoopcraftApp::new(loopcraft_engine::Session::default());
        let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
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
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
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
<<<<<<< HEAD
        rig.run("options.keyboard", json!({}));
        rig.click("settings.keyboard.cell.options.metronome");
        let parsed = control::parse_shortcut(&old).unwrap_or_else(|| panic!("{old} is no shortcut"));
        let press = json!({"key": parsed.logical_key.name(), "ctrl": parsed.modifiers.command, "shift": parsed.modifiers.shift, "alt": parsed.modifiers.alt});
        rig.send("ui.key", press.clone());
        assert_eq!((prefs::shortcut_of("options.metronome"), prefs::shortcut_of("options.typingKeyboard")), (old.clone(), String::new()));
        assert_eq!(switches(&rig), before, "neither command ran");
        let notice = rig.app().notice.clone();
        assert!(notice.contains(&old) && notice.contains(label), "the notice names the shortcut and the command it was taken from: {notice}");

        // From then on the dispatcher follows it, and the metronome's old combination does nothing.
        rig.click("settings.close");
        rig.send("ui.key", press);
        assert_eq!(switches(&rig), (before.0, !before.1));
        let own = COMMANDS.iter().find(|c| c.id == "options.metronome").map(|c| c.shortcut).unwrap_or_default();
        if let Some(own) = control::parse_shortcut(own) {
            rig.send("ui.key", json!({"key": own.logical_key.name(), "ctrl": own.modifiers.command, "shift": own.modifiers.shift, "alt": own.modifiers.alt}));
            assert_eq!(switches(&rig), (before.0, !before.1), "the old combination is no one's");
        }

        // A bare key is a shortcut too, and does not play the typing keyboard on its way in.
        rig.run("options.keyboard", json!({}));
        rig.click("settings.keyboard.cell.transport.panic");
        rig.send("ui.key", json!({"key": "Z"}));
        assert_eq!(prefs::shortcut_of("transport.panic"), "Z");
        assert!(rig.app().held.is_empty() && rig.app().session.with_renderer(|r| r.voice_count()) == 0, "no note was played");
=======
        app.exec("options.keyboard", json!({}));
        app.settings.capture = Some(Bound::Command("options.metronome"));
        press(&mut app, &ctx, Key::T, ctrl);
        assert_eq!((prefs::shortcut_of("options.metronome"), prefs::shortcut_of("options.typingKeyboard")), ("Ctrl+T".into(), String::new()));
        assert!(app.settings.capture.is_none() && app.session.typing_keyboard && !app.session.metronome);
        assert!(app.notice.contains("Ctrl+T was the shortcut of Typing keyboard"), "{}", app.notice);
        // From then on the dispatcher follows it, and the old combination does nothing.
        press(&mut app, &ctx, Key::T, ctrl);
        assert!(app.session.typing_keyboard && app.session.metronome);
        press(&mut app, &ctx, Key::M, ctrl);
        assert!(app.session.metronome);

        // A bare key is a shortcut too, and does not play the typing keyboard on its way in.
        let panic = || Some(Bound::Command("transport.panic"));
        app.settings.capture = panic();
        press(&mut app, &ctx, Key::Z, Modifiers::NONE);
        assert_eq!(prefs::shortcut_of("transport.panic"), "Z");
        assert!(app.held.is_empty() && app.session.with_renderer(|r| r.voice_count()) == 0);

        // Esc backs out; Backspace and Delete leave the command without a shortcut.
        app.settings.capture = panic();
        press(&mut app, &ctx, Key::Escape, Modifiers::NONE);
        assert_eq!((app.settings.capture.clone(), prefs::shortcut_of("transport.panic")), (None, "Z".into()));
        for key in [Key::Backspace, Key::Delete] {
            app.exec("options.shortcut", json!({"command": "transport.panic"}));
            app.settings.capture = panic();
            press(&mut app, &ctx, key, Modifiers::NONE);
            assert_eq!((app.settings.capture.clone(), prefs::shortcut_of("transport.panic")), (None, String::new()));
        }

        // A piano roll grid command: one of another's second combinations moves to it, and the notice says so;
        // Tab is refused there and the shortcut stays; Backspace clears it, as for every command.
        app.settings.capture = Some(Bound::Command("pianoRoll.addNote"));
        press(&mut app, &ctx, Key::ArrowRight, ctrl | Modifiers::ALT);
        assert_eq!(prefs::shortcut_of("pianoRoll.addNote"), "Ctrl+Alt+Right");
        assert!(app.notice.contains("Ctrl+Alt+Right no longer runs Move notes right"), "{}", app.notice);
        // (Backspace and Delete are still held from above.)
        release(&ctx, Key::Backspace);
        release(&ctx, Key::Delete);
        app.settings.capture = Some(Bound::Command("pianoRoll.addNote"));
        press(&mut app, &ctx, Key::Backspace, Modifiers::NONE);
        assert_eq!(prefs::shortcut_of("pianoRoll.addNote"), "");
        app.exec("options.shortcut", json!({"command": "pianoRoll.addNote"}));
        app.settings.capture = Some(Bound::Command("pianoRoll.deleteNotes"));
        press(&mut app, &ctx, Key::Tab, Modifiers::NONE);
        assert!(prefs::shortcut_of("pianoRoll.deleteNotes") == "Delete" && app.status.contains("Tab"), "{}", app.status);
        app.settings.capture = Some(Bound::Command("pianoRoll.deleteNotes"));
        press(&mut app, &ctx, Key::Delete, Modifiers::NONE);
        assert_eq!(prefs::shortcut_of("pianoRoll.deleteNotes"), "", "{:?}", app.settings.capture);
        app.exec("options.shortcut", json!({"command": "pianoRoll.deleteNotes"}));

        // A script's cell takes a combination the same way, from the command that had it, and
        // gives it up to a command the same way.
        let saved = app.exec("script.save", json!({"name": "Faster", "text": "transport.tempo {\"bpm\": 150}"}));
        assert!(saved.is_some(), "{}", app.status);
        app.settings.capture = Some(Bound::Script("Faster".into()));
        press(&mut app, &ctx, Key::T, ctrl);
        assert!(app.status.is_empty(), "{}", app.status);
        assert_eq!((prefs::script_shortcuts().get("Faster").cloned(), prefs::shortcut_of("options.metronome")), (Some("Ctrl+T".into()), String::new()));
        assert!(app.notice.contains("Ctrl+T was the shortcut of Metronome"), "{}", app.notice);
        assert!(app.session.metronome && app.session.project.tempo != 150.0, "nothing ran on the way in");
        app.settings.capture = Some(Bound::Command("options.metronome"));
        press(&mut app, &ctx, Key::T, ctrl);
        assert!(prefs::script_shortcuts().is_empty() && app.notice.contains("the script Faster"), "{}", app.notice);
        app.exec("options.shortcut", json!({"script": "Faster", "shortcut": "Ctrl+Shift+Y"}));
        // The Keyboard tab lists it; its reset leaves it without one.
        let names = ["Faster".to_string(), "Slower".to_string()];
        assert_eq!(rows("faster", &names), [Row::Script(0)]);
        let found = line(Row::Script(0), &names).unwrap();
        assert_eq!(
            (found.cell.as_str(), found.reset.as_str(), found.keys.as_str(), &*found.place),
            ("settings.keyboard.scripts.key.Faster", "settings.keyboard.scripts.reset.Faster", "Ctrl+Shift+Y", "Tools > Scripts")
        );
        assert_eq!(rows("Tools > Scripts", &names).iter().filter(|row| matches!(row, Row::Script(_))).count(), 2);
        app.exec("options.shortcut", shortcut_params(&Bound::Script("Faster".into()), None));
        assert!(prefs::script_shortcuts().is_empty());

        // As a desktop keyboard sends a combination: each modifier goes down as a key of its own,
        // frames before the key. The cell waits for the key.
        let held = |key, modifiers| vec![Event::ModifiersChanged(modifiers), Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }];
        app.settings.capture = Some(Bound::Script("Faster".into()));
        frame(&mut app, &ctx, held(Key::ControlLeft, ctrl));
        frame(&mut app, &ctx, held(Key::ShiftLeft, ctrl | Modifiers::SHIFT));
        assert!(app.settings.capture.is_some() && prefs::script_shortcuts().is_empty(), "still waiting");
        frame(&mut app, &ctx, held(Key::Y, ctrl | Modifiers::SHIFT));
        assert_eq!((app.settings.capture.clone(), prefs::script_shortcut("Faster")), (None, "Ctrl+Shift+Y".into()));
        // Ctrl+C (or Ctrl+Insert, …) comes from that keyboard as the system's copy, its keys lost:
        // in a script's cell or a command's, the cell says so and keeps waiting, and nothing is
        // bound or taken from Edit ▸ Copy.
        for (row, keys) in [(Bound::Script("Faster".into()), "Ctrl+Shift+Y"), (Bound::Command("options.metronome"), "Ctrl+T")] {
            for clip in [Event::Copy, Event::Cut, Event::Paste("text".into())] {
                app.settings.capture = Some(row.clone());
                frame(&mut app, &ctx, vec![Event::ModifiersChanged(ctrl), clip]);
                assert!(app.settings.capture == Some(row.clone()) && app.notice.contains("copy, cut and paste"), "{}", app.notice);
                let now = match &row {
                    Bound::Script(name) => prefs::script_shortcut(name),
                    Bound::Command(id) => prefs::shortcut_of(id),
                };
                assert_eq!(now, keys);
                let clipboard = ["edit.copy", "edit.cut", "edit.paste"].map(prefs::shortcut_of);
                assert_eq!(clipboard, ["Ctrl+C", "Ctrl+X", "Ctrl+V"].map(String::from));
            }
            press(&mut app, &ctx, Key::Escape, Modifiers::NONE);
            assert!(app.settings.capture.is_none());
        }
        app.exec("options.shortcut", shortcut_params(&Bound::Script("Faster".into()), None));

        // Closing the window ends the wait: the keys are the app's again.
        app.settings.capture = Some(Bound::Command("file.new"));
        app.session.view.settings = None;
        press(&mut app, &ctx, Key::T, ctrl);
        assert!(app.settings.capture.is_none() && !app.session.metronome && prefs::shortcut_of("file.new") == "Ctrl+N");
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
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
        let ctx = egui::Context::default();
        let ports = Ports::default();
        let mut app = LoopcraftApp::new(loopcraft_engine::Session::default()).with_midi_input(Box::new(ports.clone()));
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
        sync(&mut app, &ctx);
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
    fn scale_contrast_and_motion_follow_the_system_unless_set_in_settings() {
        /// Answers what the test last put in, once.
        struct System(Rc<RefCell<Option<SystemSight>>>);
        impl SystemSettingsHost for System {
            fn poll(&mut self) -> Option<SystemSight> {
                self.0.borrow_mut().take()
            }
        }
        let dir = sandbox("system");
        let ctx = egui::Context::default();
        let says = Rc::new(RefCell::new(None));
        let tell = |sight: SystemSight| *says.borrow_mut() = Some(sight);
        // (The zoom takes from the next pass on.)
        let applied = |ctx: &egui::Context| {
            ctx.begin_pass(egui::RawInput::default());
            ctx.end_pass().textures_delta.clear();
            (ctx.zoom_factor(), t::high_contrast(), !t::eases())
        };
        let all = |scale| SystemSight { high_contrast: Some(true), text_scale: Some(scale), reduce_motion: Some(true), text_scale_in_window: false };

        // Out of the box each follows the system, from the first frame.
        tell(all(1.5));
        let mut app = LoopcraftApp::new(loopcraft_engine::Session::default()).with_system_settings(Box::new(System(says.clone())));
        follow(&mut app, &ctx, false);
        assert_eq!(applied(&ctx), (1.5, true, true));
        // And when the system changes; what it does not report is as it comes.
        tell(SystemSight { high_contrast: Some(false), text_scale: Some(1.25), reduce_motion: None, text_scale_in_window: false });
        follow(&mut app, &ctx, false);
        assert_eq!(applied(&ctx), (1.25, false, false));
        // A text scale out of range is brought into it; one that is no number is none.
        tell(all(9.0));
        follow(&mut app, &ctx, false);
        assert_eq!(applied(&ctx), (2.5, true, true));
        tell(SystemSight { text_scale: Some(f64::NAN), ..SystemSight::default() });
        follow(&mut app, &ctx, false);
        assert_eq!(applied(&ctx), (1.0, false, false));

        // What is set in Settings wins, whatever the system says later.
        app.exec("options.set", json!({"ui_scale": 1.1, "high_contrast": false, "reduce_motion": false}));
        tell(all(2.0));
        follow(&mut app, &ctx, false);
        assert_eq!(applied(&ctx), (1.1, false, false));
        app.exec("options.set", json!({"high_contrast": true}));
        tell(SystemSight::default());
        follow(&mut app, &ctx, false);
        assert_eq!(applied(&ctx), (1.1, true, false));
        // Handed back, each follows the system again.
        tell(all(2.0));
        app.exec("options.set", json!({"ui_scale": null, "high_contrast": null, "reduce_motion": null}));
        follow(&mut app, &ctx, false);
        assert_eq!(applied(&ctx), (2.0, true, true));

        // Without a host, the saved settings and the system are left alone (tests and snapshots
        // look the same on every machine).
        t::set_sight(false, false);
        let mut bare = LoopcraftApp::new(loopcraft_engine::Session::default());
        let ctx = egui::Context::default();
        follow(&mut bare, &ctx, false);
        assert_eq!(applied(&ctx), (1.0, false, false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn where_the_window_carries_the_text_size_it_counts_once_and_a_set_scale_holds_through_a_change() {
        /// Answers what the test last put in, once.
        struct System(Rc<RefCell<Option<SystemSight>>>);
        impl SystemSettingsHost for System {
            fn poll(&mut self) -> Option<SystemSight> {
                self.0.borrow_mut().take()
            }
        }
        let dir = sandbox("window-scale");
        let ctx = egui::Context::default();
        let says = Rc::new(RefCell::new(None));
        let tell = |scale| *says.borrow_mut() = Some(SystemSight { text_scale: Some(scale), text_scale_in_window: true, ..SystemSight::default() });
        let mut app = LoopcraftApp::new(loopcraft_engine::Session::default()).with_system_settings(Box::new(System(says.clone())));
        let clock = std::cell::Cell::new(0.0);
        // A frame as the host runs it, at the window's own scale `native`: a pass, run again when
        // it is discarded. The pixels per point of the pass that is shown.
        let shown = |app: &mut LoopcraftApp, native: f32| {
            let mut ppp = 0.0;
            // Frames half a second apart.
            clock.set(clock.get() + 0.5);
            for _ in 0..2 {
                let mut input = egui::RawInput { time: Some(clock.get()), ..egui::RawInput::default() };
                input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(native);
                ctx.begin_pass(input);
                follow(app, &ctx, false);
                ppp = ctx.pixels_per_point();
                let again = ctx.will_discard();
                ctx.end_pass().textures_delta.clear();
                if !again {
                    break;
                }
            }
            ppp
        };
        let near = |shown: f32, want: f32| assert!((shown - want).abs() < 1e-4, "shown at {shown}, want {want}");

        // Set to 100% in Settings, with text at 100% on a window at 1:1.
        app.exec("options.set", json!({"ui_scale": 1.0}));
        tell(1.0);
        near(shown(&mut app, 1.0), 1.0);
        // Text size doubled to 200%: the window hears first, and its scale (2) looks just like a
        // display at twice the scale. Every frame until the reader hears is at the 100% set.
        for _ in 0..8 {
            near(shown(&mut app, 2.0), 1.0);
        }
        tell(2.0);
        near(shown(&mut app, 2.0), 1.0);
        tell(1.0);
        near(shown(&mut app, 2.0), 1.0);
        near(shown(&mut app, 1.0), 1.0);
        // Large Text to 150%: the window hears first (its scale is now 1.5), the settings reader
        // later. Every frame shown in between is at the 100% that was set.
        near(shown(&mut app, 1.5), 1.0);
        near(shown(&mut app, 1.5), 1.0);
        tell(1.5);
        near(shown(&mut app, 1.5), 1.0);
        // Back to 125%, the reader hearing first this time.
        tell(1.25);
        near(shown(&mut app, 1.5), 1.0);
        near(shown(&mut app, 1.25), 1.0);
        // The display's scale changes (to 2), and the text size does not: the size holds while
        // that could still be a text size on its way, then what was set is 100% of the new scale.
        near(shown(&mut app, 2.5), 1.0);
        clock.set(clock.get() + SETTLE_SECS);
        near(shown(&mut app, 2.5), 2.0);
        near(shown(&mut app, 2.5), 2.0);
        // Set to 200%: twice that, the text size counted once.
        app.exec("options.set", json!({"ui_scale": 2.0}));
        near(shown(&mut app, 2.5), 4.0);

        // Following the system, the text size is what the window carries, and follows it at once.
        app.exec("options.set", json!({"ui_scale": null}));
        near(shown(&mut app, 2.5), 2.5);
        near(shown(&mut app, 3.0), 3.0);
        tell(1.5);
        near(shown(&mut app, 3.0), 3.0);
        // As the system's own scale it goes as far as 250%: beyond, the rest is taken off.
        tell(3.0);
        near(shown(&mut app, 6.0), 5.0);

        // Where the window does not carry the text size, its scale is left as it is and the zoom
        // is the whole of the text size.
        *says.borrow_mut() = Some(SystemSight { text_scale: Some(1.25), ..SystemSight::default() });
        near(shown(&mut app, 2.0), 2.5);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_the_system_says_is_applied_before_the_workspace_is_drawn() {
        /// Answers what the test put in, once: ready before the frame, as the browser's media
        /// queries are.
        struct Ready(Rc<RefCell<Option<SystemSight>>>);
        impl SystemSettingsHost for Ready {
            fn poll(&mut self) -> Option<SystemSight> {
                self.0.borrow_mut().take()
            }
        }
        let dir = sandbox("system-first-frame");
        t::set_sight(false, false);
        // The toolbar's lettering with high contrast; without it, it is not white.
        let lettering = egui::Color32::WHITE;
        assert_ne!(t::TEXT(), lettering);
        // The colours of the toolbar's lettering in the frame just drawn. (Lettering in white is
        // high contrast's alone; some displays keep their colour in both.)
        let toolbar = |h: &egui_kittest::Harness<'_, LoopcraftApp>| -> Vec<egui::Color32> {
            h.output()
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.pos.y < t::TOOLBAR_H => Some(text.galley.job.sections.iter().map(|s| s.format.color).collect::<Vec<_>>()),
                    _ => None,
                })
                .flatten()
                .collect()
        };
        let all = SystemSight { high_contrast: Some(true), text_scale: Some(1.5), reduce_motion: Some(true), text_scale_in_window: false };

        // Known before the app starts (as a browser's preferences are): the first frame drawn
        // already has the scale and the contrast.
        let says = Rc::new(RefCell::new(Some(all)));
        let ready = Ready(says.clone());
        let harness = egui_kittest::Harness::builder().with_size(vec2(1400.0, 900.0));
        let mut h =
            harness.build_eframe(|cc| LoopcraftApp::new(loopcraft_engine::Session::default()).with_system_settings(Box::new(ready)).with_context(&cc.egui_ctx));
        while h.output().shapes.is_empty() {
            h.step();
        }
        let first = toolbar(&h);
        assert!(h.ctx.zoom_factor() == 1.5 && t::high_contrast() && !t::eases() && first.contains(&lettering), "first frame: {first:?}");
        drop(h);
        // The very first pass, as a window host runs it: the window (1400×900 pixels at one pixel
        // a point) is measured at the zoom the app has before it, and the workspace is laid out
        // in exactly that, at the scale: nothing beyond the window's right edge.
        t::set_sight(false, false);
        let ctx = egui::Context::default();
        let says = Rc::new(RefCell::new(Some(all)));
        let mut app = LoopcraftApp::new(loopcraft_engine::Session::default()).with_system_settings(Box::new(Ready(says))).with_context(&ctx);
        assert_eq!(ctx.zoom_factor(), 1.5, "set before the window is first measured");
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 900.0) / ctx.zoom_factor());
        ctx.begin_pass(egui::RawInput { screen_rect: Some(window), ..Default::default() });
        let content = ctx.content_rect();
        let mut ui = egui::Ui::new(ctx.clone(), egui::Id::new("first pass"), egui::UiBuilder::new().max_rect(content));
        app.frame(&mut ui);
        let mut output = ctx.end_pass();
        output.textures_delta.clear();
        assert!((content.width() - 1400.0 / 1.5).abs() < 0.5 && (content.height() - 600.0).abs() < 0.5, "the first pass was laid out in {content:?}");
        let widest = output.shapes.iter().map(|shape| shape.clip_rect.max.x).fold(0.0, f32::max);
        assert!(widest > 0.0 && widest <= window.max.x + 0.5, "drawn to x = {widest}, the window ends at {}", window.max.x);
        assert!(t::high_contrast());

        // Arriving during the first pass, after the window was measured for it (the system's
        // settings are read on a thread of their own): that pass draws nothing, and the next,
        // measured at the new scale, is the first to draw the workspace, laid out in it.
        t::set_sight(false, false);
        let ctx = egui::Context::default();
        let says = Rc::new(RefCell::new(None));
        let mut app = LoopcraftApp::new(loopcraft_engine::Session::default()).with_system_settings(Box::new(Ready(says.clone()))).with_context(&ctx);
        let pass = |app: &mut LoopcraftApp, arriving: Option<SystemSight>| {
            let window = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 900.0) / ctx.zoom_factor());
            ctx.begin_pass(egui::RawInput { screen_rect: Some(window), ..Default::default() });
            *says.borrow_mut() = arriving;
            let (content, ppp) = (ctx.content_rect(), ctx.pixels_per_point());
            let mut ui = egui::Ui::new(ctx.clone(), egui::Id::new("pass"), egui::UiBuilder::new().max_rect(content));
            app.frame(&mut ui);
            let mut output = ctx.end_pass();
            output.textures_delta.clear();
            let widest = output.shapes.iter().map(|shape| shape.clip_rect.max.x).fold(0.0, f32::max);
            (content, ppp, widest, window)
        };
        let (_, ppp, widest, _) = pass(&mut app, Some(all));
        assert!(ppp == 1.0 && widest == 0.0, "the first pass, laid out at 100%, drew to x = {widest}");
        let (content, ppp, widest, window) = pass(&mut app, None);
        assert!(ppp == 1.5 && (content.width() - 1400.0 / 1.5).abs() < 0.5 && (content.height() - 600.0).abs() < 0.5, "{content:?} at {ppp}");
        assert!(widest > 0.0 && widest <= window.max.x + 0.5 && t::high_contrast(), "drawn to x = {widest}, the window ends at {}", window.max.x);

        // Arriving later: the frame that begins with it draws with it.
        t::set_sight(false, false);
        let says = Rc::new(RefCell::new(None));
        let ready = Ready(says.clone());
        let harness = egui_kittest::Harness::builder().with_size(vec2(1400.0, 900.0));
        let mut h = harness.build_eframe(|_| LoopcraftApp::new(loopcraft_engine::Session::default()).with_system_settings(Box::new(ready)));
        for _ in 0..3 {
            h.step();
        }
        assert!(!t::high_contrast());
        *says.borrow_mut() = Some(SystemSight { text_scale: None, ..all });
        h.step();
        assert!(t::high_contrast() && !t::eases());
        let toolbar_text = toolbar(&h);
        assert!(toolbar_text.contains(&lettering), "toolbar lettering: {toolbar_text:?}");
        t::set_sight(false, false);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_workspace_waits_for_the_systems_first_answer_for_a_moment_at_most() {
        /// Reads on a thread of its own, as the desktop's does: waiting until its first answer.
        struct Late(Rc<RefCell<Option<SystemSight>>>, bool);
        impl SystemSettingsHost for Late {
            fn poll(&mut self) -> Option<SystemSight> {
                let answer = self.0.borrow_mut().take();
                self.1 |= answer.is_some();
                answer
            }
            fn waiting(&self) -> bool {
                !self.1
            }
        }
        let dir = sandbox("system-late");
        // A frame at input time `time` on a window whose own scale is `native`: its pixels per
        // point, and whether the workspace was drawn.
        let pass = |app: &mut LoopcraftApp, ctx: &egui::Context, time: f64, native: f32| {
            let mut input = egui::RawInput { time: Some(time), ..egui::RawInput::default() };
            input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(native);
            ctx.begin_pass(input);
            let mut ui = egui::Ui::new(ctx.clone(), egui::Id::new("pass"), egui::UiBuilder::new().max_rect(ctx.content_rect()));
            app.frame(&mut ui);
            let ppp = ctx.pixels_per_point();
            let mut output = ctx.end_pass();
            output.textures_delta.clear();
            (ppp, !output.shapes.is_empty())
        };

        // The answer comes after the first frames would have been drawn: none of them is, and the
        // first drawn has the scale and the contrast.
        t::set_sight(false, false);
        let ctx = egui::Context::default();
        let says = Rc::new(RefCell::new(None));
        let mut app = LoopcraftApp::new(loopcraft_engine::Session::default()).with_system_settings(Box::new(Late(says.clone(), false))).with_context(&ctx);
        for time in [0.0, 0.1, 0.2] {
            assert!(!pass(&mut app, &ctx, time, 1.0).1, "drawn at {time} s, before the answer");
        }
        *says.borrow_mut() = Some(SystemSight { high_contrast: Some(true), text_scale: Some(1.5), reduce_motion: Some(true), text_scale_in_window: false });
        let drawn = [0.3, 0.4].map(|time| pass(&mut app, &ctx, time, 1.0)).into_iter().find(|(_, drawn)| *drawn);
        assert_eq!(drawn, Some((1.5, true)));
        assert!(t::high_contrast() && !t::eases());

        // On an X11 desktop whose window scale carries a text size of 200%, set to 100% here: the
        // first frame drawn is at 100%, not twice that.
        app.exec("options.set", json!({"ui_scale": 1.0, "high_contrast": null, "reduce_motion": null}));
        t::set_sight(false, false);
        let ctx = egui::Context::default();
        let says = Rc::new(RefCell::new(None));
        let mut app = LoopcraftApp::new(loopcraft_engine::Session::default()).with_system_settings(Box::new(Late(says.clone(), false))).with_context(&ctx);
        assert!(!pass(&mut app, &ctx, 0.0, 2.0).1);
        *says.borrow_mut() = Some(SystemSight { text_scale: Some(2.0), text_scale_in_window: true, ..SystemSight::default() });
        let drawn = [0.1, 0.2].map(|time| pass(&mut app, &ctx, time, 2.0)).into_iter().find(|(_, drawn)| *drawn);
        assert_eq!(drawn, Some((1.0, true)));

        // A reader that never answers holds the workspace back for a moment, not for good.
        let ctx = egui::Context::default();
        let mut app =
            LoopcraftApp::new(loopcraft_engine::Session::default()).with_system_settings(Box::new(Late(Rc::new(RefCell::new(None)), false))).with_context(&ctx);
        assert!(!pass(&mut app, &ctx, 5.0, 1.0).1);
        assert!(!pass(&mut app, &ctx, 5.0 + FIRST_ANSWER_SECS / 2.0, 1.0).1);
        assert!(pass(&mut app, &ctx, 5.0 + FIRST_ANSWER_SECS, 1.0).1);
        assert!(pass(&mut app, &ctx, 6.0 + FIRST_ANSWER_SECS, 1.0).1);
        app.exec("options.set", json!({"ui_scale": null}));
        t::set_sight(false, false);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_settle_wait_starts_again_for_each_new_candidate_base() {
        let mut scale = WindowScale::default();
        // Text at 100% on a window at 1:1.
        assert_eq!(text_in_window(Some(1.0), 1.0, 0.0, &mut scale), 1.0);
        // The window's scale looks like a base of 2 for most of the wait, then like 3: the wait
        // for 3 starts when it shows, so neither is taken before its own wait is over.
        assert_eq!(text_in_window(Some(2.0), 1.0, 1.0, &mut scale), 2.0);
        assert_eq!(text_in_window(Some(2.0), 1.0, 1.0 + SETTLE_SECS * 0.9, &mut scale), 2.0);
        assert_eq!(text_in_window(Some(3.0), 1.0, 1.0 + SETTLE_SECS, &mut scale), 3.0);
        assert_eq!(text_in_window(Some(3.0), 1.0, 1.0 + SETTLE_SECS * 1.5, &mut scale), 3.0);
        assert_eq!(scale.base, Some(1.0));
        // Its own wait over, the base is 3, and the window carries the text size read.
        assert_eq!(text_in_window(Some(3.0), 1.0, 1.0 + SETTLE_SECS * 2.0, &mut scale), 1.0);
        assert_eq!(scale, WindowScale { base: Some(3.0), candidate: None });
    }

    #[test]
    fn a_frame_is_drawn_from_one_answer_of_the_system_and_the_zoom_keys_are_left_alone() {
        /// Answers from a queue, one entry a call, and counts the calls.
        struct Queue(Rc<RefCell<(Vec<Option<SystemSight>>, usize)>>);
        impl SystemSettingsHost for Queue {
            fn poll(&mut self) -> Option<SystemSight> {
                let mut queue = self.0.borrow_mut();
                queue.1 += 1;
                if queue.0.is_empty() { None } else { queue.0.remove(0) }
            }
        }
        let dir = sandbox("system-one-answer");
        t::set_sight(false, false);
        let ctx = egui::Context::default();
        let queue = Rc::new(RefCell::new((Vec::new(), 0)));
        let mut app = LoopcraftApp::new(loopcraft_engine::Session::default()).with_system_settings(Box::new(Queue(queue.clone()))).with_context(&ctx);
        // The Settings window is open: it is drawn after the workspace, from the same answer.
        app.session.view.settings = Some(Tab::General);
        let pass = |app: &mut LoopcraftApp, events: Vec<egui::Event>| {
            ctx.begin_pass(egui::RawInput { events, ..Default::default() });
            let mut ui = egui::Ui::new(ctx.clone(), egui::Id::new("pass"), egui::UiBuilder::new().max_rect(ctx.content_rect()));
            app.frame(&mut ui);
            ctx.end_pass().textures_delta.clear();
        };
        pass(&mut app, Vec::new());
        // Nothing as the frame begins; high contrast if asked again later in it.
        let contrast = SystemSight { high_contrast: Some(true), ..SystemSight::default() };
        *queue.borrow_mut() = (vec![None, Some(contrast)], 0);
        pass(&mut app, Vec::new());
        assert_eq!(queue.borrow().1, 1, "asked once a frame");
        assert!(!t::high_contrast(), "nothing changed as the frame began");
        *queue.borrow_mut() = (vec![Some(contrast)], 0);
        pass(&mut app, Vec::new());
        assert!(t::high_contrast());

        // Ctrl and plus, or Ctrl and 0, do not change the scale behind the setting's back.
        let zoom = ctx.zoom_factor();
        let ctrl = egui::Modifiers::CTRL | egui::Modifiers::COMMAND;
        for key in [egui::Key::Plus, egui::Key::Equals, egui::Key::Num0, egui::Key::Minus] {
            let stroke = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: ctrl };
            pass(&mut app, vec![egui::Event::ModifiersChanged(ctrl), stroke(true), stroke(false)]);
            pass(&mut app, Vec::new());
        }
        assert_eq!(ctx.zoom_factor(), zoom);
        t::set_sight(false, false);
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
