//! The LoopCraft egui frontend. A thin shell over [`loopcraft_engine::Session`]: panels read the
//! project and dispatch commands; nothing here owns document state. The same [`LoopcraftApp`] runs
//! in the desktop app, the web app and the headless snapshot harness, hosted by the framework
//! runtime, and is fully drivable through the framework control channel
//! ([`LoopcraftApp::attach_control`]: commands, state inspection, synthetic pointer and keyboard input).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::sync::Arc;

use craft::keymap::{Binding, Chord, CommandDef, CommandRef, Key, Keymap, Mods, Overrides, Platform, Scope, Scopes};
use craft::ui::contract::Tracked;
use craft::ui::runtime::commands::{AppCatalog, CommandInput, CommandSet as _, CommandState, CommandStates, FirePhase, PlayedKeys, WindowCommand};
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

/// Where the engine command `id` fires: the grid's commands (`gridkeys`) only in the piano roll,
/// which runs them at its cursor, so their keys are free everywhere else; the rest anywhere.
fn scope_of(id: &str) -> Scope {
    if loopcraft_engine::gridkeys::on_grid(id) { Scope::new(PIANO_ROLL).unwrap_or_else(Scope::app) } else { Scope::app() }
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
    let scopes = Scopes::new().with_labelled_panel(PIANO_ROLL, "Piano roll");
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
            // Shortcuts with a modifier, and keys off the piano, keep theirs.
            if self.session.typing_keyboard {
                commands = commands.played_keys(PlayedKeys::new(|key, physical| typing_note(key, physical).is_some()));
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
        // The grid's commands are the piano roll's, which runs them at its cursor (`piano`).
        if loopcraft_engine::gridkeys::on_grid(&fired.command.id) {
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

<<<<<<< HEAD
    /// Opens the workspace window of `panel` and brings it to the front.
=======
    /// A command in the main menu (`menu.<command id>`). A switch that is on shows it, and Last
    /// tweaked names the parameter. Returns whether it was chosen.
    fn menu_command(&mut self, ui: &mut egui::Ui, c: &'static loopcraft_engine::Command, label: &str) -> bool {
        let session = &self.session;
        let checked = session.checked(c.id).or_else(|| session.controllers.checked(c.id)).or_else(|| loopcraft_engine::workspace::checked(c.id));
        let tweaked = session.controllers.last_tweaked.as_ref().filter(|_| c.id == "tools.lastTweaked").map(|tweak| format!("{label}: {}", tweak.label));
        let (shortcut, mark) = (prefs::shortcut_of(c.id), checked.map_or(widgets::Mark::None, widgets::Mark::Tick));
        let row = widgets::MenuRow::new(tweaked.as_deref().unwrap_or(label)).shortcut(&shortcut).mark(mark);
        widgets::menu_entry(self, ui, "menu", c.id, label, row, true)
    }

    /// File ▸ Recent (`menu.file.sub.recent`): the projects last opened or saved, newest first
    /// (`menu.file.recent.<n>`), one whose file is gone dimmed, and Clear list
    /// (`menu.file.recent.clear`). Returns what `file.recent` is to be run with for the entry
    /// chosen, and whether that opens a project.
    fn recent_menu(&mut self, ui: &mut egui::Ui) -> Option<(Value, bool)> {
        let mut chosen = None;
        let entry = widgets::sub_menu(ui, "Recent", |ui| {
            let recent = prefs::recent_projects();
            for (n, path) in recent.iter().enumerate() {
                let (file, there) = (std::path::Path::new(path), std::path::Path::new(path).is_file());
                let name = file.file_name().map_or(path.as_str().into(), |name| name.to_string_lossy());
                let folder = file.parent().map_or_else(Default::default, |folder| folder.to_string_lossy());
                let mut label = egui::text::LayoutJob::default();
                let lettering = |color| egui::TextFormat { font_id: t::font(13.0), color, ..Default::default() };
                label.append(&name, 0.0, lettering(if there { t::TEXT() } else { t::TEXT_DIM() }));
                label.append(if there { folder.as_ref() } else { "no longer there" }, 12.0, lettering(t::TEXT_DIM()));
                if widgets::menu_entry(self, ui, "menu.file.recent", &n.to_string(), &name, widgets::MenuRow::new(label), true) {
                    chosen = Some((json!({"index": n}), there));
                }
            }
            if !recent.is_empty() {
                ui.separator();
            }
            let clear = if recent.is_empty() { "No recent projects" } else { "Clear list" };
            if widgets::menu_item(self, ui, "menu.file.recent", "clear", clear, !recent.is_empty()) {
                chosen = Some((json!({"clear": true}), false));
            }
        });
        widgets::submenu(self, ui, "menu.file.sub.recent", "Recent", &entry);
        chosen
    }

    /// The main menu: each bar entry is `menu.<name>`, a command in it `menu.<command id>`, a
    /// submenu `menu.<name>.sub.<submenu>`, an instrument of the Add menu `menu.add.<kind>` and a
    /// link of the Help menu `menu.<link id>`.
    fn menus(&mut self, ui: &mut egui::Ui) {
        let mut chosen: Option<&'static str> = None;
        let mut add_kind: Option<PluginKind> = None;
        let mut add_installed: Option<Value> = None;
        let mut recent = None;
        egui::MenuBar::new().ui(ui, |ui| {
            for (top, id) in MENUS {
                // The Add menu scrolls: a click on its scroll bar must not close it (its entries
                // close it themselves when chosen).
                let mut config = egui::containers::menu::MenuConfig::find(ui);
                if top == "Add" {
                    config = config.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
                }
                let button = egui::containers::menu::MenuButton::new(egui::RichText::new(top).font(t::font(t::BODY))).config(config);
                let (bar, _) = button.ui(ui, |ui| {
                    let mut subs: Vec<&str> = Vec::new();
                    for c in COMMANDS.iter() {
                        let Some(rest) = c.menu.strip_prefix(top).and_then(|r| r.strip_prefix('/')) else { continue };
                        match rest.split_once('/') {
                            None => {
                                if self.menu_command(ui, c, rest) {
                                    chosen = Some(c.id);
                                }
                                // What was open before sits right under Open.
                                if c.id == "file.open" {
                                    recent = self.recent_menu(ui).or(recent.take());
                                }
                            }
                            Some((sub, _)) if !subs.contains(&sub) => {
                                subs.push(sub);
                                let entry = widgets::sub_menu(ui, sub, |ui| {
                                    for c in COMMANDS.iter() {
                                        if let Some(leaf) = c
                                            .menu
                                            .strip_prefix(top)
                                            .and_then(|r| r.strip_prefix('/'))
                                            .and_then(|r| r.strip_prefix(sub))
                                            .and_then(|r| r.strip_prefix('/'))
                                            && self.menu_command(ui, c, leaf)
                                        {
                                            chosen = Some(c.id);
                                        }
                                    }
                                    if (top, sub) == ("Tools", "Scripts") {
                                        scripts::menu(self, ui);
                                    }
                                });
                                widgets::submenu(self, ui, &format!("{id}.sub.{}", widgets::menu_id(sub)), sub, &entry);
                            }
                            Some(_) => {}
                        }
                    }
                    if top == "Add" {
                        // The picker is in the View menu too: one command, two places.
                        if let Some(c) = COMMANDS.iter().find(|c| c.id == "view.pluginPicker")
                            && self.menu_command(ui, c, c.label)
                        {
                            chosen = Some(c.id);
                        }
                        // The instruments, built in and installed, scroll as one list.
                        (add_kind, add_installed) = widgets::menu_scroll(ui, id, |ui| {
                            let mut kind = None;
                            for k in loopcraft_engine::workspace::visible_kinds().into_iter().filter(|k| k.is_generator()) {
                                if widgets::menu_item(self, ui, id, k.id(), &workspace::kind_label(k), true) {
                                    kind = Some(k);
                                }
                            }
                            (kind, widgets::installed_instruments(self, ui, id))
                        });
                    }
                    if top == "Help" {
                        #[cfg(not(target_arch = "wasm32"))]
                        if widgets::menu_item(self, ui, "menu", "help.checkForUpdates", "Check for Updates…", true) {
                            self.updates.check(ui.ctx());
                            ui.close();
                        }
                        for (link, label, url) in LINKS {
                            if widgets::menu_item(self, ui, "menu", link, label, true) {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(*url));
                            }
                        }
                    }
                });
                self.register(id, bar.rect);
                self.focus.entry(&bar, top, focus::Menu::Bar);
            }
        });
        if let Some(id) = chosen {
            self.invoke(id);
        }
        if let Some(kind) = add_kind {
            self.exec("channel.add", json!({"kind": kind.id()}));
        }
        if let Some(plugin) = add_installed {
            self.exec("plugin.addInstalled", json!({"plugin": plugin}));
        }
        match recent {
            // Opening one throws the open project away: unsaved work is asked about first.
            Some((params, true)) => self.invoke_with("file.recent", params),
            // One that is gone is taken off the list, and the hint bar says so.
            Some((params, false)) => drop(self.exec("file.recent", params)),
            None => {}
        }
    }

    /// Minimize, maximize and close at the right end of the bar (custom chrome only). Returns the
    /// x where they begin, so the bar's own controls stop short of them.
    fn window_buttons(&mut self, ui: &egui::Ui, bar: Rect) -> f32 {
        if !self.chrome {
            return bar.right();
        }
        const W: f32 = 42.0;
        let p = ui.painter().clone();
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        for (i, (id, hint)) in [("window.minimize", "Minimize"), ("window.maximize", "Maximize / restore"), ("window.close", "Close")].into_iter().enumerate() {
            let r = Rect::from_min_max(pos2(bar.right() - W * (3 - i) as f32, bar.top()), pos2(bar.right() - W * (2 - i) as f32, bar.top() + 28.0));
            let resp = widgets::hit(self, ui, id, r, Sense::click(), hint);
            let close = i == 2;
            if resp.hovered() {
                p.rect_filled(r, 0.0, if close { t::RECORD() } else { widgets::tint(t::TOOLBAR(), 0.16) });
            }
            let stroke = egui::Stroke::new(1.2, if resp.hovered() && close { egui::Color32::WHITE } else { t::TEXT() });
            let (c, s) = (r.center(), 4.5);
            match i {
                0 => {
                    p.line_segment([c + vec2(-s, 0.0), c + vec2(s, 0.0)], stroke);
                }
                1 if maximized => {
                    p.rect_stroke(Rect::from_center_size(c + vec2(-1.0, 1.0), vec2(8.0, 8.0)), 1.0, stroke, egui::StrokeKind::Middle);
                    p.line_segment([c + vec2(-2.0, -5.0), c + vec2(5.0, -5.0)], stroke);
                    p.line_segment([c + vec2(5.0, -5.0), c + vec2(5.0, 2.0)], stroke);
                }
                1 => {
                    p.rect_stroke(Rect::from_center_size(c, vec2(2.0 * s, 2.0 * s)), 1.5, stroke, egui::StrokeKind::Middle);
                }
                _ => {
                    p.line_segment([c + vec2(-s, -s), c + vec2(s, s)], stroke);
                    p.line_segment([c + vec2(-s, s), c + vec2(s, -s)], stroke);
                }
            }
            if resp.clicked() {
                match i {
                    0 => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                    1 => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized)),
                    _ => self.invoke("file.exit"),
                }
            }
        }
        bar.right() - W * 3.0
    }

    /// With custom chrome the window has no system frame: its edges resize it.
    fn resize_edges(&mut self, ctx: &egui::Context, full: Rect) {
        use egui::viewport::ResizeDirection as D;
        const EDGE: f32 = 5.0;
        let (pos, pressed, maximized) = ctx.input(|i| (i.pointer.hover_pos(), i.pointer.primary_pressed(), i.viewport().maximized.unwrap_or(false)));
        let Some(pos) = pos.filter(|_| self.chrome && !maximized) else { return };
        let (n, s, w, e) = (pos.y < full.top() + EDGE, pos.y > full.bottom() - EDGE, pos.x < full.left() + EDGE, pos.x > full.right() - EDGE);
        let (direction, cursor) = match (n, s, w, e) {
            (true, _, true, _) => (D::NorthWest, egui::CursorIcon::ResizeNwSe),
            (true, _, _, true) => (D::NorthEast, egui::CursorIcon::ResizeNeSw),
            (_, true, true, _) => (D::SouthWest, egui::CursorIcon::ResizeNeSw),
            (_, true, _, true) => (D::SouthEast, egui::CursorIcon::ResizeNwSe),
            (true, ..) => (D::North, egui::CursorIcon::ResizeVertical),
            (_, true, ..) => (D::South, egui::CursorIcon::ResizeVertical),
            (_, _, true, _) => (D::West, egui::CursorIcon::ResizeHorizontal),
            (_, _, _, true) => (D::East, egui::CursorIcon::ResizeHorizontal),
            _ => return,
        };
        ctx.set_cursor_icon(cursor);
        if pressed {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
        }
    }

    /// The project panel at the start of the bar: the file over the project's title, and a key
    /// that names the project.
    fn project_panel(&mut self, ui: &egui::Ui, p: &egui::Painter, panel: Rect) {
        widgets::sunken(p, panel, 5.0, t::INSET());
        let file = self.session.path.as_deref().and_then(|path| std::path::Path::new(path).file_name()).and_then(|f| f.to_str()).unwrap_or("untitled");
        let title = &self.session.project.title;
        let text = Rect::from_min_max(panel.min + vec2(8.0, 0.0), pos2(panel.right() - 30.0, panel.bottom()));
        let clip = p.with_clip_rect(text);
        let dirty = if self.session.dirty { " •" } else { "" };
        clip.text(text.left_top() + vec2(0.0, 2.0), Align2::LEFT_TOP, format!("[{file}]{dirty}"), t::font(13.0), t::TEXT_DIM());
        clip.text(text.left_bottom() - vec2(0.0, 2.0), Align2::LEFT_BOTTOM, if title.is_empty() { "New project" } else { title }, t::font(14.0), t::TEXT());
        let key = Rect::from_center_size(pos2(panel.right() - 15.0, panel.center().y), egui::Vec2::splat(widgets::MIN_HIT + 2.0));
        if widgets::bare_button(self, ui, "options.project", key, Icon::Settings, false, t::TEXT_DIM(), "Project settings: name the project").clicked() {
            self.invoke("options.project");
        }
    }

    /// The hint bar at the end of the bar's lower row: the last error, a notice, the lead-in, or
    /// what the control under the pointer does; at rest, how far into the song the playhead is.
    fn hint_bar(&self, p: &egui::Painter, well: Rect) {
        widgets::sunken(p, well, 5.0, t::INSET());
        let inner = well.shrink2(vec2(8.0, 0.0));
        let lead = match self.lead {
            LeadIn::None => "",
            LeadIn::Count => "Counting in: recording starts after one bar",
            LeadIn::Input => "Waiting for input: the first note or sound starts recording",
        };
        let (text, color) = if !self.status.is_empty() {
            (self.status.clone(), t::RECORD())
        } else if !self.notice.is_empty() {
            (self.notice.clone(), t::TEXT())
        } else if !lead.is_empty() {
            (lead.to_string(), t::ACCENT())
        } else if !self.hint_shown.is_empty() {
            (self.hint_shown.clone(), t::TEXT())
        } else {
            let secs = self.session.secs_at(self.transport.tick);
            (format!("{}:{:02}:{:02}", (secs / 60.0) as u32, (secs % 60.0) as u32, (secs.fract() * 100.0) as u32), t::TEXT_DIM())
        };
        widgets::label(p, inner, &text, 12.5, color);
    }

    /// The top bar, two rows read left to right. Row one: the project panel, the transport,
    /// tempo, the metronome and recording switches, the song position, the output monitor and
    /// the engine's load, undo and redo, quick actions, and the window buttons (custom chrome). Row
    /// two: the menus, master volume and pitch, the song position slider, typing keyboard and step edit,
    /// snap, the pattern selector, the window shortcuts and the hint bar. Its empty space drags
    /// the window.
    fn toolbar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        self.focus.panel();
        let p = ui.painter().clone();
        let ctx = ui.ctx().clone();
        let (upper, lower) = rect.split_top_bottom_at_y(rect.top() + 41.0);
        // Flat: the upper row a step lighter than the lower, no gradient.
        p.rect_filled(upper, 0.0, widgets::tint(t::TOOLBAR(), 0.03));
        p.rect_filled(lower, 0.0, t::TOOLBAR());
        p.line_segment([upper.left_bottom() + vec2(0.0, 0.5), upper.right_bottom() + vec2(0.0, 0.5)], t::line(t::TOOLBAR_LINE()));
        p.line_segment([rect.left_bottom() - vec2(0.0, 1.0), rect.right_bottom() - vec2(0.0, 1.0)], egui::Stroke::new(2.0, t::TOOLBAR_LINE()));
        if self.chrome {
            // It says nothing of its own: the hint bar under the pointer keeps naming the project.
            self.register_in(ui, "window.titlebar", rect);
            // No stop for the keyboard: the bar does nothing a key could ask of it. Its empty part
            // moves the window, and a double-click there maximises it.
            craft_window::title_bar::empty_area(ui, rect);
        }
        let project = self.session.project.clone();
        let on = |app: &LoopcraftApp, id: &str| app.session.checked(id) == Some(true);
        // The window's own buttons keep the right end of the upper row.
        let (y1, y2, right) = (rect.top() + 3.0, rect.top() + 45.0, rect.right() - 4.0);
        let right_one = self.window_buttons(ui, rect) - 4.0;
        let panel = Rect::from_min_size(pos2(rect.left() + 4.0, y1 + 1.0), vec2(304.0, 36.0));
        self.project_panel(ui, &p, panel);

        // Row one: the groups by about what each takes, and the order they give way in when the
        // window is too narrow for all of them, the least needed first.
        const ROW_ONE: [(&str, f32); 8] = [
            ("transport", 130.0),
            ("tempo", 72.0),
            ("metronome", 195.0),
            ("position", 128.0),
            ("monitor", 292.0),
            ("monitor.graph", 20.0),
            ("history", 63.0),
            ("actions", 195.0),
        ];
        let order = ["monitor.graph", "monitor", "actions", "history", "metronome", "position"];
        let away = Row::away(&ROW_ONE, &order, right_one - panel.right());
        let mut row = Row::new(panel.right() + 2.0, y1, 38.0, right_one, away);
        if row.group(&p, "transport") {
            // PAT over SONG, play and stop in one capsule; record beside it.
            let capsule = row.slot(100.0, 0.0).shrink2(vec2(0.0, 1.0));
            widgets::sunken(&p, capsule, 5.0, t::INSET());
            let mode = Rect::from_min_size(capsule.min, vec2(35.0, capsule.height()));
            let play = Rect::from_min_max(pos2(mode.right(), capsule.top()), pos2(mode.right() + 31.0, capsule.bottom()));
            for x in [mode.right(), play.right()] {
                p.line_segment([pos2(x, capsule.top() + 7.0), pos2(x, capsule.bottom() - 7.0)], t::line(t::TOOLBAR_LINE()));
            }
            let resp = widgets::hit(self, ui, "transport.mode", mode, Sense::click(), "Pattern / song mode (L)");
            let song = self.session.song_mode;
            for (i, (text, lit)) in [("PAT", !song), ("SONG", song)].into_iter().enumerate() {
                let half = Rect::from_min_size(pos2(mode.left() + 3.0, mode.top() + 3.0 + 15.0 * i as f32), vec2(mode.width() - 6.0, 14.0));
                if lit {
                    widgets::lit(&p, half, 2.0, 0.0);
                }
                p.text(half.center(), Align2::CENTER_CENTER, text, t::font(10.5), if lit { t::TEXT_DARK() } else { t::TEXT_DIM() });
            }
            widgets::access(self, ui, resp.id, |node| node.set_value(if song { "Song" } else { "Pattern" }));
            if resp.clicked() {
                self.exec("transport.mode", json!({}));
            }
            let playing = self.transport.playing;
            let hint = widgets::shortcut_hint("Play", "transport.play");
            if widgets::bare_button(self, ui, "transport.play", play.shrink(3.0), Icon::Play, playing, t::TEXT(), &hint).clicked() {
                self.exec("transport.play", json!({}));
            }
            let stop = Rect::from_min_max(pos2(play.right(), capsule.top()), capsule.max).shrink(3.0);
            if widgets::bare_button(self, ui, "transport.stop", stop, Icon::Stop, false, t::TEXT(), "Stop").clicked() {
                self.exec("transport.stop", json!({}));
            }
            let recording = self.recording;
            let hint = "Record: typing-keyboard and MIDI notes go into the playing pattern; with Options > Record audio input, the input is recorded into the playlist in song mode";
            let record = row.slot(27.0, 0.0).shrink2(vec2(0.0, 5.0));
            if widgets::bare_button(self, ui, "transport.record", record, Icon::Record, recording, t::RECORD(), hint).clicked() {
                self.exec("transport.record", json!({}));
            }
        }
        if row.group(&p, "tempo") {
            let tempo = row.slot(tempo_width(&ctx), 0.0).shrink2(vec2(0.0, 2.0));
            let resp =
                widgets::hit(self, ui, "transport.tempo", tempo, Sense::click_and_drag(), "Tempo: drag up or down, right-click to tap it in or automate it");
            widgets::sunken(&p, tempo, 5.0, t::INSET_DARK());
            // Whole beats large, the thousandths small, and a mark that it turns up and down.
            let (whole, fraction) = tempo_lettering(&ctx, project.tempo);
            let (at, after) = tempo_places(tempo, whole.size(), fraction.size());
            let clip = p.with_clip_rect(tempo);
            clip.galley(at.min, whole, t::ACCENT());
            clip.galley(after.min, fraction, t::ACCENT());
            for (y, up) in [(tempo.center().y - 4.0, true), (tempo.center().y + 4.0, false)] {
                let tip = if up { -2.0 } else { 2.0 };
                let x = tempo.right() - 5.0;
                p.add(egui::Shape::convex_polygon(vec![pos2(x - 2.5, y - tip), pos2(x + 2.5, y - tip), pos2(x, y + tip)], t::TEXT_DIM(), egui::Stroke::NONE));
            }
            let tools = || {
                let [automate, link] = mixer::target_items(json!({"type": "tempo"}));
                [("Tap tempo", "view.tempoTapper", json!({})), automate, link]
            };
            match mixer::menu(self, &resp, "transport.tempo", tools) {
                // The tap is timed by `invoke`.
                Some(("view.tempoTapper", _)) => self.invoke("view.tempoTapper"),
                Some((command, params)) => drop(self.exec(command, params)),
                None => {}
            }
            widgets::access(self, ui, resp.id, |node| focus::slider(node, (project.tempo - 10.0) / 512.0, Some(format!("{:.3} BPM", project.tempo))));
            // An arrow key is a beat a minute.
            let nudged = self.focus.nudge(ui, &resp).and_then(focus::Nudge::pixels);
            if let Some(d) = widgets::drag_amount(ui, &resp, 1.0).or(nudged) {
                let key = self.drag_key("tempo");
                self.exec("transport.tempo", json!({"bpm": project.tempo + d * 0.5, "drag": key}));
            }
        }
        if row.group(&p, "metronome") {
            for (id, glyph, label) in [
                ("options.metronome", Icon::Metronome, "Metronome"),
                ("options.startOnInput", Icon::Hourglass, "Start on input: recording waits for the first note or sound"),
                ("options.precount", Icon::Stopwatch, "Recording precount: a bar is counted in before recording"),
                ("options.blendNotes", Icon::Blend, "Blend recorded notes: a new take adds to the notes already there"),
                ("options.loopRecord", Icon::Loop, "Loop record: the pattern keeps looping while recording"),
                ("transport.panic", Icon::Panic, "Stop sound"),
            ] {
                let lit = on(self, id);
                if widgets::icon_button(self, ui, id, row.key(), glyph, lit, t::KNOB_MARK(), &widgets::shortcut_hint(label, id)).clicked() {
                    self.exec(id, json!({}));
                }
            }
        }
        if row.group(&p, "position") {
            // A place in the song goes by the signature in force there; one in a pattern by the project's own.
            let (tick, bars) = (self.transport.tick.max(0.0) as u32, project.bars());
            let metre = if self.session.song_mode { *bars.at(tick) } else { bars.base };
            let time = format!("{}:{:02}:{:02}", metre.bar_of(tick) + 1, metre.offset(tick) / STEP + 1, metre.offset(tick) % STEP);
            let clock = row.slot(128.0, 0.0).shrink2(vec2(0.0, 1.0));
            widgets::readout(self, ui, "transport.position", clock, "Position", &time, "Position: where the playhead is, as bar, step and tick");
            widgets::sunken(&p, clock, 5.0, t::INSET_DARK());
            let digits = t::ACCENT();
            p.with_clip_rect(clock).text(clock.right_center() + vec2(-9.0, 3.0), Align2::RIGHT_CENTER, &time, t::font(28.0), digits);
            p.text(clock.right_top() + vec2(-9.0, 2.0), Align2::RIGHT_TOP, "B:S:T", t::font(8.0), t::TEXT_DIM());
        }
        if row.group(&p, "monitor") {
            let graph = !row.away.contains(&"monitor.graph");
            let slots = [row.slot(86.0, 0.0), row.slot(77.0, 0.0), row.slot(if graph { 140.0 } else { 120.0 }, 0.0)];
            self.output_monitor(ui, &p, slots, graph);
        }
        if row.group(&p, "history") {
            for (id, glyph, enabled, label) in
                [("edit.undo", Icon::Undo, self.session.can_undo(), "Undo"), ("edit.redo", Icon::Redo, self.session.can_redo(), "Redo")]
            {
                let color = if enabled { t::KNOB_MARK() } else { t::TEXT_DIM().gamma_multiply(0.5) };
                if widgets::icon_button(self, ui, id, row.key(), glyph, false, color, &widgets::shortcut_hint(label, id)).clicked() {
                    self.exec(id, json!({}));
                }
            }
        }
        if row.group(&p, "actions") {
            for (id, glyph, label) in [
                ("edit.cut", Icon::Cut, "Cut the selected notes"),
                ("options.recordAudio", Icon::Mic, "Record audio input: recording takes the audio input into the playlist"),
                ("help.index", Icon::Help, "Help: the manual"),
                ("file.save", Icon::Save, "Save the project"),
                ("file.export", Icon::Export, "Export the song as a WAV file"),
                ("options.files", Icon::Info, "Project info and file settings"),
            ] {
                let lit = on(self, id);
                if widgets::icon_button(self, ui, id, row.key(), glyph, lit, t::KNOB_MARK(), &widgets::shortcut_hint(label, id)).clicked() {
                    match LINKS.iter().find(|link| link.0 == id) {
                        Some((.., url)) => ctx.open_url(egui::OpenUrl::new_tab(*url)),
                        None => self.invoke(id),
                    }
                }
            }
        }
        row.close(&p);

        // Row two: the menus, on a panel of their own as wide as their names.
        let face = t::font(t::BODY);
        let names: f32 = MENUS.iter().map(|menu| p.layout_no_wrap(menu.0.to_string(), face.clone(), t::TEXT()).size().x + 7.0).sum();
        let menus = Rect::from_min_size(pos2(rect.left() + 4.0, y2 + 1.0), vec2(names + 8.0, 32.0));
        widgets::raised(&p, menus, 5.0, t::WINDOW_TITLE(), false);
        let mut menu_ui = ui.new_child(egui::UiBuilder::new().max_rect(menus.shrink2(vec2(4.0, 4.0))));
        menu_ui.spacing_mut().button_padding.x = 3.0;
        menu_ui.spacing_mut().item_spacing.x = 1.0;
        self.menus(&mut menu_ui);
        const ROW_TWO: [(&str, f32); 7] =
            [("volume", 30.0), ("volume.pitch", 39.0), ("seek", 190.0), ("modes", 63.0), ("snap", 92.0), ("patterns", 170.0), ("windows", 195.0)];
        let away = Row::away(&ROW_TWO, &["seek", "modes", "volume.pitch", "volume"], right - menus.right() - 120.0);
        let mut row = Row::new(menus.right() + 2.0, y2, 33.0, right, away);
        if row.group(&p, "volume") {
            let level = mixer::gain_to_fader(project.mixer.first().map_or(1.0, |m| m.volume));
            if let Some(to) = widgets::knob(self, ui, "master.volume", row.slot(30.0, 0.0), level, 0.8, "Master volume") {
                let key = self.drag_key("master.volume");
                self.exec("mixer.set", json!({"insert": 0, "volume": mixer::fader_to_gain(to), "drag": key}));
            }
            widgets::access(self, ui, egui::Id::new("master.volume"), |node| node.set_value(mixer::db_reading(mixer::fader_to_gain(level))));
            if !row.away.contains(&"volume.pitch") {
                self.master_pitch(ui, row.slot(36.0, 2.0));
            }
        }
        if row.group(&p, "seek") {
            let well = row.slot(190.0, 0.0);
            let len = if self.session.song_mode { project.song_len() } else { project.pattern_len(self.session.pattern) }.max(1) as f32;
            let at = (self.transport.tick as f32 / len).clamp(0.0, 1.0);
            let resp = widgets::hit(self, ui, "transport.seek", well, Sense::click_and_drag(), "Song position: drag or click to move the playhead");
            let track = Rect::from_center_size(well.center(), vec2(well.width() - 12.0, 2.0));
            p.rect_filled(track, 1.0, t::TOOLBAR_LINE());
            p.rect_filled(track.with_max_x(track.left() + track.width() * at), 1.0, t::ACCENT().gamma_multiply(0.6));
            let thumb = Rect::from_center_size(pos2(track.left() + track.width() * at, track.center().y), vec2(7.0, 15.0));
            widgets::raised(&p, thumb, 2.0, widgets::mix(t::BUTTON(), t::HAIRLINE(), widgets::hover(&p, &resp)), resp.dragged());
            widgets::access(self, ui, resp.id, |node| focus::slider(node, at, None));
            let to = match self.focus.nudge(ui, &resp) {
                Some(nudge) => Some(nudge.of(at, 0.0)),
                None => resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()).map(|ptr| (ptr.x - track.left()) / track.width()),
            };
            if let Some(to) = to {
                self.exec("transport.seek", json!({"tick": (to.clamp(0.0, 1.0) * len) as u32}));
            }
        }
        if row.group(&p, "modes") {
            for (id, glyph, label) in [
                ("options.typingKeyboard", Icon::Keyboard, "Typing keyboard to piano"),
                ("options.stepEdit", Icon::StepEdit, "Step edit: notes played while recording is armed go in at the cursor, which steps on"),
            ] {
                let lit = on(self, id);
                if widgets::icon_button(self, ui, id, row.key(), glyph, lit, t::KNOB_MARK(), &widgets::shortcut_hint(label, id)).clicked() {
                    self.exec(id, json!({}));
                }
            }
        }
        if row.group(&p, "snap") {
            let magnet = row.slot(18.0, 0.0);
            let snap_rect = Rect::from_min_size(pos2(row.slot(68.0, 0.0).left(), y2 + 5.5), vec2(68.0, 22.0));
            let resp = widgets::hit(self, ui, "snap", magnet.union(snap_rect), Sense::click(), "Snap: what edits align to. Click for the next setting");
            let near = widgets::hover(&p, &resp);
            widgets::icon(&p, Icon::Magnet, Rect::from_center_size(magnet.center(), egui::Vec2::splat(15.0)), widgets::mix(t::TEXT_DIM(), t::TEXT(), near));
            widgets::sunken(&p, snap_rect, 3.0, t::INSET());
            let snap = self.session.view.snap;
            widgets::label(&p, snap_rect.shrink2(vec2(7.0, 0.0)), snap.label(), 13.0, t::TEXT());
            widgets::caret(&p, snap_rect.right_center() - vec2(9.0, 0.0), widgets::mix(t::TEXT_DIM(), t::ACCENT(), near));
            widgets::access(self, ui, resp.id, |node| node.set_value(snap.label()));
            if resp.clicked() {
                self.session.view.snap = snap.next();
            }
        }
        if row.group(&p, "patterns") {
            if widgets::bare_button(self, ui, "pattern.prev", row.slot(14.0, 0.0), Icon::Left, false, t::TEXT_DIM(), "Previous pattern").clicked() {
                self.exec("pattern.select", json!({"delta": -1}));
            }
            let name = row.slot(104.0, 0.0).shrink2(vec2(0.0, 1.0));
            let hint = "Pattern selector: click to pick. In the list, drag a pattern to another place, right-click it for more";
            let resp = widgets::hit(self, ui, "pattern.picker", name, Sense::click(), hint);
            widgets::sunken(&p, name, 5.0, widgets::mix(t::INSET_DARK(), t::HAIRLINE(), 0.25 * widgets::hover(&p, &resp)));
            let label = project.patterns.get(self.session.pattern).map_or("", |pat| pat.name.as_str());
            p.with_clip_rect(name.shrink2(vec2(6.0, 0.0))).text(name.right_center() - vec2(9.0, 0.0), Align2::RIGHT_CENTER, label, t::display(21.0), t::TEXT());
            widgets::access(self, ui, resp.id, |node| {
                node.set_role(egui::accesskit::Role::ComboBox);
                node.set_value(label);
            });
            patterns::picker(self, &resp);
            if widgets::bare_button(self, ui, "pattern.next", row.slot(14.0, 0.0), Icon::Right, false, t::TEXT_DIM(), "Next pattern").clicked() {
                self.exec("pattern.select", json!({"delta": 1}));
            }
            let hint = widgets::shortcut_hint("New pattern", "pattern.add");
            if widgets::bare_button(self, ui, "pattern.add", row.slot(20.0, 0.0), Icon::Plus, false, t::TEXT(), &hint).clicked() {
                self.exec("pattern.add", json!({}));
            }
        }
        if row.group(&p, "windows") {
            let v = self.session.view.clone();
            for (id, glyph, open, label) in [
                ("view.playlist", Icon::Playlist, v.playlist, "View playlist"),
                ("view.pianoRoll", Icon::PianoRoll, v.piano_roll, "View piano roll"),
                ("view.channelRack", Icon::Rack, v.channel_rack, "View channel rack"),
                ("view.mixer", Icon::Mixer, v.mixer, "View mixer"),
                ("view.browser", Icon::Browser, v.browser, "View browser"),
                ("view.pluginPicker", Icon::Plug, v.tools.picker.is_some(), "Plugin picker"),
            ] {
                // An open window lights its key's glyph, not the key: there are often several.
                let glyph_color = if open { t::ACCENT() } else { t::KNOB_MARK() };
                let resp = widgets::icon_button(self, ui, id, row.key(), glyph, false, glyph_color, &widgets::shortcut_hint(label, id));
                widgets::access(self, ui, resp.id, |node| node.set_toggled(open.into()));
                if resp.clicked() {
                    self.invoke(id);
                }
            }
        }
        row.close(&p);
        let well = Rect::from_min_max(pos2(row.x + 7.0, y2 + 1.0), pos2(right, y2 + 33.0));
        if well.width() > 60.0 {
            self.hint_bar(&p, well);
        }
    }

    /// The output monitor: the scope, the master's peaks, and the engine's load well (with its
    /// graph when `graph`).
    fn output_monitor(&mut self, ui: &egui::Ui, p: &egui::Painter, [scope, peaks, load]: [Rect; 3], graph: bool) {
        let scope = scope.shrink2(vec2(0.0, 2.5));
        widgets::sunken(p, scope, 5.0, t::INSET_DARK());
        let n = self.heard.scope.len().max(2) as f32;
        let at = |(i, s): (usize, &f32)| {
            pos2(scope.left() + 4.0 + (scope.width() - 8.0) * i as f32 / n, scope.center().y - s.clamp(-1.0, 1.0) * (scope.height() / 2.0 - 3.0))
        };
        let trace: Vec<egui::Pos2> = self.heard.scope.iter().enumerate().map(at).collect();
        if trace.len() > 1 {
            p.with_clip_rect(scope).add(egui::Shape::line(trace, egui::Stroke::new(1.2, t::LED())));
        } else {
            p.line_segment([scope.left_center() + vec2(4.0, 0.0), scope.right_center() - vec2(4.0, 0.0)], egui::Stroke::new(1.2, t::LED().gamma_multiply(0.6)));
        }
        // Left over right, each as long as its peak reads on the meters' scale.
        let peaks = peaks.shrink2(vec2(0.0, 7.5));
        widgets::sunken(p, peaks, 4.0, t::INSET_DARK());
        for (i, level) in self.meters.first().copied().unwrap_or_default().into_iter().enumerate() {
            let frac = widgets::meter_frac(20.0 * level.max(1e-6).log10());
            let lane = Rect::from_min_size(peaks.min + vec2(4.0, 4.0 + 8.0 * i as f32), vec2((peaks.width() - 8.0) * frac, 4.0));
            if frac > 0.0 {
                p.rect_filled(lane, 1.0, if frac > 0.89 { t::RECORD() } else { t::METER_LOW() });
            }
        }
        self.load_well(ui, p, load.shrink2(vec2(0.0, 2.5)), graph);
    }

    /// A panel's body, and its tools in its title bar (`ui` has both: the bar is its top, the
    /// room for tools in it `self.dock.bar`).
    fn show_panel(&mut self, panel: Panel, ui: &mut egui::Ui) {
        let whole = ui.max_rect();
        let body = whole.with_min_y(self.dock.bar.bottom());
        let below = |ui: &mut egui::Ui| ui.new_child(egui::UiBuilder::new().max_rect(body).id_salt("body"));
        match panel {
            // These two lay out their tool strips themselves: the piano roll's wraps under the bar.
            Panel::Playlist => playlist::show(self, ui),
            Panel::PianoRoll => {
                piano::show(self, ui);
                // What the roll did to the notes itself, it has brought its selection in line with.
                self.piano.held.keep(&self.session.project);
            }
            Panel::Mixer => mixer::show(self, &mut below(ui)),
            Panel::Rack => {
                rack::tools(self, ui);
                let mut ui = below(ui);
                ui.set_clip_rect(body.intersect(ui.clip_rect()));
                ui.painter().rect_filled(body, 0.0, t::RACK());
                egui::ScrollArea::both().id_salt("rack.scroll").auto_shrink(false).show(&mut ui, |ui| rack::show(self, ui));
            }
        }
    }

    fn panel_open(&mut self, panel: Panel) -> &mut bool {
        let v = &mut self.session.view;
        match panel {
            Panel::Playlist => &mut v.playlist,
            Panel::PianoRoll => &mut v.piano_roll,
            Panel::Rack => &mut v.channel_rack,
            Panel::Mixer => &mut v.mixer,
        }
    }

    /// Whether `panel` floats over the desk (when it is open) instead of sitting docked in it.
    pub(crate) fn floating(&mut self, panel: Panel) -> &mut bool {
        let floating = &mut self.session.view.floating;
        match panel {
            Panel::Playlist => &mut floating.playlist,
            Panel::PianoRoll => &mut floating.piano_roll,
            Panel::Rack => &mut floating.channel_rack,
            Panel::Mixer => &mut floating.mixer,
        }
    }

    /// What a panel's title says after its name: where in the project it is (the arrangement the
    /// playlist shows and the pattern it places, the channel the piano roll edits), each part
    /// followed by a chevron.
    fn crumbs(&self, panel: Panel) -> Vec<String> {
        let project = &self.session.project;
        let pattern = project.patterns.get(self.session.pattern).map_or(String::new(), |pat| pat.name.clone());
        let channel = project.channels.get(self.session.channel).map_or(String::new(), |ch| ch.name.clone());
        match panel {
            Panel::Playlist => {
                let arrangement = project.arrangements.get(project.arrangement).map_or("", |a| a.name.as_str());
                vec![format!("{} \u{2013} {arrangement}", panel.title()), pattern]
            }
            Panel::PianoRoll => vec![format!("{} \u{2013} {channel}", panel.title())],
            Panel::Rack | Panel::Mixer => vec![panel.title().to_string()],
        }
    }

    /// A panel, docked or floating, in `rect`: its title bar (the panel's own tools, its title
    /// and tabs, its window keys) over its `body` (none while it is folded). Returns whether its
    /// title was double-clicked.
    fn panel(&mut self, ui: &mut egui::Ui, rect: Rect, tabs: &[Panel], active: Panel, body: bool) -> bool {
        self.focus.panel();
        // Ctrl+F6 lands on the tab that is shown, not on the first of them nor on the tools before it.
        let entered = self.focus.take_entry();
        let header = Rect::from_min_size(rect.min, vec2(rect.width(), active.header_h()));
        let p = ui.painter().with_clip_rect(header);
        p.rect_filled(header, egui::CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, t::WINDOW_TITLE());
        p.line_segment([header.left_bottom() - vec2(0.0, 0.5), header.right_bottom() - vec2(0.0, 0.5)], t::line(t::BORDER()));
        // The tools go between the left end and the window keys, leaving the title room for the
        // names of the tabs.
        let names: f32 = tabs.iter().map(|tab| p.layout_no_wrap(tab.title().to_string(), t::display(t::TITLE), t::TEXT()).size().x + 18.0).sum();
        let keys = if self.session.view.layout == Layout::Windows { 66.0 } else { 46.0 };
        self.dock.bar = Rect::from_min_max(header.min + vec2(6.0, 0.0), pos2(header.right() - keys, header.bottom()));
        self.dock.title_min = names;
        // The title is laid out first, where the tools left it room the frame before: to the
        // keyboard the tab comes first, then the window keys, the tools and the body.
        let bar = self.dock.bar;
        let kept = egui::Id::new(("panel.title", active.id()));
        let (left, right) = ui.ctx().data(|d| d.get_temp::<(f32, f32)>(kept)).unwrap_or_default();
        self.dock.tools_end(bar.left() + left, bar.right() - right);
        let flip = self.panel_title(ui, header, tabs, active, entered);
        self.dock.tools_end(bar.left(), bar.right());
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(if body { rect } else { header }).id_salt(("dock", active.id())));
        child.set_clip_rect(child.max_rect().intersect(ui.clip_rect()));
        self.show_panel(active, &mut child);
        let room = (self.dock.title.left() - bar.left(), bar.right() - self.dock.title.right());
        if room != (left, right) {
            ui.ctx().data_mut(|d| d.insert_temp(kept, room));
            ui.ctx().request_repaint();
        }
        flip
    }

    /// The title bar's lettering and keys: the tab of each panel docked here (the one in front
    /// first, with where it is as a trail of chevrons), then the window keys: in the windows
    /// layout minimise, maximise or float, and close; tiled, float or dock, and close. Returns
    /// whether the title was double-clicked.
    fn panel_title(&mut self, ui: &egui::Ui, header: Rect, tabs: &[Panel], active: Panel, entered: bool) -> bool {
        let mut flip = false;
        let room = self.dock.title.intersect(header);
        let p = ui.painter().with_clip_rect(room);
        let mut x = room.left() + 8.0;
        // The one in front first, with its trail; the others after it.
        for &tab in std::iter::once(&active).chain(tabs.iter().filter(|tab| **tab != active)) {
            let front = tab == active;
            let parts = if front { self.crumbs(tab) } else { vec![tab.title().to_string()] };
            let start = x;
            for part in &parts {
                let galley = p.layout_no_wrap(part.clone(), t::display(t::TITLE), if front { t::TEXT() } else { t::TEXT_DIM() });
                let width = galley.size().x;
                p.galley(pos2(x, header.center().y - galley.size().y / 2.0), galley, t::TEXT());
                x += width;
                if front && tab != Panel::Rack && tab != Panel::Mixer {
                    let c = pos2(x + 10.0, header.center().y);
                    p.add(egui::Shape::line(vec![c + vec2(-2.0, -4.0), c + vec2(2.0, 0.0), c + vec2(-2.0, 4.0)], egui::Stroke::new(1.3, t::TEXT_DIM())));
                    x += 20.0;
                } else {
                    x += 6.0;
                }
            }
            let r = Rect::from_x_y_ranges(start - 4.0..=(x - 2.0).min(room.right()).max(start + widgets::MIN_HIT - 4.0), header.y_range());
            let hint = if tabs.len() > 1 {
                "Show this window in front of the others docked with it"
            } else {
                "Drag the window's edges to resize it; float or close it at the right"
            };
            let resp = widgets::hit(self, ui, &format!("panel.{}.tab", tab.id()), r, Sense::click(), hint);
            widgets::access(self, ui, resp.id, |node| {
                node.set_role(egui::accesskit::Role::Tab);
                node.set_label(tab.title());
                node.set_selected(front);
            });
            if entered && front {
                resp.request_focus();
            }
            if tabs.len() > 1 && front {
                p.line_segment([r.left_bottom() + vec2(3.0, -1.5), r.right_bottom() + vec2(-3.0, -1.5)], egui::Stroke::new(2.0, t::ACCENT()));
            }
            if resp.clicked() {
                self.dock.top_tab = tab;
            }
            flip |= resp.double_clicked() && front;
            x += 10.0;
        }
        let p = ui.painter().with_clip_rect(header);
        let floating = *self.floating(active);
        let windows = self.session.view.layout == Layout::Windows;
        let float = match (windows, floating) {
            (true, true) => "Maximise this window in the workspace",
            (false, true) => "Dock this window",
            (_, false) => "Float this window",
        };
        let keys = [("close", "Close this window"), ("float", float), ("minimize", "Minimise this window to its title bar, or restore it")];
        for (i, (what, hint)) in keys.into_iter().take(if windows { 3 } else { 2 }).enumerate() {
            // The marks are small; what answers to the pointer is all the room there is between them.
            let r = Rect::from_center_size(pos2(header.right() - 13.0 - 20.0 * i as f32, header.center().y), egui::Vec2::splat(widgets::MIN_HIT));
            let resp = widgets::hit(self, ui, &format!("panel.{}.{what}", active.id()), r, Sense::click(), hint);
            widgets::access(self, ui, resp.id, |node| node.set_label(format!("{} {}", hint.trim_end_matches(" this window"), active.title())));
            let stroke = egui::Stroke::new(1.3, if resp.hovered() { t::TEXT() } else { t::TEXT_DIM() });
            let c = r.center();
            if i == 2 {
                p.line_segment([c + vec2(-4.0, 0.0), c + vec2(4.0, 0.0)], stroke);
                if resp.clicked() {
                    let folded = &mut self.win_frame(active).minimised;
                    *folded = !*folded;
                }
            } else if i == 0 {
                p.line_segment([c + vec2(-4.0, -4.0), c + vec2(4.0, 4.0)], stroke);
                p.line_segment([c + vec2(-4.0, 4.0), c + vec2(4.0, -4.0)], stroke);
                if resp.clicked() {
                    *self.panel_open(active) = false;
                }
            } else {
                p.rect_stroke(Rect::from_center_size(c + vec2(1.5, -1.5), vec2(7.0, 7.0)), 1.0, stroke, egui::StrokeKind::Middle);
                p.rect_stroke(Rect::from_center_size(c + vec2(-1.5, 1.5), vec2(7.0, 7.0)), 1.0, stroke, egui::StrokeKind::Middle);
                if resp.clicked() {
                    *self.floating(active) = !floating;
                    self.win_frame(active).minimised = false;
                }
            }
        }
        flip
    }

    /// A docked panel: frame, title bar and body laid into `rect`, so it follows the window size.
    fn docked(&mut self, ui: &mut egui::Ui, rect: Rect, tabs: &[Panel], active: Panel) {
        let radius = t::RADIUS;
        ui.painter().rect_filled(rect, radius, t::WINDOW());
        let mut framed = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        // The corners are the frame's: what is drawn inside keeps to them.
        framed.set_clip_rect(rect.shrink(1.0).intersect(ui.clip_rect()));
        self.panel(&mut framed, rect.shrink(1.0), tabs, active, true);
        ui.painter().rect_stroke(rect, radius, t::line(t::BORDER()), egui::StrokeKind::Inside);
    }

    /// The tiled layout: the playlist (and piano roll, as tabs) filling the left, the channel rack
    /// over the mixer in a column on the right, each following the app window as it resizes. The
    /// divider between them drags the column wider or narrower. A window that floats is left to
    /// [`Self::window`].
    fn tiled(&mut self, ui: &mut egui::Ui, ws: Rect, open: impl Fn(Panel) -> bool) {
        // A window that was just opened comes to the front of its tab group.
        if open(Panel::PianoRoll) && !self.dock.was_open[Panel::PianoRoll as usize] {
            self.dock.top_tab = Panel::PianoRoll;
        } else if open(Panel::Playlist) && !self.dock.was_open[Panel::Playlist as usize] {
            self.dock.top_tab = Panel::Playlist;
        }
        for p in Panel::ALL {
            self.dock.was_open[p as usize] = open(p);
        }
        let floating = Panel::ALL.map(|p| *self.floating(p));
        let docked = |p: Panel| open(p) && !floating[p as usize];
        let (rack, mixer) = (docked(Panel::Rack), docked(Panel::Mixer));
        let main: Vec<Panel> = [Panel::Playlist, Panel::PianoRoll].into_iter().filter(|p| docked(*p)).collect();

        const GAP: f32 = 4.0;
        let area = ws.shrink(GAP);
        let (mut side, mut rest) = (None, None);
        match (rack || mixer, !main.is_empty()) {
            (true, true) => {
                let width = self.dock.side_width.clamp(260.0, (area.width() - 320.0).max(260.0));
                let (left, _) = area.split_left_right_at_x(area.right() - width - GAP);
                let handle = Rect::from_min_max(pos2(left.right(), area.top()), pos2(left.right() + GAP, area.bottom()));
                let resp = widgets::hit(self, ui, "dock.split", handle, Sense::drag(), "Drag to resize the panels");
                if resp.hovered() || resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    ui.painter().rect_filled(handle.shrink2(vec2(1.0, 0.0)), 1.0, t::ACCENT().gamma_multiply(0.6));
                }
                if resp.dragged() {
                    self.dock.side_width = width - resp.drag_delta().x;
                }
                (rest, side) = (Some(left), Some(Rect::from_min_max(pos2(handle.right(), area.top()), area.max)));
            }
            (true, false) => side = Some(area),
            (false, true) => rest = Some(area),
            (false, false) => {}
        }
        if let Some(side) = side {
            match (rack, mixer) {
                (true, true) => {
                    // The rack takes the height its channels need, up to 55% of the column.
                    let wanted = rack::height(&self.session, ui.ctx()) + Panel::Rack.header_h();
                    let (top, bottom) = side.split_top_bottom_at_y(side.top() + wanted.min(side.height() * 0.55));
                    self.docked(ui, top, &[Panel::Rack], Panel::Rack);
                    self.docked(ui, Rect::from_min_max(bottom.min + vec2(0.0, GAP), bottom.max), &[Panel::Mixer], Panel::Mixer);
                }
                (true, false) => self.docked(ui, side, &[Panel::Rack], Panel::Rack),
                _ => self.docked(ui, side, &[Panel::Mixer], Panel::Mixer),
            }
        }
        if let Some(rest) = rest {
            let active = if main.contains(&self.dock.top_tab) { self.dock.top_tab } else { main.first().copied().unwrap_or(Panel::Playlist) };
            self.docked(ui, rest, &main, active);
        }
    }

    /// Where a floating window's rect may go in the workspace `ws`: its left edge in it and at
    /// least 100 points of it in sight at the right, its top in it and 30 points above the foot.
    fn held(rect: Rect, ws: Rect) -> Rect {
        let x = rect.left().clamp(ws.left(), (ws.right() - 100.0).max(ws.left()));
        let y = rect.top().clamp(ws.top(), (ws.bottom() - 30.0).max(ws.top()));
        Rect::from_min_size(pos2(x, y), rect.size())
    }

    /// Opens the workspace window of `panel` (unfolded) and brings it to the front.
>>>>>>> 0af1bfcd1e28567f1970bfdafb92eea58a83d032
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
        }
<<<<<<< HEAD
        // Last: the desk reads this pass's front-to-back report of the floating windows, which
        // must follow every window above, and resolves Escape, closing the unfocused editors and
        // the window keys' toggles from it.
        dock::Desk::settle(self, ui);
=======
        resized
    }

    /// The workspace windows in the layout the view asks for (see [`Layout`]), then the tool
    /// windows over them.
    fn windows(&mut self, ui: &mut egui::Ui, ws: Rect) {
        let ctx = ui.ctx().clone();
        let view = self.session.view.clone();
        let open = |p: Panel| match p {
            Panel::Playlist => view.playlist,
            Panel::PianoRoll => view.piano_roll,
            Panel::Rack => view.channel_rack,
            Panel::Mixer => view.mixer,
        };
        let tiled = view.layout == Layout::Tiled;
        // (As the frame began: a window floated or docked this frame moves in the next.)
        let floating = Panel::ALL.map(|p| *self.floating(p));
        if tiled {
            self.tiled(ui, ws, open);
        }
        // The windows that are open, back to front: one just opened comes to the front.
        self.dock.order.retain(|p| open(*p));
        let opened: Vec<Panel> = Panel::ALL.into_iter().filter(|p| open(*p) && !self.dock.order.contains(p)).collect();
        self.dock.order.extend(opened);
        for panel in [Panel::Playlist, Panel::Mixer, Panel::PianoRoll, Panel::Rack] {
            if open(panel) && (!tiled || floating[panel as usize]) {
                self.window(&ctx, ws, panel, !tiled && !floating[panel as usize]);
            }
        }
        self.dock.raise = None;

        let frame = egui::Frame::new()
            .fill(t::WINDOW())
            .stroke(t::line(t::BORDER()))
            .corner_radius(t::RADIUS_PANEL as u8)
            .shadow(ctx.global_style().visuals.window_shadow);
        plugin::show_windows(self, &ctx, ws, frame);
        settings::show(self, &ctx, ws, frame);
        export::show(self, &ctx, ws, frame);
        midiimport::show(self, &ctx, ws, frame);
        pickers::show(self, &ctx, ws, frame);
        workspace::show(self, &ctx, ws, frame);
        controllers::show(self, &ctx, ws, frame);
        surface::show(self, &ctx, ws, frame);
        composer::show(self, &ctx, ws, frame);
        pianotools::show(self, &ctx, ws, frame);
        audioedit::show(self, &ctx, ws, frame);
        autoedit::show(self, &ctx, ws, frame);
        welcome::show(self, &ctx, ws, frame);
        jobs::show(self, &ctx, ws);
        perform::show(self, &ctx, ws, frame);
>>>>>>> 0af1bfcd1e28567f1970bfdafb92eea58a83d032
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
