//! The LoopCraft egui frontend. A thin shell over [`loopcraft_engine::Session`]: panels read the
//! project and dispatch commands; nothing here owns document state. The same [`LoopcraftApp`] runs
//! in the desktop app, the web app and the headless snapshot harness, hosted by the framework
//! runtime, and is fully drivable through the framework control channel
//! ([`LoopcraftApp::attach_control`]: commands, state inspection, synthetic pointer and keyboard input).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::sync::Arc;
<<<<<<< HEAD
=======
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Duration;
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4

use craft::keymap::{Binding, Chord, CommandDef, CommandRef, Key, Keymap, Mods, Overrides, Platform, Scope, Scopes};
use craft::ui::contract::Tracked;
use craft::ui::runtime::commands::{AppCatalog, CommandInput, CommandSet as _, CommandState, CommandStates, FirePhase, WindowCommand};
use craft::ui::runtime::env::{RootEnv, WindowKey};
use craft::ui::runtime::frame::FrameInput;
use craft::ui::shell::{AppShell, embed};
use loopcraft_engine::views::Layout;
use loopcraft_engine::{COMMANDS, Held, Session, Snapshot, prefs, recopts::LeadIn};
use loopcraft_project::STEP;
use serde_json::{Value, json};

mod audioedit;
mod autocurve;
mod autoedit;
mod browser;
mod composer;
mod contributors;
mod control;
mod controllers;
mod desk;
mod dialogs;
mod dock;
mod export;
mod file_settings;
mod gesture;
mod glyphs;
mod grid;
mod in_use;
mod jobs;
mod markerlane;
mod menus;
pub mod midi;
mod midiimport;
mod mixer;
mod overview;
mod pads;
mod patterns;
mod payload;
#[cfg(test)]
mod perf;
mod perform;
mod piano;
mod pianotools;
mod pickers;
mod playlist;
mod plots;
mod plugin;
mod plugin_manage;
mod plugin_picker;
mod project_picker;
mod rack;
mod readout;
mod recording;
#[cfg(test)]
mod rig;
mod scripts;
mod settings;
mod tempolane;
#[cfg(test)]
mod tests_agent;
#[cfg(test)]
mod tests_extras;
#[cfg(test)]
mod tests_journeys;
#[cfg(test)]
mod tests_journeys2;
#[cfg(test)]
mod tests_keyboard;
#[cfg(test)]
mod tests_stack;
pub mod theme;
mod toolbar;
mod welcome;
mod widgets;
mod workspace;

<<<<<<< HEAD
pub(crate) use dialogs::FileDialog;
pub(crate) use payload::DragPayload;
=======
use theme as t;
use widgets::Icon;

/// One request on the control channel; the reply is `{"ok": true, "result": …}` or
/// `{"ok": false, "error": "…"}`.
pub struct ControlRequest {
    pub method: String,
    pub params: Value,
    pub reply: Sender<Value>,
    /// Set by whichever comes first: the app taking the request on, or its requester giving up
    /// on it (see [`ask`]). A request given up on is never carried out.
    taken: Arc<AtomicBool>,
}

impl ControlRequest {
    pub fn new(method: impl Into<String>, params: Value, reply: Sender<Value>) -> Self {
        ControlRequest { method: method.into(), params, reply, taken: Arc::default() }
    }

    /// The app takes the request on: false when its requester gave up on it first.
    pub(crate) fn take(&self) -> bool {
        !self.taken.swap(true, Ordering::AcqRel)
    }
}

/// How long a request waits for a frame to take it on. The app answers once a frame, and a frame
/// comes within a few milliseconds of being asked for, unless the window isn't being drawn.
pub const UNDRAWN_AFTER: Duration = Duration::from_secs(2);

/// How long a request the app has taken on may take to answer.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(30);

/// What a requester hears when no frame took its request on in time.
pub const UNDRAWN: &str = "the window isn't being drawn (it is minimised or hidden, or the screen is off or locked), so LoopCraft can't answer until it's visible; the request was not carried out";

/// Sends one request to the app and waits for its reply, for a control channel on another thread
/// than the app's. `wake` asks the app for a frame. A request no frame takes on within
/// [`UNDRAWN_AFTER`] is given up on, and the reply says why ([`UNDRAWN`]): a window nobody can
/// see is not drawn on every system (a Wayland compositor sends it no frames), and the app answers
/// in its frames. One that was taken on is waited for up to [`ANSWER_WITHIN`].
pub fn ask(requests: &Sender<ControlRequest>, method: &str, params: Value, wake: impl Fn()) -> Value {
    ask_within(requests, method, params, wake, UNDRAWN_AFTER, ANSWER_WITHIN)
}

fn ask_within(requests: &Sender<ControlRequest>, method: &str, params: Value, wake: impl Fn(), undrawn: Duration, within: Duration) -> Value {
    let failed = |error: &str| json!({"ok": false, "error": error});
    let (reply, replies) = std::sync::mpsc::channel();
    let request = ControlRequest::new(method, params, reply);
    let taken = request.taken.clone();
    if requests.send(request).is_err() {
        return failed("the app is shutting down");
    }
    wake();
    let unanswered = || failed(&format!("the app did not answer within {} s", within.as_secs()));
    match replies.recv_timeout(undrawn) {
        Ok(reply) => return reply,
        Err(RecvTimeoutError::Disconnected) => return unanswered(),
        Err(RecvTimeoutError::Timeout) => {}
    }
    // No frame took it on: it is withdrawn, unless one does so just now.
    if !taken.swap(true, Ordering::AcqRel) {
        return failed(UNDRAWN);
    }
    replies.recv_timeout(within.saturating_sub(undrawn)).unwrap_or_else(|_| unanswered())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileDialog {
    Open,
    Save,
    ExportWav,
    ImportAudio,
    ImportMidi,
    ExportMidi,
    /// A folder to write several files into.
    ExportFolder,
    ExportFlac,
    ExportMp3,
    ExportOgg,
    /// A folder to look for installed plugins in.
    PluginFolder,
    ExportZip,
    OpenZip,
    /// A mixer track state (`.loopmix`) to write, and one to read.
    SaveMixerState,
    OpenMixerState,
    /// A channel state (`.loopchan`) to write, and one to read.
    SaveChannelState,
    OpenChannelState,
}

impl FileDialog {
    /// The dialog for the state file `command` reads or writes, when a menu runs it: a
    /// programmatic call names its path.
    pub(crate) fn of_state(command: &str) -> Option<FileDialog> {
        Some(match command {
            "mixer.saveState" => FileDialog::SaveMixerState,
            "mixer.loadState" => FileDialog::OpenMixerState,
            "channel.saveState" => FileDialog::SaveChannelState,
            "channel.loadState" => FileDialog::OpenChannelState,
            _ => return None,
        })
    }
}

/// Supplied by the host (native dialogs on desktop); returns the chosen path.
pub type FilePicker = Box<dyn FnMut(FileDialog) -> Option<String>>;
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4

pub use loopcraft_engine::recording::TakeFile;
pub use recording::{InputInfo, Latency, Monitored};

/// The id every OS window of the app carries (dock icon, Wayland compositor rules).
// The nightly build's id lives in the launcher, which this crate cannot read: the launcher sets the
// root window's own id, so only child windows carry this one.
const APP_ID: &str = "ai.storyteller.loopcraft";

/// The system audio input, supplied by hosts that have one. `start` begins a take (opening the
/// device if it is not open: the moment the system may ask the user for the microphone) into
/// `file`: the host tells it the device's format (`TakeFile::begin`) and writes every channel of
/// what it hears to it as it comes, away from its audio callback. `stop` ends the take and hands
/// the file back.
pub trait AudioRecorder {
    fn start(&mut self, file: TakeFile) -> Result<(), String>;
    fn stop(&mut self) -> Result<TakeFile, String>;
    /// The loudest sample (0–1) heard since the last call while the device is open (a take,
    /// monitoring), from hosts that can say: the input meter shows it, and Options ▸ Start on
    /// input lets the song wait for it.
    fn level(&mut self) -> f32 {
        0.0
    }
    /// What the chosen input is, from hosts that can say: its channels, and its rate and latency
    /// once it has run. Asked when the audio settings change and after a take, not every frame.
    fn input(&mut self) -> Option<InputInfo> {
        None
    }
    /// Begins querying the chosen input's format without blocking the interface thread.
    /// Synchronous hosts answer immediately; desktop hosts probe on a background thread and
    /// deliver the result through [`Self::poll_input`].
    fn start_input_probe(&mut self) -> Option<Option<InputInfo>> {
        Some(self.input())
    }
    /// Finishes a background [`Self::start_input_probe`] once it has answered.
    fn poll_input(&mut self) -> Option<Option<InputInfo>> {
        None
    }
    /// Input monitoring: passes the live input on (opening the device) until handed `None`.
    fn monitor(&mut self, _to: Option<Monitored>) -> Result<(), String> {
        Err("this version of LoopCraft cannot pass its input on".into())
    }
}

/// How loud the audio input has to get to start a song that waits for it.
const INPUT_THRESHOLD: f32 = 0.05;

/// A take that began while the song waited for its input, from where the input was first heard:
/// the wait is not part of the take.
/// shortcut: a take whose song a key started (the input stayed quiet) keeps the wait at its head;
/// time the wait if recording audio is ever begun that way.
fn heard(mut audio: loopcraft_dsp::AudioBuffer) -> loopcraft_dsp::AudioBuffer {
    let loud = |i: usize| audio.channels.iter().any(|c| c.get(i).is_some_and(|s| s.abs() > INPUT_THRESHOLD));
    let first = (0..audio.frames()).find(|&i| loud(i)).unwrap_or(0);
    for channel in &mut audio.channels {
        channel.drain(..first.min(channel.len()));
    }
    audio
}

/// The system's audio devices, supplied by hosts that can choose among them. `apply` opens the
/// output as the preferences ask (falling back where the device will not) and answers with what
/// was actually opened, for display; an error leaves the app running silent.
pub trait AudioSettingsHost {
    fn outputs(&self) -> Vec<String>;
    fn inputs(&self) -> Vec<String>;
    fn apply(&mut self, prefs: &loopcraft_engine::prefs::Prefs) -> Result<String, String>;
    /// Begins opening the output for `prefs` without blocking the interface thread. Synchronous
    /// hosts answer immediately; desktop hosts open in the background and deliver the outcome
    /// through [`Self::poll`].
    fn start_apply(&mut self, prefs: &loopcraft_engine::prefs::Prefs) -> Option<Result<String, String>> {
        Some(self.apply(prefs))
    }
    /// Finishes a background [`Self::start_apply`] once the device has opened or failed.
    fn poll(&mut self) -> Option<Result<String, String>> {
        None
    }
    /// How late what is played is heard, as far as the open output says.
    fn latency(&self) -> Option<Latency> {
        None
    }
}

/// What the operating system's own accessibility settings say, as far as the platform reports
/// them: `None` is a setting it does not report (or could not be read).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SystemSight {
    /// A high-contrast mode or "increase contrast" is on.
    pub high_contrast: Option<bool>,
    /// How much larger the system draws its text (1.0 is as it comes).
    pub text_scale: Option<f64>,
    /// The window system already puts the text size in the window's own scale (X11 desktops that
    /// turn it into the Xft DPI). The interface is then zoomed only by what the window's scale
    /// does not carry, so the text size counts once.
    pub text_scale_in_window: bool,
    /// Animations are switched off, or "reduce motion" is on.
    pub reduce_motion: Option<bool>,
}

/// The system's accessibility settings, supplied by hosts that can read them. Interface scale,
/// high contrast and reduce motion follow them unless the user chose otherwise in Settings.
pub trait SystemSettingsHost {
    /// What the settings say now, when that differs from what was last answered (the first call
    /// answers whatever is known). Called every frame: reading the system belongs elsewhere.
    fn poll(&mut self) -> Option<SystemSight>;
    /// The first reading is still on its way (not: it came, and found nothing). The workspace is
    /// first drawn once it is in, so it is not first seen at a scale and contrast nobody chose;
    /// a reader that stalls holds it back for a moment at most.
    fn waiting(&self) -> bool {
        false
    }
}

/// Installed plugins' own editors, supplied by hosts that load plugins
/// ([`loopcraft_engine::hosting`]). A copy is named by its handle ([`loopcraft_audio::hosted::Plugin::handle`]).
pub trait PluginHost {
    /// Does what the plugins left for the interface's thread. Called every frame.
    fn idle(&mut self);
    /// Shows the editor of the copy `handle`, its window titled `title`.
    fn open_editor(&mut self, handle: u64, title: &str) -> Result<(), String>;
    fn editor_open(&self, handle: u64) -> bool;
    /// What stopped the copy `handle`, when its code crashed.
    fn stopped(&self, handle: u64) -> Option<String>;
}

/// A plugin whose editor window is open, named so that the window stays on it: a channel's
/// instrument by the channel's id, an effect by its mixer track and slot, which
/// `plugin::follow_windows` follows as the project changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, craft::ui::contract::PlainData, serde::Serialize, serde::Deserialize)]
pub(crate) enum PluginTarget {
    Channel(u32),
    Effect(usize, usize),
}

/// The panels of the desk's dock: the four workspace windows, the browser and the plugin editors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, craft::ui::contract::PlainData, serde::Serialize, serde::Deserialize)]
pub(crate) enum Panel {
    Playlist,
    PianoRoll,
    Rack,
    Mixer,
    /// The browser, a panel of the dock.
    Browser,
    /// A plugin's editor, a floating group.
    Plugin(PluginTarget),
}

impl Panel {
    /// The four workspace windows: the ones the window keys show and hide.
    const ALL: [Panel; 4] = [Panel::Playlist, Panel::PianoRoll, Panel::Rack, Panel::Mixer];

    /// The panel's name in its title and tab. A plugin editor's group is titled by the plugin
    /// (`plugin::title`), this is only its kind.
    pub(crate) fn title(self) -> &'static str {
        match self {
            Panel::Playlist => "Playlist",
            Panel::PianoRoll => "Piano roll",
            Panel::Rack => "Channel rack",
            Panel::Mixer => "Mixer",
            Panel::Browser => "Browser",
            Panel::Plugin(_) => "Plugin",
        }
    }

    /// The panel's part of its automation keys (`panel.<id>.tab`). A plugin editor has no fixed
    /// one: the desk keys each by its target.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Panel::Playlist => "playlist",
            Panel::PianoRoll => "pianoRoll",
            Panel::Rack => "channelRack",
            Panel::Mixer => "mixer",
            Panel::Browser => "browser",
            Panel::Plugin(_) => "plugin",
        }
    }

    /// The window key and command that shows and hides it.
    fn of_command(id: &str) -> Option<Panel> {
        Panel::ALL.into_iter().find(|p| p.command() == Some(id))
    }

    /// The command that shows and hides it; a plugin editor has none of its own.
    fn command(self) -> Option<&'static str> {
        match self {
            Panel::Playlist => Some("view.playlist"),
            Panel::PianoRoll => Some("view.pianoRoll"),
            Panel::Rack => Some("view.channelRack"),
            Panel::Mixer => Some("view.mixer"),
            Panel::Browser => Some("view.browser"),
            Panel::Plugin(_) => None,
        }
    }
}

#[derive(Default)]
pub(crate) struct Transport {
    pub playing: bool,
    pub tick: f64,
}

<<<<<<< HEAD
/// The binding a shortcut as the preferences spell it (`Ctrl+Shift+K`, see
/// [`control::parse_shortcut`]) stands for on `platform`; `None` for no shortcut, or one the
/// keymap has no key for.
fn binding_of(text: &str, platform: Platform) -> Option<Binding> {
    let shortcut = control::parse_shortcut(text)?;
    let key = Key::from_egui(shortcut.logical_key)?;
    Some(Binding::new(Chord::new(Mods::from_egui(&shortcut.modifiers, platform), key)))
}

/// An engine command as the keymap knows it: in the app scope, under its menu path, bound to its
/// own shortcut.
fn command_def(command: &loopcraft_engine::Command, platform: Platform) -> CommandDef {
    let mut def = CommandDef::new(CommandRef::new(command.id), command.label, Scope::app());
    if !command.menu.is_empty() {
        def = def.with_path(command.menu.split('/').map(str::to_string).collect());
    }
    match binding_of(command.shortcut, platform) {
        Some(binding) => def.with_default(binding),
        None => def,
    }
}

/// The user's shortcuts (the preferences' `shortcuts`, which keep only what differs from a
/// command's own) as keymap overrides. An empty one is no shortcut; one the keymap cannot read is
/// left to the command's own.
fn shortcut_overrides(shortcuts: &std::collections::BTreeMap<String, String>, platform: Platform) -> Overrides {
    let home = Scope::app();
    let mut overrides = Overrides::new();
    for (id, text) in shortcuts {
        let texts = match binding_of(text, platform) {
            Some(binding) => vec![binding.text(&home)],
            None if text.trim().is_empty() => Vec::new(),
            None => continue,
        };
        overrides.insert(id.clone(), texts);
    }
    overrides
=======
/// What is dragged out of the browser (`browser.rs` says what a drop of each does where).
pub(crate) enum DragPayload {
    /// A file on disk: its path and kind.
    File(String, String),
    Plugin(PluginKind),
    Pattern(usize),
    /// An automation clip of the project, by its index.
    Automation(usize),
}

/// A drag out of the browser: what it carries, the lettering that follows the pointer, and the
/// command letting go would run, which the panel under the pointer offers every frame.
pub(crate) struct Drag {
    pub payload: DragPayload,
    label: String,
    drop: Option<(&'static str, Value)>,
    /// Whether a panel under the pointer answered this frame, taking the drop or turning it down:
    /// either way what it covers (a mixer strip behind it) is not offered the drop.
    claimed: bool,
    /// The layer the mixer was drawn on this frame: its strips take a drop only where it is in front.
    mixer: Option<egui::LayerId>,
}

/// What a keyboard shortcut runs: a command, by id, or one of the user's scripts, by name.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Bound {
    Command(&'static str),
    Script(String),
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
}

pub struct LoopcraftApp {
    /// The update check and install, run by `dialogs::show`.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) updates: updates::Updates,
    pub session: Session,
    /// The framework control channel and the server that feeds it, once a host attached them.
    control: Option<control::Control>,
    /// The host window has no system frame: the desk bar is the title bar.
    chrome: bool,
    /// Last command error, shown in the hint well until the next hint.
    pub(crate) status: String,
    /// Something to tell that is no error (what a controller is waited for, what was last
    /// tweaked): shown in the hint well as plain lettering, until the next command.
    pub(crate) notice: String,
    pub(crate) transport: Transport,
    /// Smoothed mixer meters.
    pub(crate) meters: Vec<[f32; 2]>,
    pub(crate) mixer: mixer::State,
    pub(crate) plugin_windows: Vec<PluginTarget>,
    /// The project the open plugin windows were last checked against.
    pub(crate) plugins_held: Held,
    pub(crate) piano: piano::View,
    pub(crate) playlist: playlist::View,
    /// The automation point the playlist's point menu is for, and the one its last click added.
    pub(crate) curves: autocurve::Picked,
    /// This frame's clock reading, in seconds.
    now: f64,
    recovery: bool,
    /// When the recovery copy was last written (`dialogs::autosave`).
    pub(crate) last_autosave: f64,
    /// Record is armed (as the session had it when the frame began): notes played on the typing
    /// keyboard and on MIDI inputs are written into the playing pattern.
    recording: bool,
    /// The lead-in the transport was in when the frame began: playing, but counting in or waiting.
    lead: LeadIn,
    /// The note-recording pass as the last frame saw it: whether one ran, and where the playhead was.
    pass: (bool, f64),
    /// Notes held on the typing keyboard and on MIDI inputs: the note, its channel, the tick it
    /// went down and how hard (see [`LoopcraftApp::play`]).
    held: Vec<(u8, usize, f64, Option<f32>)>,
    /// The MIDI channels whose sustain pedal is down, and the keys let go while one is, still
    /// sounding.
    pedal: Vec<u8>,
    sustained: Vec<u8>,
<<<<<<< HEAD
    /// The channel a MIDI keyboard's pitch wheel bent, while it is off its middle.
    bent: Option<usize>,
    /// The engine's commands and their bindings, the user's shortcuts over them: what the
    /// shortcuts page shows ([`LoopcraftApp::keymap`]) and the runtime fires.
    keymap: Keymap,
    /// The engine's commands as the runtime's app catalog; `None` only if the catalog refused them.
    catalog: Option<AppCatalog>,
    /// The commands' states as the menus and keys show them, handed to the runtime every frame.
    commands: Tracked<CommandStates>,
    /// The app's services (files, jobs), the same `Arc` every frame until a service is switched.
    host: Arc<craft::host::Host>,
    /// The native file panels behind the host's file service, from hosts that show them: pumped
    /// once a frame after the UI pass.
    #[cfg(not(target_arch = "wasm32"))]
    file_panels: Option<craft::dialogs::service::FilePanels>,
=======
    /// The channel a MIDI keyboard's pitch wheel bent, while it is off its middle, and the MIDI
    /// channel of that wheel.
    bent: Option<(usize, u8)>,
    /// The shortcuts as the preferences have them, most modifiers first, and the preferences
    /// revision they were read at.
    bound: (Option<u64>, Vec<(egui::KeyboardShortcut, Bound)>),
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
    recorder: Option<Box<dyn AudioRecorder>>,
    pub(crate) plugin_host: Option<Box<dyn PluginHost>>,
    /// Last frame's answer to "should the audio input be captured now?".
    capture_wanted: bool,
    /// The audio take being captured: the song position (in ticks) it started at.
    take: Option<f64>,
    /// The input beside the take: its level, monitoring, the round trip ([`recording`]).
    pub(crate) rec: recording::State,
    /// The take began while the song waited for input: its head is the wait.
    waited: bool,
    /// What the renderer last reported: transport, meters, scope and load, read once a frame.
    pub(crate) heard: Snapshot,
    /// The readings of the load well in the desk bar ([`toolbar`]).
    pub(crate) load_meter: toolbar::LoadMeter,
    pub(crate) settings: settings::State,
    pub(crate) controllers: controllers::State,
    /// The render strip: what it has told of and what waits for the renders to end.
    pub(crate) jobs: jobs::State,
    /// Whether the rack shows the graph editor, and what its bars edit. Not saved.
    pub(crate) rack_graph: bool,
    pub(crate) rack_graph_kind: rack::Graph,
    /// The page each open plugin editor shows.
    pub(crate) plugin_pages: std::collections::HashMap<PluginTarget, usize>,
    /// The pad each drum kit shows (by channel id), and the pad copied (channel id and pad).
    pub(crate) pad_selected: std::collections::HashMap<u32, usize>,
    pub(crate) pad_copied: Option<(u32, usize)>,
    /// The panels and floating groups, through the framework dock.
    pub(crate) desk: dock::Desk,
    /// The browser panel's state.
    pub(crate) browser: browser::Browser,
    /// The pattern selector's list is down.
    pub(crate) patterns_open: bool,
    /// The keyboard's line in each column of the welcome window.
    pub(crate) welcome_leads: [Option<usize>; 3],
    /// The File settings window's state.
    pub(crate) file_settings: file_settings::State,
    /// The scripts window's prompt.
    pub(crate) script_prompt: scripts::Prompt,
    /// The one pick the host has outstanding, and what its answer runs.
    pub(crate) pick: Option<(craft::host::PickId, dialogs::Then)>,
    /// Every hosted dialog of the app.
    pub(crate) dialogs: craft::ui::dialog::DialogHost,
    /// What the open dialogs go on to run, the pick asked for and the chosen exit.
    pub(crate) pending: dialogs::Pending,
}

impl LoopcraftApp {
    /// Show the last update's result once the native window begins drawing.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn show_update_outcome_on_start(&mut self) {
        self.updates.startup();
    }

    pub fn new(session: Session) -> Self {
        #[cfg(test)]
        rig::scratch_data();
        let platform = Platform::current();
        let defs: Vec<CommandDef> = COMMANDS.iter().map(|c| command_def(c, platform)).collect();
        // The panels' command sets (playlist, piano roll, audio and automation editors) are joined to
        // this catalog by the runtime, under their own scopes, from their derive.
        let keymap = Keymap::new(defs.clone(), Scopes::new(), platform).with_overrides(shortcut_overrides(&prefs::stored().shortcuts, platform));
        // A refused catalog leaves every engine shortcut and menu state out: the hint well says why.
        // Alt+F8 is the browser's key, as in every version of the app: the framework's keyboard
        // resize of a floating window gives it up (its title-row menu still offers Size).
        let (catalog, status) = match AppCatalog::new(defs, 1) {
            Ok(catalog) => (Some(catalog.replace_defaults(WindowCommand::Size.id(), Vec::new())), String::new()),
            Err(error) => (None, format!("The commands' shortcuts and menu states are not available: {error}")),
        };
        let desk = dock::Desk::from_view(&session.view);
        let app = craft::host::AppInfo { id: "loopcraft", name: "LoopCraft", version: env!("CARGO_PKG_VERSION") };
        LoopcraftApp {
            #[cfg(not(target_arch = "wasm32"))]
            updates: Default::default(),
            session,
            control: None,
            chrome: false,
            status,
            notice: String::new(),
            transport: Transport::default(),
            meters: Vec::new(),
            mixer: mixer::State::default(),
            plugin_windows: Vec::new(),
            plugins_held: Held::default(),
            piano: piano::View::default(),
            playlist: playlist::View::default(),
            curves: autocurve::Picked::default(),
            now: 0.0,
            recovery: false,
            last_autosave: 0.0,
            recording: false,
            lead: LeadIn::None,
            pass: (false, 0.0),
            held: Vec::new(),
            pedal: Vec::new(),
            sustained: Vec::new(),
            bent: None,
            keymap,
            catalog,
            commands: Tracked::default(),
            host: Arc::new(craft::host::Host::builder(app).build()),
            #[cfg(not(target_arch = "wasm32"))]
            file_panels: None,
            recorder: None,
            plugin_host: None,
            capture_wanted: false,
            take: None,
            rec: recording::State::default(),
            waited: false,
            heard: Snapshot::default(),
            load_meter: toolbar::LoadMeter::default(),
            settings: settings::State::new(),
            controllers: controllers::State::default(),
            jobs: jobs::State::default(),
            rack_graph: false,
            rack_graph_kind: rack::Graph::default(),
            plugin_pages: Default::default(),
            pad_selected: Default::default(),
            pad_copied: None,
            desk,
            browser: Default::default(),
            patterns_open: false,
            welcome_leads: welcome::LEADS_ON_OPEN,
            file_settings: Default::default(),
            script_prompt: Default::default(),
            pick: None,
            dialogs: craft::ui::dialog::DialogHost::new(),
            pending: Default::default(),
        }
    }

    /// For hosts that open the window without decorations: LoopCraft draws its own title bar.
    pub fn with_custom_chrome(mut self) -> Self {
        self.chrome = true;
        self
    }

    /// Offers to recover work left behind by a session that did not end cleanly, and keeps a
    /// recovery copy of this one. For hosts with a real user (not the snapshot harness).
    pub fn with_recovery(mut self) -> Self {
        self.recovery = true;
        // Asks only when a recovery copy is there.
        dialogs::offer_recovery(&mut self);
        self
    }

    /// Installs the framework runtime and the app's glyphs on the eframe context, chained after
    /// [`LoopcraftApp::new`]: the one install body, `install_on` with the host's window system.
    pub fn install(self, cc: &eframe::CreationContext<'_>) -> Result<Self, craft::ui::InstallError> {
        #[cfg(not(target_arch = "wasm32"))]
        let windows = embed::listed_monitors(cc);
        // The running platform's services: in the browser it answers none and lists no monitors.
        #[cfg(target_arch = "wasm32")]
        let windows: Arc<dyn craft::window::system::WindowSystem> = Arc::new(craft::window::system::SystemWindows);
        self.install_on(&cc.egui_ctx, windows)
    }

    /// The install body: runs `embed::install` with the app's spec and fonts on `ctx`, then
    /// registers the glyphs before the first pass. It installs no root values: the root env goes
    /// in every frame through [`LoopcraftApp::before_input`].
    pub(crate) fn install_on(self, ctx: &egui::Context, windows: Arc<dyn craft::window::system::WindowSystem>) -> Result<Self, craft::ui::InstallError> {
        let spec = craft::ui::InstallSpec::new(craft::host::target::ShellInfo::current(), windows).app_id(APP_ID);
        // In the browser the page opens links itself.
        #[cfg(not(target_arch = "wasm32"))]
        let spec = spec.open_links(craft::platform::open::open_external);
        let _fonts = embed::install(ctx, spec, &theme::fonts(&craft::ui::fonts::I18nScripts))?;
        glyphs::register();
        Ok(self)
    }

    /// The one pre-input step: runs the commands the last frame fired, hands the runtime this
    /// frame's root env, command states, bindings and host, then queues the control channel's
    /// input requests. Called once a frame, before its first pass (eframe's `raw_input_hook`, the
    /// rig, the snapshot example and the perf rig), so nothing here runs twice when a pass reruns.
    pub fn before_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let platform = craft::keymap::egui::platform(ctx);
        embed::before_input(ctx, |output| {
            #[cfg(test)]
            {
                let thread = std::thread::current();
                let test = thread.name().unwrap_or("?").rsplit("::").next().unwrap_or("?").to_string();
                if test.starts_with("journey_") {
                    for fired in output.fired.iter() {
                        let id = fired.command.id.as_str();
                        if id.starts_with("edit.") || id.starts_with("window.") || id.starts_with("view.") {
                            eprintln!("DIAG {test}: fired {id} phase {:?}", fired.phase);
                        }
                    }
                }
            }
            // A shortcut or a menu row of an engine command: menu-style, so a path is asked for.
            for fired in output.fired.iter().filter(|fired| matches!(fired.phase, FirePhase::Press | FirePhase::Repeat)) {
                if let Some(command) = COMMANDS.iter().find(|c| c.id == fired.command.id) {
                    let params = if fired.command.params.is_object() { fired.command.params.clone() } else { json!({}) };
                    self.invoke_with(command.id, params);
                }
            }
            if let Some((_, error)) = output.open_failures.last() {
                self.status = error.clone();
            }
            let prefs = self.session.prefs();
            // The preferences are the one store of the bindings (`options.shortcut` writes them,
            // from the shortcuts page, the CLI and the control channel alike): the keymap takes
            // them as it is handed over.
            self.keymap.set_overrides(shortcut_overrides(&prefs.shortcuts, platform));
            // Written only when they changed: a write moves the revision every reader of the states
            // runs again on.
            let states = self.command_states();
            if *self.commands != states {
                self.commands.edit(|held| *held = states);
            }
            // A picker open over the desk is a modal layer: the runtime's modal rule keeps the
            // desk's shortcuts from firing under it, with no flag of the app's.
            let mut commands = CommandInput::new().states(&self.commands).overrides(Arc::new(self.keymap.overrides().clone()));
            if let Some(catalog) = &self.catalog {
                commands = commands.catalog(catalog.clone());
            }
            FrameInput::new(theme::root_env(&prefs, RootEnv::new())).commands(commands).host(self.host.clone())
        });
        // The control channel's input requests go in through the window host, which queues them
        // for this frame: `raw` itself is left as the platform gave it.
        let _ = raw;
        self.take_control_input(ctx);
    }

    /// Attaches the framework control channel and, from the launcher, the running server: the app
    /// holds the `Listening`, so the server stops when the app drops.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn attach_control(&mut self, channel: craft::automation::control::ControlChannel, listening: Option<craft::automation::server::Listening>) {
        self.control = Some(control::Control::new(channel, listening));
    }

    /// Attaches the framework control channel. The browser runs no server.
    // The control server is native only, so there is no `Listening` to hold here.
    #[cfg(target_arch = "wasm32")]
    pub fn attach_control(&mut self, channel: craft::automation::control::ControlChannel) {
        self.control = Some(control::Control::new(channel));
    }

    /// The status line text: the last error, a notice, the lead-in, what the hovered control does
    /// (its tooltip or command hint, whether or not tooltips show); at rest, how far into the song
    /// the playhead is. In that priority.
    pub(crate) fn hint(&self, ctx: &egui::Context) -> String {
        let lead = match self.lead {
            LeadIn::None => "",
            LeadIn::Count => "Counting in: recording starts after one bar",
            LeadIn::Input => "Waiting for input: the first note or sound starts recording",
        };
        if !self.status.is_empty() {
            self.status.clone()
        } else if !self.notice.is_empty() {
            self.notice.clone()
        } else if !lead.is_empty() {
            lead.to_string()
        } else if let Some(hovered) = craft::ui::contract::tooltip::hovered_hint(ctx) {
            hovered.to_string()
        } else {
            let secs = self.session.secs_at(self.transport.tick);
            format!("{}:{:02}:{:02}", (secs / 60.0) as u32, (secs % 60.0) as u32, (secs.fract() * 100.0) as u32)
        }
    }

    /// The app's keymap, for the live shortcuts page.
    pub(crate) fn keymap(&mut self) -> &mut Keymap {
        &mut self.keymap
    }

    /// Replaces the file service of the app's host: the platform service, or a scripted one.
    /// Without a call the app keeps the platform's.
    pub fn attach_files(&mut self, files: Arc<dyn craft::host::Files>) {
        self.host = Arc::new(self.host.with_files(files));
    }

    /// For hosts whose file service is the native one: the main-thread half that shows the
    /// system's choosers and the replace question, pumped once a frame after the UI pass.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn attach_file_panels(&mut self, panels: craft::dialogs::service::FilePanels) {
        self.file_panels = Some(panels);
    }

    /// Asks the host to pick a file for `dialog`; the answer runs `then` in the pass it arrives
    /// (`dialogs::show`), and a cancel drops it. One pick is outstanding: a second replaces it.
    // The request goes out in `dialogs::show`, through the frame's host (the same `Arc` as
    // `self.host`), which also forgets the pick it replaces: one place sends picks.
    pub(crate) fn pick(&mut self, dialog: FileDialog, then: dialogs::Then) {
        self.pending.ask_file(dialog, then);
    }

    /// For hosts with an audio input: Options ▸ Record audio input captures it into the playlist.
    pub fn attach_audio_recorder(&mut self, recorder: Box<dyn AudioRecorder>) {
        self.recorder = Some(recorder);
    }

    /// For hosts with a real user and audio devices: the saved preferences apply from the start
    /// (theme and options here, the audio settings through `host`) and are kept on exit.
    pub fn attach_audio_settings(&mut self, host: Box<dyn AudioSettingsHost>) {
        self.session.apply_prefs(&loopcraft_engine::prefs::stored());
        self.settings.attach(host);
    }

    /// For hosts that can read the system's accessibility settings: interface scale, high contrast
    /// and reduce motion follow them, from the first frame and whenever they change, unless the
    /// user set them in Settings.
    pub fn with_system_settings(mut self, host: Box<dyn SystemSettingsHost>) -> Self {
        self.settings.attach_system(host);
        self
    }

    /// For hosts with MIDI input ports: the ones switched on in the settings play the selected
    /// channel, as the typing keyboard does.
    pub fn attach_midi_input(&mut self, host: Box<dyn midi::MidiInputHost>) {
        self.settings.attach_midi(host);
    }

    /// For hosts with MIDI output ports: the one chosen in the settings is sent the notes that
    /// play and the clock (Options ▸ Enable MIDI output, Enable MIDI master sync).
    pub fn attach_midi_output(&mut self, host: Box<dyn midi::MidiOutputHost>) {
        self.settings.attach_midi_output(host);
    }

<<<<<<< HEAD
    /// For hosts that load installed plugins: their editors show from the plugins' windows. Both
    /// the installed plugins and a test's fixture host attach here.
    pub fn attach_plugin_host(&mut self, host: Box<dyn PluginHost>) {
        self.plugin_host = Some(host);
    }

    /// The states the menus and the desk's keys show of the engine's commands: the switches on or
    /// off, undo and redo as the history allows, and Last tweaked naming what was tweaked. A
    /// command with nothing to say resolves enabled under its own label.
    fn command_states(&self) -> CommandStates {
        let session = &self.session;
        let mut states = CommandStates::new();
        for c in COMMANDS.iter() {
            let checked = session.checked(c.id).or_else(|| session.controllers.checked(c.id)).or_else(|| loopcraft_engine::workspace::checked(c.id));
            let enabled = match c.id {
                "edit.undo" => session.can_undo(),
                "edit.redo" => session.can_redo(),
                _ => true,
            };
            let tweaked = session.controllers.last_tweaked.as_ref().filter(|_| c.id == "tools.lastTweaked");
            if checked.is_none() && enabled && tweaked.is_none() {
                continue;
            }
            let mut state = CommandState::new().enabled(enabled);
            if let Some(on) = checked {
                state = state.checked(on);
            }
            if let Some(tweak) = tweaked {
                state = state.title(format!("{}: {}", c.label, tweak.label));
            }
            states.set(CommandRef::new(c.id), state);
        }
        states
=======
    /// Installs the app's fonts and active theme on `ctx` before the first pass so the first
    /// rendered frame draws the workspace immediately instead of presenting a blank frame.
    pub fn with_context(mut self, ctx: &egui::Context) -> Self {
        theme::install_fonts(ctx);
        theme::set(self.session.view.theme);
        theme::install(ctx);
        // The interface scale is LoopCraft's (Settings, or the system's): egui's own zoom keys
        // would change it behind the setting's back.
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        // Interface scale, high contrast and reduce motion as known now, before the first pass.
        settings::follow(&mut self, ctx, true);
        self.styled = true;
        self.fonts_ready = true;
        self
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
    }

    /// Ends the take and keeps what it captured in the playlist: the channels the input
    /// settings pick, moved earlier by the round trip ([`recording`]).
    fn end_take(&mut self) {
        let (Some(pos), Some(recorder)) = (self.take.take(), self.recorder.as_mut()) else { return };
        let (waited, stopped, saved) = (std::mem::take(&mut self.waited), recorder.stop(), loopcraft_engine::prefs::stored());
        let kept = stopped.and_then(|mut file| {
            let committed = file.read().and_then(|audio| {
                let audio = recording::chosen(audio, saved.input_channel as usize, saved.input_stereo, saved.mono_files);
                let (start, take) = self.take_plan(pos, audio.sample_rate, waited);
                self.session.commit_take(if waited { heard(audio) } else { audio }, start, &take)
            });
            match committed {
                Ok(_) => Ok(file.trouble().map(str::to_string)),
                // Kept it could not be for want of disk: what was recorded stays where it is.
                Err(loopcraft_engine::Error::Io(e)) if file.frames() > 0 => Err(format!("{e}. The take is kept as it was recorded, in {}", file.keep())),
                Err(e) => Err(e.to_string()),
            }
        });
        match kept {
            Ok(Some(trouble)) => self.status = format!("Audio recording: {trouble}"),
            Ok(None) if self.rec.clipped => self.status = "The input clipped during this take: turn it down and record the take again".into(),
            Ok(None) => self.status.clear(),
            Err(e) => self.status = format!("Audio recording: {e}"),
        }
    }

    /// The song moves: it plays, and is past any count-in or wait for input.
    fn rolling(&self) -> bool {
        self.transport.playing && self.lead == LeadIn::None
    }

    /// Audio recording: with Record armed and Options ▸ Record audio input on, capture runs for
    /// as long as the song plays, and the take lands where the song was when capture began,
    /// moved earlier by the round trip (the engine's `recording` module says what that leaves).
    /// A count-in is not captured; a wait for input is, as the input may be what ends it.
    fn record_audio(&mut self) {
        if self.session.record_audio && self.recorder.is_none() {
            self.exec("options.recordAudio", json!({"on": false}));
            self.status = "Recording audio needs an audio input: it is not available in this version of LoopCraft".into();
        }
        // A cancelled recording lets its take go, and its file with it.
        if std::mem::take(&mut self.session.live.cancelled)
            && let (Some(_), Some(recorder)) = (self.take.take(), self.recorder.as_mut())
        {
            let _ = recorder.stop();
        }
        self.follow_input();
        let waiting = self.lead == LeadIn::Input;
        if waiting && self.take.is_some() && self.rec.level > INPUT_THRESHOLD {
            self.session.with_renderer(|r| r.go());
        }
        let want = self.recording && self.session.record_audio && self.transport.playing && self.lead != LeadIn::Count;
        if want == std::mem::replace(&mut self.capture_wanted, want) {
            return;
        }
        if !want {
            self.end_take();
        } else if !self.session.song_mode {
            self.status = "Audio is recorded into the playlist: switch to song mode (L)".into();
        } else if self.recorder.is_some() {
            match self.start_capture() {
                // Read once the device is open: opening it takes a moment, and the song plays on.
                Ok(()) => {
                    let pos = self.session.with_renderer(|r| r.pos_ticks());
                    (self.take, self.waited) = (Some(pos), waiting);
                    (self.rec.started, self.rec.lap, self.rec.clipped) = (self.now, self.session.looped(pos), false);
                }
                Err(e) => self.status = format!("Audio recording did not start: {e}. Choose an input under Options > Audio settings"),
            }
        }
    }

    /// Kept for the panels whose controls have no automation key of their own yet (sh.A5, which
    /// removes it once the last of them has one): a control's key is its `automation_key`, read
    /// from the access tree, so nothing is recorded here.
    // PLAN: sh.A4 removes the widget list this wrote into, and note 6 keeps `register`/`register_in` until the integration step; until then they record nothing.
    pub(crate) fn register(&mut self, id: &str, rect: egui::Rect) {
        let _ = (id, rect);
    }

    /// As [`Self::register`], for a control laid out by `ui`: the access tree says whether a
    /// scroll area has it out of sight.
    pub(crate) fn register_in(&mut self, ui: &egui::Ui, id: &str, rect: egui::Rect) {
        let _ = ui;
        self.register(id, rect);
    }

    /// Whether `key` is for the tool window `id`: it was pressed, the window is the one in front,
    /// and nothing with a better claim to the key is up (a field being typed in, a layer that takes
    /// keys: a menu, a dialog, a picker; a drag in flight). The key is used up, so one press reaches
    /// one window. A frame's key events reach only its first pass, so a pass run again sees no key.
    /// Kept for the tool windows that still ask it until sh.A5 removes it.
    pub(crate) fn keyed(&self, ctx: &egui::Context, id: egui::Id, key: egui::Key) -> bool {
        use craft::ui::runtime::egui::areas::{FloatingWindow, floating_front_to_back};
        use craft::ui::runtime::overlay::{OpenFilter, any_open, open_popups};
        // Asked by every open window every pass: the key itself comes first.
        if !ctx.input(|i| i.key_pressed(key)) || craft::ui::runtime::drag::active::<DragPayload>(ctx).is_some() {
            return false;
        }
        // A picker or a dialog over the desk is a modal layer: no flag of the app's is read. (Not
        // `OpenFilter::Keys`, which counts a floating dock panel too.)
        if ctx.egui_wants_keyboard_input() || any_open(ctx, OpenFilter::Modal) || !open_popups(ctx).is_empty() || self.dialogs.shows_modal() {
            return false;
        }
        // The window in front, from the framework's report of the floating windows shown in this
        // pass, front first (a tool window is in it as a modeless dialog, by its own id).
        let front = floating_front_to_back(ctx).first().copied();
        front == Some(FloatingWindow::Dialog(id)) && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key))
    }

    /// Escape closes the tool window in front: every such window asks this of itself once shown.
    pub(crate) fn escaped(&self, ctx: &egui::Context, id: egui::Id) -> bool {
        self.keyed(ctx, id, egui::Key::Escape)
    }

    /// Enter is the primary button of the tool window in front, for the windows that have one.
    pub(crate) fn entered(&self, ctx: &egui::Context, id: egui::Id) -> bool {
        self.keyed(ctx, id, egui::Key::Enter)
    }

    /// Runs a command; an error lands in the hint well instead of interrupting the user.
    pub(crate) fn exec(&mut self, id: &str, params: Value) -> Option<Value> {
        self.notice.clear();
        match self.session.execute(id, &params) {
            Ok(v) => {
                // What the command did but warns about (a file it could not read or play) is shown
                // as an error would be: the command still did what it could.
                let warned: Vec<&str> = v["warnings"].as_array().map_or(Vec::new(), |w| w.iter().filter_map(Value::as_str).collect());
                self.status = warned.join("; ");
                // A plugin added by hand opens its editor. (A command from outside does not come
                // this way, and a channel made for a file is not asked to show its knobs.)
                let added = match id {
                    "channel.add" if params.get("sample").is_none() => v["id"].as_u64().map(|id| PluginTarget::Channel(id as u32)),
                    "mixer.addEffect" => {
                        let insert = params["insert"].as_u64().map_or(self.session.insert, |insert| insert as usize);
                        v["slot"].as_u64().map(|slot| PluginTarget::Effect(insert, slot as usize))
                    }
                    "plugin.addInstalled" => match (v["id"].as_u64(), v["insert"].as_u64(), v["slot"].as_u64()) {
                        (Some(id), ..) => Some(PluginTarget::Channel(id as u32)),
                        (None, Some(insert), Some(slot)) => Some(PluginTarget::Effect(insert as usize, slot as usize)),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(target) = added {
                    self.open_plugin(target);
                }
                // What a MIDI import left out of the file is said, however it was started (the
                // dialog, a drop, a one-part file the dialog imports at once, or after the question
                // about unsaved work).
                if matches!(id, "file.importMidi" | "view.midiImport")
                    && let Some(report) = midiimport::report(&v)
                {
                    self.notice = report;
                }
                Some(v)
            }
            Err(e) => {
                self.status = e.to_string();
                None
            }
        }
    }

    /// The snap grid in ticks: `auto` is the calling editor's own grid.
    pub(crate) fn snap_grid(&self, auto: u32, bar: u32) -> u32 {
        grid::snap_cell(self.session.view.snap, auto, self.session.project.beat_ticks(), bar)
    }

    /// Menu-style invocation: commands that need a path ask the host's file dialog first.
    pub fn invoke(&mut self, id: &str) {
        self.invoke_with(id, json!({}));
    }

    /// [`Self::invoke`] with parameters (an object) that are known already: a path among them is
    /// not asked for.
    pub(crate) fn invoke_with(&mut self, id: &str, mut params: Value) {
        let dialog = match id {
            "file.open" => Some((FileDialog::Open, "file.open")),
            "file.saveAs" => Some((FileDialog::Save, "file.saveAs")),
            "file.save" if self.session.path.is_none() => Some((FileDialog::Save, "file.save")),
            "file.importSample" => Some((FileDialog::ImportAudio, "file.importSample")),
            "file.importMidi" => Some((FileDialog::ImportMidi, "file.importMidi")),
            "file.exportZip" => Some((FileDialog::ExportZip, "file.exportZip")),
            "file.openZip" => Some((FileDialog::OpenZip, "file.openZip")),
            _ => None,
        };
        let pick = dialog.filter(|_| params.get("path").is_none());
        // The answer to the unsaved question, or a pick's word that the guard passed before it, is
        // for this call only.
        let confirmed = self.pending.take_confirmed();
        // Anything that throws the open project away asks first when there is unsaved work.
        // (Every demo song and starter template has a command of its own under these two ids.)
        let discards = matches!(id, "file.new" | "file.open" | "file.revert" | "file.exit" | "file.recent" | "file.restoreBackup")
            || id.starts_with("file.newFromTemplate")
            || id.starts_with("file.openDemo")
            || (id == "file.importMidi" && params["mode"] == "newProject");
        // So does anything that would leave a render in the background behind.
        if discards && self.session.jobs.busy() {
            dialogs::ask_jobs(self, id, params);
            return;
        }
        if discards {
            // A take in progress belongs to the project that is about to go.
            self.end_take();
        }
        if discards && self.session.dirty && !confirmed {
            dialogs::ask_unsaved(self, id, params);
            return;
        }
        // In the windows layout a window key on a floating window brings it to the front when it is
        // covered and hides it when it is in front, and on a docked one that a floating window
        // covers it hides the floating window in front; the desk decides both once every floating
        // window of the pass has shown (`Desk::settle`). On a hidden window, or a docked one nothing
        // covers, it shows or hides it as the command does.
        let covered = |desk: &dock::Desk, panel: Panel| desk.is_floating(panel) || desk.front().is_some_and(|front| front != panel);
        if let Some(panel) =
            Panel::of_command(id).filter(|panel| self.session.view.layout == Layout::Windows && self.desk.is_open(*panel) && covered(&self.desk, *panel))
        {
            self.desk.show_window(panel);
            return;
        }
        // Renaming asks for the name first.
        if id == "view.tempoTapper" {
            // The tap is timed here, where the clock is.
            self.exec(id, json!({"seconds": self.now}));
            return;
        }
        if id == "options.project" {
            let title = self.session.project.title.clone();
            self.ask("Project title", &title, "options.project", json!({}));
            return;
        }
        if id == "pattern.timeSignature" {
            let project = &self.session.project;
            let signature = format!("{}/{}", project.beats_per_bar, project.beat_unit);
            self.ask("Time signature", &signature, "pattern.timeSignature", json!({}));
            return;
        }
        if id == "file.saveAsTemplate" {
            self.ask("Template name", "", "file.saveAsTemplate", json!({}));
            return;
        }
        if id == "pattern.set" {
            let pattern = self.session.pattern;
            let name = self.session.project.patterns.get(pattern).map_or(String::new(), |p| p.name.clone());
            self.ask("Rename pattern", &name, "pattern.set", json!({"pattern": pattern}));
            return;
        }
        // Rendering asks how first: the export dialog picks the path once the options are set.
        if export::open(self, id) {
            return;
        }
        // A bounce asked for by hand renders in the background: the render strip shows it.
        if matches!(id, "pattern.quickRender" | "pattern.render" | "pattern.renderAndReplace" | "playlist.consolidate") {
            params["background"] = json!(true);
        }
        // The answer runs this again with the path; the questions above were asked before the pick,
        // so it carries that their guard passed and is not asked twice.
        if let Some((dialog, command)) = pick {
            self.pick(dialog, dialogs::Then::Run(command, params, discards));
            return;
        }
        // A MIDI file is imported in more than one way: its dialog asks how, and runs this again with the answer.
        if let ("file.importMidi", None, Some(path)) = (id, params.get("mode"), params["path"].as_str()) {
            return midiimport::open(self, path);
        }
        // Clipboard commands act on the piano roll's selection (every note when nothing is selected).
        let on_selection = matches!(id, "edit.copy" | "edit.cut" | "note.duplicate");
        if on_selection && !self.piano.selected.is_empty() {
            params["indexes"] = json!(self.piano.selected);
        }
        // The playlist's selection is kept here too.
        if id == "playlist.zoomSelection" {
            params["clips"] = json!(self.playlist.selected);
        }
        // These go by the snap setting, which is kept here.
        if matches!(id, "record.rest" | "tools.dumpScoreLog") {
            params["grid"] = json!(self.snap_grid(STEP, self.session.project.bar_ticks()));
        }
        let result = self.exec(id, params);
        match id {
            "file.exit" => self.pending.request_exit(),
            "edit.cut" => self.piano.selected.clear(),
            "tools.lastTweaked" => {
                let label = result.as_ref().and_then(|tweak| tweak["label"].as_str());
                self.notice = label.map_or("Nothing has been tweaked yet".into(), |l| {
                    format!("Last tweaked: {l} (right-click a control to automate it or link a controller)")
                });
            }
            "edit.paste" | "note.duplicate" => {
                if let Some(result) = result.as_ref().filter(|r| r["indexes"].is_array()) {
                    self.piano.select(piano::indexes_of(result), &self.session.project);
                }
            }
            _ => {}
        }
    }

    /// Opens the one-line prompt; on Enter `command` runs with `params` plus the typed `name`.
    pub(crate) fn ask(&mut self, title: &str, text: &str, command: &'static str, params: Value) {
<<<<<<< HEAD
        dialogs::ask(self, title, text, command, params);
=======
        self.prompt = Some(Prompt { title: title.to_string(), text: text.to_string(), command, params, focused: false });
    }

    /// Whether `preset.save` with these parameters would replace a preset the user has.
    fn replaces_preset(&self, p: &Value) -> bool {
        let (project, session) = (&self.session.project, &self.session);
        let at = |key: &str, selected: usize| p[key].as_u64().map_or(selected, |i| i as usize);
        let plugin = if p.get("slot").is_some() {
            project.mixer.get(at("insert", session.insert)).and_then(|track| track.effects.get(at("slot", 0))).map(|fx| &fx.plugin)
        } else {
            project.channels.get(at("channel", session.channel)).map(|channel| &channel.plugin)
        };
        plugin.zip(p["name"].as_str()).is_some_and(|(plugin, name)| loopcraft_engine::userpresets::find(plugin.kind, name).is_some())
    }

    fn show_prompt(&mut self, ctx: &egui::Context) {
        let Some(mut prompt) = self.prompt.take() else { return };
        self.focus.dialog(egui::Id::new("prompt"));
        let mut done = None;
        egui::Window::new(prompt.title.clone()).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, -60.0]).show(ctx, |ui| {
            ui.add_space(6.0);
            let mut shown = egui::TextEdit::singleline(&mut prompt.text).desired_width(260.0).margin(egui::vec2(8.0, 6.0)).show(ui);
            let edit = shown.response;
            self.register("prompt.text", edit.rect);
            if !prompt.focused {
                // The text comes selected, so that typing replaces it.
                edit.request_focus();
                let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(prompt.text.chars().count()));
                shown.state.cursor.set_char_range(Some(all));
                shown.state.store(ui.ctx(), edit.id);
                prompt.focused = true;
            }
            ui.add_space(6.0);
            // Used up here: the answer to the prompt is not also the answer to a question it raises.
            let (enter, escape) = ui.input_mut(|i| [egui::Key::Enter, egui::Key::Escape].map(|key| i.consume_key(egui::Modifiers::NONE, key)).into());
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                let ok = ui.button("   OK   ");
                self.register("prompt.ok", ok.rect);
                let cancel = ui.button(" Cancel ");
                self.register("prompt.cancel", cancel.rect);
                if ok.clicked() || enter {
                    done = Some(true);
                } else if cancel.clicked() || escape {
                    done = Some(false);
                }
            });
            ui.add_space(6.0);
        });
        match done {
            Some(true) => {
                prompt.params["name"] = json!(prompt.text.trim());
                // Saving over a preset of one's own is asked about first.
                if prompt.command == "preset.save" && self.replaces_preset(&prompt.params) {
                    self.confirm = Some(Confirm::Replace(prompt.params));
                } else {
                    self.exec(prompt.command, prompt.params);
                }
            }
            Some(false) => {}
            None => self.prompt = Some(prompt),
        }
    }

    /// The questions LoopCraft ever interrupts with: unsaved changes before they are lost, renders
    /// still running, work left behind by a session that ended badly, and a preset about to be saved over.
    fn show_confirm(&mut self, ctx: &egui::Context) {
        let Some(confirm) = self.confirm.take() else { return };
        self.focus.dialog(egui::Id::new("confirm"));
        let (title, text, buttons): (&str, String, &[&str]) = match &confirm {
            Confirm::Unsaved(..) => ("Unsaved changes", "This project has changes that are not saved.".into(), &["Save", "Don't save", "Cancel"]),
            Confirm::Replace(params) => {
                ("Replace preset?", format!("You already have a preset called \"{}\".", params["name"].as_str().unwrap_or_default()), &["Replace", "Cancel"])
            }
            Confirm::Jobs(..) => ("Still rendering", "A render is still running in the background.".into(), &["Wait", "Cancel job", "Keep working"]),
            Confirm::Recover => {
                ("Recover your work?", "LoopCraft did not close cleanly last time. The work that was not saved has been kept.".into(), &["Recover", "Discard"])
            }
        };
        let mut picked = None;
        egui::Window::new(title).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, -40.0]).show(ctx, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.label(text);
                ui.add_space(10.0);
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                for (i, label) in buttons.iter().enumerate() {
                    let button = ui.button(format!("  {label}  "));
                    // The padding is for the eye: a screen reader hears the word.
                    widgets::access(self, ui, button.id, |node| node.set_label(*label));
                    self.register(&format!("confirm.{}", label.to_lowercase().replace([' ', '\''], "")), button.rect);
                    if button.clicked() {
                        picked = Some(i);
                    }
                }
            });
            ui.add_space(8.0);
        });
        let pressed = |key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
        if picked.is_none() && pressed(egui::Key::Enter) {
            picked = Some(0);
        } else if picked.is_none() && pressed(egui::Key::Escape) {
            picked = buttons.iter().position(|label| matches!(*label, "Cancel" | "Keep working"));
        }
        match (confirm, picked) {
            (confirm, None) => self.confirm = Some(confirm),
            (Confirm::Unsaved(then, params), Some(0)) => {
                self.invoke("file.save");
                // A cancelled save dialog or a failed save leaves the project dirty: stay put.
                if !self.session.dirty {
                    self.invoke_with(&then, params);
                }
            }
            (Confirm::Unsaved(then, params), Some(1)) => {
                self.confirmed = true;
                self.invoke_with(&then, params);
            }
            (Confirm::Replace(params), Some(0)) => {
                self.exec("preset.save", params);
            }
            (Confirm::Recover, Some(0)) => {
                self.exec("file.recover", json!({}));
            }
            (Confirm::Recover, Some(_)) => {
                self.exec("file.discardRecovery", json!({}));
            }
            // The command runs once the renders have ended (`jobs::show` sees to it), or now without them.
            (Confirm::Jobs(then, params), Some(0)) => self.jobs.after = Some((then, params)),
            (Confirm::Jobs(then, params), Some(1)) => {
                let _ = self.session.cancel_jobs(None);
                self.invoke_with(&then, params);
            }
            (Confirm::Unsaved(..) | Confirm::Replace(_) | Confirm::Jobs(..), Some(_)) => {}
        }
    }

    /// Keeps the recovery copy fresh while there is unsaved work.
    fn autosave(&mut self, ctx: &egui::Context) {
        let every = self.settings.autosave_secs;
        let now = ctx.input(|i| i.time);
        if now - self.last_autosave >= every {
            self.last_autosave = now;
            if let Err(e) = self.session.autosave() {
                self.status = e.to_string();
            }
        }
        if self.session.dirty {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(every));
        }
    }

    fn show_about(&mut self, ctx: &egui::Context) {
        let mut open = self.session.view.about;
        if !open {
            return;
        }
        let id = egui::Id::new("about");
        egui::Window::new("About LoopCraft").id(id).open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(
            ctx,
            |ui| {
                ui.add_space(8.0);
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new("LoopCraft").font(t::display(26.0)).color(t::ACCENT()));
                    ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                    ui.add_space(6.0);
                    ui.label("Beats, patterns and songs. Free and open source,");
                    ui.label("written from scratch in Rust by the ArtCraft team and community.");
                    ui.add_space(8.0);
                    for (id, label, url) in LINKS {
                        let link = ui.link(*label);
                        self.register(&format!("about.{id}"), link.rect);
                        if link.clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(*url));
                        }
                    }
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("MIT OR Apache-2.0. The lettering is Roboto Condensed (SIL OFL 1.1).").color(t::TEXT_DIM()).small());
                    ui.add_space(8.0);
                    // What a bug report needs: the version, the system, the audio engine and the size of the project.
                    let (button, _) = ui.allocate_exact_size(vec2(150.0, 24.0), Sense::hover());
                    let hint = "Copies the version, the system and the state of the audio engine, for a bug report";
                    if widgets::text_button(self, ui, "about.diagnostics", button, "Copy diagnostics", false, hint)
                        && let Some(report) = self.exec("help.diagnostics", json!({}))
                    {
                        ui.ctx().copy_text(serde_json::to_string_pretty(&report).unwrap_or_default());
                        self.notice = "Diagnostics copied".into();
                    }
                });
                let section = ui.collapsing("Contributors", |ui| crate::contributors::show(self, ui));
                self.register("about.contributors", section.header_response.rect);
            },
        );
        self.session.view.about = open && !self.escaped(ctx, id);
    }

    /// Files dropped on the window: packages open, and the rest does what it does out of the
    /// browser (a project opens, a MIDI file is imported, a SoundFont gets its player, audio a sampler).
    fn dropped_files(&mut self, ctx: &egui::Context) {
        let paths: Vec<String> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_string_lossy().into_owned()).filter(|p| !p.is_empty()).collect());
        for path in paths {
            let file = std::path::Path::new(&path);
            if file.extension().and_then(|e| e.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("zip")) {
                self.exec("file.openZip", json!({"path": path}));
            } else {
                self.open_file(&path, loopcraft_engine::library::kind_of(file));
            }
        }
    }

    /// Starts a drag out of the browser.
    pub(crate) fn start_drag(&mut self, payload: DragPayload, label: &str) {
        self.drag = Some(Drag { payload, label: label.to_string(), drop: None, claimed: false, mixer: None });
    }

    /// A panel under a drag out of the browser says what letting go there would do. Returns whether
    /// that is anything, for the panel to mark the place. Nothing means no drop there at all.
    pub(crate) fn offer_drop(&mut self, offer: impl FnOnce(&DragPayload) -> Option<(&'static str, Value)>) -> bool {
        let Some(drag) = &mut self.drag else { return false };
        drag.claimed = true;
        drag.drop = offer(&drag.payload);
        drag.drop.is_some()
    }

    /// The mixer, drawn on `layer` while something is dragged out of the browser: its strips take
    /// what is let go over them where no other window is in front of it.
    pub(crate) fn mixer_under_drag(&mut self, layer: egui::LayerId) {
        if let Some(drag) = &mut self.drag {
            drag.mixer = Some(layer);
        }
    }

    /// The drag out of the browser, once the panels have made their offers: its lettering follows
    /// the pointer, letting go runs the offer and Esc lets it fall. The mixer makes no offer of
    /// its own: an effect goes to the track whose controls are under the pointer, unless a panel in
    /// front of them answered for the place.
    fn finish_drag(&mut self, ctx: &egui::Context) {
        let Some(mut drag) = self.drag.take() else { return };
        let (pos, down, cancel) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down(), i.key_pressed(egui::Key::Escape)));
        let Some(pos) = pos.filter(|_| !cancel) else { return };
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("drag")));
        let mut drop = drag.drop.take();
        // (Docked, the mixer shares the workspace's layer, which no window is over.)
        let mixer_in_front = drag.mixer.take().is_some_and(|mixer| ctx.layer_id_at(pos).is_none_or(|top| top == mixer));
        if !std::mem::take(&mut drag.claimed) && mixer_in_front {
            let strips = self.widgets.iter().filter_map(|(id, rect)| Some((id.strip_prefix("mixer.")?.split('.').next()?.parse::<usize>().ok()?, *rect)));
            let strip = strips.fold(std::collections::BTreeMap::new(), |mut all, (i, rect)| {
                all.entry(i).and_modify(|strip: &mut Rect| *strip = strip.union(rect)).or_insert(rect);
                all
            });
            if let Some((insert, rect)) = strip.into_iter().find(|(_, rect)| rect.contains(pos)) {
                drop = drag.payload.on_mixer(insert);
                if drop.is_some() {
                    p.rect_stroke(rect, 3.0, egui::Stroke::new(1.5, t::ACCENT()), egui::StrokeKind::Inside);
                }
            }
        }
        if !down {
            if let Some((command, params)) = drop {
                self.exec(command, params);
            }
            return;
        }
        ctx.set_cursor_icon(if drop.is_some() { egui::CursorIcon::Copy } else { egui::CursorIcon::NoDrop });
        let galley = p.layout_no_wrap(drag.label.clone(), t::font(12.0), t::TEXT());
        let tag = Rect::from_min_size(pos + vec2(14.0, 12.0), galley.size() + vec2(14.0, 8.0));
        p.rect_filled(tag, 3.0, t::WINDOW_TITLE());
        p.rect_stroke(tag, 3.0, t::line(if drop.is_some() { t::ACCENT() } else { t::BORDER() }), egui::StrokeKind::Inside);
        p.galley(tag.min + vec2(7.0, 4.0), galley, t::TEXT());
        self.drag = Some(drag);
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
    }

    pub(crate) fn open_plugin(&mut self, target: PluginTarget) {
        if !self.plugin_windows.contains(&target) {
            self.plugin_windows.push(target);
        }
    }

<<<<<<< HEAD
=======
    fn shortcuts(&mut self, ctx: &egui::Context) {
        // A text field keeps every key but the ones with Ctrl; a focused control keeps the bare
        // keys, which press and adjust it (the rule is `focus`'s).
        let (typing, focused) = (ctx.text_edit_focused(), ctx.egui_wants_keyboard_input());
        let revision = prefs::revision();
        if self.bound.0 != Some(revision) {
            // The piano roll grid's commands run from its own keys only (`piano`), while it has the keyboard.
            let everywhere = COMMANDS.iter().filter(|c| !loopcraft_engine::gridkeys::on_grid(c.id));
            let commands = everywhere.filter_map(|c| Some((control::parse_shortcut(&prefs::shortcut_of(c.id))?, Bound::Command(c.id))));
            let scripts = prefs::script_shortcuts().into_iter().filter_map(|(name, keys)| Some((control::parse_shortcut(&keys)?, Bound::Script(name))));
            let mut bound: Vec<_> = commands.chain(scripts).collect();
            // Most modifiers first: Ctrl+Shift+Z must win over Ctrl+Z.
            bound.sort_by_key(|(s, _)| std::cmp::Reverse(u8::from(s.modifiers.shift) + u8::from(s.modifiers.alt) + u8::from(s.modifiers.command)));
            self.bound = (Some(revision), bound);
        }
        // A key the typing keyboard plays is the piano's, whatever letter the layout prints on it.
        let piano = self.piano_keys(ctx);
        // Lent out while the commands run: they borrow the whole app.
        let bound = std::mem::take(&mut self.bound.1);
        for (shortcut, target) in &bound {
            let shortcut = *shortcut;
            if !shortcut.modifiers.any() && piano.contains(&shortcut.logical_key) {
                continue;
            }
            // Over the playlist, cut, copy, paste and duplicate are the playlist's; over the audio editor, its own.
            if let Bound::Command(id) = target
                && (self.playlist.claims(ctx, id) || audioedit::claims(ctx, id))
            {
                continue;
            }
            // (A canvas has nothing for Space to press: there it plays, as it does with nothing focused.)
            let own = focused && !focus::passes(&shortcut) && !(self.focus.on_canvas() && shortcut.logical_key == egui::Key::Space);
            let kept = if typing { !shortcut.modifiers.command } else { own };
            if kept || !ctx.input_mut(|i| i.consume_shortcut(&shortcut)) {
                continue;
            }
            match target {
                Bound::Command(id) => self.invoke(id),
                Bound::Script(name) => scripts::run(self, name),
            }
        }
        self.bound.1 = bound;
    }

>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
    /// One event of the note-recording pass (the engine's `recopts` module): everything a take
    /// records is one undo step.
    fn record(&mut self, mut event: Value) {
        event["drag"] = json!("take");
        self.exec("record.pass", event);
    }

    /// Follows the pass of note recording over the playing pattern, so the session knows where
    /// it begins, wraps and ends: what Blend and Loop record make of that is its business. A
    /// playhead that went back is taken for a wrap.
    fn record_pass(&mut self) {
        let (tick, on) = (self.transport.tick, self.recording && self.rolling() && !self.session.song_mode);
        let (was, last) = std::mem::replace(&mut self.pass, (on, tick));
        self.record(match (was, on) {
            (false, true) => json!({"from": tick}),
            (true, true) if tick < last => json!({"to": self.session.project.pattern_len(self.session.pattern), "from": 0}),
            (true, false) => json!({"to": last}),
            _ => return,
        });
    }

    /// A key of the typing keyboard or of a MIDI keyboard going down (`on`) or coming up, on the
    /// selected channel. While a MIDI keyboard's sustain pedal is down a key let go keeps sounding
    /// (and recording) until the pedal lifts ([`Self::pedal`]); struck again, it ends and starts
    /// over. `vel` (0–1) is how hard the key was struck; keys with no touch leave it to the engine.
    fn play(&mut self, note: u8, on: bool, vel: Option<f32>) {
        let sustained = self.sustained.iter().position(|key| *key == note).map(|at| self.sustained.swap_remove(at));
        if on && sustained.is_some() {
            self.sound(note, false, None);
        } else if !on && !self.pedal.is_empty() && self.held.iter().any(|held| held.0 == note) {
            self.sustained.push(note);
            return;
        }
        self.sound(note, on, vel);
    }

    /// The sustain pedal of MIDI channel `channel` went down, or came up: with no pedal down any
    /// more, the keys they held end.
    fn pedal(&mut self, channel: u8, down: bool) {
        self.pedal.retain(|c| *c != channel);
        if down {
            self.pedal.push(channel);
        } else if self.pedal.is_empty() {
            for key in std::mem::take(&mut self.sustained) {
                self.sound(key, false, None);
            }
        }
    }

    /// A key going down or up as [`Self::play`] has it, the pedal aside. With Record armed and a
    /// pattern playing, what is played is written into that pattern, snapped to the grid; what
    /// else a key does while recording (starting a song that waits for input, step edit) is the
    /// engine's `record.key`.
    fn sound(&mut self, note: u8, on: bool, vel: Option<f32>) {
        let (tick, rolling, now) = (self.transport.tick, self.rolling(), self.now);
        let grid = self.snap_grid(STEP, self.session.project.bar_ticks());
        let key = |channel: usize| json!({"channel": channel, "key": note, "on": on, "vel": vel, "seconds": now, "grid": grid});
        match (on, self.held.iter().position(|h| h.0 == note)) {
            (true, None) => {
                let channel = self.session.channel;
                self.exec("record.key", key(channel));
                self.held.push((note, channel, tick, vel));
            }
            (false, Some(at)) => {
                let (note, channel, start, vel) = self.held.remove(at);
                self.exec("record.key", key(channel));
                if self.recording && rolling {
                    if self.session.song_mode {
                        self.status = "Recording writes into a pattern: switch to pattern mode (L)".into();
                        return;
                    }
                    // A note held across the loop point ends at the pattern's end.
                    let end = if tick < start { f64::from(self.session.project.pattern_len(self.session.pattern)) } else { tick };
                    let begin = grid::snap(start as f32 + grid as f32 / 2.0, grid);
                    let len = (grid::snap((end - start) as f32 + grid as f32 / 2.0, grid)).max(grid);
                    self.record(json!({"channel": channel, "start": begin, "key": note, "len": len, "vel": vel}));
                }
            }
            _ => {}
        }
    }

    /// Notes from the MIDI inputs play and record as the typing keyboard's do, at their own
    /// velocity through their port's curve (Settings ▸ MIDI), whether or not the typing keyboard
    /// is on. The sustain pedal holds keys let go, the pitch wheel bends the selected channel and
    /// key pressure goes to its hosted instrument. Controllers move what they are linked to (a
    /// linked wheel or pedal then neither bends nor holds); an external clock moves the transport.
    fn midi_input(&mut self) {
        // The wheel bends the selected channel: one bent before goes back to its middle.
        if let Some((old, _)) = self.bent.filter(|(old, _)| *old != self.session.channel) {
            self.bent = None;
            self.exec("channel.bend", json!({"channel": old, "amount": 0}));
        }
        // shortcut: notes are taken once a frame, so they sound up to a frame late; hand them to
        // the renderer from the MIDI thread when that is too loose.
        let (mut moved, mut pressed, mut bend) = (Vec::<(midi::MidiControl, usize)>::new(), Vec::<(Option<u8>, f32)>::new(), None);
        let mut routing = None;
        for (port, event) in self.settings.midi_events() {
            match event {
                midi::MidiEvent::Note(note) if perform::midi(self, note) => {}
                midi::MidiEvent::Note(note) => {
                    let vel = prefs::velocity_of(&port).apply(note.vel);
                    self.play(note.key, vel > 0, Some(f32::from(vel) / 127.0));
                }
                midi::MidiEvent::Control(control) => {
                    let routing = routing.get_or_insert_with(|| controllers::Routing::new(self));
                    let route = routing.route(&self.session.project, &control);
                    if route.sent {
                        // A sweep is many messages: only where each controller stands by now is
                        // acted on, in the order they first moved, as long as nothing is learned
                        // in between (that can change what the rest of the sweep moves).
                        let at = (control.channel, control.cc, routing.learned);
                        match moved.iter_mut().find(|(m, learned)| (m.channel, m.cc, *learned) == at) {
                            Some(m) => m.0 = control,
                            None => moved.push((control, routing.learned)),
                        }
                    }
                    match (route.linked, control.pedal()) {
                        (false, Some(down)) => self.pedal(control.channel, down),
                        (false, None) => bend = control.bend().map(|amount| (amount, control.channel)).or(bend),
                        // Taken by a link, the pedal lets go of what it held and the wheel of its bend.
                        (true, Some(_)) if self.pedal.contains(&control.channel) => self.pedal(control.channel, false),
                        (true, None) if control.bend().is_some() && self.bent.is_some_and(|(_, wheel)| wheel == control.channel) => {
                            bend = bend.or(Some((0.0, control.channel)));
                        }
                        (true, _) => {}
                    }
                }
                midi::MidiEvent::Pressure { key, value, .. } => {
                    pressed.retain(|p| p.0 != key);
                    pressed.push((key, value));
                }
                midi::MidiEvent::Sync { message, micros } => controllers::clocked(self, message, micros),
            }
        }
        if let Some((amount, wheel)) = bend {
            let channel = self.session.channel;
            self.bent = (amount != 0.0).then_some((channel, wheel));
            self.exec("channel.bend", json!({"channel": channel, "amount": amount, "drag": "wheel"}));
        }
        for (key, amount) in pressed {
            self.exec("channel.pressure", json!({"channel": self.session.channel, "key": key, "amount": amount, "drag": "pressure"}));
        }
        controllers::moved(self, &moved.into_iter().map(|(control, _)| control).collect::<Vec<_>>());
    }

<<<<<<< HEAD
    /// What the MIDI keyboards do this frame, and what the hosted plugins left for this thread.
    /// The typing keyboard plays in the root pass, where the keys no component took are known
    /// ([`Self::typing_keyboard`]).
    fn keyboards(&mut self) {
=======
    /// What the keyboards do this frame. A shortcut cell that is waiting for its combination
    /// takes the computer keyboard whole.
    fn keyboards(&mut self, ctx: &egui::Context) {
        self.forget_said();
        if !settings::capture(self, ctx) {
            self.shortcuts(ctx);
            focus::keys(self, ctx);
            self.typing_keyboard(ctx);
        }
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
        self.midi_input();
        if let Some(host) = self.plugin_host.as_mut() {
            host.idle();
        }
    }

    /// The computer keyboard as a two-octave piano for the selected channel: Z S X D C… from C5,
<<<<<<< HEAD
    /// Q 2 W 3 E… from C6 (see [`Self::play`]). It plays the keys of this pass that no component
    /// claimed (a field being typed in, a focused control and a shortcut keep theirs). A frame's
    /// key events reach only its first pass, so a pass run again plays no key twice.
    fn typing_keyboard(&mut self, ctx: &egui::Context) {
        use egui::Key as K;
        const KEYS: [(K, u8); 25] = [
            (K::Z, 0),
            (K::S, 1),
            (K::X, 2),
            (K::D, 3),
            (K::C, 4),
            (K::V, 5),
            (K::G, 6),
            (K::B, 7),
            (K::H, 8),
            (K::N, 9),
            (K::J, 10),
            (K::M, 11),
            (K::Q, 12),
            (K::Num2, 13),
            (K::W, 14),
            (K::Num3, 15),
            (K::E, 16),
            (K::R, 17),
            (K::Num5, 18),
            (K::T, 19),
            (K::Num6, 20),
            (K::Y, 21),
            (K::Num7, 22),
            (K::U, 23),
            (K::I, 24),
        ];
        // A field being typed in keeps its keys.
        if !self.session.typing_keyboard || ctx.text_edit_focused() {
            return;
        }
        let events: Vec<(K, bool)> = craft::ui::runtime::keys::unclaimed_events(ctx)
            .into_iter()
            .filter_map(|e| match e {
                egui::Event::Key { key, pressed, repeat: false, modifiers, .. } if !modifiers.any() => Some((key, pressed)),
                _ => None,
            })
            .collect();
        for (key, pressed) in events {
            if let Some((_, offset)) = KEYS.iter().find(|(k, _)| *k == key) {
                self.play(loopcraft_project::ROOT_KEY + offset, pressed, None);
            }
        }
    }

    /// What the renderer reported since the last frame: the transport, the record markers and the
    /// meters. Once a frame, from `logic`.
=======
    /// Q 2 W 3 E… from C6 (see [`Self::play`]). The keys are where those are on a US keyboard,
    /// whatever the system's layout prints on them, so QWERTZ and AZERTY play the same shape.
    fn typing_keyboard(&mut self, ctx: &egui::Context) {
        if !self.session.typing_keyboard || ctx.text_edit_focused() {
            return;
        }
        let events: Vec<(u8, bool)> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key { key, physical_key, pressed, repeat: false, modifiers } if !modifiers.any() => {
                        Some((typing_note(*key, *physical_key)?, *pressed))
                    }
                    _ => None,
                })
                .collect()
        });
        for (offset, pressed) in events {
            self.play(loopcraft_project::ROOT_KEY + offset, pressed, None);
        }
    }

    /// The keys pressed this frame that the typing keyboard plays, by the name they are pressed
    /// under: a shortcut with no modifier on one of those (L where Colemak prints it on the U
    /// key) leaves it to the piano.
    fn piano_keys(&self, ctx: &egui::Context) -> Vec<egui::Key> {
        if !self.session.typing_keyboard || ctx.text_edit_focused() {
            return Vec::new();
        }
        ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } if !modifiers.any() => typing_note(*key, *physical_key).map(|_| *key),
                    _ => None,
                })
                .collect()
        })
    }

>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
    fn begin_frame(&mut self, ctx: &egui::Context) {
        self.now = ctx.input(|i| i.time);
        // The spectra are asked for by the analyser editors that are open (`plugin::spectrum`).
        let windows = &self.plugin_windows;
        self.heard.spectra.retain(|(insert, slot, _)| windows.contains(&PluginTarget::Effect(*insert, *slot)));
        let record = self.session.with_renderer(|r| {
            r.snapshot(&mut self.heard);
            r.take_record()
        });
        // The song passed a record marker: recording starts there.
        if record && !self.session.live.armed {
            self.exec("transport.record", json!({"on": true}));
        }
        let playing = self.heard.playing;
        self.transport = Transport { playing, tick: self.heard.tick };
        (self.lead, self.recording) = (self.heard.lead, self.session.live.armed);
        self.meters.resize(self.heard.peaks.len(), [0.0; 2]);
        // The meters fall back slowly, unless motion is reduced: then they show the level as it is.
        let fall = if prefs::stored().reduce_motion { 0.0 } else { 0.86 };
        for (m, p) in self.meters.iter_mut().zip(&self.heard.peaks) {
            for (m, p) in m.iter_mut().zip(p) {
                *m = if playing { p.max(*m * fall) } else { *m * fall };
            }
        }
        self.mixer.hold(&self.meters);
        if playing || self.meters.iter().flatten().any(|m| *m > 1e-3) {
            ctx.request_repaint();
        }
    }

    /// Opens the workspace window of `panel` and brings it to the front.
    pub(crate) fn show_window(&mut self, panel: Panel) {
        match panel {
            Panel::Playlist => self.session.view.playlist = true,
            Panel::PianoRoll => self.session.view.piano_roll = true,
            Panel::Rack => self.session.view.channel_rack = true,
            Panel::Mixer => self.session.view.mixer = true,
            Panel::Browser => self.session.view.browser = true,
            Panel::Plugin(target) => self.open_plugin(target),
        }
        self.desk.show_window(panel);
    }

    /// The desk's body: the dock with its panels, then the tool windows, the render strip and the
    /// dialogs over it. Every pass of the root window.
    fn desk_body(&mut self, ui: &mut egui::Ui) {
        #[cfg(test)]
        tests_stack::diag_probe("desk_body");
        // Each part in a frame of its own (`widgets::shown_apart`): the dock nests every panel,
        // and must not hold the dialogs' frames while it does.
        let parts: [fn(&mut LoopcraftApp, &mut egui::Ui); 12] = [
            dock::Desk::show,
            export::show,
            midiimport::show,
            pickers::show,
            workspace::show,
            composer::show,
            pianotools::show,
            audioedit::show,
            autoedit::show,
            welcome::show,
            jobs::show,
            // Also runs the updater, and sends the close and the link it asks for.
            dialogs::show,
        ];
        for part in parts {
            widgets::shown_apart(ui, &mut |ui| part(self, ui));
            #[cfg(test)]
            tests_stack::diag_probe("desk_body part shown");
        }
        // Last: the desk reads this pass's front-to-back report of the floating windows, which
        // must follow every window above, and resolves Escape, closing the unfocused editors and
        // the window keys' toggles from it.
        dock::Desk::settle(self, ui);
    }

    /// One pass of the root window: the typing keyboard, then the window shell with the desk bar
    /// (the title bar under custom chrome, else the options bar) over the desk.
    fn frame(&mut self, ui: &mut egui::Ui) {
<<<<<<< HEAD
        #[cfg(test)]
        tests_stack::diag_probe("frame");
        self.typing_keyboard(ui.ctx());
        let chrome = self.chrome;
        let shell = widgets::built_apart(|| {
            AppShell::new(WindowKey::main())
                .title_bar_if(chrome, |_| None, |ui, _, app: &mut LoopcraftApp| desk::desk_bar(app, ui))
                .options_bar(!chrome, |_| None, |ui, _, app: &mut LoopcraftApp| desk::desk_bar(app, ui))
                .body(|ui, _, app: &mut LoopcraftApp| app.desk_body(ui))
        });
        let shown = shell.show(ui, self);
        // The OS files dropped on the window that no panel took (`AppShellOutput::dropped_files`,
        // `shell/app_shell.rs:534`): a pass reports only its own drop, so a pass run again opens
        // nothing twice.
        if !shown.dropped_files.is_empty() {
            dialogs::dropped_files(self, shown.dropped_files);
=======
        let ctx = ui.ctx().clone();
        // Before anything is drawn: the theme's high contrast, reduce motion and scale as the
        // preferences and the system's settings have them now. The workspace is first drawn once
        // the system's first answer is in (or has been waited for a moment), and at the scale it
        // brings: one that arrives in a pass takes from the next, which this pass was not
        // measured for.
        let rescaled = settings::follow(self, &ctx, false);
        if settings::hold_workspace(self, &ctx, rescaled) {
            return;
        }
        self.record_pass();
        self.keyboards(&ctx);
        self.midi_output();
        self.record_audio();
        let full = ui.max_rect();
        let (bar, mut ws) = full.split_top_bottom_at_y(full.top() + t::TOOLBAR_H);
        workspace::desk(ui.painter(), ws);
        // First, as it is the first thing read: the keyboard walks the controls in the order they are laid out.
        self.toolbar(ui, bar);
        if self.session.view.browser {
            // The browser, then its splitter: 6 points with a dark line down its right side.
            let width = self.dock.browser_w.clamp(150.0, (ws.width() * 0.5).max(150.0));
            let (side, rest) = ws.split_left_right_at_x(ws.left() + width);
            let (side, split) = side.split_left_right_at_x(side.right() - 6.0);
            ws = rest;
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(side));
            self.focus.panel();
            browser::show(self, &mut child, side);
            let resp = widgets::hit(self, ui, "dock.browser", split, Sense::drag(), "Drag to resize the browser");
            ui.painter().rect_filled(split, 0.0, t::WORKSPACE());
            ui.painter().rect_filled(Rect::from_min_max(pos2(split.right() - 2.0, split.top()), split.max), 0.0, t::BORDER());
            if resp.hovered() || resp.dragged() {
                ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            if resp.dragged() {
                self.dock.browser_w = width + resp.drag_delta().x;
            }
        }
        self.dropped_files(&ctx);
        // File > Exit run as a command from outside (`invoke` has seen to its own): it gets the
        // question about unsaved changes too.
        if std::mem::take(&mut self.session.view.tools.exit) && !self.quit {
            self.invoke("file.exit");
        }
        if self.quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.windows(ui, ws);
        self.finish_drag(&ctx);
        self.show_prompt(&ctx);
        self.show_confirm(&ctx);
        if self.recovery {
            self.autosave(&ctx);
        }
        self.show_about(&ctx);
        self.resize_edges(&ctx, full);
        self.focus.end(&ctx);
        if let Some(request) = self.focus.wanted() {
            self.synthetic.push(request);
            ctx.request_repaint();
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
        }
        // Due screenshots are issued and the input this pass finished replies.
        self.control_pass_end(ui.ctx());
    }
}

impl eframe::App for LoopcraftApp {
    fn on_exit(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.updates.start_pending_update();
        // The window closed mid-take: the recording is still written to disk.
        self.end_take();
        // Options switched from the toolbar and the menus are remembered too.
        if self.settings.persistent() {
            self.exec("options.set", json!({}));
        }
        // A clean exit: whatever was unsaved was let go on purpose.
        if self.recovery {
            loopcraft_engine::autosave::clear();
        }
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.before_input(ctx, raw_input);
    }

    /// Once a frame, also while the window is minimised: the renderer's report, the control
    /// channel, recording and the MIDI keyboards, then the root window's close path.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // While an update replaces the app's files nothing may change the saved document; the
        // close waits too (`dialogs::close_requested`).
        #[cfg(not(target_arch = "wasm32"))]
        let installing = self.updates.is_installing();
        #[cfg(target_arch = "wasm32")]
        let installing = false;
        if !installing {
            self.begin_frame(ctx);
            self.serve_control(ctx);
            self.record_pass();
            self.keyboards();
            self.midi_output();
            self.record_audio();
            plugin::follow_windows(self);
            settings::follow(self);
            controllers::follow(self);
            // File > Exit run as a command from outside (`invoke` sees to its own): it gets the
            // question about unsaved changes too.
            if std::mem::take(&mut self.session.view.tools.exit) {
                self.invoke("file.exit");
            }
            if self.recovery {
                dialogs::autosave(self, ctx);
            }
        }
        // The system's own close button gets the same question as File > Exit.
        embed::logic(ctx, || dialogs::close_requested(self));
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        #[cfg(not(target_arch = "wasm32"))]
        embed::before_ui(ui.ctx(), &*frame);
        #[cfg(target_arch = "wasm32")]
        let _ = frame;
        self.frame(ui);
        // The picks this pass asked for go to the native panels, and their answers and replace
        // questions come back to the app's dialog host, over the root window.
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(panels) = self.file_panels.as_mut() {
            panels.pump_with(&mut self.dialogs, Some(&*frame));
        }
    }
}

/// The semitone above C5 that a key of the typing keyboard plays: `key` is the name the layout
/// gives it, `physical` its place on a US keyboard (none for a key sent by name, from the control
/// channel or a test: its name is its place). `None` for a key that plays nothing, and for a
/// keypad digit that moves the cursor with Num Lock off (it has a digit's place).
fn typing_note(key: egui::Key, physical: Option<egui::Key>) -> Option<u8> {
    use egui::Key as K;
    let moves = [K::ArrowDown, K::ArrowLeft, K::ArrowRight, K::ArrowUp, K::Home, K::End, K::PageUp, K::PageDown, K::Insert, K::Delete];
    if moves.contains(&key) {
        return None;
    }
    let key = physical.unwrap_or(key);
    const KEYS: [(K, u8); 25] = [
        (K::Z, 0),
        (K::S, 1),
        (K::X, 2),
        (K::D, 3),
        (K::C, 4),
        (K::V, 5),
        (K::G, 6),
        (K::B, 7),
        (K::H, 8),
        (K::N, 9),
        (K::J, 10),
        (K::M, 11),
        (K::Q, 12),
        (K::Num2, 13),
        (K::W, 14),
        (K::Num3, 15),
        (K::E, 16),
        (K::R, 17),
        (K::Num5, 18),
        (K::T, 19),
        (K::Num6, 20),
        (K::Y, 21),
        (K::Num7, 22),
        (K::U, 23),
        (K::I, 24),
    ];
    KEYS.iter().find(|(k, _)| *k == key).map(|&(_, offset)| offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEAT: u32 = loopcraft_project::PPQ;

    /// An input that "hears" a short ramp at this level, or cannot be opened; the take it writes.
    struct Input(bool, std::rc::Rc<std::cell::Cell<f32>>, Option<TakeFile>);

    impl AudioRecorder for Input {
        fn start(&mut self, mut file: TakeFile) -> Result<(), String> {
            if !self.0 {
                return Err("no audio input device".into());
            }
            file.begin(1, 48000);
            self.2 = Some(file);
            Ok(())
        }

        fn stop(&mut self) -> Result<TakeFile, String> {
            let mut file = self.2.take().ok_or("no take is being recorded")?;
            file.write(&(0..480).map(|i| i as f32 / 480.0).collect::<Vec<_>>());
            Ok(file)
        }

        fn level(&mut self) -> f32 {
            self.1.get()
        }
    }

    /// An app whose project is "saved" in its own temporary folder, at 120 BPM: 250 frames a tick.
    fn app(name: &str) -> (LoopcraftApp, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("loopcraft-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = LoopcraftApp::new(Session::default());
        app.session.path = Some(dir.join("song.loopproj").to_string_lossy().into_owned());
        app.exec("transport.tempo", json!({"bpm": 120}));
        (app, dir)
    }

    /// The audio device plays `frames`, and the next frame of the app begins: it sees the
    /// transport and Record as the session has them, and follows the recording pass.
    fn advance(app: &mut LoopcraftApp, frames: usize) {
        let (playing, tick, lead) = app.session.with_renderer(|r| {
            r.render(&mut vec![0.0; frames * 2]);
            (r.playing, r.pos_ticks(), r.leading())
        });
        (app.transport, app.lead, app.recording) = (Transport { playing, tick }, lead, app.session.live.armed);
        app.record_pass();
    }

    /// (start, key, len) of the first channel's notes in the first pattern, in order.
    fn notes(app: &LoopcraftApp) -> Vec<(u32, u8, u32)> {
        let project = &app.session.project;
        let mut notes: Vec<_> = project.patterns[0].notes.get(&project.channels[0].id).into_iter().flatten().map(|n| (n.start, n.key, n.len)).collect();
        notes.sort_unstable();
        notes
    }

    #[test]
    fn the_typing_keyboard_maps_the_us_rows_and_ignores_every_other_key() {
        use egui::Key as K;
        let notes: Vec<_> =
            [K::Z, K::S, K::X, K::M, K::Q, K::Num2, K::W, K::Y, K::Num7, K::U, K::I].into_iter().map(|key| typing_note(key, Some(key))).collect();
        assert_eq!(notes, [0, 1, 2, 11, 12, 13, 14, 21, 22, 23, 24].map(Some));
        for key in [K::A, K::F, K::K, K::L, K::O, K::P, K::Num1, K::Num4, K::Num8, K::Num0, K::Escape, K::Space, K::Enter, K::F1, K::Comma] {
            assert_eq!((typing_note(key, Some(key)), typing_note(key, None)), (None, None), "{key:?} plays nothing");
        }
        // Keypad 2, 3, 6, 7 with Num Lock off move the cursor, though they are where digits are.
        for (key, place) in [(K::ArrowDown, K::Num2), (K::PageDown, K::Num3), (K::ArrowRight, K::Num6), (K::Home, K::Num7), (K::Delete, K::Z)] {
            assert_eq!(typing_note(key, Some(place)), None, "{key:?} plays nothing");
        }
        // A number-row key plays by its place whatever the layout prints on it (AZERTY's " on 3).
        assert_eq!(typing_note(K::Num2, Some(K::Num2)), Some(13));
        assert_eq!(typing_note(K::Quote, Some(K::Num3)), Some(15));
    }

    #[test]
    fn the_typing_keyboard_plays_where_the_key_is_whatever_the_layout_prints_on_it() {
        use egui::Key as K;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|_| LoopcraftApp::new(Session::default()));
        h.run_steps(3);
        let strike = |h: &mut egui_kittest::Harness<'_, LoopcraftApp>, key: K, physical_key: Option<K>| {
            let stroke = |pressed| egui::Event::Key { key, physical_key, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
            h.event(stroke(true));
            h.run_steps(2);
            let held: Vec<u8> = h.state().held.iter().map(|&(note, ..)| note).collect();
            h.event(stroke(false));
            h.run_steps(2);
            assert!(h.state().held.is_empty(), "{key:?} let go ends its note");
            held
        };
        let root = loopcraft_project::ROOT_KEY;
        // QWERTY: the letter is the place.
        assert_eq!(strike(&mut h, K::Z, Some(K::Z)), [root]);
        assert_eq!(strike(&mut h, K::Y, Some(K::Y)), [root + 21]);
        // QWERTZ prints Y bottom left and Z in the top row: the bottom-left key is still C5, the top-row one A6.
        assert_eq!(strike(&mut h, K::Y, Some(K::Z)), [root]);
        assert_eq!(strike(&mut h, K::Z, Some(K::Y)), [root + 21]);
        // AZERTY prints A where Q is and W where Z is.
        assert_eq!(strike(&mut h, K::A, Some(K::Q)), [root + 12]);
        assert_eq!(strike(&mut h, K::W, Some(K::Z)), [root]);
        // A key sent by name has no place: its name is taken. A key off the piano plays nothing.
        assert_eq!(strike(&mut h, K::X, None), [root + 2]);
        assert!(strike(&mut h, K::Q, Some(K::A)).is_empty());
        assert!(strike(&mut h, K::A, None).is_empty());
        // Keypad 2 with Num Lock off is Down, not C♯6.
        assert!(strike(&mut h, K::ArrowDown, Some(K::Num2)).is_empty());

        // Colemak prints L, Pattern / song mode's key, where U is: that key plays B6 and the mode stays.
        let song = h.state().session.song_mode;
        assert_eq!(strike(&mut h, K::L, Some(K::U)), [root + 23]);
        assert_eq!(h.state().session.song_mode, song, "the piano key is not the shortcut");
        // Where L is on a US keyboard it plays nothing, so it is the shortcut there.
        assert!(strike(&mut h, K::L, Some(K::L)).is_empty());
        assert_ne!(h.state().session.song_mode, song);
        // With the typing keyboard off every key is a shortcut again.
        h.state_mut().session.typing_keyboard = false;
        assert!(strike(&mut h, K::L, Some(K::U)).is_empty());
        assert_eq!(h.state().session.song_mode, song);
    }

    #[test]
    fn charcoal_is_the_default_theme_and_every_theme_draws_the_whole_desk() {
        use loopcraft_engine::Theme;
        assert_eq!((Session::default().view.theme, loopcraft_engine::prefs::Prefs::default().theme), (Theme::Charcoal, Theme::Charcoal));
        for theme in Theme::ALL {
            let mut session = Session::default();
            session.view.theme = theme;
            // Every docked panel, and a floating one: their group headers carry their tools.
            (session.view.piano_roll, session.view.mixer, session.view.floating.mixer) = (true, true, true);
            // The whole app window, as a host with custom chrome opens it, on in-memory settings.
            let mut rig = rig::Rig::windows(session, 1.0 / 60.0, LoopcraftApp::with_custom_chrome);
            rig.h.set_size(egui::vec2(1600.0, 900.0));
            rig.frames(4);
            // The desk bar, the panels' tools and the dock's own keys (a tab, a group's menu).
            eprintln!("DIAG charcoal_is_the_default_theme_and_every_theme_draws_the_whole_desk: {theme:?} panel keys {:?}", rig.keys("panel."));
            for id in ["transport.play", "master.volume", "piano.tool.draw", "rack.filter", "rack.swing", "panel.pianoRoll.tab", "panel.mixer.menu"] {
                assert!(rig.has(id), "{theme:?}: {id} is not drawn");
            }
        }
    }

    #[test]
    fn start_on_input_waits_for_the_first_note_or_sound() {
        let (mut app, dir) = app("start-on-input");
        app.exec("options.startOnInput", json!({}));
        app.exec("transport.record", json!({}));
        app.exec("transport.play", json!({}));
        advance(&mut app, 48000);
        assert!(app.transport.playing && app.transport.tick == 0.0 && app.lead == LeadIn::Input && !app.rolling(), "Play waits");

        // The first note starts the song and is recorded where the song started.
        app.play(60, true, None);
        advance(&mut app, 12000);
        assert!(app.rolling() && app.transport.tick == 48.0);
        app.play(60, false, None);
        assert_eq!(notes(&app), [(0, 60, 48)]);
        app.exec("transport.stop", json!({}));
        advance(&mut app, 0);

        // So does a sound on the audio input; the take starts where it was heard, not where the wait began.
        let loud = std::rc::Rc::new(std::cell::Cell::new(0.0));
        app.attach_audio_recorder(Box::new(Input(true, loud.clone(), None)));
        let channels = app.session.project.channels.len();
        app.exec("tools.recordAudio", json!({}));
        for _ in 0..3 {
            advance(&mut app, 4800);
            app.record_audio();
            assert!(app.lead == LeadIn::Input && app.take == Some(0.0) && app.waited, "listening, and the song waits in the quiet");
        }
        loud.set(0.5);
        app.record_audio();
        advance(&mut app, 24000);
        assert!(app.rolling() && app.transport.tick == 96.0);
        app.record_audio();
        app.exec("transport.stop", json!({}));
        advance(&mut app, 0);
        app.record_audio();
        let project = app.session.project.clone();
        let (take, clip) = (project.channels.last().unwrap(), project.clips.last().unwrap());
        assert_eq!((project.channels.len(), take.name.as_str(), clip.start), (channels + 1, "Take 1", 0));
        // The ramp reaches the threshold at its 25th frame.
        assert_eq!(app.session.sample(&take.plugin.sample).unwrap().frames(), 480 - 25);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn step_edit_writes_played_chords_at_the_cursor_on_the_snap_grid() {
        let (mut app, _) = app("step-edit");
        app.exec("options.stepEdit", json!({}));
        app.session.view.snap = loopcraft_engine::views::Snap::Beat;
        app.play(60, true, None);
        app.play(60, false, None);
        assert!(notes(&app).is_empty(), "only with Record armed");

        app.exec("transport.record", json!({}));
        advance(&mut app, 0);
        for (key, on) in [(60, true), (64, true), (60, false), (64, false), (67, true), (67, false)] {
            app.play(key, on, Some(0.5));
        }
        assert_eq!(notes(&app), [(0, 60, BEAT), (0, 64, BEAT), (BEAT, 67, BEAT)]);
        assert!(app.held.is_empty() && app.session.live.step == 2 * BEAT);
        // The rest key moves on by the same grid.
        app.invoke("record.rest");
        app.play(72, true, None);
        app.play(72, false, None);
        assert_eq!(notes(&app).last(), Some(&(3 * BEAT, 72, BEAT)));
    }

    #[test]
    fn a_recording_pass_follows_blend_and_loop_record_and_can_be_cancelled() {
        let (mut app, dir) = app("pass");
        app.exec("note.add", json!({"start": 0, "key": 59}));
        app.exec("options.blendNotes", json!({"on": false}));
        app.exec("transport.record", json!({}));
        app.exec("transport.play", json!({}));
        let steps = app.session.history().0.len();
        // One bar is 96000 frames. Lap one: a note over the first two steps.
        advance(&mut app, 0);
        app.play(62, true, None);
        advance(&mut app, 12000);
        app.play(62, false, None);
        assert_eq!(notes(&app), [(0, 59, STEP), (0, 62, 48)], "what was there stays until the pass is over it");
        // Lap two replaces lap one with the note played in it.
        advance(&mut app, 90000);
        assert!(app.transport.tick == 24.0 && notes(&app) == [(0, 62, 48)], "the wrap closed the first lap");
        app.play(64, true, None);
        advance(&mut app, 6000);
        app.play(64, false, None);
        advance(&mut app, 90000);
        assert_eq!(notes(&app), [(24, 64, STEP)]);
        assert_eq!(app.session.history().0.len(), steps + 1, "the take is one undo step");

        // Cancelling stops and takes all of it back.
        app.invoke("transport.cancelRecording");
        advance(&mut app, 0);
        assert!(notes(&app) == [(0, 59, STEP)] && !app.transport.playing && app.recording);

        // Loop record off: the first wrap ends the recording, and the song plays on.
        app.exec("options.blendNotes", json!({"on": true}));
        app.exec("options.loopRecord", json!({"on": false}));
        app.exec("transport.play", json!({}));
        advance(&mut app, 0);
        app.play(65, true, None);
        advance(&mut app, 6000);
        app.play(65, false, None);
        advance(&mut app, 93000);
        advance(&mut app, 0);
        assert!(!app.recording && app.transport.playing);
        app.play(67, true, None);
        advance(&mut app, 6000);
        app.play(67, false, None);
        assert_eq!(notes(&app), [(0, 59, STEP), (0, 65, STEP)], "nothing more is written");

        // A cancelled audio take is let go: no channel, no clip, no file.
        app.attach_audio_recorder(Box::new(Input(true, Default::default(), None)));
        let channels = app.session.project.channels.len();
        app.exec("tools.recordAudio", json!({}));
        advance(&mut app, 4800);
        app.record_audio();
        assert!(app.recording && app.take.is_some());
        app.invoke("transport.cancelRecording");
        app.record_audio();
        advance(&mut app, 0);
        app.record_audio();
        let files = std::fs::read_dir(dir.join("recordings")).map_or(0, Iterator::count);
        assert!(app.take.is_none() && app.session.project.channels.len() == channels && app.session.project.clips.is_empty() && files == 0);
    }

    /// Record armed, the option on, and the transport as given: one frame of the recording logic.
    fn frame(app: &mut LoopcraftApp, playing: bool) {
        app.recording = true;
        app.transport.playing = playing;
        app.record_audio();
    }

    #[test]
    fn a_take_runs_from_play_to_stop_and_lands_in_the_playlist() {
        let dir = std::env::temp_dir().join(format!("loopcraft-ui-take-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = LoopcraftApp::new(Session::default());
        app.session.path = Some(dir.join("song.loopproj").to_string_lossy().into_owned());
        let channels = app.session.project.channels.len();

        // No input (web, headless): the option says so and switches itself off.
        app.session.record_audio = true;
        frame(&mut app, true);
        assert!(!app.session.record_audio && app.status.contains("audio input") && app.take.is_none());
        frame(&mut app, false);

        // An input that cannot be opened is a message, and nothing is recorded.
        app.attach_audio_recorder(Box::new(Input(false, Default::default(), None)));
        app.session.execute("transport.mode", &json!({"mode": "song"})).unwrap();
        app.session.record_audio = true;
        frame(&mut app, true);
        assert!(app.status.contains("no audio input device") && app.take.is_none());
        frame(&mut app, false);
        assert_eq!(app.session.project.channels.len(), channels);

        // Pattern mode has no playlist position to record at.
        app.attach_audio_recorder(Box::new(Input(true, Default::default(), None)));
        app.session.song_mode = false;
        frame(&mut app, true);
        assert!(app.status.contains("song mode") && app.take.is_none());
        frame(&mut app, false);

        app.session.song_mode = true;
        app.session.execute("transport.seek", &json!({"tick": 192})).unwrap();
        frame(&mut app, true);
        frame(&mut app, true);
        assert_eq!((app.take, app.session.project.channels.len()), (Some(192.0), channels), "capturing, nothing committed yet");
        frame(&mut app, false);
        let (project, clip) = (app.session.project.clone(), app.session.project.clips.last().cloned().unwrap());
        assert_eq!((project.channels.len(), project.channels.last().unwrap().name.as_str(), clip.start), (channels + 1, "Take 1", 192));
        assert!(app.take.is_none() && app.status.is_empty());

        // Disarming Record ends a take too.
        frame(&mut app, true);
        app.recording = false;
        app.record_audio();
        assert_eq!(app.session.project.channels.len(), channels + 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_dropped_soundfont_gets_its_player_and_a_dropped_project_asks_about_unsaved_work() {
        let dir = rig::sandbox("drops");
        // `file.save` writes into a folder that is there; the sandbox is only a name.
        let _ = std::fs::create_dir_all(&dir);
        let song = dir.join("another song.loopproj").to_string_lossy().into_owned();
        let mut rig = rig::Rig::with(Session::default(), 1.0 / 60.0);
        // The project to drop: kept at 133 BPM; the open one then changed and not saved.
        rig.run("transport.tempo", json!({"bpm": 133}));
        rig.run("file.save", json!({"path": song}));
        rig.run("transport.tempo", json!({"bpm": 99}));

        // As out of the browser: a SoundFont is no sample to decode. (The file is not there: the channel waits for it.)
        rig.send("ui.drop", json!({"paths": ["Grand Piano.SF2"]}));
        let before = rig.app().session.project.channels.len();
        rig.frames(3);
        eprintln!(
            "DIAG a_dropped_soundfont_gets_its_player_and_a_dropped_project_asks_about_unsaved_work: channels {before} then {}, status {:?}",
            rig.app().session.project.channels.len(),
            rig.app().status
        );
        let added = rig.app().session.project.channels.last().cloned().unwrap();
        assert_eq!(
            (added.plugin.kind, added.name.as_str(), added.plugin.sample.as_str()),
            (loopcraft_project::PluginKind::SoundFont, "Grand Piano", "Grand Piano.SF2")
        );

        // A project is asked about first, and nothing is thrown away while the question is open.
        let project = rig.app().session.project.clone();
        rig.send("ui.drop", json!({"paths": [song]}));
        let app = rig.app();
        // The framework's Unsaved dialog keys its Don't Save button by its answer name.
        assert!(rig.has("confirm.dontSave") && app.session.project == project && app.session.dirty, "{}", app.status);
        // The question holds the command that would open it: letting the changes go opens the dropped project.
        rig.click("confirm.dontSave");
        let app = rig.app();
        assert!(!rig.has("confirm.dontSave") && app.session.project.tempo == 133.0 && !app.session.dirty, "{}", app.status);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_puts_the_fonts_in_so_the_first_pass_draws_the_workspace() {
        let ctx = egui::Context::default();
        let _app =
            LoopcraftApp::new(Session::default()).install_on(&ctx, Arc::new(craft::window::system::NoWindows)).expect("the runtime installs on a bare context");
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            // Fonts installed before the first pass are active on pass 0 (including custom families).
            let galley = ui.ctx().fonts_mut(|f| f.layout_no_wrap("LoopCraft".into(), egui::TextStyle::Body.resolve(ui.style()), ui.visuals().text_color()));
            assert!(galley.size().x > 0.0);
        });
        assert!(!output.textures_delta.set.is_empty());
        // No renderer to hand the font atlas to.
        output.textures_delta.clear();
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub mod updates;
