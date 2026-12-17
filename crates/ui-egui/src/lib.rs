//! The LoopCraft egui frontend. A thin shell over [`loopcraft_engine::Session`]: panels read the
//! project and dispatch commands; nothing here owns document state. The same [`LoopcraftApp`] runs
//! in the desktop app, the web app and the headless snapshot harness, hosted by the framework
//! runtime, and is fully drivable through the framework control channel
//! ([`LoopcraftApp::attach_control`]: commands, state inspection, synthetic pointer and keyboard input).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::sync::Arc;

use craft::keymap::{Binding, Chord, CommandDef, CommandRef, Key, Keymap, Mods, Overrides, Platform, Scope, Scopes};
use craft::ui::contract::Tracked;
use craft::ui::runtime::commands::{
    AppCatalog, ClipItem, ClipboardHandle, CommandInput, CommandSet as _, CommandState, CommandStates, FirePhase, PlayedKeys, WindowCommand, binds_scoped,
};
use craft::ui::runtime::env::{RootEnv, WindowKey};
use craft::ui::runtime::frame::FrameInput;
use craft::ui::shell::{AppShell, Slot, SlotSize, embed, slots};
use loopcraft_engine::views::Layout;
use loopcraft_engine::{COMMANDS, Held, Session, Snapshot, prefs, recopts::LeadIn};
use loopcraft_project::STEP;
use serde_json::{Value, json};

mod audioedit;
mod autocurve;
mod autoedit;
mod browser;
mod composer;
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
mod surface;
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

pub(crate) use dialogs::FileDialog;
pub(crate) use payload::DragPayload;

/// The reader of the system's appearance a host hands [`LoopcraftApp::install`].
pub use craft::platform::appearance::SystemReader;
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

/// What a copy or cut of ours leaves on the system clipboard: the window system turns Ctrl+V into
/// a paste only while the clipboard holds something, so copied notes and clips paste back whatever
/// the clipboard held before.
pub(crate) const CLIPBOARD_TEXT: &str = "LoopCraft selection";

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

/// The binding a shortcut as the preferences spell it (`Ctrl+Shift+K`, see
/// [`control::parse_shortcut`]) stands for on `platform`; `None` for no shortcut, or one the
/// keymap has no key for.
fn binding_of(text: &str, platform: Platform) -> Option<Binding> {
    let shortcut = control::parse_shortcut(text)?;
    let key = Key::from_egui(shortcut.logical_key)?;
    Some(Binding::new(Chord::new(Mods::from_egui(&shortcut.modifiers, platform), key)))
}

/// The keymap scope of the piano roll's grid: its body's command scope (`piano::PianoCommand`).
const PIANO_ROLL: &str = "pianoRoll";

/// Where the engine command `id` fires: the piano grid's commands (`gridkeys`) only in the piano
/// roll and the playlist grid's (`Command::scope` [`loopcraft_engine::PLAYLIST_GRID`]) only in the
/// playlist, each of which runs them at its cursor, so their keys are free everywhere else; the
/// rest anywhere.
fn scope_of(id: &str) -> Scope {
    let panel = if loopcraft_engine::gridkeys::on_grid(id) {
        Some(PIANO_ROLL)
    } else if COMMANDS.iter().any(|c| c.id == id && c.scope == loopcraft_engine::PLAYLIST_GRID) {
        Some(playlist::SCOPE.name())
    } else {
        None
    };
    panel.map_or_else(Scope::app, |name| Scope::new(name).unwrap_or_else(Scope::app))
}

/// Whether the engine command `id` belongs to a panel's grid, which runs it at its cursor: its
/// shortcut fires there, never as a plain command ([`LoopcraftApp::run_fired`]).
fn on_a_grid(id: &str) -> bool {
    loopcraft_engine::gridkeys::on_grid(id) || COMMANDS.iter().any(|c| c.id == id && !c.scope.is_empty())
}

/// An engine command as the keymap knows it: in its scope, under its menu path, bound to its own
/// shortcut.
fn command_def(command: &loopcraft_engine::Command, platform: Platform) -> CommandDef {
    let mut def = CommandDef::new(CommandRef::new(command.id), command.label, scope_of(command.id));
    if !command.menu.is_empty() {
        def = def.with_path(command.menu.split('/').map(str::to_string).collect());
    }
    match binding_of(command.shortcut, platform) {
        Some(binding) => def.with_default(binding),
        None => def,
    }
}

/// Every command the keymap and the app catalog know: the engine's, then the user's `scripts`
/// ([`scripts::Listed`]).
fn catalog_defs(scripts: &[String], platform: Platform) -> Vec<CommandDef> {
    COMMANDS.iter().map(|c| command_def(c, platform)).chain(scripts::defs(scripts)).collect()
}

/// The user's shortcuts (the preferences' `shortcuts`, which keep only what differs from a
/// command's own, and `script_shortcuts`, by script name) as keymap overrides. An empty one is no
/// shortcut; one the keymap cannot read is left to the command's own.
fn shortcut_overrides(prefs: &prefs::Prefs, platform: Platform) -> Overrides {
    let mut overrides = Overrides::new();
    for (id, text) in &prefs.shortcuts {
        let texts = match binding_of(text, platform) {
            Some(binding) => vec![binding.text(&scope_of(id))],
            None if text.trim().is_empty() => Vec::new(),
            None => continue,
        };
        overrides.insert(id.clone(), texts);
    }
    scripts::bind(&prefs.script_shortcuts, platform, &mut overrides);
    overrides
}

/// The keymap and the runtime's app catalog of `defs`, at catalog generation `generation`, with
/// the user's shortcuts over them; and what to tell when the catalog refused them.
fn command_tables(defs: Vec<CommandDef>, generation: u64, prefs: &prefs::Prefs, platform: Platform) -> (Keymap, Option<AppCatalog>, String) {
    // The panels' command sets (playlist, piano roll, audio and automation editors) are joined to
    // this catalog by the runtime, under their own scopes, from their derive.
    let scopes = Scopes::new().with_labelled_panel(PIANO_ROLL, "Piano roll").with_labelled_panel(playlist::SCOPE.name(), "Playlist");
    let keymap = Keymap::new(defs.clone(), scopes, platform).with_overrides(shortcut_overrides(prefs, platform));
    // A refused catalog leaves every engine shortcut and menu state out: the hint well says why.
    // Alt+F8 is the browser's key, as in every version of the app: the framework's keyboard
    // resize of a floating window gives it up (its title-row menu still offers Size).
    match AppCatalog::new(defs, generation) {
        Ok(catalog) => (keymap, Some(catalog.replace_defaults(WindowCommand::Size.id(), Vec::new())), String::new()),
        Err(error) => (keymap, None, format!("The commands' shortcuts and menu states are not available: {error}")),
    }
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
    /// The channel a MIDI keyboard's pitch wheel bent, while it is off its middle, and the MIDI
    /// channel of that wheel.
    bent: Option<(usize, u8)>,
    /// The engine's commands and the user's scripts with their bindings, the user's shortcuts over
    /// them: what the shortcuts page shows ([`LoopcraftApp::keymap`]) and the runtime fires.
    keymap: Keymap,
    /// The same commands as the runtime's app catalog; `None` only if the catalog refused them.
    catalog: Option<AppCatalog>,
    /// The user's scripts the keymap and the catalog list.
    scripts: scripts::Listed,
    /// The catalog's generation: it changes with every listing.
    generation: u64,
    /// The commands' states as the menus and keys show them, handed to the runtime every frame.
    commands: Tracked<CommandStates>,
    /// The app's services (files, jobs), the same `Arc` every frame until a service is switched.
    host: Arc<craft::host::Host>,
    /// The native file panels behind the host's file service, from hosts that show them: pumped
    /// once a frame after the UI pass.
    #[cfg(not(target_arch = "wasm32"))]
    file_panels: Option<craft::dialogs::service::FilePanels>,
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
    /// Whether a copy or cut of this pass took something: the end of the pass leaves
    /// [`CLIPBOARD_TEXT`] on the clipboard for it.
    copied: bool,
    /// The panels and floating groups, through the framework dock.
    pub(crate) desk: dock::Desk,
    /// The browser panel's state.
    pub(crate) browser: browser::Browser,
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

/// What the commands the desk's keys run say they do: the key's hover text and the hint well's
/// line while the pointer is on it, and the second line of their menu items' tooltips.
const COMMAND_HINTS: &[(&str, &str)] = &[
    ("options.project", "Project settings: name the project"),
    ("options.metronome", "Metronome"),
    ("options.startOnInput", "Start on input: recording waits for the first note or sound"),
    ("options.precount", "Recording precount: a bar is counted in before recording"),
    ("options.blendNotes", "Blend recorded notes: a new take adds to the notes already there"),
    ("options.loopRecord", "Loop record: the pattern keeps looping while recording"),
    ("transport.panic", "Stop sound"),
    ("edit.undo", "Undo"),
    ("edit.redo", "Redo"),
    ("edit.cut", "Cut the selected notes"),
    ("options.recordAudio", "Record audio input: recording takes the audio input into the playlist"),
    ("file.save", "Save the project"),
    ("file.export", "Export the song as a WAV file"),
    ("options.files", "Project info and file settings"),
    ("options.typingKeyboard", "Typing keyboard to piano"),
    ("options.stepEdit", "Step edit: notes played while recording is armed go in at the cursor, which steps on"),
    ("pattern.add", "New pattern"),
    ("view.playlist", "View playlist"),
    ("view.pianoRoll", "View piano roll"),
    ("view.channelRack", "View channel rack"),
    ("view.mixer", "View mixer"),
    ("view.browser", "View browser"),
    ("view.pluginPicker", "Plugin picker"),
    ("tools.browserFind", "Search"),
];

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
        let prefs = prefs::stored();
        let mut scripts = scripts::Listed::default();
        scripts.refresh(false, 0.0);
        let generation = 1;
        let (keymap, catalog, status) = command_tables(catalog_defs(scripts.names(), platform), generation, &prefs, platform);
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
            scripts,
            generation,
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
            copied: false,
            desk,
            browser: Default::default(),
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
    /// [`LoopcraftApp::new`]: the one install body with the host's window system, and `system`, the
    /// reader of the system's contrast, text size and motion, which the preferences the user left
    /// unset follow (`SystemReader::start` in a window; `SystemReader::unwatched` where every
    /// machine must draw alike).
    pub fn install(self, cc: &eframe::CreationContext<'_>, system: SystemReader) -> Result<Self, craft::ui::InstallError> {
        #[cfg(not(target_arch = "wasm32"))]
        let windows = embed::listed_monitors(cc);
        // The running platform's services: in the browser it answers none and lists no monitors.
        #[cfg(target_arch = "wasm32")]
        let windows: Arc<dyn craft::window::system::WindowSystem> = Arc::new(craft::window::system::SystemWindows);
        self.install_with(&cc.egui_ctx, windows, system)
    }

    /// The install body on a bare context with no system to follow (the perf rig, the install
    /// test): every machine draws them alike.
    #[cfg(test)]
    pub(crate) fn install_on(self, ctx: &egui::Context, windows: Arc<dyn craft::window::system::WindowSystem>) -> Result<Self, craft::ui::InstallError> {
        self.install_with(ctx, windows, SystemReader::unwatched())
    }

    /// Runs `embed::install` with the app's spec and fonts on `ctx`, then registers the glyphs
    /// before the first pass. It installs no root values: the root env goes in every frame through
    /// [`LoopcraftApp::before_input`].
    fn install_with(
        self,
        ctx: &egui::Context,
        windows: Arc<dyn craft::window::system::WindowSystem>,
        system: SystemReader,
    ) -> Result<Self, craft::ui::InstallError> {
        // The install waits up to a second for the reader's first answer, so the first frame is
        // drawn in the system's contrast, motion and text scale.
        let spec = craft::ui::InstallSpec::new(craft::host::target::ShellInfo::current(), windows).app_id(APP_ID).system(system);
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
            for fired in output.fired.iter() {
                self.run_fired(fired);
            }
            if let Some((_, error)) = output.open_failures.last() {
                self.status = error.clone();
            }
            let prefs = self.session.prefs();
            // The preferences are the one store of the bindings (`options.shortcut` writes them,
            // from the shortcuts page, the CLI and the control channel alike): the keymap takes
            // them as it is handed over. The scripts are listed again when they may have changed
            // ([`scripts::Listed::refresh`]), so a script given its first shortcut is a command the
            // keymap knows.
            if self.scripts.refresh(self.session.view.settings == Some(prefs::Tab::Keyboard), self.now) {
                self.list_commands(&prefs, platform);
            }
            self.keymap.set_overrides(shortcut_overrides(&prefs, platform));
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
            // A key the typing keyboard plays is the piano's, whatever letter the layout prints on
            // it: no bare shortcut fires on it, and the root pass plays it (`typing_keyboard`).
            // Shortcuts with a modifier, and keys off the piano, keep theirs. So does a key that a
            // command of the focused grid binds (Q given to the playlist's Shorten at the start):
            // the grid with the keyboard runs its own keys first.
            if self.session.typing_keyboard {
                let ctx = ctx.clone();
                commands = commands.played_keys(PlayedKeys::new(move |key, physical| {
                    typing_note(key, physical).is_some() && !Key::from_egui(key).is_some_and(|key| binds_scoped(&ctx, &Chord::plain(key)))
                }));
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

    /// The app's keymap, for the live shortcuts page.
    pub(crate) fn keymap(&mut self) -> &mut Keymap {
        &mut self.keymap
    }

    /// Lists the engine's commands and the user's scripts in the keymap and the app catalog again,
    /// when the scripts listed changed.
    fn list_commands(&mut self, prefs: &prefs::Prefs, platform: Platform) {
        self.generation += 1;
        let (keymap, catalog, status) = command_tables(catalog_defs(self.scripts.names(), platform), self.generation, prefs, platform);
        (self.keymap, self.catalog) = (keymap, catalog);
        if !status.is_empty() {
            self.status = status;
        }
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
            let hint = COMMAND_HINTS.iter().find(|(id, _)| *id == c.id).map(|(_, hint)| *hint);
            if checked.is_none() && enabled && tweaked.is_none() && hint.is_none() {
                continue;
            }
            let mut state = CommandState::new().enabled(enabled);
            if let Some(on) = checked {
                state = state.checked(on);
            }
            if let Some(hint) = hint {
                state = state.hint(hint);
            }
            if let Some(tweak) = tweaked {
                state = state.title(format!("{}: {}", c.label, tweak.label));
            }
            states.set(CommandRef::new(c.id), state);
        }
        states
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
    #[allow(dead_code, reason = "kept for later, per the PLAN note above: removed with sh.A5 / the integration step")]
    pub(crate) fn register(&mut self, id: &str, rect: egui::Rect) {
        let _ = (id, rect);
    }

    /// As [`Self::register`], for a control laid out by `ui`: the access tree says whether a
    /// scroll area has it out of sight.
    #[allow(dead_code, reason = "kept for later, per the PLAN note on `register`: removed with sh.A5 / the integration step")]
    pub(crate) fn register_in(&mut self, ui: &egui::Ui, id: &str, rect: egui::Rect) {
        let _ = ui;
        self.register(id, rect);
    }

    /// Whether `key` is for the tool window `id`: it was pressed, the window is the one in front,
    /// and nothing with a better claim to the key is up (a field being typed in, a layer that takes
    /// keys: a menu, a dialog, a picker; a drag in flight). The key is used up, so one press reaches
    /// one window. A frame's key events reach only its first pass, so a pass run again sees no key.
    /// Kept for the tool windows that still ask it until sh.A5 removes it.
    #[allow(dead_code, reason = "kept for later, per its doc: the tool windows may still ask it until sh.A5 removes it")]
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

    /// Escape closes the tool window in front: every such window asks this of itself once shown. The
    /// key is the window's Cancel intent, an Escape no component took (the key stage keeps it out of
    /// egui's events), as a plugin editor's is (`Desk::settle`); a layer that takes keys (a menu, a
    /// dialog, a picker) or a drag in flight has the better claim.
    pub(crate) fn escaped(&self, ctx: &egui::Context, id: egui::Id) -> bool {
        use craft::ui::runtime::egui::areas::{FloatingWindow, floating_front_to_back};
        use craft::ui::runtime::keys::{Intent, with_window_intents};
        use craft::ui::runtime::overlay::{OpenFilter, any_open, open_popups};
        if craft::ui::runtime::drag::active::<DragPayload>(ctx).is_some()
            || any_open(ctx, OpenFilter::Modal)
            || !open_popups(ctx).is_empty()
            || self.dialogs.shows_modal()
        {
            return false;
        }
        floating_front_to_back(ctx).first().copied() == Some(FloatingWindow::Dialog(id))
            && with_window_intents(ctx, false, |window| window.take(Intent::Cancel))
    }

    /// Enter is the primary button of the tool window in front, for the windows that have one.
    #[allow(dead_code, reason = "the Enter form of `keyed`, which is kept until sh.A5 removes it")]
    pub(crate) fn entered(&self, ctx: &egui::Context, id: egui::Id) -> bool {
        self.keyed(ctx, id, egui::Key::Enter)
    }

    /// Runs a command; an error lands in the hint well instead of interrupting the user.
    pub(crate) fn exec(&mut self, id: &str, params: Value) -> Option<Value> {
        self.notice.clear();
        match self.session.execute(id, &params) {
            Ok(v) => {
                // A copy or cut that took something leaves text on the system clipboard (at the
                // end of the pass), so that the paste that follows reaches us: a window system
                // drops a paste on an empty clipboard.
                let cuts = matches!(params["op"].as_str(), Some("copy" | "cut"));
                let copies = matches!(id, "edit.copy" | "edit.cut" | "playlist.copyClips" | "playlist.cutClips" | "playlist.copyTime" | "playlist.cutTime")
                    || (id == "audio.op" && cuts);
                if copies && v["copied"].as_u64() != Some(0) {
                    self.copied = true;
                }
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
                if id == "script.save" {
                    self.scripts.stale();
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

    /// A shortcut or a menu row of an engine command, as the frame fired it: run menu-style, so a
    /// path is asked for. The panels that take the framework's edit set (`take_command`) take
    /// every app command of it, Undo and Redo among them, so what a panel does not handle itself
    /// comes here too and reaches the project's history.
    pub(crate) fn run_fired(&mut self, fired: &craft::ui::runtime::commands::Fired) {
        if !matches!(fired.phase, FirePhase::Press | FirePhase::Repeat) {
            return;
        }
        let params = if fired.command.params.is_object() { fired.command.params.clone() } else { json!({}) };
        // One of the user's scripts, by its key or its Tools ▸ Scripts row, a failure shown in the
        // Script output window.
        if let Some(name) = scripts::named(&fired.command) {
            scripts::run(self, name);
            return;
        }
        // A grid's commands are its panel's (the piano roll's, the playlist's), which runs them at
        // its cursor (`piano`, `playlist`).
        if on_a_grid(&fired.command.id) {
            return;
        }
        if let Some(command) = COMMANDS.iter().find(|c| c.id == fired.command.id) {
            self.invoke_with(command.id, params);
        }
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
        let covered = |desk: &dock::Desk, panel: Panel| desk.is_floating(panel) || desk.behind_tab(panel) || desk.front().is_some_and(|front| front != panel);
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
        dialogs::ask(self, title, text, command, params);
    }

    pub(crate) fn open_plugin(&mut self, target: PluginTarget) {
        if !self.plugin_windows.contains(&target) {
            self.plugin_windows.push(target);
        }
    }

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

    /// What the MIDI keyboards do this frame, and what the hosted plugins left for this thread.
    /// The typing keyboard plays in the root pass, where the keys no component took are known
    /// ([`Self::typing_keyboard`]).
    fn keyboards(&mut self) {
        self.midi_input();
        if let Some(host) = self.plugin_host.as_mut() {
            host.idle();
        }
    }

    /// The computer keyboard as a two-octave piano for the selected channel: Z S X D C… from C5,
    /// Q 2 W 3 E… from C6 (see [`Self::play`]). The keys are where those are on a US keyboard,
    /// whatever the system's layout prints on them, so QWERTZ and AZERTY play the same shape
    /// ([`typing_note`]). It plays the keys of this pass that no component claimed (a field being
    /// typed in and a focused control keep theirs, and so does a shortcut with a modifier; a bare
    /// one gives a piano key up, see [`Self::before_input`]). A frame's key events reach only its
    /// first pass, so a pass run again plays no key twice.
    fn typing_keyboard(&mut self, ctx: &egui::Context) {
        // A field being typed in keeps its keys.
        if !self.session.typing_keyboard || ctx.text_edit_focused() {
            return;
        }
        let events: Vec<(u8, bool)> = craft::ui::runtime::keys::unclaimed_events(ctx)
            .into_iter()
            .filter_map(|e| match e {
                egui::Event::Key { key, physical_key, pressed, repeat: false, modifiers } if !modifiers.any() => {
                    Some((typing_note(key, physical_key)?, pressed))
                }
                _ => None,
            })
            .collect();
        for (offset, pressed) in events {
            self.play(loopcraft_project::ROOT_KEY + offset, pressed, None);
        }
    }

    /// What the renderer reported since the last frame: the transport, the record markers and the
    /// meters. Once a frame, from `logic`.
    fn begin_frame(&mut self, ctx: &egui::Context) {
        self.now = ctx.input(|i| i.time);
        self.rec.frame = ctx.cumulative_frame_nr();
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
        let mut motion = RootEnv::new();
        motion.motion = theme::motion(&self.session.prefs());
        let reduced = motion.resolved(ctx).motion != craft::behavior::MotionMode::Full;
        let fall = if reduced { 0.0 } else { 0.86 };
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
    #[inline(never)]
    fn desk_body(&mut self, ui: &mut egui::Ui) {
        #[cfg(test)]
        tests_stack::diag_probe("desk_body");
        // Each part in a frame of its own (`widgets::shown_apart`): the dock nests every panel,
        // and must not hold the dialogs' frames while it does.
        let parts: [fn(&mut LoopcraftApp, &mut egui::Ui); 13] = [
            dock::Desk::show,
            export::show,
            midiimport::show,
            pickers::show,
            workspace::show,
            surface::show,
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
        }
        // Last: the desk reads this pass's front-to-back report of the floating windows, which
        // must follow every window above, and resolves Escape, closing the unfocused editors and
        // the window keys' toggles from it.
        dock::Desk::settle(self, ui);
    }

    /// One pass of the root window: the typing keyboard, then the window shell with the desk bar
    /// (the title bar under custom chrome, else the options bar) over the desk.
    #[inline(never)]
    fn frame(&mut self, ui: &mut egui::Ui) {
        #[cfg(test)]
        tests_stack::diag_probe("frame");
        self.typing_keyboard(ui.ctx());
        let chrome = self.chrome;
        let shell = widgets::built_apart(|| {
            // The desk is two rows: both its slots are as tall as the bar, where the slots' defaults
            // are one bar's height and would cut the second row off.
            AppShell::new(WindowKey::main())
                .title(
                    Slot::new(slots::TITLE).visible(chrome).reveal_if(chrome).size(SlotSize::Content),
                    |_| None,
                    |ui, _, app: &mut LoopcraftApp| {
                        #[cfg(test)]
                        tests_stack::diag_probe("shell title bar");
                        desk::desk_bar(app, ui)
                    },
                )
                .top(
                    Slot::new(slots::OPTIONS).visible(!chrome).reveal().label("Options").size(SlotSize::Content),
                    |_| None,
                    |ui, _, app: &mut LoopcraftApp| desk::desk_bar(app, ui),
                )
                .body(|ui, _, app: &mut LoopcraftApp| {
                    #[cfg(test)]
                    tests_stack::diag_probe("shell body");
                    app.desk_body(ui)
                })
        });
        let shown = shell.show(ui, self);
        // The OS files dropped on the window that no panel took (`AppShellOutput::dropped_files`,
        // `shell/app_shell.rs:534`): a pass reports only its own drop, so a pass run again opens
        // nothing twice.
        if !shown.dropped_files.is_empty() {
            dialogs::dropped_files(self, shown.dropped_files);
        }
        // What a copy of this pass took is ours; the clipboard holds the marker text for it.
        if std::mem::take(&mut self.copied) {
            ClipboardHandle::of(ui.ctx()).put(&[ClipItem::Text(CLIPBOARD_TEXT.into())]);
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
        #[cfg(test)]
        tests_stack::diag_probe("app ui");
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
        let mut rig = rig::Rig::with(Session::default(), 1.0 / 60.0);
        rig.frames(3);
        // Each stroke through the app's pre-input step, as a window runs it: the keymap fires there.
        let strike = |rig: &mut rig::Rig, key: K, physical_key: Option<K>| {
            let stroke = |pressed| egui::Event::Key { key, physical_key, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
            rig.h.event(stroke(true));
            rig.frames(2);
            let held: Vec<u8> = rig.app().held.iter().map(|&(note, ..)| note).collect();
            rig.h.event(stroke(false));
            rig.frames(2);
            assert!(rig.app().held.is_empty(), "{key:?} let go ends its note");
            held
        };
        let root = loopcraft_project::ROOT_KEY;
        // QWERTY: the letter is the place.
        assert_eq!(strike(&mut rig, K::Z, Some(K::Z)), [root]);
        assert_eq!(strike(&mut rig, K::Y, Some(K::Y)), [root + 21]);
        // QWERTZ prints Y bottom left and Z in the top row: the bottom-left key is still C5, the top-row one A6.
        assert_eq!(strike(&mut rig, K::Y, Some(K::Z)), [root]);
        assert_eq!(strike(&mut rig, K::Z, Some(K::Y)), [root + 21]);
        // AZERTY prints A where Q is and W where Z is.
        assert_eq!(strike(&mut rig, K::A, Some(K::Q)), [root + 12]);
        assert_eq!(strike(&mut rig, K::W, Some(K::Z)), [root]);
        // A key sent by name has no place: its name is taken. A key off the piano plays nothing.
        assert_eq!(strike(&mut rig, K::X, None), [root + 2]);
        assert!(strike(&mut rig, K::Q, Some(K::A)).is_empty());
        assert!(strike(&mut rig, K::A, None).is_empty());
        // Keypad 2 with Num Lock off is Down, not C♯6.
        assert!(strike(&mut rig, K::ArrowDown, Some(K::Num2)).is_empty());

        // Colemak prints L, Pattern / song mode's key, where U is: that key plays B6 and the mode stays.
        let song = rig.app().session.song_mode;
        assert_eq!(strike(&mut rig, K::L, Some(K::U)), [root + 23]);
        assert_eq!(rig.app().session.song_mode, song, "the piano key is not the shortcut");
        // Where L is on a US keyboard it plays nothing, so it is the shortcut there.
        assert!(strike(&mut rig, K::L, Some(K::L)).is_empty());
        assert_ne!(rig.app().session.song_mode, song);
        // With the typing keyboard off every key is a shortcut again.
        rig.h.state_mut().session.typing_keyboard = false;
        assert!(strike(&mut rig, K::L, Some(K::U)).is_empty());
        assert_eq!(rig.app().session.song_mode, song);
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
        // A drop has a place: the window's own target takes the files at the pointer.
        let at = rig.rect("transport.position").center();
        rig.send("ui.drop", json!({"paths": ["Grand Piano.SF2"], "x": at.x, "y": at.y}));
        rig.frames(3);
        eprintln!(
            "DIAG a_dropped_soundfont_gets_its_player_and_a_dropped_project_asks_about_unsaved_work: at {at:?}, channels {}",
            rig.app().session.project.channels.len()
        );
        let added = rig.app().session.project.channels.last().cloned().unwrap();
        assert_eq!(
            (added.plugin.kind, added.name.as_str(), added.plugin.sample.as_str()),
            (loopcraft_project::PluginKind::SoundFont, "Grand Piano", "Grand Piano.SF2")
        );

        // A project is asked about first, and nothing is thrown away while the question is open.
        let project = rig.app().session.project.clone();
        rig.send("ui.drop", json!({"paths": [song], "x": at.x, "y": at.y}));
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
