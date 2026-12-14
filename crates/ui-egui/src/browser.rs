//! The browser: tabs and a search field over a tree of the current project, the plugin database
<<<<<<< HEAD
//! and the user's folders. Clicking a folder opens or closes it, an instrument adds a channel, an
//! effect goes onto the selected mixer track, an audio file is auditioned (and loaded on a
//! double-click). With the tree or the search field holding the keys, the arrow keys walk the rows
//! and Enter loads. Audio files, SoundFonts, plugins and patterns can be dragged out, onto the
//! channel rack, the playlist or a mixer track: [`DragPayload`]'s methods say what a drop does
//! where.
=======
//! and the user's folders. Rows are bare lettering with a small icon; the row under the pointer
//! lights up. Clicking a folder opens or closes it, an instrument adds a channel, an effect goes
//! onto the selected mixer track, an audio file is auditioned (and loaded on a double-click).
//! With the pointer over the browser the arrow keys walk the rows and Enter loads. Audio files,
//! SoundFonts, plugins, patterns and automation clips can be dragged out, onto the channel rack, the
//! playlist, the piano roll or a mixer track: [`DragPayload`]'s methods here say what a drop does where.
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
//!
//! Its title bar has the options menu, Collapse all and Back (to the row selected before). Any
//! file, instrument, effect or preset can be starred (from its menu, or the star at its right
//! end under the pointer) to keep it in the Favourites tab, and tagged from its menu; the TAGS
//! key in the footer narrows the tree to what carries the tags chosen. A file selected shows its
//! title, date, size and path over the footer.

use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;

use craft::behavior::{DisplayOrder, ItemSource, Selection, SelectionChange};
use craft::i18n::{TimePrecision, utc_stamp};
use craft::theme::variant::Tone;
use craft::ui::buttons::{Button, IconButton};
use craft::ui::contract::{
    Bind, CollectionEvent, LeadSource, ListDrag, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, SizeLimits, Sizing, Tracked,
    Trigger, bind_tracked,
};
use craft::ui::display::Text;
use craft::ui::docking::PanelSpec;
use craft::ui::form::{Field, FieldGroup};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::list::{List, ListRow, RowEvent, RowInk, TrailingFace, TrailingPart};
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::primitives::IconSpec;
use craft::ui::runtime::env::Env;
use craft::ui::runtime::focus::FocusRequest;
use craft::ui::tabs::{Tab as TabFace, TabKind, TabStrip};
use craft::ui::text::TextField;
use egui::{Ui, vec2};
use loopcraft_engine::library;
use serde_json::json;

mod actions;
pub(crate) mod model;

<<<<<<< HEAD
use actions::Choice;
pub(crate) use model::Tab;
use model::{Act, Kind, Node, Section, Tree};

use crate::glyphs::Icon;
use crate::widgets::menu_id;
use crate::{DragPayload, LoopcraftApp};

/// The browser's state on one carrier: the tab, the closed sections, the cursor row, the selected
/// file's facts, the open folders' entries, the search and its reply, the last audition's note,
/// the Back history and the tag filter. The tree itself is not kept: it is built each pass.
#[derive(Default)]
pub(crate) struct Browser {
    /// The tab shown.
    pub tab: Tab,
    /// The sections closed, by their keys (`patterns`, `files`, …).
    pub closed: Vec<&'static str>,
    /// The id of the row the keyboard is on (`browser.channel0`).
    pub cursor: Option<String>,
    /// What the panel over the footer says about the file the cursor is on; set when the cursor
    /// moves, never per pass.
    pub about: Option<About>,
    /// The open folders on disk and what was listed in each.
    pub listing: model::Listing,
    /// What the search field holds. Tracked, so the tree built from it reruns the pass when the field edits it.
    pub query: Tracked<String>,
    /// The files the search found, for the query and the folders it was made over.
    pub found: Option<model::Found>,
    /// The file auditioned last and what its decode said about it: that row's tooltip.
    pub info: Option<(String, String)>,
    /// The rows the cursor was on before, the last last (Back).
    pub back: Vec<String>,
=======
/// The tabs: the name in their ids, what assistive technology calls them, their glyphs and hints.
const TABS: [(&str, &str, widgets::Icon, &str); 5] = [
    ("all", "All", widgets::Icon::Wave, "All: the project, the plugins and your folders"),
    ("project", "Project", widgets::Icon::File, "Current project: its patterns, automation clips, history and channels"),
    ("plugins", "Plugins", widgets::Icon::Speaker, "Plugin database: the instruments and effects, and their presets"),
    ("files", "Files", widgets::Icon::Folder, "Files: the folders you have added"),
    ("favorites", "Favourites", widgets::Icon::Star, "Favourites: every file, instrument, effect, preset and automation clip you starred"),
];
/// The Favourites tab.
const FAVOURITES: usize = 4;
/// Every section of the tree, by its key in `browser_closed`: Collapse all closes them all.
const SECTIONS: [&str; 11] = ["project", "patterns", "automation", "history", "channels", "plugins", "generators", "effects", "presets", "files", "favorites"];
/// The heights of the title bar, the footer and the panel about the selected file.
const HEADER: f32 = 22.0;
const FOOTER: f32 = 27.0;
const ABOUT: f32 = 84.0;
/// The menu items that star a row and take its star off.
const STAR: &str = "Add to favourites";
const UNSTAR: &str = "Remove from favourites";
/// The most rows Back remembers.
const MAX_BACK: usize = 64;
/// How deep the file tree goes before a folder has to be added on its own.
const MAX_DEPTH: usize = 8;
/// File matches one search shows; past that it asks for a narrower one.
const MAX_FOUND: usize = 300;
const ROW: f32 = 23.0;
const INDENT: f32 = 13.0;
/// Room left of the tree's first level.
const GUTTER: f32 = 13.0;
pub(crate) const REVEAL: &str = "Show in file manager";
/// A folder's menu item that opens the batch dialog of the audio editor on it.
const PROCESS: &str = "Process…";

#[derive(Clone, Copy, PartialEq)]
enum Glyph {
    Folder { open: bool },
    Pattern,
    Automation,
    Channel,
    Generator,
    Effect,
    Audio,
    Add,
    History,
    None,
}

/// A small original pictogram at `c`, about 12 px across.
fn glyph(p: &egui::Painter, kind: Glyph, c: Pos2, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    match kind {
        Glyph::Folder { open } => {
            let body = Rect::from_center_size(c + vec2(0.0, 1.0), vec2(12.0, 8.0));
            p.rect_filled(Rect::from_min_size(body.left_top() - vec2(0.0, 2.5), vec2(5.5, 3.5)), 1.0, color);
            // (Line art: an open folder shows its flap.)
            p.rect_stroke(body, 1.5, stroke, egui::StrokeKind::Inside);
            if open {
                p.line_segment([body.left_top() + vec2(2.0, 3.0), body.right_top() + vec2(-2.0, 3.0)], stroke);
            }
        }
        Glyph::Pattern => {
            for (i, w) in [8.0, 5.0, 10.0].into_iter().enumerate() {
                p.rect_filled(Rect::from_min_size(c + vec2(-5.0 + i as f32 * 1.5, -4.5 + i as f32 * 3.5), vec2(w, 2.0)), 0.5, color);
            }
        }
        // A curve rising between two points.
        Glyph::Automation => {
            let (from, to) = (c + vec2(-5.0, 3.5), c + vec2(5.0, -3.5));
            let curve: Vec<Pos2> = (0..=8).map(|i| i as f32 / 8.0).map(|f| pos2(from.x + (to.x - from.x) * f, from.y + (to.y - from.y) * f * f)).collect();
            p.add(egui::Shape::line(curve, stroke));
            p.circle_filled(from, 1.6, color);
            p.circle_filled(to, 1.6, color);
        }
        Glyph::Channel => {
            p.circle_stroke(c, 4.5, stroke);
            p.circle_filled(c, 1.8, color);
        }
        Glyph::Generator => {
            p.rect_stroke(Rect::from_center_size(c, vec2(10.0, 9.0)), 1.5, stroke, egui::StrokeKind::Inside);
            for x in [-2.5, 0.0, 2.5] {
                p.line_segment([c + vec2(x, -1.5), c + vec2(x, 2.0)], Stroke::new(1.0, color));
            }
        }
        Glyph::Audio => {
            for (i, h) in [3.0, 8.0, 5.0, 10.0, 4.0].into_iter().enumerate() {
                let x = c.x - 5.0 + i as f32 * 2.5;
                p.line_segment([pos2(x, c.y - h / 2.0), pos2(x, c.y + h / 2.0)], Stroke::new(1.4, color));
            }
        }
        Glyph::History => {
            p.circle_stroke(c, 4.5, stroke);
            p.line_segment([c, c + vec2(0.0, -3.0)], Stroke::new(1.0, color));
            p.line_segment([c, c + vec2(2.5, 0.0)], Stroke::new(1.0, color));
        }
        Glyph::Add => {
            p.line_segment([c - vec2(4.5, 0.0), c + vec2(4.5, 0.0)], stroke);
            p.line_segment([c - vec2(0.0, 4.5), c + vec2(0.0, 4.5)], stroke);
        }
        Glyph::None => {}
        Glyph::Effect => {
            let points: Vec<Pos2> =
                [(-6.0, 0.0), (-3.5, -4.0), (-1.0, 4.0), (1.5, -4.0), (4.0, 4.0), (6.0, 0.0)].into_iter().map(|(x, y)| c + vec2(x, y)).collect();
            p.add(egui::Shape::line(points, stroke));
        }
    }
}

/// A folder entry: name, path and kind ("folder", "audio", "midi", "soundfont" or "project").
type Entry = (String, String, String);

/// The entries in a `browser.list` or `browser.search` reply that are on disk.
fn entries(list: &Value) -> Vec<Entry> {
    let field = |e: &Value, key: &str| Some(e[key].as_str()?.to_string());
    list.as_array().into_iter().flatten().filter_map(|e| Some((field(e, "name")?, field(e, "path")?, field(e, "kind")?))).collect()
}

/// The folders on disk that are open, by path, with what was listed in each. `changed` counts the
/// times one was read, read again or closed: what was made from the listings is good until then.
#[derive(Default)]
pub(crate) struct Listing {
    dirs: HashMap<String, Vec<Entry>>,
    changed: u64,
}

impl Listing {
    fn edit(&mut self) -> &mut HashMap<String, Vec<Entry>> {
        self.changed += 1;
        &mut self.dirs
    }
}

/// A project by identity: the very same one, not one that reads the same.
#[derive(Clone)]
struct Same(Arc<Project>);

impl PartialEq for Same {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Everything the tree is built from while nothing is searched for. For as long as it stays as it
/// is, so does the tree, and the tree is not built again.
#[derive(Clone, PartialEq)]
struct Basis {
    project: Same,
    /// The selected pattern, channel and mixer track, and the automation clip in the editor.
    selected: [usize; 3],
    editing: Option<usize>,
    history: (Vec<&'static str>, Vec<&'static str>),
    /// The revision of the preferences: the plugins on offer, and the favourites among them.
    prefs: u64,
    favorites: Vec<String>,
    items: Vec<String>,
    tags: BTreeMap<String, Vec<String>>,
    filter: Vec<String>,
    folders: Vec<String>,
    /// The user's presets, by the count of changes to them.
    presets: u64,
    listed: u64,
    tab: usize,
    closed: Vec<&'static str>,
    theme: loopcraft_engine::Theme,
}

/// The files one search found. The walk through the folders is made once, when the query or the
/// folders change, never per frame.
#[derive(Clone, Default)]
struct Found {
    query: String,
    roots: Vec<String>,
    files: Vec<Entry>,
    truncated: bool,
}

/// What the browser keeps between frames, in egui's memory under [`State::id`].
#[derive(Clone, Default)]
struct State {
    query: String,
    /// The automation id of the row the keyboard is on.
    selected: String,
    found: Option<Found>,
    /// The file last auditioned and what its decode said about it, for the hint bar.
    info: Option<(String, String)>,
    /// The tree as last built, and what it was built from.
    tree: Option<(Basis, Arc<Vec<Node>>)>,
    /// The rows selected before this one, the last last (Back).
    back: Vec<String>,
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
    /// The tags the tree is narrowed to: it shows what carries any of them.
    pub filter: Tracked<Vec<String>>,
}

/// What the panel over the footer says about the selected file.
pub(crate) struct About {
    /// Where the file is.
    pub path: String,
    /// When it was last changed, in UTC to the minute.
    pub date: String,
    /// How big it is, in the user's units.
    pub size: String,
}

/// The key of the divider between the browser and the workspace.
pub(crate) const DIVIDER_KEY: &str = "dock.browser";

/// The least width the browser's column narrows to.
const LEAST_WIDTH: f32 = 150.0;

/// The tabs in the order the tab row shows them: the tab, the name in its key, what assistive
/// technology calls it, its glyph and its tooltip.
const TABS: [(Tab, &str, &str, Icon, &str); 5] = [
    (Tab::All, "all", "All", Icon::Wave, "All: the project, the plugins and your folders"),
    (Tab::Project, "project", "Project", Icon::File, "Current project: its patterns, history and channels"),
    (Tab::Plugins, "plugins", "Plugins", Icon::Speaker, "Plugin database: the instruments and effects, and their presets"),
    (Tab::Files, "files", "Files", Icon::Folder, "Files: the folders you have added"),
    (Tab::Favorites, "favorites", "Favourites", Icon::Star, "Favourites: every file, instrument, effect and preset you starred"),
];

/// The star at a row's end that keeps it in the Favourites tab.
const STAR: TrailingPart = TrailingPart::new(0);

/// The dock spec of the browser panel: least width 150.
pub(crate) fn spec() -> PanelSpec {
    PanelSpec::new("Browser").limits(SizeLimits::at_least(vec2(LEAST_WIDTH, 0.0)))
}

/// The tone of a section's glyphs: the closest semantic tone to the colour production gave it.
fn tone(section: Section) -> Tone {
    match section {
        Section::Project | Section::Favorites => Tone::Accent,
        Section::Patterns | Section::History => Tone::Warn,
        Section::Channels => Tone::Info,
        Section::Plugins => Tone::Bad,
        Section::Effects => Tone::Good,
        Section::Files | Section::Dim => Tone::Neutral,
    }
}

<<<<<<< HEAD
/// Whether `node` is starred: a file among the `favorites`, a plugin or preset among the `items`.
fn is_favorite(node: &Node, favorites: &[String], items: &[String]) -> bool {
    match node.star() {
        Some(("path", path)) => favorites.iter().any(|f| f == path),
        Some((_, item)) => items.iter().any(|f| f == item),
        None => false,
    }
}

/// The row of `node`, keyed by its id. Its tooltip is where a file is, or what the file auditioned
/// last (`info`) holds; a row that can be starred has the star at its end, shown under the pointer
/// or while it is starred (`<row>.star`).
fn row<'r>(node: &Node, favorite: bool, info: Option<&(String, String)>) -> ListRow<'r> {
    let hint = match (&node.kind, info) {
        (Kind::File(path, _), Some((of, said))) if of == path => said.clone(),
        _ => node.hint().to_string(),
=======
/// What a row is, which decides what clicks, keys and its right-click menu do.
enum Kind {
    /// A section of the tree, by its key in `browser_closed`.
    Folder(&'static str),
    /// A folder on disk; the ones the user added (`root`) can be removed.
    Dir {
        path: String,
        root: bool,
    },
    /// A file on disk: its path and kind.
    File(String, String),
    /// Runs a command; `menu` is what its right-click menu calls that (no menu when empty).
    Run {
        command: &'static str,
        params: Value,
        menu: &'static str,
    },
    AddFolder,
    /// Lettering only.
    Note,
}

struct Node {
    id: String,
    depth: usize,
    glyph: Glyph,
    text: String,
    tint: Color32,
    /// The selected pattern or channel, or where the project stands in its history.
    current: bool,
    kind: Kind,
}

/// What was done to a row.
#[derive(Clone, Copy)]
enum Act {
    /// The keyboard selection moved onto it.
    Arrive,
    Click,
    /// A double-click or Enter.
    Open,
    Expand,
    Collapse,
    /// An item of its right-click menu, by label.
    Menu(&'static str),
}

/// Where a row's star is kept.
#[derive(Clone, Copy)]
enum Star<'a> {
    /// In the user's favourites, as `browser.favorite` names it: a file by its `path`, an
    /// instrument, an effect or a preset as an `item`.
    Library(&'static str, &'a str),
    /// In the project, on the automation clip of this index: the star goes where the clip goes.
    Clip(usize),
}

impl Star<'_> {
    /// The command that stars the row, or takes its star off.
    fn toggle(self) -> (&'static str, Value) {
        match self {
            Star::Library(param, key) => ("browser.favorite", json!({param: key})),
            Star::Clip(automation) => ("automation.favorite", json!({"automation": automation})),
        }
    }

    /// Whether the row is starred: `favorites` are the files starred, `items` the rest.
    fn on(self, project: &Project, favorites: &[String], items: &[String]) -> bool {
        match self {
            Star::Library("path", path) => favorites.iter().any(|f| f == path),
            Star::Library(_, item) => items.iter().any(|f| f == item),
            Star::Clip(i) => project.automation.get(i).is_some_and(|clip| clip.favorite),
        }
    }
}

impl Node {
    /// What the user's tags are kept by: a file's path, any other row's id.
    fn key(&self) -> &str {
        if let Kind::File(path, _) = &self.kind { path } else { &self.id }
    }

    /// How the row is starred, for a row that can be.
    fn star(&self) -> Option<Star<'_>> {
        match &self.kind {
            Kind::File(path, _) => Some(Star::Library("path", path)),
            Kind::Run { command: "channel.add" | "mixer.addEffect" | "preset.apply", .. } => Some(Star::Library("item", &self.id)),
            Kind::Run { command: "automation.edit", params, .. } => params["automation"].as_u64().map(|i| Star::Clip(i as usize)),
            _ => None,
        }
    }

    /// Whether the row is a thing the user can tag: a file, a pattern, an automation clip, a channel, a plugin or a preset (no step of the history).
    fn taggable(&self) -> bool {
        matches!(&self.kind, Kind::File(..)) || matches!(&self.kind, Kind::Run { command, .. } if *command != "edit.step")
    }

    /// What the hint bar says of the row. (A file says where it is instead, or what it holds.)
    fn hint(&self) -> &str {
        match &self.kind {
            Kind::Folder(_) => "Click to open or close this section",
            Kind::Dir { root: true, .. } => "One of your folders: click to open or close it, right-click to rescan it, process its audio files or remove it",
            Kind::Dir { .. } => "Folder: click to open or close it, right-click to rescan it or process its audio files",
            Kind::File(path, _) => path,
            Kind::Run { command, .. } => match *command {
                "pattern.select" => "Pattern: click to select it, or drag it onto the playlist",
                "automation.edit" => "Automation clip: click to edit its curve, or drag it onto the playlist",
                "channel.select" => "Channel: click to select it",
                "edit.step" => "History: click to go back or forward to this step",
                "channel.add" => "Instrument: click to add it as a channel, or drag it onto the channel rack",
                "mixer.addEffect" => "Effect: click to add it to the selected mixer track, or drag it onto a track",
                _ => "Preset: click to load it into the selected channel or mixer track; right-click for the same",
            },
            Kind::AddFolder => "Add a folder of yours: its audio, MIDI and project files are listed and searched here",
            // Lettering only: it says what it says.
            Kind::Note => &self.text,
        }
    }

    /// What dragging the row out of the browser carries: an audio file, a SoundFont or a MIDI
    /// file, a plugin, a pattern or an automation clip. The other rows stay where they are.
    fn payload(&self) -> Option<DragPayload> {
        match &self.kind {
            Kind::File(path, kind) if matches!(kind.as_str(), "audio" | "soundfont" | "midi") => Some(DragPayload::File(path.clone(), kind.clone())),
            Kind::Run { command: "channel.add" | "mixer.addEffect", params, .. } => {
                params["kind"].as_str().and_then(PluginKind::from_id).map(DragPayload::Plugin)
            }
            Kind::Run { command: "pattern.select", params, .. } => params["pattern"].as_u64().map(|i| DragPayload::Pattern(i as usize)),
            Kind::Run { command: "automation.edit", params, .. } => params["automation"].as_u64().map(|i| DragPayload::Automation(i as usize)),
            _ => None,
        }
    }
}

/// The `channel.add` parameters of a channel that plays the file at `path`: a sampler for audio,
/// the SoundFont player for a SoundFont, named after the file.
fn channel_for(path: &str, kind: &str) -> Value {
    let plugin = if kind == "soundfont" { PluginKind::SoundFont } else { PluginKind::Sampler };
    json!({"kind": plugin.id(), "sample": path, "name": Path::new(path).file_stem().and_then(|stem| stem.to_str())})
}

impl LoopcraftApp {
    /// Takes the file at `path` into the project by its kind (`library::kind_of`), opened in the
    /// browser or dropped on the window: a project opens, a MIDI file opens its import dialog, a
    /// SoundFont gets a player channel and audio a sampler.
    pub(crate) fn open_file(&mut self, path: &str, kind: &str) {
        let (command, params) = match kind {
            // Opening replaces the project: unsaved work is asked about first, as File ▸ Open does.
            "project" => return self.invoke_with("file.open", json!({"path": path})),
            "midi" => return self.invoke_with("file.importMidi", json!({"path": path})),
            "soundfont" => ("channel.add", channel_for(path, kind)),
            _ => ("file.importSample", json!({"path": path})),
        };
        self.exec(command, params);
    }
}

/// What letting go of a drag does, by where: the command and its parameters, or nothing.
impl DragPayload {
    /// The import of a MIDI file dropped where it adds channels (the rack, the playlist): the
    /// project keeps its tempo. Nothing for anything else.
    fn midi(&self, place: Value) -> Option<(&'static str, Value)> {
        let DragPayload::File(path, kind) = self else { return None };
        let mut params = place;
        (params["path"], params["mode"], params["tempo"]) = (json!(path), json!("appendChannels"), json!(false));
        (kind == "midi").then_some(("file.importMidi", params))
    }

    /// On the piano roll showing `pattern` for `channel`, its start at `tick`: a MIDI file's notes
    /// go in (a file of several tracks opens the import dialog set to that, to choose one or all),
    /// and so do the notes a pattern holds for the channel. A pattern with none is nothing to it.
    pub(crate) fn on_piano(&self, project: &Project, channel: usize, pattern: usize, tick: u32) -> Option<(&'static str, Value)> {
        match self {
            // The channel goes by its id too, so that the dialog keeps to it while the rack changes.
            DragPayload::File(path, kind) if kind == "midi" => {
                let id = project.channels.get(channel)?.id;
                let params =
                    json!({"path": path, "mode": "intoPattern", "channel": channel, "channel_id": id, "pattern": pattern, "tick": tick, "choose": true});
                Some(("view.midiImport", params))
            }
            DragPayload::Pattern(from) => {
                let id = project.channels.get(channel)?.id;
                let holds = project.patterns.get(*from)?.notes.get(&id).is_some_and(|notes| !notes.is_empty());
                holds.then(|| ("note.pastePattern", json!({"from": from, "channel": channel, "pattern": pattern, "start": tick})))
            }
            _ => None,
        }
    }

    /// Whether this is a file a channel playing a `kind` instrument can load in place of its own.
    pub(crate) fn loads_into(&self, kind: PluginKind) -> bool {
        matches!(self, DragPayload::File(_, file) if kind.plays_files() && file != "midi" && (file == "soundfont") == (kind == PluginKind::SoundFont))
    }

    /// On the channel rack: a file goes into the channel `over` (one that [`Self::loads_into`]
    /// it: a kit takes it on its first free pad), else it or an instrument becomes a new channel in
    /// row `at`. A MIDI file becomes a channel for each of its tracks, with their pattern and clip.
    pub(crate) fn on_rack(&self, over: Option<usize>, at: usize) -> Option<(&'static str, Value)> {
        if let Some(import) = self.midi(json!({})) {
            return Some(import);
        }
        let mut added = match (self, over) {
            (DragPayload::File(path, _), Some(channel)) => return Some(("channel.sample", json!({"channel": channel, "path": path}))),
            (DragPayload::File(path, kind), None) => channel_for(path, kind),
            (DragPayload::Plugin(kind), _) if kind.is_generator() => json!({"kind": kind.id()}),
            _ => return None,
        };
        added["at"] = json!(at);
        Some(("channel.add", added))
    }

    /// On pad `pad` of the Drum Pads kit on `channel`: a file the kit can play becomes the pad's.
    pub(crate) fn on_pad(&self, channel: usize, pad: usize) -> Option<(&'static str, Value)> {
        match self {
            DragPayload::File(path, _) if self.loads_into(PluginKind::DrumPads) => Some(("pads.load", json!({"channel": channel, "pad": pad, "path": path}))),
            _ => None,
        }
    }

    /// On the playlist grid: an audio file becomes a channel and its clip, a pattern or an
    /// automation clip a clip of it, a MIDI file channels and the clips of its patterns from there on.
    pub(crate) fn on_playlist(&self, track: usize, tick: u32) -> Option<(&'static str, Value)> {
        match self {
            DragPayload::File(_, kind) if kind == "midi" => self.midi(json!({"tick": tick, "track": track})),
            DragPayload::File(path, kind) if kind == "audio" => Some(("record.import", json!({"path": path, "tick": tick, "track": track}))),
            DragPayload::Pattern(pattern) => Some(("playlist.addClip", json!({"pattern": pattern, "track": track, "start": tick}))),
            DragPayload::Automation(automation) => Some(("playlist.addClip", json!({"automation": automation, "track": track, "start": tick}))),
            _ => None,
        }
    }

    /// On the editor of a `kind` effect in `slot` of mixer track `insert`: an audio file becomes
    /// the file it plays (a convolution reverb's impulse response).
    pub(crate) fn on_effect(&self, kind: PluginKind, insert: usize, slot: usize) -> Option<(&'static str, Value)> {
        match self {
            DragPayload::File(path, file) if kind.takes_file() && file == "audio" => {
                Some(("mixer.effect", json!({"insert": insert, "slot": slot, "sample": path})))
            }
            _ => None,
        }
    }

    /// On a mixer track: an effect joins its chain.
    pub(crate) fn on_mixer(&self, insert: usize) -> Option<(&'static str, Value)> {
        match self {
            DragPayload::Plugin(kind) if !kind.is_generator() => Some(("mixer.addEffect", json!({"insert": insert, "kind": kind.id()}))),
            _ => None,
        }
    }
}

/// The rows of the tree, top to bottom, as this frame shows them.
struct Tree {
    nodes: Vec<Node>,
    /// What is searched for, trimmed and in lower case; empty shows everything.
    query: String,
    closed: Vec<&'static str>,
    /// The user's tags by [`Node::key`], and the ones the tree is narrowed to (none: no narrowing).
    tags: BTreeMap<String, Vec<String>>,
    filter: Vec<String>,
}

impl Tree {
    /// Whether a search or tags narrow the tree: then every section is open, and the empty ones go.
    fn narrowed(&self) -> bool {
        !self.query.is_empty() || !self.filter.is_empty()
    }

    /// Adds a row, unless a search is on and its lettering does not match, or tags are chosen and it carries none of them.
    fn leaf(&mut self, id: String, depth: usize, glyph: Glyph, text: &str, tint: Color32, current: bool, kind: Kind) {
        let node = Node { id, depth, glyph, text: text.to_string(), tint, current, kind };
        let tagged = self.filter.is_empty() || self.tags.get(node.key()).is_some_and(|tags| tags.iter().any(|tag| self.filter.contains(tag)));
        if tagged && (self.query.is_empty() || text.to_lowercase().contains(&self.query)) {
            self.nodes.push(node);
        }
    }

    /// Adds a row that is there whatever is searched for.
    fn fixed(&mut self, id: String, depth: usize, glyph: Glyph, text: &str, tint: Color32, kind: Kind) {
        self.nodes.push(Node { id, depth, glyph, text: text.to_string(), tint, current: false, kind });
    }

    /// Adds a section and says whether it is open; a search opens them all.
    fn folder(&mut self, key: &'static str, depth: usize, title: &str, tint: Color32) -> bool {
        let open = self.narrowed() || !self.closed.contains(&key);
        self.fixed(format!("browser.folder.{key}"), depth, Glyph::Folder { open }, title, tint, Kind::Folder(key));
        open
    }

    /// Adds a file; `list` tells the places one file can show up in apart (the folder tree, the
    /// favourites, the search results).
    fn file(&mut self, list: &str, depth: usize, name: &str, path: &str, kind: &str) {
        let (glyph, tint) = match kind {
            "audio" => (Glyph::Audio, t::TREE_FILES()),
            "midi" => (Glyph::Pattern, t::TREE_PATTERNS()),
            // An instrument on disk: the instruments' glyph in the files' colour.
            "soundfont" => (Glyph::Generator, t::TREE_FILES()),
            _ => (Glyph::Generator, t::TREE_PROJECT()),
        };
        self.leaf(format!("browser.{list}.{path}"), depth, glyph, name, tint, false, Kind::File(path.to_string(), kind.to_string()));
    }

    /// Adds a folder on disk and, when it is open, what was listed in it.
    fn directory(&mut self, listing: &std::collections::HashMap<String, Vec<Entry>>, path: &str, name: &str, depth: usize, root: bool) {
        let listed = listing.get(path);
        self.fixed(
            format!("browser.dir.{path}"),
            depth,
            Glyph::Folder { open: listed.is_some() },
            name,
            t::TREE_FILES(),
            Kind::Dir { path: path.to_string(), root },
        );
        for (name, full, kind) in listed.into_iter().flatten() {
            if kind != "folder" {
                self.file("file", depth + 1, name, full, kind);
            } else if depth < MAX_DEPTH {
                self.directory(listing, full, name, depth + 1, false);
            }
        }
    }

    /// Drops the sections a search left empty: the ones with no deeper row kept after them.
    fn prune(&mut self) {
        let mut below = 0;
        let mut keep: Vec<bool> = (self.nodes.iter().rev())
            .map(|node| {
                let kept = !matches!(node.kind, Kind::Folder(_)) || below > node.depth;
                if kept {
                    below = node.depth;
                }
                kept
            })
            .collect();
        self.nodes.retain(|_| keep.pop().unwrap_or(true));
    }
}

/// The Favourites tab: the files starred, then the instruments, effects, presets and automation clips, in the
/// order they were starred, each as the other tabs show it.
fn starred(app: &mut LoopcraftApp, st: &mut State, favorites: &[String], roots: Vec<String>) -> Vec<Node> {
    let mut tree = Tree { nodes: Vec::new(), query: st.query.trim().to_lowercase(), closed: Vec::new(), tags: library::tags(), filter: st.filter.clone() };
    for path in favorites {
        tree.file("favorite", 0, file_name(path), path, library::kind_of(Path::new(path)));
    }
    // Everything there is, every section open, as the place to find the rest in.
    let mut everything = build(app, st, &[], roots, 0, Vec::new());
    for item in library::favorite_items() {
        if let Some(at) = everything.iter().position(|node| node.id == item && matches!(node.star(), Some(Star::Library(..)))) {
            tree.nodes.push(Node { depth: 0, ..everything.swap_remove(at) });
        }
    }
    // Then the project's own: the automation clips starred in it.
    let project = Arc::clone(&app.session.project);
    for node in everything {
        let clip = if let Some(Star::Clip(i)) = node.star() { project.automation.get(i) } else { None };
        if clip.is_some_and(|clip| clip.favorite) {
            tree.nodes.push(Node { depth: 0, ..node });
        }
    }
    if tree.nodes.is_empty() {
        let note = if tree.narrowed() { "Nothing matches" } else { "Star a file, an instrument, an effect, a preset or an automation clip to keep it here" };
        tree.fixed("browser.favorites.none".into(), 0, Glyph::None, note, t::TEXT_DIM(), Kind::Note);
    }
    tree.nodes
}

fn file_name(path: &str) -> &str {
    Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or(path)
}

/// The tree for the open tab: built when what it shows changes, not every frame. A search asks
/// the engine as it goes, so its tree is built each time.
fn tree(app: &mut LoopcraftApp, st: &mut State, favorites: &[String]) -> Arc<Vec<Node>> {
    let roots = library::folders();
    let (tab, closed) = (app.browser_tab, app.browser_closed.clone());
    if !st.query.trim().is_empty() {
        return Arc::new(build(app, st, favorites, roots, tab, closed));
    }
    let session = &app.session;
    let basis = Basis {
        project: Same(Arc::clone(&session.project)),
        selected: [session.pattern, session.channel, session.insert],
        editing: session.view.automation.clip,
        history: session.history(),
        prefs: loopcraft_engine::prefs::revision(),
        favorites: favorites.to_vec(),
        items: library::favorite_items(),
        tags: library::tags(),
        filter: st.filter.clone(),
        folders: roots.clone(),
        presets: userpresets::revision(),
        listed: app.browser_listing.changed,
        tab: app.browser_tab,
        closed: app.browser_closed.clone(),
        theme: t::current(),
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
    };
    // `List::current` marks one key, and the tree has several current rows (the pattern, the channel, the history step), so each takes the row's highlight look.
    let mut row = ListRow::new(node.text.clone()).tone(tone(node.section)).highlight(node.current).tooltip(hint).automation_key(node.id.clone());
    if let Some(icon) = node.icon {
        row = row.icon(IconSpec::svg(icon.id()));
    }
    if node.section == Section::Dim {
        row = row.ink(RowInk::Muted);
    }
<<<<<<< HEAD
    if node.star().is_some() {
        let face = TrailingFace::Icon(IconSpec::svg(Icon::Star.id()));
        row = if favorite {
            row.trailing_part(STAR, face, "Take it out of the favourites").trailing_key(format!("{}.star", node.id)).trailing_tone(Tone::Accent)
        } else {
            row.trailing_part_revealed(STAR, face, "Star it: keep it in the Favourites tab").trailing_key(format!("{}.star", node.id))
=======
    let project = app.session.project.clone();
    let mut tree = Tree { nodes: Vec::new(), query: st.query.trim().to_lowercase(), closed, tags: library::tags(), filter: st.filter.clone() };
    let searching = !tree.query.is_empty();
    let filtering = !tree.filter.is_empty();
    let run = |command, params| Kind::Run { command, params, menu: "" };
    if (tab == 0 || tab == 1) && tree.folder("project", 0, "Current project", t::TREE_PROJECT()) {
        if tree.folder("patterns", 1, "Patterns", t::TREE_PATTERNS()) {
            for (i, pat) in project.patterns.iter().enumerate() {
                tree.leaf(
                    format!("browser.pattern{i}"),
                    2,
                    Glyph::Pattern,
                    &pat.name,
                    t::TREE_PATTERNS(),
                    app.session.pattern == i,
                    run("pattern.select", json!({"pattern": i})),
                );
            }
        }
        // The automation clips: a click opens one in its editor, a drag places it on the playlist.
        if !project.automation.is_empty() && tree.folder("automation", 1, "Automation clips", t::TREE_AUTOMATION()) {
            for (i, clip) in project.automation.iter().enumerate() {
                tree.leaf(
                    format!("browser.automation{i}"),
                    2,
                    Glyph::Automation,
                    &clip.name,
                    t::TREE_AUTOMATION(),
                    app.session.view.automation.clip == Some(i),
                    run("automation.edit", json!({"automation": i})),
                );
            }
        }
        // Undo history: every step by name. Click one to return to just after it. A search is
        // for things, not for what was done to them.
        if !tree.narrowed() && tree.folder("history", 1, "History", t::TREE_HISTORY()) {
            let (undo, redo) = app.session.history();
            let done = undo.len();
            let step = |steps: i64| if steps == 0 { Kind::Note } else { run("edit.step", json!({"steps": steps})) };
            tree.leaf("browser.history.start".into(), 2, Glyph::History, "Project as opened", t::TREE_HISTORY(), done == 0, step(-(done as i64)));
            for (i, label) in undo.iter().enumerate() {
                tree.leaf(format!("browser.history.{i}"), 2, Glyph::History, label, t::TREE_HISTORY(), i + 1 == done, step(-((done - 1 - i) as i64)));
            }
            for (j, label) in redo.iter().enumerate() {
                tree.leaf(format!("browser.history.redo{j}"), 2, Glyph::History, label, t::TEXT_DIM().gamma_multiply(0.6), false, step(j as i64 + 1));
            }
        }
        if tree.folder("channels", 1, "Channels", t::TREE_CHANNELS()) {
            for (i, ch) in project.channels.iter().enumerate() {
                tree.leaf(
                    format!("browser.channel{i}"),
                    2,
                    Glyph::Channel,
                    &ch.name,
                    t::TREE_CHANNELS(),
                    app.session.channel == i,
                    run("channel.select", json!({"channel": i})),
                );
            }
        }
    }
    if (tab == 0 || tab == 2) && tree.folder("plugins", 0, "Plugin database", t::TREE_PLUGINS()) {
        let look = |generator| if generator { (Glyph::Generator, t::TREE_PLUGINS()) } else { (Glyph::Effect, t::TREE_EFFECTS()) };
        for (key, title, generators, command, menu) in [
            ("generators", "Generators", true, "channel.add", "Add as channel"),
            ("effects", "Effects", false, "mixer.addEffect", "Add to selected mixer track"),
        ] {
            let (icon, tint) = look(generators);
            if tree.folder(key, 1, title, tint) {
                for kind in loopcraft_engine::workspace::visible_kinds().into_iter().filter(|k| k.is_generator() == generators) {
                    let params = json!({"kind": kind.id()});
                    let name = crate::workspace::kind_label(kind);
                    tree.leaf(format!("browser.plugin.{}", kind.id()), 2, icon, &name, tint, false, Kind::Run { command, params, menu });
                }
            }
        }
        if tree.folder("presets", 1, "Presets", t::TREE_PLUGINS()) {
            // The factory presets, then the user's own (marked: they are saved, renamed and
            // deleted in the plugin's window).
            let own = userpresets::all();
            let factory = presets::FACTORY.iter().map(|preset| (preset.kind, preset.name, ""));
            for (kind, name, mark) in factory.chain(own.iter().map(|(kind, name)| (*kind, name.as_str(), "  (yours)"))) {
                // An instrument's preset goes to the selected channel, an effect's to the first
                // such effect on the selected mixer track.
                let (params, menu) = if kind.is_generator() {
                    (json!({"name": name}), "Load into selected channel")
                } else {
                    let effects = project.mixer.get(app.session.insert).map(|insert| &insert.effects);
                    let slot = effects.and_then(|fx| fx.iter().position(|slot| slot.plugin.kind == kind)).unwrap_or(0);
                    (json!({"name": name, "slot": slot}), "Load into selected mixer track")
                };
                let (icon, tint) = look(kind.is_generator());
                let text = format!("{}: {name}{mark}", kind.label());
                let id = format!("browser.preset.{}.{name}", kind.id());
                tree.leaf(id, 2, icon, &text, tint, false, Kind::Run { command: "preset.apply", params, menu });
            }
        }
    }
    if (tab == 0 || tab == 3) && tree.folder("files", 0, "Files", t::TREE_FILES()) {
        if tree.folder("favorites", 1, "Favourites", t::ACCENT()) {
            for path in favorites {
                tree.file("favorite", 2, file_name(path), path, library::kind_of(Path::new(path)));
            }
        }
        if searching {
            if st.found.as_ref().is_none_or(|f| f.query != tree.query || f.roots != roots) {
                let reply = app.exec("browser.search", json!({"query": tree.query, "limit": MAX_FOUND})).unwrap_or_default();
                let (files, truncated) = (entries(&reply["matches"]), reply["truncated"] == true);
                st.found = Some(Found { query: tree.query.clone(), roots, files, truncated });
            }
            let found = st.found.as_ref();
            for (name, path, kind) in found.into_iter().flat_map(|f| &f.files) {
                tree.file("found", 1, name, path, kind);
            }
            if found.is_some_and(|f| f.truncated) {
                tree.fixed("browser.found.more".into(), 1, Glyph::None, "More in your folders: narrow the search", t::TEXT_DIM(), Kind::Note);
            }
        } else if filtering {
            // The files that carry the tags, wherever they are: no folder is walked for them.
            let files: Vec<String> = tree.tags.keys().filter(|key| !key.starts_with("browser.")).cloned().collect();
            for path in files {
                tree.file("tagged", 1, file_name(&path), &path, library::kind_of(Path::new(&path)));
            }
        } else {
            for root in &roots {
                tree.directory(&app.browser_listing.dirs, root, file_name(root), 1, true);
            }
            tree.fixed("browser.addFolder".into(), 1, Glyph::Add, "Add a folder…", t::TEXT_DIM(), Kind::AddFolder);
        }
    }
    if tree.narrowed() {
        tree.prune();
        if tree.nodes.is_empty() {
            tree.fixed("browser.found.none".into(), 0, Glyph::None, "Nothing matches", t::TEXT_DIM(), Kind::Note);
        }
    }
    tree.nodes
}

/// One row of the tree. The lettering and icon ease towards white under the pointer and step
/// down a pixel while pressed; `cursor` rings the row the keyboard is on and `star` marks a
/// favourite. A row that can be starred shows its star under the pointer, to click
/// (`<row>.star`).
fn row(app: &mut LoopcraftApp, ui: &mut Ui, node: &Node, cursor: bool, star: bool, hint: &str) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    let payload = node.payload();
    let sense = match node.kind {
        Kind::Note => Sense::hover(),
        _ if payload.is_some() => Sense::click_and_drag(),
        _ => Sense::click(),
    };
    let resp = widgets::hit(app, ui, &node.id, rect, sense, hint);
    widgets::access(app, ui, resp.id, |told| {
        told.set_role(egui::accesskit::Role::TreeItem);
        told.set_label(node.text.as_str());
        told.set_selected(node.current);
    });
    if let Some(payload) = payload.filter(|_| resp.drag_started_by(egui::PointerButton::Primary)) {
        app.start_drag(payload, &node.text);
    }
    let p = ui.painter().clone();
    let lit = ui.ctx().animate_bool_with_time(resp.id.with("lit"), resp.hovered(), t::motion(0.1));
    let down = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };
    // The row under the pointer, and the current one, are filled across.
    if node.current || lit > 0.02 {
        p.rect_filled(rect, 0.0, t::WINDOW_TITLE().gamma_multiply(if node.current { 1.0 } else { lit }));
    }
    if cursor {
        p.rect_stroke(rect.shrink2(vec2(1.0, 1.0)), 3.0, Stroke::new(1.0, t::ACCENT().gamma_multiply(0.75)), egui::StrokeKind::Inside);
    }
    // A row keeps its section's tint: brighter at the top of the tree, a little dimmer down it.
    let color = widgets::tint(node.tint, if node.depth == 0 { 0.12 } else { -0.06 * node.depth.min(2) as f32 });
    let x = rect.left() + GUTTER + node.depth as f32 * INDENT;
    glyph(&p, node.glyph, pos2(x + 14.0, rect.center().y + down), color);
    let mut lettering = rect;
    if let Some(starring) = node.star().filter(|_| star || ui.rect_contains_pointer(rect)) {
        lettering.set_right(rect.right() - 20.0);
        let at = Rect::from_center_size(pos2(rect.right() - 11.0, rect.center().y), egui::Vec2::splat(18.0));
        let hint = if star { "Take it out of the favourites" } else { "Star it: keep it in the Favourites tab" };
        let pressed = widgets::bare_button(app, ui, &format!("{}.star", node.id), at, widgets::Icon::Star, star, t::TEXT_DIM(), hint);
        if pressed.clicked() {
            let (command, params) = starring.toggle();
            app.exec(command, params);
        }
    }
    p.with_clip_rect(lettering).text(pos2(x + 25.0, rect.center().y + down), egui::Align2::LEFT_CENTER, &node.text, font(t::BODY), color);
    resp
}

/// The right-click menu of `node`: the item chosen, if one was. Agents click an item as
/// `<id>.menu.<label>`, the label spelled as [`widgets::menu_id`] has it. A row that can be
/// starred has Add to (or Remove from) favourites, and every row that is a thing has Tags, a
/// submenu that ticks the user's tags on it (`<id>.menu.tags.<tag>`) and makes new ones
/// (`<id>.menu.tags.new`).
fn menu(app: &mut LoopcraftApp, resp: &egui::Response, node: &Node, favorite: bool, tags: &BTreeMap<String, Vec<String>>) -> Option<&'static str> {
    let star: &[&str] = match node.star() {
        Some(_) if favorite => &[UNSTAR],
        Some(_) => &[STAR],
        None => &[],
    };
    let items = match &node.kind {
        Kind::File(_, kind) => {
            let own: &[&str] = match kind.as_str() {
                "audio" => &["Preview", "Load into selected channel", "Add as new channel"],
                "midi" => &["Import"],
                "soundfont" => &["Add as new channel"],
                _ => &["Open"],
            };
            // The web build has no file manager to show anything in.
            [own, star, if cfg!(target_arch = "wasm32") { &[] } else { &[REVEAL] }].concat()
        }
        // (The web build has no folders to write processed files into.)
        Kind::Dir { root, .. } => {
            [&["Rescan"][..], if cfg!(target_arch = "wasm32") { &[] } else { &[PROCESS] }, if *root { &["Remove folder"] } else { &[] }].concat()
        }
        Kind::Run { menu, .. } if node.taggable() => std::iter::once(*menu).filter(|menu| !menu.is_empty()).chain(star.iter().copied()).collect(),
        _ => return None,
    };
    let mut chosen = None;
    resp.context_menu(|ui| {
        let menu = format!("{}.menu", node.id);
        for item in &items {
            if widgets::menu_item(app, ui, &menu, &widgets::menu_id(item), item, true) {
                chosen = Some(*item);
            }
        }
        if node.taggable() {
            if !items.is_empty() {
                ui.separator();
            }
            let (key, sub) = (node.key(), format!("{menu}.tags"));
            let mut all: Vec<&String> = tags.values().flatten().collect();
            all.sort();
            all.dedup();
            let entry = widgets::sub_menu(ui, "Tags", |ui| {
                let mine = tags.get(key);
                for tag in all {
                    let row = widgets::MenuRow::new(tag.as_str()).mark(widgets::Mark::Tick(mine.is_some_and(|mine| mine.contains(tag))));
                    if widgets::menu_entry(app, ui, &sub, &widgets::menu_id(tag), tag, row, true) {
                        app.exec("browser.tag", json!({"key": key, "tag": tag}));
                    }
                }
                if widgets::menu_item(app, ui, &sub, "new", "New tag…", true) {
                    app.ask("New tag", "", "browser.tag", json!({"key": key, "on": true}));
                }
            });
            widgets::submenu(app, ui, &sub, "Tags", &entry);
        }
    });
    chosen
}

/// Opens the system file manager on a file, selected where the platform can do that.
pub(crate) fn reveal(path: &str) -> std::io::Result<()> {
    // A test's state is its own, and the desktop is not part of it: nothing opens there.
    if loopcraft_engine::scope::isolated() {
        return Ok(());
    }
    let (program, args) = if cfg!(windows) {
        // The file manager there only follows backslashes.
        ("explorer", vec!["/select,".to_string(), path.replace('/', "\\")])
    } else if cfg!(target_os = "macos") {
        ("open", vec!["-R".to_string(), path.to_string()])
    } else {
        ("xdg-open", vec![Path::new(path).parent().map_or_else(|| path.to_string(), |dir| dir.to_string_lossy().into_owned())])
    };
    let mut child = std::process::Command::new(program).args(args).spawn()?;
    // Nobody waits for the file manager, but a child that has exited still has to be collected.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Reads a folder on disk into the tree; one that cannot be read closes.
fn list(app: &mut LoopcraftApp, path: &str) {
    match app.exec("browser.list", json!({"path": path})) {
        Some(listed) => app.browser_listing.edit().insert(path.to_string(), entries(&listed["entries"])),
        None => app.browser_listing.edit().remove(path),
    };
}

/// Auditions an audio file and keeps what its decode said about it for the hint bar.
fn preview(app: &mut LoopcraftApp, st: &mut State, path: &str) {
    st.info = app.exec("browser.preview", json!({"path": path})).map(|info| {
        let channels = match info["channels"].as_u64() {
            Some(1) => "mono".to_string(),
            Some(2) => "stereo".to_string(),
            n => format!("{} channels", n.unwrap_or(0)),
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
        };
    }
    row
}

/// The tabs, keyed by their place in [`TABS`].
struct Tabs;

impl DisplayOrder<usize> for Tabs {
    fn len(&self) -> usize {
        TABS.len()
    }

    fn key(&self, at: usize) -> usize {
        at
    }

    fn index_of(&self, key: &usize) -> Option<usize> {
        (*key < TABS.len()).then_some(*key)
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        TABS.get(at).map(|(_, _, name, ..)| Cow::Borrowed(*name))
    }
}

<<<<<<< HEAD
impl ItemSource<usize> for Tabs {}
=======
/// Does to a row what a click, a key or its menu asked for.
fn apply(app: &mut LoopcraftApp, st: &mut State, node: &Node, act: Act) {
    // Whether a folder that is `open` should be after `act`.
    let wanted = |open: bool| match act {
        Act::Expand => true,
        Act::Collapse => false,
        _ => !open,
    };
    let under = |dir: &String, path: &str| Path::new(dir).starts_with(path);
    if let (Act::Menu(STAR | UNSTAR), Some(starring)) = (act, node.star()) {
        let (command, params) = starring.toggle();
        app.exec(command, params);
        return;
    }
    match (&node.kind, act) {
        (Kind::File(path, kind), _) => file(app, st, path, kind, act),
        (Kind::Run { command, params, .. }, Act::Click | Act::Open | Act::Menu(_)) => {
            app.exec(command, params.clone());
        }
        (Kind::Dir { path, .. }, Act::Menu(PROCESS)) => crate::audioedit::process(app, path),
        (Kind::Dir { path, .. }, Act::Menu("Remove folder")) => {
            app.exec("browser.removeFolder", json!({"path": path}));
            app.browser_listing.edit().retain(|dir, _| !under(dir, path));
        }
        // Rescan: everything open under it is read again, and so is the search.
        (Kind::Dir { path, .. }, Act::Menu(_)) => {
            let open: Vec<String> = app.browser_listing.dirs.keys().filter(|dir| under(dir, path)).cloned().collect();
            for dir in open {
                list(app, &dir);
            }
            st.found = None;
        }
        (Kind::Dir { path, .. }, Act::Click | Act::Open | Act::Expand | Act::Collapse) => {
            let open = app.browser_listing.dirs.contains_key(path);
            if wanted(open) == open {
            } else if open {
                app.browser_listing.edit().remove(path);
            } else {
                list(app, path);
            }
        }
        (Kind::Folder(key), Act::Click | Act::Open | Act::Expand | Act::Collapse) => {
            let open = !app.browser_closed.contains(key);
            if wanted(open) == open {
            } else if open {
                app.browser_closed.push(key);
            } else {
                app.browser_closed.retain(|k| k != key);
            }
        }
        (Kind::AddFolder, Act::Click | Act::Open) => {
            if let Some(path) = app.pick(crate::FileDialog::ExportFolder) {
                app.exec("browser.addFolder", json!({"path": path}));
            }
        }
        _ => {}
    }
}
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4

/// The title bar: the options key and its menu, Collapse all, Back and the title. Returns the row
/// Back went to, to bring into view.
fn header(app: &mut LoopcraftApp, ui: &mut Ui) -> Option<String> {
    let (tab, back, tagged) = (app.browser.tab, !app.browser.back.is_empty(), !app.browser.filter.is_empty());
    let mut chosen = None;
    let _ = Row::new().show(ui, |ui, _| {
        let opener = IconButton::new(Icon::Down.id())
            .label("Browser options")
            .tooltip("Browser options: which tab shows, collapse all, back, add a folder")
            .automation_key("browser.options")
            .show(ui);
        if let Some(choice) = actions::options(ui, &opener.response, tab, back, tagged) {
            chosen = Some(choice);
        }
        let collapse = IconButton::new(Icon::Up.id()).label("Collapse all").tooltip("Collapse all: close every open folder").automation_key("browser.collapse");
        if collapse.show(ui).clicked() {
            chosen = Some(Choice::Item("collapseAll"));
        }
        let before = IconButton::new(Icon::Left.id()).label("Back").tooltip("Back: to the row selected before").enabled(back).automation_key("browser.back");
        if before.show(ui).clicked() {
            chosen = Some(Choice::Item("back"));
        }
        let _ = Text::new("Browser").show(ui);
    });
    chosen.and_then(|choice| actions::choose(app, choice))
}

/// The row of tabs, each a glyph: a click shows its tab.
fn tabs(app: &mut LoopcraftApp, ui: &mut Ui) {
    let shown = TABS.iter().position(|(tab, ..)| *tab == app.browser.tab).unwrap_or(0);
    let out = TabStrip::new("Browser tabs").kind(TabKind::Icon).shown(shown).automation_key("browser.tabs").show_items(ui, &Tabs, &mut |key, _| {
        let Some(&(_, id, name, icon, hint)) = TABS.get(*key) else { return TabFace::new("") };
        TabFace::new(name).icon(icon.id()).tooltip(hint).automation_key(format!("browser.tab.{id}"))
    });
    if let Some((tab, ..)) = out.picked.and_then(|at| TABS.get(at)) {
        app.browser.tab = *tab;
    }
}

/// The tree of this pass. The search's files are brought up to date first: the folders are walked
/// again only when the query or the folders differ from the ones `found` was made for, so an
/// agent's `browser.addFolder` (which changes the folders without a click here) is searched too.
fn build(app: &mut LoopcraftApp) -> Tree {
    let query = app.browser.query.trim().to_lowercase();

    if !query.is_empty() && matches!(app.browser.tab, Tab::All | Tab::Files) {
        let roots = library::folders();
        if !app.browser.found.as_ref().is_some_and(|found| found.is_for(&query, &roots)) {
            let reply = app.exec("browser.search", json!({"query": query, "limit": model::MAX_FOUND})).unwrap_or_default();
            app.browser.found = Some(model::Found::new(query, roots, &reply));
        }
    }
    model::build(app, &app.browser)
}

/// What the search field reported in this pass.
#[derive(Default)]
struct Typed {
    /// Up (`Some(true)`) or Down (`Some(false)`) in the field.
    up_down: Option<bool>,
    /// Enter in the field.
    submitted: bool,
    /// Escape in the field.
    escaped: bool,
}

/// The footer: the TAGS key and its menu, the search field, the Find key and the Reveal key (on
/// platforms with a file manager). `focus` gives the search field the caret, in the pass Tools ▸
/// Browser find asked for it. Escape clears the search; a tag picked narrows the tree to it.
fn footer(app: &mut LoopcraftApp, ui: &mut Ui, tree: &Tree, focus: bool) -> Typed {
    let mut all: Vec<String> = library::tags().into_values().flatten().collect();
    all.sort();
    all.dedup();
    // A tag that is gone narrows nothing.
    if app.browser.filter.iter().any(|tag| !all.contains(tag)) {
        app.browser.filter.retain(|tag| all.contains(tag));
    }
    let filter = app.browser.filter.to_vec();
    let place = app.browser.cursor.as_deref().and_then(|key| tree.get(key)).and_then(|node| match &node.kind {
        Kind::File(path, _) | Kind::Dir { path, .. } => Some(path.clone()),
        _ => None,
    });
    let file_system = actions::file_system(ui);
    // A tag to tick or untick, or `None` to clear them all.
    let mut picked: Option<Option<String>> = None;
    let mut typed = Typed::default();
    let mut reveal = false;
    let _ = Row::new().show(ui, |ui, _| {
        let opener = Button::new("TAGS")
            .selected(!filter.is_empty())
            .tooltip("Tags: show only what carries the tags you choose (tag a row from its menu)")
            .automation_key("browser.tags")
            .show(ui);
        let shown = Menu::new("Tags").opened_by(&opener.response, Trigger::Click).show(ui, |ui, _| {
            let mut chosen = None;
            let _ = MenuItem::heading(if all.is_empty() { "No tags yet: tag a row from its menu" } else { "Show what carries" }).show(ui);
            for tag in &all {
                let item = MenuItem::new(tag.clone()).check(filter.contains(tag)).automation_key(format!("browser.tags.menu.{}", menu_id(tag)));
                if item.show(ui).ran {
                    chosen = Some(Some(tag.clone()));
                }
            }
<<<<<<< HEAD
            if MenuItem::new("Clear").enabled(!filter.is_empty()).automation_key("browser.tags.menu.clear").show(ui).ran {
                chosen = Some(None);
=======
        }
        ui.separator();
        if widgets::menu_item(app, ui, "browser.tags.menu", "clear", "Clear", !st.filter.is_empty()) {
            st.filter.clear();
        }
    });
    // (A tag that is gone narrows nothing.)
    st.filter.retain(|tag| all.contains(tag));
    let typing = search(app, ui, well, &mut st, hovered);
    if widgets::bare_button(app, ui, "browser.find", find, widgets::Icon::Search, false, t::TEXT_DIM(), &widgets::shortcut_hint("Search", "tools.browserFind"))
        .clicked()
    {
        ui.memory_mut(|m| m.request_focus(egui::Id::new("browser.search")));
    }
    let favorites = library::favorites();
    let nodes = tree(app, &mut st, &favorites);
    let selected = nodes.iter().find(|node| node.id == st.selected);
    let place = match selected.map(|node| &node.kind) {
        Some(Kind::File(path, _) | Kind::Dir { path, .. }) => Some(path.clone()),
        _ => None,
    };
    if !cfg!(target_arch = "wasm32") {
        let hint = "Show the selected file or folder in the file manager";
        let ink = if place.is_some() { t::TEXT_DIM() } else { t::TEXT_DIM().gamma_multiply(0.4) };
        if widgets::bare_button(app, ui, "browser.reveal", folder, widgets::Icon::Folder, false, ink, hint).clicked()
            && let Some(path) = &place
            && let Err(e) = reveal(path)
        {
            app.status = format!("{REVEAL}: {e}");
        }
    }
    // A file on disk selected: the panel about it over the footer.
    let mut foot = bar.top();
    if let Some(Kind::File(path, _)) = selected.map(|node| &node.kind) {
        let panel = Rect::from_min_max(pos2(rect.left(), bar.top() - ABOUT), pos2(rect.right() - 1.0, bar.top()));
        about(app, ui, panel, &mut st, path);
        foot = panel.top();
    }
    let reveal_row = nodes.iter().position(|node| went_back && node.id == st.selected);
    let key = keys(ui, &st, &nodes, hovered, typing);
    let mut act = key;
    let tags = library::tags();

    let body = Rect::from_min_max(tabs.left_bottom() + vec2(0.0, 4.0), pos2(rect.right() - 1.0, foot - 2.0));
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(body));
    inner.spacing_mut().item_spacing.y = 0.0;
    let items = library::favorite_items();
    egui::ScrollArea::vertical().id_salt("browser").auto_shrink(false).show_rows(&mut inner, ROW, nodes.len(), |ui, rows| {
        // The row the keyboard moved to, or Back went to, is brought into view, drawn yet or not.
        if let Some(to) = reveal_row.or(match key {
            Some((to, Act::Arrive)) => Some(to),
            _ => None,
        }) {
            let top = ui.max_rect().top() + (to as f32 - rows.start as f32) * ROW;
            ui.scroll_to_rect(Rect::from_min_size(pos2(ui.max_rect().left(), top), vec2(1.0, ROW)), None);
        }
        for (i, node) in nodes.iter().enumerate().take(rows.end).skip(rows.start) {
            let path = if let Kind::File(path, _) = &node.kind { path.as_str() } else { "" };
            let favorite = node.star().is_some_and(|star| star.on(&app.session.project, &favorites, &items));
            // A file says where it is; the one just auditioned, what it holds.
            let hint = st.info.as_ref().filter(|(of, _)| of == path).map_or(node.hint(), |(_, info)| info);
            let resp = row(app, ui, node, node.id == st.selected, favorite, hint);
            if let Some(item) = menu(app, &resp, node, favorite, &tags) {
                act = Some((i, Act::Menu(item)));
            } else if resp.double_clicked() {
                act = Some((i, Act::Open));
            } else if resp.clicked() {
                act = Some((i, Act::Click));
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
            }
            chosen
        });
        if let Some(chosen) = shown.inner.flatten() {
            picked = Some(chosen);
        }
        let mut field = TextField::new("Search", bind_tracked!(app.browser.query))
            .placeholder("Search…")
            .up_down_reports()
            .submits()
            .sizing(Sizing::Fill)
            .tooltip("Search the project, the plugins and your folders")
            .automation_key("browser.search");
        if focus {
            field = field.request_focus(FocusRequest::Take);
        }
        let edit = field.show(ui);
        typed = Typed { up_down: edit.up_down, submitted: edit.submitted, escaped: edit.escaped };
        // The Find key is Tools ▸ Browser find: its tooltip shows the command's shortcut.
        let _ = IconButton::command(Icon::Search.id(), "tools.browserFind").label("Search").automation_key("browser.find").show(ui);
        if file_system {
            let key = IconButton::new(Icon::Folder.id())
                .label("Show the selected file or folder in the file manager")
                .enabled(place.is_some())
                .automation_key("browser.reveal");
            reveal |= key.show(ui).clicked();
        }
    });
    if typed.escaped && !app.browser.query.is_empty() {
        app.browser.query.clear();
    }
    match picked {
        Some(Some(tag)) if app.browser.filter.contains(&tag) => app.browser.filter.retain(|chosen| *chosen != tag),
        Some(Some(tag)) => app.browser.filter.push(tag),
        Some(None) => app.browser.filter.clear(),
        None => {}
    }
    if reveal && let Some(path) = &place {
        crate::jobs::reveal(app, ui, Path::new(path));
    }
    typed
}

/// The row an arrow key in the search field moves the cursor to: the one before it (`up`) or after
/// it in this pass's tree, clamped to the first and the last; the first row when the cursor is on
/// none shown.
fn step(tree: &Tree, cursor: Option<&str>, up: bool) -> Option<String> {
    let last = tree.len().checked_sub(1)?;
    let at = cursor.and_then(|key| tree.nodes().iter().position(|node| node.id == key));
    let to = match at {
        Some(at) if up => at.saturating_sub(1),
        Some(at) => (at + 1).min(last),
        None => 0,
    };
    Some(tree.key(to))
}

/// The panel over the footer about the file the cursor is on: its title, date, size and path.
fn details(app: &LoopcraftApp, ui: &mut Ui) {
    let Some(about) = &app.browser.about else { return };
    let title = Path::new(&about.path).file_stem().and_then(|stem| stem.to_str()).unwrap_or(&about.path).to_string();
    let lines = [("Title", title.as_str()), ("Date", about.date.as_str()), ("Size", about.size.as_str()), ("Path", about.path.as_str())];
    let _ = FieldGroup::new("Selected file").tooltip("The selected file: its title, date, size and where it is").automation_key("browser.about").show(
        ui,
        |ui, _| {
            for (label, value) in lines {
                let _ = Field::new(label).value(value).show(ui, |_, _| {});
            }
        },
    );
}

/// What the panel over the footer says about the row `cursor` of `tree`: the file's facts, or
/// nothing for a row that is no file.
fn facts(ui: &Ui, tree: &Tree, cursor: Option<&str>) -> Option<About> {
    let node = tree.get(cursor?)?;
    let Kind::File(path, _) = &node.kind else { return None };
    let meta = std::fs::metadata(path).ok();
    let modified = meta.as_ref().and_then(|m| m.modified().ok()).and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok());
    Some(About {
        path: path.clone(),
        date: modified.map_or_else(|| "?".into(), |since| utc_stamp(i64::try_from(since.as_secs()).unwrap_or(i64::MAX), TimePrecision::Minutes)),
        size: meta.map_or_else(|| "?".into(), |m| Env::of(ui).view().units().file_size(m.len())),
    })
}

/// Moves the cursor to the row `key` of `tree` and does `act` to it. The row the cursor was on
/// before (`last`) goes on Back's list when it is another one.
fn act_on(app: &mut LoopcraftApp, ui: &Ui, tree: &Tree, last: &mut Option<String>, key: &str, act: Act) {
    let Some(node) = tree.get(key) else { return };
    if let Some(before) = last.take().filter(|before| before != key) {
        let back = &mut app.browser.back;
        back.push(before);
        let over = back.len().saturating_sub(actions::MAX_BACK);
        back.drain(..over);
    }
    *last = Some(key.to_string());
    app.browser.cursor = Some(key.to_string());
    actions::apply(app, ui, node, act);
}

/// The tree as one list: rows keyed by their ids, the cursor as the keyboard's lead, the rows that
/// drag carrying their payloads, and `reveal` brought into view. Returns what was done to which
/// rows, in order; a star clicked and a tag picked from a row's menu are done here.
fn tree_list(app: &mut LoopcraftApp, ui: &mut Ui, tree: &Tree, reveal: Option<String>) -> Vec<(String, Act)> {
    let favorites = library::favorites();
    let items = library::favorite_items();
    let info = app.browser.info.clone();
    let carried: Arc<Vec<(String, DragPayload)>> = Arc::new(tree.nodes().iter().filter_map(|node| Some((node.id.clone(), node.payload()?))).collect());
    let selection = app.browser.cursor.clone().map_or_else(Selection::default, Selection::single);
    let mut list = List::<String>::new("Browser")
        .tree(true)
        .select(SelectMode::Single)
        .selection(Bind::given(selection))
        .keyboard_lead(Bind::bound(&mut app.browser.cursor))
        .drag_payload(move |drag: &ListDrag<String>| carried.iter().find(|(id, _)| *id == drag.grabbed).map(|(_, payload)| payload.clone()))
        .sizing(Sizing::Fill)
        .automation_key("browser.tree");
    if let Some(key) = reveal {
        list = list.reveal(key);
    }
    // PLAN: `Tree::get` scans every row; browser-w4's `build` should keep a key-to-position index for `get` and `index_of`.
    let out = list.show_items(ui, tree, &mut |key, icx| {
        let Some(node) = tree.get(key) else { return ListRow::new("") };
        row(node, is_favorite(node, &favorites, &items), info.as_ref()).state(icx.row.clone())
    });

    let mut acts = Vec::new();
    // A click on a folder's disclosure reports the open change; the click it also is does not
    // toggle the folder back.
    let mut opened: Vec<&String> = Vec::new();
    for event in &out.events {
        match event {
            CollectionEvent::Open(change) => {
                opened.push(&change.key);
                acts.push((change.key.clone(), if change.open { Act::Expand } else { Act::Collapse }));
            }
            CollectionEvent::LeadMoved { key, by: LeadSource::Keys, .. } => acts.push((key.clone(), Act::Arrive)),
            CollectionEvent::Selection { change: SelectionChange::Set(keys), by: LeadSource::Pointer, .. } => {
                if let Some(key) = keys.last() {
                    acts.push((key.clone(), Act::Click));
                }
            }
            CollectionEvent::Selection { change: SelectionChange::Toggle(key), by: LeadSource::Pointer, .. } | CollectionEvent::Picked { key, .. } => {
                acts.push((key.clone(), Act::Click));
            }
            CollectionEvent::Activate(key) => acts.push((key.clone(), Act::Open)),
            CollectionEvent::Item(key, RowEvent::Trailing { part, .. }) if *part == STAR => {
                if let Some((param, star)) = tree.get(key).and_then(Node::star) {
                    app.exec("browser.favorite", json!({param: star}));
                }
            }
            _ => {}
        }
    }
    acts.retain(|(key, act)| !(*act == Act::Click && opened.contains(&key)));
    if let Some(request) = &out.menu
        && let Some(node) = tree.get(&request.key)
        && let Some(act) = actions::menu(app, ui, &out.response, node, is_favorite(node, &favorites, &items))
    {
        acts.push((node.id.clone(), act));
    }
    acts
}

/// The browser panel's body, for the dock (`Panel::Browser`): the title bar and the tabs at the
/// top, the footer and the panel about the selected file at the bottom, the tree between them. The
/// dock draws the panel's surface and edge.
pub(crate) fn show(app: &mut LoopcraftApp, ui: &mut Ui) {
    let asked = actions::search_requests(app);
    let _ = Stack::new().fill().show(ui, |ui, _| {
        let mut reveal = asked.reveal.clone();
        if let Some(row) = header(app, ui) {
            reveal = Some(row);
        }
        tabs(app, ui);

        // The cursor row as the pass began: a row acted on that is not it puts it on Back's list, and a
        // cursor that moved tells the panel over the footer about its file.
        let before = app.browser.cursor.clone();
        let mut last = before.clone();
        let tree = build(app);
        let acts = tree_list(app, ui, &tree, reveal);
        details(app, ui);
        let typed = footer(app, ui, &tree, asked.focus);
        if let Some(up) = typed.up_down
            && let Some(key) = step(&tree, app.browser.cursor.as_deref(), up)
        {
            act_on(app, ui, &tree, &mut last, &key, Act::Arrive);
        }
        if typed.submitted
            && let Some(key) = app.browser.cursor.clone()
        {
            act_on(app, ui, &tree, &mut last, &key, Act::Open);
        }
        for (key, act) in acts {
            act_on(app, ui, &tree, &mut last, &key, act);
        }
        if app.browser.cursor != before {
            app.browser.about = facts(ui, &tree, app.browser.cursor.as_deref());
        }
    });
}

#[cfg(test)]
mod tests {
    use egui::{Key, Pos2, pos2, vec2};
    use loopcraft_engine::Session;
    use loopcraft_project::{ClipSource, PluginKind};
    use serde_json::json;

    use super::model::Tab;

    use crate::rig::Rig;

    /// The key on screen of the browser row whose key ends in `tail`.
    fn row(rig: &Rig, tail: &str) -> String {
        let keys = rig.keys("browser.");
        keys.iter().find(|key| key.ends_with(tail)).cloned().unwrap_or_else(|| panic!("no row '…{tail}' in {keys:?}"))
    }

    /// The channels' names, in the rack's order.
    fn names(rig: &Rig) -> Vec<String> {
        rig.app().session.project.channels.iter().map(|c| c.name.clone()).collect()
    }

    /// The middle of the control `key`.
    fn centre(rig: &Rig, key: &str) -> Pos2 {
        rig.rect(key).center()
    }

    /// The line between the rack's rows `above` and `below`.
    fn between(rig: &Rig, above: &str, below: &str) -> Pos2 {
        let (a, b) = (rig.rect(above), rig.rect(below));
        pos2(a.center().x, (a.bottom() + b.top()) / 2.0)
    }

    #[test]
    fn an_audio_file_dropped_on_a_convolution_reverb_becomes_its_impulse_response() {
        let (audio, midi) = (DragPayload::File("hall.wav".into(), "audio".into()), DragPayload::File("song.mid".into(), "midi".into()));
        assert_eq!(audio.on_effect(PluginKind::Convolution, 2, 1), Some(("mixer.effect", json!({"insert": 2, "slot": 1, "sample": "hall.wav"}))));
        assert!(midi.on_effect(PluginKind::Convolution, 2, 1).is_none() && audio.on_effect(PluginKind::Reverb, 2, 1).is_none());
    }

    #[test]
    fn search_takes_the_keyboard_and_the_arrows_walk_the_rows() {
        // On the rig's tiled desk, where the rack, the mixer and the playlist are all in sight to drop onto.
        let mut rig = Rig::with(Session::default(), 1.0 / 60.0);

        // Typing in Find narrows the tree and plays nothing on the typing keyboard.
        rig.run("tools.browserFind", json!({}));
        rig.text("zzzz");
        rig.h.key_down(Key::Z);
        rig.frames(3);
        assert_eq!(rig.value("browser.search").as_deref(), Some("zzzz"));
        assert!(rig.app().held.is_empty(), "no note while the search field has the caret");
        assert!(rig.has("browser.found.none"), "{:?}", rig.keys("browser."));
        rig.h.key_up(Key::Z);
        rig.frames(1);
        // Escape clears the search and hands the keyboard back.
        rig.key("Escape");
        assert_eq!(rig.app().browser.query.as_str(), "");
        rig.h.key_down(Key::X);
        rig.frames(3);
        assert_eq!(rig.app().held.len(), 1, "and the typing keyboard plays again");
        rig.h.key_up(Key::X);
        rig.frames(1);

        // A click gives the tree the keys (and closes the section clicked). Up and Down walk the
        // rows; Right and Left open and close a folder.
        rig.click("browser.folder.project");
        let at = |rig: &Rig| {
            (
                rig.app().browser.cursor.clone().unwrap_or_default(),
                rig.app().browser.closed.contains(&"project"),
                rig.app().browser.closed.contains(&"patterns"),
            )
        };
        assert_eq!(at(&rig), ("browser.folder.project".to_string(), true, false));
        for (key, cursor, project, patterns) in [
            ("ArrowRight", "browser.folder.project", false, false),
            ("ArrowDown", "browser.folder.patterns", false, false),
            ("ArrowLeft", "browser.folder.patterns", false, true),
            ("ArrowRight", "browser.folder.patterns", false, false),
            ("ArrowUp", "browser.folder.project", false, false),
        ] {
            rig.key(key);
            assert_eq!(at(&rig), (cursor.to_string(), project, patterns), "{key}");
        }

        // A SoundFont in an added folder: Enter on its row adds a channel that plays it.
        let dir = std::env::temp_dir().join(format!("loopcraft-ui-browser-sf2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Keys.sf2"), b"RIFF").unwrap();
        // A tenth of a second of 16-bit mono, for the drags further down.
        let (rate, frames) = (48_000u32, 4_800u32);
        let mut wav = [&b"RIFF"[..], &(36 + frames * 2).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &1u16.to_le_bytes()].concat();
        wav.extend(
            [&rate.to_le_bytes()[..], &(rate * 2).to_le_bytes(), &2u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &(frames * 2).to_le_bytes()].concat(),
        );
        wav.extend((0..frames).flat_map(|i| (((i as f32 * 0.05).sin() * 9000.0) as i16).to_le_bytes()));
        for name in ["Boom.wav", "Tick.wav"] {
            std::fs::write(dir.join(name), &wav).unwrap();
        }
        let folder = dir.to_string_lossy().into_owned();
        rig.run("browser.addFolder", json!({"path": folder}));
        rig.h.state_mut().browser.tab = Tab::Files;
        rig.frames(3);
        rig.click(&format!("browser.dir.{folder}"));
        let keys = row(&rig, "Keys.sf2");
        rig.click(&keys);
        let channels = rig.app().session.project.channels.len();
        rig.key("Enter");
        let project = &rig.app().session.project;
        let added = project.channels.last().unwrap();
        assert_eq!(project.channels.len(), channels + 1);
        assert_eq!((added.name.as_str(), added.plugin.kind), ("Keys", PluginKind::SoundFont));
        assert!(added.plugin.sample.ends_with("Keys.sf2"), "{}", added.plugin.sample);

        // Rows drag out of the browser. An audio file let go between the second and third rows is
        // a new sampler channel there.
        let (boom, tick) = (row(&rig, "Boom.wav"), row(&rig, "Tick.wav"));
        rig.drag(centre(&rig, &boom), between(&rig, "rack.1.name", "rack.2.name"));
        assert_eq!(names(&rig), ["Kick", "Clap", "Boom", "Hat", "Snare", "Keys"]);
        // On the middle of a sampler's row it replaces the sample; on a drum synth's it cannot, and is a new channel.
        rig.drag(centre(&rig, &tick), centre(&rig, "rack.2.name"));
        let project = rig.app().session.project.clone();
        assert!(project.channels.len() == 6 && project.channels[2].plugin.sample.ends_with("Tick.wav"), "{:?}", names(&rig));
        rig.drag(centre(&rig, &tick), centre(&rig, "rack.0.name"));
        assert_eq!(names(&rig)[..2], ["Kick", "Tick"]);
        // A SoundFont only loads into a SoundFont player; anywhere else it brings its own.
        rig.drag(centre(&rig, &keys), centre(&rig, "rack.3.name"));
        assert_eq!((names(&rig).len(), names(&rig)[4].as_str()), (8, "Keys"));
        // On the playlist an audio file is a channel and its clip on the track and the beat under the pointer.
        let beat = crate::playlist::View::default().px_per_tick() * 96.0;
        let on_track = |rig: &Rig, track: &str, beats: f32| pos2(rig.rect("playlist.ruler").left() + beats * beat, rig.rect(track).center().y);
        rig.drag(centre(&rig, &boom), on_track(&rig, "playlist.track2.name", 2.3));
        let project = rig.app().session.project.clone();
        let (clip, take) = (project.clips.last().unwrap(), project.channels.last().unwrap());
        assert_eq!((project.channels.len(), take.name.as_str(), clip.track, clip.start), (9, "Boom", 2, 192));
        assert_eq!(clip.source, ClipSource::Audio { channel: take.id });
        // Outside any panel that takes it, a drag does nothing.
        rig.drag(centre(&rig, &boom), centre(&rig, "browser.search"));
        assert_eq!(rig.app().session.project.channels.len(), 9);

        // A pattern goes onto the playlist as a clip of it; an instrument onto the rack, an effect onto a mixer track.
        rig.h.state_mut().browser.tab = Tab::All;
        rig.h.state_mut().browser.closed.extend(["files", "channels", "history", "generators"]);
        rig.frames(3);
        rig.drag(centre(&rig, "browser.pattern0"), on_track(&rig, "playlist.track4.name", 4.1));
        let project = rig.app().session.project.clone();
        let clip = project.clips.last().unwrap();
        assert_eq!((clip.track, clip.start, &clip.source), (4, 384, &ClipSource::Pattern { index: 0 }));
        rig.drag(centre(&rig, "browser.plugin.reverb"), centre(&rig, "mixer.2.volume"));
        let project = rig.app().session.project.clone();
        assert_eq!(project.mixer[2].effects.iter().map(|fx| fx.plugin.kind).collect::<Vec<_>>(), [PluginKind::Reverb]);
        // An effect is nothing to the rack, and an instrument nothing to the mixer.
        rig.drag(centre(&rig, "browser.plugin.reverb"), centre(&rig, "rack.0.name"));
        rig.h.state_mut().browser.closed.retain(|key| *key != "generators");
        rig.h.state_mut().browser.closed.push("effects");
        rig.frames(3);
        rig.drag(centre(&rig, "browser.plugin.pluck"), centre(&rig, "mixer.2.volume"));
        let project = rig.app().session.project.clone();
        assert_eq!((project.channels.len(), project.mixer[2].effects.len()), (9, 1));
        rig.drag(centre(&rig, "browser.plugin.pluck"), centre(&rig, "rack.0.name") + vec2(0.0, -14.0));
        assert_eq!((names(&rig).len(), names(&rig)[0].as_str()), (10, "Pluck"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn automation_clips_are_listed_searched_starred_and_dragged_onto_the_playlist() {
        crate::rig::scratch_data();
        let mut session = loopcraft_engine::Session::default();
        session.execute("automation.add", &json!({"target": {"type": "insert-volume", "insert": 2}, "name": "Fade in"})).unwrap();
        let mut rig = crate::rig::Rig::with(session, 1.0 / 60.0);
        assert!(rig.has("browser.folder.automation") && rig.has("browser.automation0"));

        // A click opens the clip in its editor, and its row is the current one.
        rig.click("browser.automation0");
        assert_eq!(rig.app().session.view.automation.clip, Some(0));
        rig.run("automation.edit", json!({"open": false}));

        // A search finds it by its name, and leaves it out when it does not match.
        rig.run("tools.browserFind", json!({"query": "fade"}));
        rig.frames(3);
        assert!(rig.has("browser.automation0") && !rig.has("browser.pattern0"));
        rig.run("tools.browserFind", json!({"query": "zzzz"}));
        rig.frames(3);
        assert!(!rig.has("browser.automation0") && rig.has("browser.found.none"));
        rig.key("Escape");
        assert!(rig.has("browser.automation0") && rig.has("browser.pattern0"));

        // Dragged onto the playlist grid it is a clip of it on the track and the beat let go on, in one undo step.
        let (ruler, track) = (rig.rect("playlist.ruler"), rig.rect("playlist.track4.name"));
        let beat = crate::playlist::View::default().px_per_tick * 96.0;
        let (clips, steps) = (rig.app().session.project.clips.len(), rig.app().session.history().0.len());
        let on_grid = pos2(ruler.left() + 4.1 * beat, track.center().y);
        assert!(rig.rect("playlist.grid").contains(on_grid));
        rig.send("ui.drag", json!({"from": "browser.automation0", "to": [on_grid.x, on_grid.y]}));
        let project = rig.app().session.project.clone();
        let clip = project.clips.last().unwrap();
        assert_eq!(project.clips.len(), clips + 1);
        assert_eq!((clip.track, clip.start, &clip.source), (4, 384, &loopcraft_project::ClipSource::Automation { index: 0 }));
        assert_eq!(rig.app().session.history().0.len(), steps + 1);
        rig.run("edit.undo", json!({}));
        assert_eq!(rig.app().session.project.clips.len(), clips);
        // Onto a track's name, the same on that track at the start of the song.
        rig.send("ui.drag", json!({"from": "browser.automation0", "to": "playlist.track3.name"}));
        let project = rig.app().session.project.clone();
        let clip = project.clips.last().unwrap();
        assert_eq!((project.clips.len(), clip.track, clip.start, &clip.source), (clips + 1, 3, 0, &loopcraft_project::ClipSource::Automation { index: 0 }));
        rig.run("edit.undo", json!({}));
        assert_eq!(rig.app().session.project.clips.len(), clips);
        // Anywhere on a track's header: below the name of a tall track, too.
        rig.run("playlist.trackHeight", json!({"track": 5, "height": "large"}));
        let (head, name) = (rig.rect("playlist.track5.head"), rig.rect("playlist.track5.name"));
        let below = head.center();
        assert!(below.y > name.bottom() + 4.0, "{head:?} {name:?}");
        let clips = rig.app().session.project.clips.len();
        rig.send("ui.drag", json!({"from": "browser.automation0", "to": [below.x, below.y]}));
        let project = rig.app().session.project.clone();
        let clip = project.clips.last().unwrap();
        assert_eq!((project.clips.len(), clip.track, &clip.source), (clips + 1, 5, &loopcraft_project::ClipSource::Automation { index: 0 }));
        rig.run("edit.undo", json!({}));
        assert_eq!(rig.app().session.project.clips.len(), clips);
        // And in the strip between the header and the grid.
        let grid = rig.rect("playlist.grid");
        let edge = pos2(grid.left() - 3.0, head.center().y);
        assert!(edge.x > head.right() - 12.0, "{head:?} {grid:?}");
        rig.send("ui.drag", json!({"from": "browser.automation0", "to": [edge.x, edge.y]}));
        let project = rig.app().session.project.clone();
        assert_eq!((project.clips.len(), project.clips.last().map(|c| c.track)), (clips + 1, Some(5)));
        rig.run("edit.undo", json!({}));
        assert_eq!(rig.app().session.project.clips.len(), clips);

        // Its menu stars it in the project, and the Favourites tab keeps it.
        rig.run("automation.add", json!({"target": {"type": "tempo"}, "name": "Tempo ramp"}));
        rig.send("ui.click", json!({"id": "browser.automation1", "button": "secondary"}));
        rig.click("browser.automation1.menu.addToFavourites");
        let starred = |rig: &crate::rig::Rig| rig.app().session.project.automation.iter().map(|a| (a.name.clone(), a.favorite)).collect::<Vec<_>>();
        assert_eq!(starred(&rig), [("Fade in".to_string(), false), ("Tempo ramp".to_string(), true)]);
        assert!(library::favorite_items().iter().all(|item| !item.starts_with("browser.automation")), "kept in the project, not per user");
        rig.click("browser.tab.favorites");
        assert!(rig.has("browser.automation1") && !rig.has("browser.automation0"));
        // Deleting the clip before it keeps the star on the clip, now in the first place.
        rig.run("automation.remove", json!({"automation": 0}));
        rig.frames(3);
        assert_eq!(starred(&rig), [("Tempo ramp".to_string(), true)]);
        assert!(rig.has("browser.automation0") && !rig.has("browser.automation1"));
        // Another project's clip in the same place is not starred.
        rig.run("file.new", json!({}));
        rig.run("automation.add", json!({"target": {"type": "tempo"}, "name": "Other"}));
        rig.frames(3);
        assert!(!rig.app().session.project.automation[0].favorite && !rig.has("browser.automation0"));
        assert!(rig.has("browser.favorites.none"));
    }
}
