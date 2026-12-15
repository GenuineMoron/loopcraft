<<<<<<< HEAD
//! The piano roll for the selected channel in the selected pattern. The strip in the panel's header
//! picks the tool (draw, paint, delete, mute, select, slice), the channel being edited, the scale to
//! highlight (and to snap to), whether the other channels' notes show through as ghosts (and can
//! be grabbed), the chord or scale run the draw tool stamps, the view and the note tools. With the
//! draw tool, click to add a note, drag to move, drag the right edge to resize; double-click or
//! Alt+click a note for its properties. Right-click opens the note tools; drag on the ruler selects
//! a stretch of time for them. The lane at the bottom edits velocity, pan or fine pitch, as the key
//! in its corner under the keyboard picks.
=======
//! The piano roll for the selected channel in the selected pattern. The strip along the top picks
//! the tool (draw, paint, delete, mute, select, slice), whether the notes drawn are slide or
//! portamento notes, the channel being edited, the scale to
//! highlight (and to snap to), whether the other channels' notes show through as ghosts (and can
//! be grabbed), the chord or scale run the draw tool stamps, the view and the note tools. With the
//! draw tool, click to add a note, drag to move, drag the right edge to resize; double-click or
//! Alt+click a note for its properties. Right-click deletes a note, or opens the note tools on empty space;
//! drag on the ruler selects a stretch of time for them. The lane at the bottom edits velocity,
//! pan or fine pitch. Muted notes are hollow, slide notes carry a ramp, portamento notes a tab
//! in the corner they start at.
>>>>>>> 0af1bfcd1e28567f1970bfdafb92eea58a83d032
//!
//! What is switched on here beyond the tool in hand is `Session::view.piano` (so `inspect` shows
//! it); the tools that take numbers open the dialog in [`crate::pianotools`].

use std::ops::RangeInclusive;
use std::sync::Arc;

// PLAN: the roll and its gutter are craft-audio's `ui` feature: `crates/ui-egui/Cargo.toml` asks `craft` for `audio` beside `ui` (owner shell-w4, the P3 line there).
use craft::audio::ui::piano_keys::PianoKeys;
use craft::audio::ui::piano_roll::{EditKeys, NoteEdit, NoteLevels, NoteTool, PianoNote, PianoRoll, PianoRollOutput};
use craft::behavior::geometry::SnapSuspend;
use craft::behavior::{EditEvent, EditEvents, SelectionChange};
use craft::keymap::Mods;
use craft::time::{Tick, TimeRange};
use craft::timeline::ui::{RangeGrab, RulerSpan, TimeAxis, TimeKeys, TimeMark, TimeMarkLook, TimelineRuler, TimelineView, time_axis};
use craft::timeline::{FollowMode, SnapTargets, TimeDivisions, TimeView, snap_floor};
use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::{Button, ToggleButton};
use craft::ui::choice::Segmented;
use craft::ui::contract::{
    Bind, CommandSet, Commands as _, DropMark, DropOperation, DropTarget, DropZone, Entry, Props as _, Show as _, ShowContainer as _, Sizing, Trigger,
};
use craft::ui::display::Text;
use craft::ui::layout_components::Stack;
use craft::ui::menu::{Menu, MenuRow, menu_rows};
use craft::ui::pickers::Select;
use craft::ui::runtime::access::{Politeness, announce};
use craft::ui::runtime::commands::{CommandState, EditCommands};
use craft::ui::runtime::drag;
use craft::ui::runtime::env::Env;
use egui::{Pos2, Rect, Ui, pos2};
use loopcraft_engine::Held;
use loopcraft_engine::pianoroll::{CHORDS, KEY_HEIGHTS, SCALES, STAMP_RUN, in_scale, nearest_in_scale};
use loopcraft_engine::views::Tool;
use loopcraft_project::{MAX_TICK, Note, Project, STEP};
use serde_json::{Value, json};

use crate::grid::{self, MusicGrid};
use crate::pianotools::{self, PROPS, PROPS_MANY};
use crate::{DragPayload, LoopcraftApp, gesture, glyphs, readout};

pub(crate) const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
/// How far a press of the View menu's key-height entries goes.
const KEY_ZOOM: f32 = 1.25;

/// Each tool with its automation name and hint.
const TOOLS: [(Tool, &str, &str); 6] = [
    (Tool::Draw, "draw", "Draw: click to add a note (or the stamp), drag to move it or its right edge to resize"),
    (Tool::Paint, "paint", "Paint: drag to lay down a run of notes on the snap grid"),
    (Tool::Delete, "delete", "Delete: click or drag over notes to remove them"),
    (Tool::Mute, "mute", "Mute: click a note to silence it or bring it back"),
    (Tool::Select, "select", "Select: drag a box around notes, click one to pick it"),
    (Tool::Slice, "slice", "Slice: click a note to cut it in two"),
];

/// Semitone moves of the selection: the command that carries the shortcut, the semitones, the
/// automation name and the menu label.
const TRANSPOSE: [(PianoCommand, i32, &str, &str); 4] = [
    (PianoCommand::OctaveUp, 12, "octaveUp", "Octave up"),
    (PianoCommand::OctaveDown, -12, "octaveDown", "Octave down"),
    (PianoCommand::SemitoneUp, 1, "semitoneUp", "Semitone up"),
    (PianoCommand::SemitoneDown, -1, "semitoneDown", "Semitone down"),
];

/// Moves of the selection in time: the command that carries the shortcut, the direction, and
/// whether it goes a bar (Ctrl) rather than a grid step (Shift).
const NUDGES: [(PianoCommand, i64, bool); 4] =
    [(PianoCommand::StepLeft, -1, false), (PianoCommand::StepRight, 1, false), (PianoCommand::BarLeft, -1, true), (PianoCommand::BarRight, 1, true)];

/// The piano roll's own chords, taken in its command scope while focus is in the roll: the
/// nudges and transposes of [`NUDGES`] and [`TRANSPOSE`], and the note tools' shortcuts. Ctrl is the
/// platform's command key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, CommandSet)]
#[command(prefix = "pianoRoll", scope = "pianoRoll")]
enum PianoCommand {
    #[command(label = "Octave up", default = "Cmd+Up")]
    OctaveUp,
    #[command(label = "Octave down", default = "Cmd+Down")]
    OctaveDown,
    #[command(label = "Semitone up", default = "Shift+Up")]
    SemitoneUp,
    #[command(label = "Semitone down", default = "Shift+Down")]
    SemitoneDown,
    #[command(label = "Earlier by a grid step", default = "Shift+Left")]
    StepLeft,
    #[command(label = "Later by a grid step", default = "Shift+Right")]
    StepRight,
    #[command(label = "Earlier by a bar", default = "Cmd+Left")]
    BarLeft,
    #[command(label = "Later by a bar", default = "Cmd+Right")]
    BarRight,
    #[command(label = "Invert selection", default = "Cmd+I")]
    Invert,
    #[command(label = "Quantize", default = "Cmd+Q")]
    Quantize,
    #[command(label = "Legato", default = "Cmd+L")]
    Legato,
    #[command(label = "Chop", default = "Cmd+U")]
    Chop,
    #[command(label = "Randomize…", default = "Alt+R")]
    Randomize,
    #[command(label = "Claw…", default = "Alt+W")]
    Claw,
    #[command(label = "Flam…", default = "Alt+F")]
    Flam,
}

impl PianoCommand {
    const ALL: [PianoCommand; 15] = [
        PianoCommand::OctaveUp,
        PianoCommand::OctaveDown,
        PianoCommand::SemitoneUp,
        PianoCommand::SemitoneDown,
        PianoCommand::StepLeft,
        PianoCommand::StepRight,
        PianoCommand::BarLeft,
        PianoCommand::BarRight,
        PianoCommand::Invert,
        PianoCommand::Quantize,
        PianoCommand::Legato,
        PianoCommand::Chop,
        PianoCommand::Randomize,
        PianoCommand::Claw,
        PianoCommand::Flam,
    ];

    /// What the chord picks: a Shift nudge goes `step`, a Ctrl nudge a `bar`, and the quick tools
    /// work on `grid`.
    fn pick(self, step: u32, bar: u32, grid: u32) -> Pick {
        if let Some((_, semitones, ..)) = TRANSPOSE.iter().find(|row| row.0 == self) {
            return Pick::Run("note.transpose", json!({"semitones": semitones}));
        }
        if let Some((_, sign, by_bar)) = NUDGES.iter().find(|row| row.0 == self) {
            let by = i64::from(if *by_bar { bar } else { step });
            return Pick::Run("note.edit", json!({"dstart": sign * by}));
        }
        match self {
            PianoCommand::Quantize => Pick::Run("note.quantize", json!({"grid": grid})),
            PianoCommand::Legato => Pick::Run("note.legato", json!({})),
            PianoCommand::Chop => Pick::Run("note.chop", json!({"grid": grid})),
            PianoCommand::Randomize => Pick::Dialog("randomize"),
            PianoCommand::Claw => Pick::Dialog("claw"),
            PianoCommand::Flam => Pick::Dialog("flam"),
            _ => Pick::Invert,
        }
    }
}

/// The grid's commands from the keyboard, each the engine's command of the same id
/// ([`loopcraft_engine::gridkeys`]) run at the roll's cursor: on the selection when there is one,
/// else on the notes that sound under the cursor. Taken in the roll's command scope, so their keys
/// work only there, and rebound like every command (the preferences keep a binding under the
/// engine's id). The moves with Ctrl go a bar or an octave.
#[derive(Clone, Copy, Debug, PartialEq, Eq, CommandSet)]
#[command(prefix = "pianoRoll", scope = "pianoRoll")]
enum GridCommand {
    #[command(id = "pianoRoll.addNote", label = "Add note at cursor", default = "Insert")]
    AddNote,
    #[command(id = "pianoRoll.selectNote", label = "Select note at cursor", default = "Enter")]
    SelectNote,
    #[command(id = "pianoRoll.moveLeft", label = "Move notes left", default = "Alt+Left")]
    MoveLeft,
    #[command(id = "pianoRoll.moveRight", label = "Move notes right", default = "Alt+Right")]
    MoveRight,
    #[command(id = "pianoRoll.moveUp", label = "Move notes up", default = "Alt+Up")]
    MoveUp,
    #[command(id = "pianoRoll.moveDown", label = "Move notes down", default = "Alt+Down")]
    MoveDown,
    #[command(label = "Move notes left a bar", default = "Cmd+Alt+Left")]
    MoveLeftBar,
    #[command(label = "Move notes right a bar", default = "Cmd+Alt+Right")]
    MoveRightBar,
    #[command(label = "Move notes up an octave", default = "Cmd+Alt+Up")]
    MoveUpOctave,
    #[command(label = "Move notes down an octave", default = "Cmd+Alt+Down")]
    MoveDownOctave,
    #[command(id = "pianoRoll.lengthen", label = "Lengthen notes", default = "=", default = "+")]
    Lengthen,
    #[command(id = "pianoRoll.shorten", label = "Shorten notes", default = "-")]
    Shorten,
    #[command(id = "pianoRoll.deleteNotes", label = "Delete notes at cursor", default = "Delete", default = "Backspace")]
    DeleteNotes,
}

impl GridCommand {
    const ALL: [GridCommand; 13] = [
        GridCommand::AddNote,
        GridCommand::SelectNote,
        GridCommand::MoveLeft,
        GridCommand::MoveRight,
        GridCommand::MoveUp,
        GridCommand::MoveDown,
        GridCommand::MoveLeftBar,
        GridCommand::MoveRightBar,
        GridCommand::MoveUpOctave,
        GridCommand::MoveDownOctave,
        GridCommand::Lengthen,
        GridCommand::Shorten,
        GridCommand::DeleteNotes,
    ];

    /// The engine command it runs, and what it is given beside the cursor and the selection: the
    /// grid a move or a stretch goes by (`step` or a `bar`), the semitones a move goes, and for
    /// a note written the length new notes get (`len`).
    fn engine(self, step: u32, bar: u32, len: u32) -> (&'static str, Value) {
        match self {
            GridCommand::AddNote => ("pianoRoll.addNote", json!({"len": len})),
            GridCommand::SelectNote => ("pianoRoll.selectNote", json!({"len": len})),
            GridCommand::MoveLeft => ("pianoRoll.moveLeft", json!({"grid": step})),
            GridCommand::MoveRight => ("pianoRoll.moveRight", json!({"grid": step})),
            GridCommand::MoveUp => ("pianoRoll.moveUp", json!({"semitones": 1})),
            GridCommand::MoveDown => ("pianoRoll.moveDown", json!({"semitones": 1})),
            GridCommand::MoveLeftBar => ("pianoRoll.moveLeft", json!({"grid": bar})),
            GridCommand::MoveRightBar => ("pianoRoll.moveRight", json!({"grid": bar})),
            GridCommand::MoveUpOctave => ("pianoRoll.moveUp", json!({"semitones": 12})),
            GridCommand::MoveDownOctave => ("pianoRoll.moveDown", json!({"semitones": 12})),
            GridCommand::Lengthen => ("pianoRoll.lengthen", json!({"grid": step})),
            GridCommand::Shorten => ("pianoRoll.shorten", json!({"grid": step})),
            GridCommand::DeleteNotes => ("pianoRoll.deleteNotes", json!({})),
        }
    }
}

/// Runs the grid command `command` at the roll's cursor in `pattern` for `channel`, brings the
/// selection and the cursor in line with what it did, and says that: "Note added", "2 notes
/// moved", "Cannot move further". A note written is the selection, so the keys after it act on it
/// alone; a move takes the cursor along with the notes.
fn grid_command(app: &mut LoopcraftApp, ctx: &egui::Context, command: GridCommand, (channel, pattern): (usize, usize), (step, bar): (u32, u32)) {
    let (tick, key) = (ticks(app.piano.cursor.0), app.piano.cursor.1);
    let (id, mut params) = command.engine(step, bar, app.piano.note_len);
    (params["channel"], params["pattern"], params["start"], params["key"]) = (json!(channel), json!(pattern), json!(tick), json!(key));
    let writes = matches!(command, GridCommand::AddNote | GridCommand::SelectNote);
    if !writes && !app.piano.selected.is_empty() {
        params["indexes"] = json!(app.piano.selected);
    }
    let Some(out) = app.exec(id, params) else { return };
    let picked = indexes_of(&out);
    let count = |n: usize| if n == 1 { "1 note".to_string() } else { format!("{n} notes") };
    let lengthen = command == GridCommand::Lengthen;
    let said = match command {
        _ if writes => {
            app.piano.selected = picked.clone();
            if out["added"] == true { "Note added".to_string() } else { format!("{} selected", count(picked.len())) }
        }
        GridCommand::DeleteNotes => {
            app.piano.selected.clear();
            match out["removed"].as_u64().unwrap_or(0) as usize {
                0 => "No note here".to_string(),
                n => format!("{} deleted", count(n)),
            }
        }
        // With no note to stretch, the notes drawn next are.
        GridCommand::Lengthen | GridCommand::Shorten if picked.is_empty() => {
            let by = if lengthen { i64::from(step) } else { -i64::from(step) };
            app.piano.note_len = (i64::from(app.piano.note_len) + by).clamp(i64::from(step), i64::from(MAX_TICK)) as u32;
            format!("New notes {} long", readout::length(app.piano.note_len, bar))
        }
        // Told by what changed: at the shortest, or at the end of the grid, nothing did.
        GridCommand::Lengthen | GridCommand::Shorten => match (out["changed"].as_u64().unwrap_or(0) as usize, out["lens"].as_array().map(Vec::as_slice)) {
            (0, _) => format!("Cannot {} further", if lengthen { "lengthen" } else { "shorten" }),
            (_, Some([len])) => format!("Note {} long", readout::length(len.as_u64().unwrap_or(0) as u32, bar)),
            (changed, _) => format!("{} {}", count(changed), if lengthen { "lengthened" } else { "shortened" }),
        },
        _ if picked.is_empty() => "No note here".to_string(),
        _ if out["moved"] != true => "Cannot move further".to_string(),
        _ => {
            let (dtick, dkey) = (out["dstart"].as_i64().unwrap_or(0), out["dkey"].as_i64().unwrap_or(0));
            let to = (i64::from(tick) + dtick).clamp(0, i64::from(MAX_TICK)) as u32;
            app.piano.cursor = (at(to), (i64::from(key) + dkey).clamp(0, 127) as u8);
            format!("{} moved", count(picked.len()))
        }
    };
    // The selection names the notes as this command left them.
    app.piano.held.keep(&app.session.project);
    announce(ctx, said, Politeness::Polite);
}

/// What the lane under the grid edits.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Lane {
    #[default]
    Velocity,
    Pan,
    Fine,
    Cutoff,
    Resonance,
}

impl Lane {
    const ALL: [Lane; 5] = [Lane::Velocity, Lane::Pan, Lane::Fine, Lane::Cutoff, Lane::Resonance];

    /// The label and the automation name, which is also the level's name in the note tools.
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Lane::Velocity => ("Velocity", "velocity"),
            Lane::Pan => ("Pan", "pan"),
            Lane::Fine => ("Fine pitch", "fine"),
            Lane::Cutoff => ("Filter cutoff", "cutoff"),
            Lane::Resonance => ("Resonance", "resonance"),
        }
    }

    /// Pan, pitch and the filter rest in the middle of the lane.
    fn bipolar(self) -> bool {
        self != Lane::Velocity
    }

    /// The note's value as a height in the lane, 0..1.
    fn frac(self, n: &Note) -> f32 {
        match self {
            Lane::Velocity => n.vel,
            Lane::Pan => (n.pan + 1.0) / 2.0,
            Lane::Fine => (n.fine + 100.0) / 200.0,
            Lane::Cutoff => (n.cutoff + 1.0) / 2.0,
            Lane::Resonance => (n.resonance + 1.0) / 2.0,
        }
    }

    /// The command that gives note `index` the value at height `frac`.
    fn set(self, index: usize, frac: f32) -> (&'static str, Value) {
        match self {
            Lane::Velocity => ("note.set", json!({"index": index, "vel": frac})),
            Lane::Pan => ("note.set", json!({"index": index, "pan": frac * 2.0 - 1.0})),
            Lane::Fine => ("note.fine", json!({"indexes": [index], "cents": (frac * 200.0 - 100.0).round()})),
            Lane::Cutoff => ("note.set", json!({"index": index, "cutoff": frac * 2.0 - 1.0})),
            Lane::Resonance => ("note.set", json!({"index": index, "resonance": frac * 2.0 - 1.0})),
        }
    }
}

/// What was picked from the note tools, by menu or by key.
#[derive(Clone)]
enum Pick {
    /// A command to run on the notes the tools act on.
    Run(&'static str, Value),
    /// A tool of [`pianotools::TOOLS`] whose dialog to open.
    Dialog(&'static str),
    Props,
    SelectAll,
    Invert,
    /// Delete with focus in the roll's scope but not on the roll, which erases on its own.
    Erase,
    /// What the lane edits.
    Lane(Lane),
}

/// What was picked from the View menu.
#[derive(Clone, Copy)]
enum ViewPick {
    /// The pattern (`true`) or the notes the tools act on, across the grid.
    Zoom(bool),
    /// Key rows this many times as tall.
    Keys(f32),
    Shade,
    ClearRange,
}

pub(crate) struct View {
    /// The time axis the roll sits on: its zoom and scroll.
    pub view: TimeView,
    /// The key in the top row.
    pub top_key: f32,
    /// Length given to new notes: the last length drawn or resized to.
    pub note_len: u32,
    /// The note sounding while the pointer is held (channel, key).
    previewing: Option<(usize, u8)>,
    /// Selected note indexes, valid for `selected_in` (channel, pattern).
    pub selected: Vec<usize>,
    selected_in: (usize, usize),
    /// The project the selection was made or kept in: see [`Held`].
    pub held: Held,
    pub lane: Lane,
    /// The keyboard's cursor on the grid: a tick and a key.
    pub cursor: (Tick, u8),
    /// Where a selection made with Shift and the arrows began: the roll's `cursor_anchor`, held
    /// here from one key press to the next.
    anchor: Option<(Tick, u8)>,
    /// What the View menu asked to show; `show` takes it once and hands it to the view and the
    /// roll, which alone know the grid's width and its rows.
    fit: Option<Fit>,
}

/// A View menu request to bring a stretch of the pattern into view.
struct Fit {
    /// The span to show across the grid.
    span: TimeRange,
    /// The keys to bring into the rows, when the request is for notes.
    keys: Option<RangeInclusive<u8>>,
}

impl Default for View {
    fn default() -> Self {
        View {
            view: TimeView::default(),
            top_key: 84.0,
            note_len: STEP * 2,
            previewing: None,
            selected: Vec::new(),
            selected_in: (0, 0),
            held: Held::default(),
            lane: Lane::default(),
            cursor: (Tick(0), loopcraft_project::ROOT_KEY),
            anchor: None,
            fit: None,
        }
    }
}

impl View {
    /// The first tick the grid shows.
    #[cfg(test)]
    pub fn scroll(&self) -> f32 {
        grid::app_tick(self.view.start)
    }

    /// Points a tick.
    #[cfg(test)]
    pub fn px_per_tick(&self) -> f32 {
        (self.view.points_per_second * grid::tick(1.0).seconds()) as f32
    }

    /// The selection when note `i` is part of it, that note alone otherwise.
    fn group(&self, i: usize) -> Vec<usize> {
        if self.selected.contains(&i) { self.selected.clone() } else { vec![i] }
    }

    /// Selects `notes` of `project`, the project as a command run from outside the roll (a
    /// shortcut, a tool's dialog) left it and reported them in.
    pub(crate) fn select(&mut self, notes: Vec<usize>, project: &std::sync::Arc<Project>) {
        self.selected = notes;
        self.held.keep(project);
    }
}

/// The framework time of tick `t`.
fn at(t: u32) -> Tick {
    grid::tick(t as f32)
}

/// The tick of framework time `t`, held to the ticks a note can have.
fn ticks(t: Tick) -> u32 {
    grid::app_tick(t).round().clamp(0.0, MAX_TICK as f32) as u32
}

<<<<<<< HEAD
/// A framework span of time in ticks, either way.
fn delta(t: Tick) -> i64 {
    grid::app_tick(t).round() as i64
=======
/// Runs the grid command `command` at the cursor (on the selection, when there is one), and brings
/// the selection, the cursor and what is told in line with what it did. `far`: a move by a bar or
/// an octave.
fn grid_command(app: &mut LoopcraftApp, command: &str, far: bool, (channel, pattern): (usize, usize), (step, bar): (u32, u32)) {
    let (tick, pitch) = app.piano.cursor;
    // A Shift range that a command acts on is done: the next Shift move starts one where the cursor is.
    if app.piano.anchor.take().is_some() {
        app.piano.passing = Some(app.piano.selected.clone());
    }
    let mut params = json!({"channel": channel, "pattern": pattern, "start": tick, "key": pitch});
    let writes = matches!(command, "pianoRoll.addNote" | "pianoRoll.selectNote");
    if !writes && !app.piano.selected.is_empty() {
        params["indexes"] = json!(app.piano.selected);
    }
    match command {
        _ if writes => {
            // A note written is of the kind the draw mode says.
            let draw = &app.session.view.piano;
            (params["len"], params["slide"], params["porta"]) = (json!(app.piano.note_len), json!(draw.slide), json!(draw.porta));
        }
        "pianoRoll.moveUp" | "pianoRoll.moveDown" => params["semitones"] = json!(if far { 12 } else { 1 }),
        "pianoRoll.moveLeft" | "pianoRoll.moveRight" => params["grid"] = json!(if far { bar } else { step }),
        _ => params["grid"] = json!(step),
    }
    let Some(out) = app.exec(command, params) else { return };
    let picked = indexes_of(&out);
    let count = |n: usize| if n == 1 { "1 note".to_string() } else { format!("{n} notes") };
    let lengthen = command == "pianoRoll.lengthen";
    let said = match command {
        _ if writes => {
            // A note just written is the selection, so the keys after it act on it alone, even where it
            // overlaps another; a plain arrow lets it go. (What Enter selects stays.)
            let added = out["added"] == true;
            app.piano.selected = picked.clone();
            app.piano.passing = added.then(|| picked.clone());
            if added { "Note added".to_string() } else { format!("{} selected", count(picked.len())) }
        }
        "pianoRoll.deleteNotes" => {
            app.piano.selected.clear();
            match out["removed"].as_u64().unwrap_or(0) as usize {
                0 => "No note here".to_string(),
                n => format!("{} deleted", count(n)),
            }
        }
        // With no note to stretch, the notes drawn next are.
        "pianoRoll.lengthen" | "pianoRoll.shorten" if picked.is_empty() => {
            let longer = if lengthen { i64::from(step) } else { -i64::from(step) };
            app.piano.note_len = (i64::from(app.piano.note_len) + longer).clamp(i64::from(step), i64::from(MAX_TICK)) as u32;
            format!("New notes {} long", focus::length(app.piano.note_len, bar))
        }
        // Told by what changed: at the shortest, or at the end of the grid, nothing did.
        "pianoRoll.lengthen" | "pianoRoll.shorten" => match (out["changed"].as_u64().unwrap_or(0) as usize, out["lens"].as_array().map(Vec::as_slice)) {
            (0, _) => format!("Cannot {} further", if lengthen { "lengthen" } else { "shorten" }),
            (_, Some([len])) => format!("Note {} long", focus::length(len.as_u64().unwrap_or(0) as u32, bar)),
            (changed, _) => format!("{} {}", count(changed), if lengthen { "lengthened" } else { "shortened" }),
        },
        _ if picked.is_empty() => "No note here".to_string(),
        _ if out["moved"] != true => "Cannot move further".to_string(),
        _ => {
            // The cursor goes along with the notes it moved.
            let (dtick, dkey) = (out["dstart"].as_i64().unwrap_or(0), out["dkey"].as_i64().unwrap_or(0));
            app.piano.cursor = ((i64::from(tick) + dtick).clamp(0, i64::from(MAX_TICK)) as u32, (i64::from(pitch) + dkey).clamp(0, 127) as u8);
            format!("{} moved", count(picked.len()))
        }
    };
    app.piano.said = Some((said, app.said_of()));
}

/// What the grid's cursor is told as (its accessible value): what the last key did, where the
/// cursor stands, the note under it and how many are selected. "Note added. C5, bar 1 beat 1, on a
/// note 2 steps long".
fn cursor_value(app: &LoopcraftApp, (tick, pitch): (u32, u8), beat: u32, bar: u32) -> String {
    let session = &app.session;
    let id = session.project.channels.get(session.channel).map(|ch| ch.id);
    let notes = session.project.patterns.get(session.pattern).zip(id).and_then(|(pattern, id)| pattern.notes.get(&id)).map_or(&[][..], Vec::as_slice);
    let holds = app.piano.said.as_ref().filter(|(_, then)| *then == app.said_of());
    let mut value = holds.map_or(String::new(), |(said, _)| format!("{said}. "));
    value += &format!("{}, {}", key_name(pitch), focus::beat_place(tick, beat, bar));
    // (The note the keys act on there, where notes overlap.)
    if let Some(n) = gridkeys::top(notes, (tick, pitch)).and_then(|i| notes.get(i)) {
        value += &format!(", on a note {} long", focus::length(n.len, bar));
    }
    if !app.piano.selected.is_empty() {
        value += &format!(", {} selected", app.piano.selected.len());
    }
    value
}

fn is_black(key: i32) -> bool {
    matches!(key.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
>>>>>>> 0af1bfcd1e28567f1970bfdafb92eea58a83d032
}

pub fn key_name(key: u8) -> String {
    format!("{}{}", NOTE_NAMES[usize::from(key % 12)], key / 12)
}

/// A command name as a label: `harmonic-minor` → `Harmonic minor`.
pub(crate) fn title(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars.map(|c| if c == '-' { ' ' } else { c })).collect()).unwrap_or_default()
}

/// The note indexes a command answered with.
pub(crate) fn indexes_of(result: &Value) -> Vec<usize> {
    result["indexes"].as_array().into_iter().flatten().filter_map(Value::as_u64).map(|i| i as usize).collect()
}

/// The notes that start in `from..to`, by index.
fn in_range(notes: &[Note], (from, to): (u32, u32)) -> Vec<usize> {
    notes.iter().enumerate().filter(|(_, n)| (from..to).contains(&n.start)).map(|(i, _)| i).collect()
}

/// The notes of `channel` (by id) in `pattern`. The selection names notes by their place: it
/// holds while these are as the roll left them, and goes when something else (an undo, a command
/// from elsewhere) has changed them.
fn shown(project: &Project, pattern: usize, channel: u32) -> Option<&Vec<Note>> {
    project.patterns.get(pattern)?.notes.get(&channel)
}

/// The grid the note tools work on: the snap grid, or steps when snap is off.
fn tool_grid(app: &LoopcraftApp, project: &Project) -> u32 {
    match app.snap_grid(STEP, project.bar_ticks()) {
        1 => STEP,
        grid => grid,
    }
}

<<<<<<< HEAD
/// The roll's tool for the app's.
fn note_tool(tool: Tool) -> NoteTool {
    match tool {
        Tool::Draw => NoteTool::Draw,
        Tool::Paint => NoteTool::Paint,
        Tool::Delete => NoteTool::Delete,
        Tool::Mute => NoteTool::Mute,
        Tool::Slice => NoteTool::Slice,
        Tool::Select => NoteTool::Select,
    }
=======
/// A note that is not there yet (a stamp under the pointer, a resize being dragged): see-through.
fn preview(g: &egui::Painter, r: Rect, color: Color32) {
    g.rect_filled(r, 3.0, color.gamma_multiply(0.25));
    g.rect_stroke(r, 3.0, line(color.gamma_multiply(0.8)), egui::StrokeKind::Inside);
}

/// Where a click (forwards) or right-click (back) takes position `at` of `len` choices.
fn cycled(resp: &Response, at: usize, len: usize) -> Option<usize> {
    let step = if resp.clicked() {
        1
    } else if resp.secondary_clicked() {
        len.saturating_sub(1)
    } else {
        return None;
    };
    Some((at + step) % len.max(1))
}

/// A [`caption_key`] that turns something on and off: to a screen reader, a button pressed or not.
fn switch_key(app: &mut LoopcraftApp, ui: &Ui, p: &egui::Painter, id: &str, rect: Rect, caption: &str, on: bool, hint: &str) -> Response {
    let resp = caption_key(app, ui, p, id, rect, caption, on, hint);
    widgets::access(app, ui, resp.id, |node| node.set_toggled(on.into()));
    resp
}

/// A key of the tool strip with a caption, lit while `on`.
fn caption_key(app: &mut LoopcraftApp, ui: &Ui, p: &egui::Painter, id: &str, rect: Rect, caption: &str, on: bool, hint: &str) -> Response {
    let resp = widgets::strip_button(app, ui, p, id, rect, None, on, hint);
    p.text(rect.center(), Align2::CENTER_CENTER, caption, font(11.0), if on { t::TEXT_DARK() } else { t::TEXT() });
    resp
>>>>>>> 0af1bfcd1e28567f1970bfdafb92eea58a83d032
}

/// The menu entry that opens the dialog of the tool `id`; `keys` names its shortcut, if it has one.
fn dialog_item(id: &str, keys: &'static str) -> Option<MenuRow<Pick>> {
    let tool = pianotools::tool(id)?;
    let entry = Entry::new(Pick::Dialog(tool.id), format!("{}…", tool.label)).key(format!("dialog.{id}"));
    Some(if keys.is_empty() { MenuRow::Entry(entry) } else { MenuRow::Shortcut(entry, keys.into()) })
}

/// A plain entry of the note tools, keyed `id` under the menu's key.
fn item(pick: Pick, id: &str, label: &'static str) -> MenuRow<Pick> {
    MenuRow::Entry(Entry::new(pick, label).key(id.to_owned()))
}

/// An entry of the note tools that shows its shortcut.
fn keyed(pick: Pick, id: &str, label: &'static str, keys: &'static str) -> MenuRow<Pick> {
    MenuRow::Shortcut(Entry::new(pick, label).key(id.to_owned()), keys.into())
}

/// The note tools: what a right-click on the roll and the strip's Tools key open, as rows of the
/// menu they show in. The quick ones work on `grid`; `scale` is the highlighted scale, as its root
/// and name.
fn tools_menu(ui: &mut Ui, grid: u32, scale: Option<(u8, &str)>) -> Option<Pick> {
    let on_grid = json!({"grid": grid});
    let quick = [
        keyed(Pick::Run("note.quantize", on_grid.clone()), "quantize", "Quantize", "Ctrl+Q"),
        keyed(Pick::Run("note.legato", json!({})), "legato", "Legato", "Ctrl+L"),
        keyed(Pick::Run("note.chop", on_grid), "chop", "Chop", "Ctrl+U"),
        item(Pick::Run("note.glue", json!({})), "glue", "Glue"),
    ];
    let mut pick = menu_rows(ui, &quick);
    let chords: Vec<MenuRow<Pick>> = CHORDS
        .iter()
        .map(|(kind, _)| MenuRow::Entry(Entry::new(Pick::Run("note.chord", json!({"kind": kind})), title(kind)).key(format!("chord.{kind}"))))
        .collect();
    let flips = [("time", "In time"), ("pitch", "In pitch")]
        .map(|(axis, label)| MenuRow::Entry(Entry::new(Pick::Run("note.flip", json!({"axis": axis})), label).key(format!("flip.{axis}"))));
    for (label, key, rows) in [("Chord", "piano.menu.chord", &chords[..]), ("Flip", "piano.menu.flip", &flips[..])] {
        Menu::submenu_row_keyed(ui, label, key, true, None, |ui, _| {
            if let Some(picked) = menu_rows(ui, rows) {
                pick = Some(picked);
            }
        });
    }
    let limit = match scale {
        Some((root, kind)) => {
            let label = format!("Limit to {} {}", NOTE_NAMES.get(usize::from(root)).copied().unwrap_or_default(), title(kind).to_lowercase());
            MenuRow::Entry(Entry::new(Pick::Run("note.limit", json!({"key": root, "scale": kind})), label).key("scale"))
        }
<<<<<<< HEAD
        None => MenuRow::Entry(Entry::new(Pick::Run("note.limit", Value::Null), "Limit to scale (pick a scale above)").key("scale").enabled(false)),
    };
    let mut rows = vec![limit, MenuRow::Entry(Entry::separator())];
    rows.extend(
        [
            ("quantize", ""),
            ("staccato", ""),
            ("arpeggiate", ""),
            ("strum", ""),
            ("chop", ""),
            ("claw", "Alt+W"),
            ("flam", "Alt+F"),
            ("thin", ""),
            ("randomize", "Alt+R"),
            ("humanize", ""),
            ("scaleLevels", ""),
            ("lfo", ""),
        ]
        .into_iter()
        .filter_map(|(id, keys)| dialog_item(id, keys)),
    );
    rows.push(MenuRow::Entry(Entry::separator()));
    rows.extend(
        [("mute", "Mute or unmute", "note.mute"), ("slide", "Slide on or off", "note.slide")]
            .map(|(id, label, command)| item(Pick::Run(command, json!({})), id, label)),
    );
    pick = menu_rows(ui, &rows).or(pick);
    let mut moves: Vec<MenuRow<Pick>> = TRANSPOSE
        .iter()
        .map(|(_, semitones, id, label)| item(Pick::Run("note.transpose", json!({"semitones": semitones})), &format!("transpose.{id}"), label))
        .collect();
    moves.extend(dialog_item("transpose", ""));
    Menu::submenu_row_keyed(ui, "Transpose", "piano.menu.transpose", true, None, |ui, _| {
        if let Some(picked) = menu_rows(ui, &moves) {
=======
        None => drop(ui.add_enabled_ui(false, |ui| widgets::menu_row(ui, widgets::MenuRow::new("Limit to scale (pick a scale above)"), Sense::hover()))),
    }
    ui.separator();
    for (id, keys) in [
        ("quantize", ""),
        ("staccato", ""),
        ("arpeggiate", ""),
        ("strum", ""),
        ("chop", ""),
        ("claw", " (Alt+W)"),
        ("flam", " (Alt+F)"),
        ("thin", ""),
        ("randomize", " (Alt+R)"),
        ("humanize", ""),
        ("scaleLevels", ""),
        ("lfo", ""),
    ] {
        pick = dialog_item(&mut item, ui, id, keys).or(pick);
    }
    ui.separator();
    for (id, label, command) in
        [("mute", "Mute or unmute", "note.mute"), ("slide", "Slide on or off", "note.slide"), ("porta", "Portamento on or off", "note.porta")]
    {
        if item(ui, id, label) {
            pick = Some(Pick::Run(command, json!({})));
        }
    }
    let entry = widgets::sub_menu(ui, "Transpose", |ui| {
        for (.., semitones, id, label) in TRANSPOSE {
            if item(ui, &format!("transpose.{id}"), label) {
                pick = Some(Pick::Run("note.transpose", json!({"semitones": semitones})));
            }
        }
        pick = dialog_item(&mut item, ui, "transpose", "").or(pick.take());
    });
    subs.push(("piano.menu.transpose", "Transpose", entry));
    for id in ["length", "fine"] {
        pick = dialog_item(&mut item, ui, id, "").or(pick);
    }
    if item(ui, "props", "Properties… (Alt+click a note)") {
        pick = Some(Pick::Props);
    }
    ui.separator();
    for (id, label, picked) in [("selectAll", "Select all (Ctrl+A)", Pick::SelectAll), ("invertSelection", "Invert selection (Ctrl+I)", Pick::Invert)] {
        if item(ui, id, label) {
>>>>>>> 0af1bfcd1e28567f1970bfdafb92eea58a83d032
            pick = Some(picked);
        }
    });
    let mut rest: Vec<MenuRow<Pick>> = ["length", "fine"].into_iter().filter_map(|id| dialog_item(id, "")).collect();
    rest.extend([
        keyed(Pick::Props, "props", "Properties…", "Alt+click a note"),
        MenuRow::Entry(Entry::separator()),
        keyed(Pick::SelectAll, "selectAll", "Select all", "Ctrl+A"),
        keyed(Pick::Invert, "invertSelection", "Invert selection", "Ctrl+I"),
    ]);
    menu_rows(ui, &rest).or(pick)
}

/// Opens the properties of the selection: one note's own values to set, or the amounts to change
/// several notes (every note, when none is selected) by.
fn open_props(app: &mut LoopcraftApp, notes: &[Note]) {
    let one = match *app.piano.selected {
        [i] => notes.get(i),
        _ => None,
    };
    match one {
        Some(n) => {
            let own = json!({"velocity": n.vel, "pan": n.pan, "fine": n.fine, "cutoff": n.cutoff, "resonance": n.resonance, "start": n.start, "len": n.len, "muted": n.muted, "slide": n.slide, "porta": n.porta});
            pianotools::open(app, PROPS, &own);
        }
        None => pianotools::open(app, PROPS_MANY, &Value::Null),
    }
}

/// Runs what was picked from the note tools, by menu or by key, on the selected channel's notes.
fn run(app: &mut LoopcraftApp, pick: Pick) {
    let project = app.session.project.clone();
    let channel = app.session.channel;
    let Some(ch) = project.channels.get(channel) else { return };
    let notes = shown(&project, app.session.pattern, ch.id).map_or(&[][..], Vec::as_slice);
    let grid = tool_grid(app, &project);
    match pick {
        Pick::Run(command, params) => drop(app.note_tool(command, params)),
        // A dialog opens on the grid in use and on the level the lane shows, where its tool has those.
        Pick::Dialog(id) => {
            let given = json!({"grid": grid, "len": grid, "field": app.piano.lane.names().1});
            pianotools::open(app, id, &given);
        }
        Pick::Props => open_props(app, notes),
        // With a time selection, all is all of it.
        Pick::SelectAll => app.piano.selected = app.session.view.piano.range.map_or_else(|| (0..notes.len()).collect(), |range| in_range(notes, range)),
        Pick::Invert => app.piano.selected = (0..notes.len()).filter(|i| !app.piano.selected.contains(i)).collect(),
        Pick::Erase => {
            let group = std::mem::take(&mut app.piano.selected);
            if !group.is_empty() {
                app.exec("note.removeMany", json!({"channel": channel, "indexes": group}));
            }
        }
        Pick::Lane(lane) => app.piano.lane = lane,
    }
}

/// Shows the pattern, or the notes the tools act on, across the grid: the span of
/// `piano.rs`'s View menu, at least a step, and for the notes their keys, handed to the view and
/// the roll through [`View::fit`].
fn zoom(app: &mut LoopcraftApp, whole: bool) {
    let project = app.session.project.clone();
    let pattern = app.session.pattern;
    let Some(ch) = project.channels.get(app.session.channel) else { return };
    let notes = shown(&project, pattern, ch.id).map_or(&[][..], Vec::as_slice);
    // The selection is the notes the tools act on: its span in time, and in keys.
    let picked: Vec<&Note> = app.note_targets().map_or_else(|| notes.iter().collect(), |targets| targets.iter().filter_map(|i| notes.get(*i)).collect());
    let starts = picked.iter().map(|n| n.start).min();
    let ends = picked.iter().map(|n| n.start.saturating_add(n.len)).max();
    let (from, to) = match (whole, app.session.view.piano.range.filter(|_| app.piano.selected.is_empty())) {
        (true, _) => (0, project.pattern_len(pattern)),
        (false, Some(range)) => range,
        (false, None) => (starts.unwrap_or(0), ends.unwrap_or_else(|| project.pattern_len(pattern))),
    };
    let span = TimeRange::from_bounds(at(from), at(from.saturating_add(to.saturating_sub(from).max(STEP))));
    let keys = match (whole, picked.iter().map(|n| n.key).min(), picked.iter().map(|n| n.key).max()) {
        (false, Some(low), Some(high)) => Some(low..=high),
        _ => None,
    };
    app.piano.fit = Some(Fit { span, keys });
}

impl LoopcraftApp {
    /// Sounds `note` (channel, key) at `vel` (the channel's own when left out) until another, or none, is asked for.
    pub(crate) fn preview(&mut self, note: Option<(usize, u8)>, vel: Option<f32>) {
        if self.piano.previewing == note {
            return;
        }
        if let Some((channel, key)) = self.piano.previewing.take() {
            self.exec("channel.noteOff", json!({"channel": channel, "key": key}));
        }
        if let Some((channel, key)) = note {
            self.exec("channel.noteOn", json!({"channel": channel, "key": key, "vel": vel}));
            self.piano.previewing = note;
        }
    }

    /// What the note tools act on: the selection, else the notes that start in the time
    /// selection, else (`None`) every note.
    pub(crate) fn note_targets(&self) -> Option<Vec<usize>> {
        if !self.piano.selected.is_empty() {
            return Some(self.piano.selected.clone());
        }
        let (session, range) = (&self.session, self.session.view.piano.range?);
        let id = session.project.channels.get(session.channel)?.id;
        Some(in_range(session.project.patterns.get(session.pattern)?.notes.get(&id)?, range))
    }

    /// Runs a note command on [`Self::note_targets`] and keeps the selection on what it made.
    /// Returns whether the command went through.
    pub(crate) fn note_tool(&mut self, command: &str, mut params: Value) -> bool {
        let chosen = !self.piano.selected.is_empty();
        if let Some(targets) = self.note_targets() {
            params["indexes"] = json!(targets);
        }
        let Some(result) = self.exec(command, params) else { return false };
        // A command that removed notes renumbered the rest: only what it made is still known.
        if result["removed"].as_u64().unwrap_or(0) > 0 {
            self.piano.selected.clear();
        }
        if chosen {
            self.piano.selected.extend(indexes_of(&result));
        }
        // Run from the tools' dialog as well as from the roll: the selection is in line either way.
        self.piano.held.keep(&self.session.project);
        true
    }
}

/// The piano roll panel's header controls: the tools, the channel, the scale, the ghost notes, the
/// stamp, the view and the note tools, on a tool bar as the playlist's are: when the header is too
/// narrow for them the bar narrows its selects, then scrolls.
pub(crate) fn tools(app: &mut LoopcraftApp, ui: &mut Ui) {
    let project = app.session.project.clone();
    let channel = app.session.channel;
    let grid = tool_grid(app, &project);
    let set = app.session.view.piano.clone();
    let tools: Vec<Entry<Tool>> = TOOLS.iter().map(|(tool, name, hint)| Entry::new(*tool, *hint).icon(glyphs::tool_icon(*tool).id()).key(*name)).collect();
    let channels: Vec<Entry<usize>> = project.channels.iter().enumerate().map(|(i, c)| Entry::new(i, c.name.clone()).key(i.to_string())).collect();
    // PLAN: the sheet keeps `cycled` (click for the next root or scale, right-click for the one before); the root and the scale are `Select`s by decision, so it has no caller left and goes, as `caption_key` does.
    let roots: Vec<Entry<u8>> = NOTE_NAMES.iter().enumerate().map(|(i, name)| Entry::new(i as u8, *name).key(i.to_string())).collect();
    // Off comes first, then the scales in their order.
    let kinds: Vec<Entry<String>> = std::iter::once(Entry::new(String::new(), "Scale: Off").key("0"))
        .chain(SCALES.iter().enumerate().map(|(i, scale)| Entry::new(scale.0.to_owned(), title(scale.0)).key((i + 1).to_string())))
        .collect();
    let stamp_name = |kind: &str| match kind {
        "" => "Stamp: Off".to_owned(),
        STAMP_RUN => "Stamp: Scale run".to_owned(),
        chord => format!("Stamp: {}", title(chord)),
    };
    let stamps: Vec<Entry<String>> = [""]
        .into_iter()
        .chain(CHORDS.iter().map(|c| c.0))
        .chain([STAMP_RUN])
        .enumerate()
        .map(|(n, kind)| Entry::new(kind.to_owned(), stamp_name(kind)).key(n.to_string()))
        .collect();
    let views = [
        MenuRow::Entry(Entry::new(ViewPick::Zoom(true), "Zoom to pattern").key("fit")),
        MenuRow::Entry(Entry::new(ViewPick::Zoom(false), "Zoom to selection").key("selection")),
        MenuRow::Shortcut(Entry::new(ViewPick::Keys(KEY_ZOOM), "Taller keys").key("taller"), "Ctrl+Alt+scroll".into()),
        MenuRow::Entry(Entry::new(ViewPick::Keys(1.0 / KEY_ZOOM), "Shorter keys").key("shorter")),
        MenuRow::Entry(Entry::new(ViewPick::Shade, "Velocity shading").key("shade").checked(set.velocity_shade)),
        MenuRow::Entry(Entry::new(ViewPick::ClearRange, "Clear the time selection").key("clearRange").enabled(set.range.is_some())),
    ];
    let scale = set.highlighted().map(|(kind, _)| (set.root, kind));

    let mut chosen = channel;
    let mut picks: Vec<Pick> = Vec::new();
    let mut viewed = None;
    let piano = &mut app.session.view.piano;
    Bar::new("Piano roll tools", BarKind::Tool).show(ui, |ui, _| {
        // A body may run twice in a pass: only the last run's picks count.
        picks.clear();
        Segmented::new("Tool", Bind::bound(&mut piano.tool), &tools).automation_key("piano.tool").show(ui);
        Select::new("Channel", Bind::bound(&mut chosen), &channels)
            .automation_key("piano.channel")
            .tooltip("The channel being edited: pick another to edit its notes without leaving the piano roll")
            .show(ui);
        Select::new("Scale root", Bind::bound(&mut piano.root), &roots)
            .automation_key("piano.scale.root")
            .tooltip("Scale root: pick the key the scale starts on")
            .show(ui);
        Select::new("Scale", Bind::bound(&mut piano.scale), &kinds)
            .automation_key("piano.scale.kind")
            .tooltip("Scale highlight: pick a scale. Its notes light up on the keys and rows")
            .show(ui);
        ToggleButton::new("Snap", Bind::bound(&mut piano.snap_to_scale))
            .automation_key("piano.scale.snap")
            .tooltip("Scale snap: notes drawn and moved land on the highlighted scale")
            .show(ui);
        ToggleButton::new("Ghosts", Bind::bound(&mut piano.ghosts))
            .automation_key("piano.ghosts")
            .tooltip("Ghost notes: show the pattern's other channels faintly behind the grid")
            .show(ui);
        ToggleButton::new("Lock", Bind::bound(&mut piano.ghost_lock))
            .automation_key("piano.ghosts.lock")
            .tooltip("Ghost lock: ghost notes cannot be grabbed. Unlocked, a click on one edits its channel")
            .show(ui);
        Select::new("Stamp", Bind::bound(&mut piano.stamp), &stamps)
            .automation_key("piano.stamp")
            .lists_every_option()
            .tooltip("Stamp: the draw tool lays down this chord, or a run up the highlighted scale, from the key you click")
            .show(ui);
        let opener =
            Button::new("View").automation_key("piano.view").tooltip("View: zoom to the pattern or the selection, key height, velocity shading").show(ui);
        viewed = Menu::new("View")
            .rows_key(Some("piano.view".into()))
            .opened_by(&opener.response, Trigger::Press)
            .show(ui, |ui, _| menu_rows(ui, &views))
            .inner
            .flatten();
        let opener = Button::new("Tools")
            .automation_key("piano.tools")
            .tooltip("Note tools: they act on the selection, else the time selection, else every note")
            .show(ui);
        let shown = Menu::new("Note tools")
            .rows_key(Some("piano.menu".into()))
            .opened_by(&opener.response, Trigger::Press)
            .show(ui, |ui, _| tools_menu(ui, grid, scale));
        picks.extend(shown.inner.flatten());
    });
    if chosen != channel {
        app.exec("channel.select", json!({"channel": chosen}));
    }
    match viewed {
        Some(ViewPick::Zoom(whole)) => zoom(app, whole),
        Some(ViewPick::Keys(by)) => {
            let piano = &mut app.session.view.piano;
            piano.key_height = (piano.key_height.clamp(*KEY_HEIGHTS.start(), *KEY_HEIGHTS.end()) * by).clamp(*KEY_HEIGHTS.start(), *KEY_HEIGHTS.end());
        }
        Some(ViewPick::Shade) => app.session.view.piano.velocity_shade ^= true,
        Some(ViewPick::ClearRange) => app.session.view.piano.range = None,
        None => {}
    }
    for pick in picks {
        run(app, pick);
    }
}

/// The browser's drop on the piano roll: what [`DragPayload::on_piano`] runs for the channel and
/// the pattern shown, its start on the grid line at or before the pointer (Alt places freely). The
/// target covers the whole roll, so what it turns down over the keys or the ruler reaches nothing
/// behind it.
struct PianoDrop<'a> {
    project: &'a Project,
    channel: usize,
    pattern: usize,
    /// Where a drop lands: the part of the roll under its ruler, from the time area's left edge.
    grid: Rect,
    /// The time axis the roll showed.
    axis: TimeAxis,
    targets: &'a SnapTargets,
}

impl DropTarget<DragPayload> for PianoDrop<'_> {
    /// The command, and the time it lands at.
    type Drop = ((&'static str, Value), Tick);

    fn accept(&self, payload: &DragPayload, at: Pos2, _: DropOperation) -> Option<Self::Drop> {
        if !self.grid.contains(at) {
            return None;
        }
        let t = snap_floor(self.targets, self.axis.tick_at(at.x, self.grid.left()));
        Some((payload.on_piano(self.project, self.channel, self.pattern, ticks(t))?, t))
    }

    /// The grid outlined, and the line the drop starts on.
    fn mark(&self, (_, t): &Self::Drop) -> DropMark {
        let x = self.axis.x_of(*t, self.grid.left());
        DropMark::region_at(self.grid, pos2(x, self.grid.top()), pos2(x, self.grid.bottom()))
    }
}

/// The rows of the lane-kind menu: what the lane edits, then the tools that work on its level.
fn lane_rows(lane: Lane) -> Vec<MenuRow<Pick>> {
    let mut rows: Vec<MenuRow<Pick>> = Lane::ALL
        .iter()
        .map(|l| {
            let (label, name) = l.names();
            MenuRow::Entry(Entry::new(Pick::Lane(*l), label).key(format!("lane.{name}")).checked(*l == lane))
        })
        .collect();
    rows.push(MenuRow::Entry(Entry::separator()));
    rows.extend(["lfo", "scaleLevels"].into_iter().filter_map(|id| dialog_item(id, "")));
    rows
}

/// The piano roll panel's body: the roll with its ruler on the pattern's time axis, in the roll's
/// command scope.
pub(crate) fn show(app: &mut LoopcraftApp, ui: &mut Ui) {
    let project = app.session.project.clone();
    let (channel, pattern) = (app.session.channel, app.session.pattern);
    let Some(ch) = project.channels.get(channel) else {
        Text::new("Add a channel to edit its notes").show(ui);
        return;
    };
    let notes = shown(&project, pattern, ch.id).map_or(&[][..], Vec::as_slice);
    if app.piano.held.stale(&project, |then, now| shown(then, pattern, ch.id) == shown(now, pattern, ch.id)) {
        app.piano.selected.clear();
    }
    if app.piano.selected_in != (channel, pattern) {
        // A Shift range on the cursor belongs to the notes it was made on: on others the next one
        // starts where the cursor is.
        (app.piano.selected, app.piano.anchor) = (Vec::new(), None);
        app.piano.selected_in = (channel, pattern);
    }
    app.piano.selected.retain(|i| *i < notes.len());
    let set = app.session.view.piano.clone();
<<<<<<< HEAD
=======
    let key_h = set.key_height.clamp(*KEY_HEIGHTS.start(), *KEY_HEIGHTS.end());

    // The tool strip starts in the title bar and goes on, as far as it needs, in rows under it.
    let (bar, title_min) = (app.dock.bar, app.dock.title_min);
    let strip = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + TOOLS_H * app.piano.strip_rows.saturating_sub(1) as f32));
    let ruler = Rect::from_min_max(pos2(rect.left() + KEYS_W, strip.bottom()), pos2(rect.right(), strip.bottom() + RULER_H));
    let lane = Rect::from_min_max(pos2(ruler.left(), rect.bottom() - VEL_H), rect.max);
    let grid = Rect::from_min_max(ruler.left_bottom(), lane.right_top());
    let keys = Rect::from_min_max(pos2(rect.left(), grid.top()), grid.left_bottom());
    if app.session.record.auto_scroll && !app.session.song_mode && app.transport.playing {
        crate::follow(&mut app.piano.scroll, app.transport.tick as f32, grid.width() / app.piano.px_per_tick, project.bar_ticks());
    }
    let (ppt, scroll, top_key) = (app.piano.px_per_tick, app.piano.scroll, app.piano.top_key);
    // The grid the note tools work on: the snap grid, or steps when snap is off.
    let tool_grid = match app.snap_grid(STEP, project.bar_ticks()) {
        1 => STEP,
        grid => grid,
    };
    let (ctrl, shift, alt) = ui.input(|i| (i.modifiers.command, i.modifiers.shift, i.modifiers.alt));
    // Alt places freely.
    let grid_step = app.snap_grid(STEP, project.bar_ticks());
    let snap_with = |alt: bool| if alt { 1 } else { grid_step };
    let snap_to = snap_with(alt);
    let x_of = |tick: f32| grid.left() + (tick - scroll) * ppt;
    let tick_of = |x: f32| scroll + (x - grid.left()) / ppt;
    // The line nearest to `x` of a grid `step` ticks wide, and of the snap grid.
    let nearest_on = |x: f32, step: u32| snap(tick_of(x) + step as f32 / 2.0, step);
    let nearest = |x: f32| nearest_on(x, snap_to);
    let y_of = |key: f32| grid.top() + (top_key - key) * key_h;
    // A row starts at y_of(key). Keep the fractional scroll offset until we have the pitch.
    let key_of = |y: f32| (top_key - (y - grid.top()) / key_h).ceil().clamp(0.0, 127.0) as u8;
    // The top row the keyboard can be scrolled to, with rows of this height.
    let top_row = |top: f32| top.clamp((grid.height() / key_h).min(127.0), 127.0);
    let note_rect = |n: &Note| {
        let (top, end) = (y_of(f32::from(n.key)), n.start.saturating_add(n.len));
        Rect::from_min_max(pos2(x_of(n.start as f32), top + 1.0), pos2(x_of(end as f32) - 1.0, top + key_h))
    };

    // Tool strip: the tools, the channel, the scale, the ghost notes, the stamp, the view and the note tools.
    if strip.height() > 0.0 {
        p.line_segment([strip.left_bottom(), strip.right_bottom()], line(t::BORDER()));
    }
    let (mut x, mut row, mut first_end) = (bar.left(), 0, bar.left());
    let mut cell = |w: f32| {
        // A control that would be cut off starts the next row (a gap between groups never does).
        // In the title bar it leaves the title room for its name.
        let (left, right) = if row == 0 { (bar.left(), bar.right() - title_min) } else { (strip.left() + 6.0, strip.right() - 2.0) };
        if w > 8.0 && x + w > right && x > left {
            (x, row) = (strip.left() + 6.0, row + 1);
        }
        let top = if row == 0 { bar.center().y - (TOOLS_H - 6.0) / 2.0 } else { strip.top() + 3.0 + TOOLS_H * (row - 1) as f32 };
        let r = Rect::from_min_size(pos2(x, top), vec2(w, TOOLS_H - 6.0));
        x += w + 2.0;
        if row == 0 {
            first_end = x;
        }
        r
    };
    for (tool, name, hint) in TOOLS {
        let (r, active) = (cell(24.0), set.tool == tool);
        if widgets::strip_button(app, ui, &p, &format!("piano.tool.{name}"), r, Some(widgets::tool_icon(tool)), active, hint).clicked() {
            app.session.view.piano.tool = tool;
        }
    }
    // The kind of note drawn: one of the two, or plain notes with both off.
    let hint = "Slide: the notes drawn and painted glide the notes sounding under them to their pitch, and start no sound";
    if switch_key(app, ui, &p, "piano.slide", cell(36.0), "Slide", set.slide, hint).clicked() {
        let piano = &mut app.session.view.piano;
        (piano.slide, piano.porta) = (!set.slide, false);
    }
    let hint = "Portamento: the notes drawn and painted glide in from the note played before them, over the channel's Porta time";
    if switch_key(app, ui, &p, "piano.porta", cell(36.0), "Porta", set.porta, hint).clicked() {
        let piano = &mut app.session.view.piano;
        (piano.porta, piano.slide) = (!set.porta, false);
    }
    cell(8.0);
    let names: Vec<&str> = project.channels.iter().map(|c| c.name.as_str()).collect();
    let hint = "The channel being edited: pick another to edit its notes without leaving the piano roll";
    if let Some(other) = widgets::dropdown(app, ui, "piano.channel", cell(112.0), &ch.name, &names, Some(channel), hint) {
        app.exec("channel.select", json!({"channel": other}));
    }
    cell(8.0);
    let (root, highlighted) = (set.root, set.highlighted());
    let captions = [
        (
            "piano.scale.root",
            30.0,
            NOTE_NAMES.get(usize::from(root)).copied().unwrap_or_default().to_string(),
            "Scale root: click for the next, right-click for the one before",
        ),
        (
            "piano.scale.kind",
            112.0,
            highlighted.map_or("Scale: Off".to_string(), |(name, _)| title(name)),
            "Scale highlight: click for the next scale, right-click for the one before. Its notes light up on the keys and rows",
        ),
    ];
    let scale_keys = captions.map(|(id, w, caption, hint)| {
        let r = cell(w);
        let resp = widgets::strip_button(app, ui, &p, id, r, None, false, hint);
        p.with_clip_rect(r).text(r.center(), Align2::CENTER_CENTER, caption, font(11.0), if highlighted.is_some() { t::ACCENT() } else { t::TEXT() });
        resp
    });
    if let Some(next) = cycled(&scale_keys[0], usize::from(root), NOTE_NAMES.len()) {
        app.session.view.piano.root = next as u8;
    }
    // Off comes first, then the scales in their order.
    let at = SCALES.iter().position(|scale| scale.0 == set.scale).map_or(0, |at| at + 1);
    if let Some(next) = cycled(&scale_keys[1], at, SCALES.len() + 1) {
        app.session.view.piano.scale = next.checked_sub(1).and_then(|at| SCALES.get(at)).map_or_else(String::new, |scale| scale.0.to_string());
    }
    let hint = "Scale snap: notes drawn and moved land on the highlighted scale";
    if caption_key(app, ui, &p, "piano.scale.snap", cell(38.0), "Snap", set.snap_to_scale, hint).clicked() {
        app.session.view.piano.snap_to_scale = !set.snap_to_scale;
    }
    cell(8.0);
    let ghosts_on = set.ghosts;
    if caption_key(app, ui, &p, "piano.ghosts", cell(54.0), "Ghosts", ghosts_on, "Ghost notes: show the pattern's other channels faintly behind the grid")
        .clicked()
    {
        app.session.view.piano.ghosts = !ghosts_on;
    }
    let r = cell(22.0);
    let hint = "Ghost lock: ghost notes cannot be grabbed. Unlocked, a click on one edits its channel";
    if widgets::strip_button(app, ui, &p, "piano.ghosts.lock", r, None, set.ghost_lock, hint).clicked() {
        app.session.view.piano.ghost_lock = !set.ghost_lock;
    }
    widgets::padlock(&p, Rect::from_center_size(r.center(), vec2(10.0, 10.0)), if set.ghost_lock { t::TEXT_DARK() } else { t::TEXT() });
    cell(8.0);
    let stamps: Vec<&str> = [""].into_iter().chain(CHORDS.iter().map(|c| c.0)).chain([STAMP_RUN]).collect();
    let stamp_name = |kind: &str| match kind {
        "" => "Off".to_string(),
        STAMP_RUN => "Scale run".to_string(),
        chord => title(chord),
    };
    let labels: Vec<String> = stamps.iter().map(|kind| stamp_name(kind)).collect();
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let shown = format!("Stamp: {}", stamp_name(&set.stamp));
    let hint = "Stamp: the draw tool lays down this chord, or a run up the highlighted scale, from the key you click";
    let stamp = widgets::dropdown(app, ui, "piano.stamp", cell(124.0), &shown, &labels, stamps.iter().position(|kind| *kind == set.stamp), hint);
    if let Some(kind) = stamp.and_then(|n| stamps.get(n)) {
        app.session.view.piano.stamp = kind.to_string();
    }
    cell(8.0);
    // The view: what the pattern, or the notes the tools act on, take up; the key rows; the shading.
    let resp = caption_key(app, ui, &p, "piano.view", cell(42.0), "View", false, "View: zoom to the pattern or the selection, key height, velocity shading");
    let (mut zoom, mut taller, mut shade, mut whole) = (None, None, false, false);
    egui::Popup::menu(&resp).show(|ui| {
        let mut item = |ui: &mut Ui, id: &str, label: &str| widgets::menu_item(app, ui, "piano.view", id, label, true);
        for (id, label, fit) in [("fit", "Zoom to pattern", true), ("selection", "Zoom to selection", false)] {
            if item(ui, id, label) {
                zoom = Some(fit);
            }
        }
        for (id, label, by) in [("taller", "Taller keys (Ctrl+Alt+scroll)", KEY_ZOOM), ("shorter", "Shorter keys", 1.0 / KEY_ZOOM)] {
            if item(ui, id, label) {
                taller = Some(by);
            }
        }
        shade = item(ui, "shade", if set.velocity_shade { "Velocity shading: on" } else { "Velocity shading: off" });
        whole = set.range.is_some() && item(ui, "clearRange", "Clear the time selection");
    });
    if let Some(fit) = zoom {
        // The selection is the notes the tools act on: its span in time, and in keys.
        let picked: Vec<&Note> = app.note_targets().map_or_else(|| notes.iter().collect(), |targets| targets.iter().filter_map(|i| notes.get(*i)).collect());
        let ticks = |of: fn(&Note) -> u32| picked.iter().map(move |n| of(n));
        let (from, to) = match (fit, set.range.filter(|_| app.piano.selected.is_empty())) {
            (true, _) => (0, project.pattern_len(pattern)),
            (false, Some(range)) => range,
            (false, None) => {
                (ticks(|n| n.start).min().unwrap_or(0), ticks(|n| n.start.saturating_add(n.len)).max().unwrap_or_else(|| project.pattern_len(pattern)))
            }
        };
        let view = &mut app.piano;
        view.px_per_tick = ((grid.width() - 24.0) / to.saturating_sub(from).max(STEP) as f32).clamp(0.05, 8.0);
        view.scroll = (from as f32 - 12.0 / view.px_per_tick).max(0.0);
        let pitches = picked.iter().map(|n| f32::from(n.key));
        if let (false, Some(low), Some(high)) = (fit, pitches.clone().reduce(f32::min), pitches.reduce(f32::max)) {
            view.top_key = top_row(((low + high + grid.height() / key_h) / 2.0).round());
        }
    }
    let piano = &mut app.session.view.piano;
    if let Some(by) = taller {
        piano.key_height = (key_h * by).clamp(*KEY_HEIGHTS.start(), *KEY_HEIGHTS.end());
    }
    piano.velocity_shade ^= shade;
    if whole {
        piano.range = None;
    }
    let resp =
        caption_key(app, ui, &p, "piano.tools", cell(46.0), "Tools", false, "Note tools: they act on the selection, else the time selection, else every note");
    // The editors under the strip make room for its rows from the next frame on.
    if std::mem::replace(&mut app.piano.strip_rows, row + 1) != row + 1 {
        ui.ctx().request_repaint();
    }
    app.dock.tools_end(first_end + 2.0, bar.right());
    let scale = highlighted.map(|(kind, _)| (root, kind));
    let mut pick = None;
    egui::Popup::menu(&resp).show(|ui| pick = tools_menu(app, ui, tool_grid, scale));
    let tool = set.tool;
    // A key drawn or dragged to: on the highlighted scale, when notes snap to it.
    let in_key = |key: u8| match highlighted.filter(|_| set.snap_to_scale) {
        Some((_, tones)) => nearest_in_scale(key, root, tones),
        None => key,
    };

    // Rows and keyboard.
    let g = p.with_clip_rect(grid);
    let k = p.with_clip_rect(keys);
    g.rect_filled(grid, 0.0, t::GRID());
    let first_key = i32::from(key_of(grid.top()));
    let rows = (grid.height() / key_h).ceil() as i32 + 1;
    for row in 0..rows {
        let key = first_key - row;
        if !(0..=127).contains(&key) {
            continue;
        }
        let y = y_of(key as f32);
        if is_black(key) {
            g.rect_filled(Rect::from_min_max(pos2(grid.left(), y), pos2(grid.right(), y + key_h)), 0.0, t::GRID_BLACK_KEY());
        }
        // The highlighted scale tints its rows, the root's most.
        let in_key = highlighted.is_some_and(|(_, tones)| in_scale(key as u8, root, tones));
        if in_key {
            let strength = if key % 12 == i32::from(root) { 0.24 } else { 0.12 };
            g.rect_filled(Rect::from_min_max(pos2(grid.left(), y), pos2(grid.right(), y + key_h)), 0.0, t::ACCENT().gamma_multiply(strength));
        }
        let key_color = |sounding: bool, plain: Color32| {
            if sounding {
                t::ACCENT()
            } else if in_key {
                widgets::mix(plain, t::ACCENT(), 0.3)
            } else {
                plain
            }
        };
        if key % 12 == 0 {
            g.line_segment([pos2(grid.left(), y + key_h), pos2(grid.right(), y + key_h)], line(t::GRID_BAR()));
        }
        let key_rect = Rect::from_min_size(pos2(keys.left(), y), vec2(KEYS_W, key_h));
        let sounding = app.piano.previewing == Some((channel, key as u8));
        // White rows span the keyboard; black keys are shorter and sit on top, like the real thing.
        let white = key_rect.shrink2(vec2(0.0, 0.5));
        k.rect_filled(white, 0.0, key_color(sounding && !is_black(key), WHITE_KEY));
        k.rect_filled(Rect::from_min_max(pos2(white.right() - 3.0, white.top()), white.max), 0.0, egui::Color32::from_black_alpha(40));
        // A key of a kit is a pad, whatever its colour on a piano: it shows the pad's name, whole.
        let pad = crate::pads::key_pad(&ch.plugin, key as u8).filter(|_| key_h >= 10.0);
        if is_black(key) && pad.is_none() {
            let black = Rect::from_min_size(white.min, vec2(KEYS_W * 0.62, white.height()));
            widgets::raised(&k, black, 1.0, key_color(sounding, BLACK_KEY), false);
        } else if is_black(key) {
            k.rect_filled(white, 0.0, key_color(sounding, WHITE_KEY));
        }
        // Every octave is named; with rows tall enough to read, every white key is.
        if pad.is_some() || key % 12 == 0 || (key_h >= 16.0 && !is_black(key)) {
            let name = pad.unwrap_or_else(|| key_name(key as u8));
            k.text(key_rect.right_center() - vec2(4.0, 0.0), Align2::RIGHT_CENTER, name, font((key_h - 4.0).clamp(8.0, 11.0)), t::TEXT_DARK());
        }
    }

    // Time lines and ruler.
    let r = p.with_clip_rect(ruler);
    r.rect_filled(ruler, 0.0, t::RULER());
>>>>>>> 0af1bfcd1e28567f1970bfdafb92eea58a83d032
    let bar = project.bar_ticks();
    let grid = tool_grid(app, &project);
    let step = app.snap_grid(STEP, bar);
    let highlighted = set.highlighted();
    let lane = app.piano.lane;

    let divisions: Arc<dyn TimeDivisions> = Arc::new(MusicGrid::pattern(&project, app.session.view.snap));
    let mut targets = SnapTargets::new();
    targets.grid(Arc::clone(&divisions));
    // Alt places freely.
    targets.suspend(SnapSuspend::Alt.is_held(craft::ui::runtime::pointer::mods(ui.ctx()), craft::keymap::egui::platform(ui.ctx())));
    let rolled: Vec<PianoNote> = notes
        .iter()
        .enumerate()
        .map(|(i, n)| PianoNote::new(i as u64, at(n.start), at(n.len), n.key).level(lane.frac(n).clamp(0.0, 1.0)).muted(n.muted))
        .collect();
    // Ghost notes carry the channel they belong to as their id.
    let ghosts: Vec<PianoNote> = project
        .patterns
        .get(pattern)
        .filter(|_| set.ghosts)
        .into_iter()
        .flat_map(|pat| {
            project
                .channels
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != channel)
                .flat_map(move |(i, c)| pat.notes.get(&c.id).into_iter().flatten().map(move |n| PianoNote::new(i as u64, at(n.start), at(n.len), n.key)))
        })
        .collect();
    let selection: Vec<u64> = app.piano.selected.iter().map(|i| *i as u64).collect();
    let scale: Option<[bool; 12]> = highlighted.map(|(_, tones)| std::array::from_fn(|pc| in_scale(pc as u8, set.root, tones)));
    // A key of a kit is a pad, whatever its colour on a piano: it goes by the pad's name.
    let names = |key: u8| crate::pads::key_pad(&ch.plugin, key);
    // The cursor has no length and is told as where it stands in beats; a note by its place and length.
    let beat = project.beat_ticks();
    let places = |start: Tick, len: Tick| {
        if ticks(len) == 0 { readout::beat_place(ticks(start), beat, bar) } else { readout::place(ticks(start), ticks(len), bar) }
    };
<<<<<<< HEAD
    let held: Vec<u8> = app.piano.previewing.filter(|(on, _)| *on == channel).map(|(_, key)| key).into_iter().collect();
    let levels = NoteLevels::new(lane.names().0, lane.bipolar());
    let sweeps = [(Mods::NONE, RulerSpan::InOut)];
    let in_out = set.range.map_or((None, None), |(from, to)| (Some(at(from)), Some(at(to) - at(1))));
    let playing = app.session.record.auto_scroll && !app.session.song_mode && app.transport.playing;
    let playhead = grid::tick(app.transport.tick as f32);
    let end = at(project.pattern_len(pattern));
    let (fit_span, fit_keys) = app.piano.fit.take().map_or((None, None), |fit| (Some(fit.span), fit.keys));
    let menu_scale = highlighted.map(|(kind, _)| (set.root, kind));
    // The pattern's end, and while step edit is on the step cursor, where it writes the next played note.
    let mut marks = vec![TimeMark::new("end", "Pattern end", end, TimeMarkLook::Flag)];
    if app.session.record.step_edit {
        marks.push(TimeMark::new("step", "Step edit position", at(app.session.live.step), TimeMarkLook::Line));
=======
    for (i, n) in notes.iter().enumerate().filter(|(_, n)| in_sight(n)) {
        let nr = note_rect(n);
        app.register(&format!("piano.note{i}"), nr.intersect(grid));
        // A note of a kit goes by its pad's name, to the eye and to a screen reader.
        let name = || crate::pads::key_pad(&ch.plugin, n.key).unwrap_or_else(|| key_name(n.key));
        focus::item(app, ui, egui::Id::new(("piano.note", i)), nr.intersect(grid), || {
            let porta = if n.porta { ", portamento" } else { "" };
            (format!("{}, {}{porta}", name(), focus::place(n.start, n.len, project.bar_ticks())), app.piano.selected.contains(&i))
        });
        if resize_group.contains(&i) {
            g.rect_stroke(nr, 3.0, line(color.gamma_multiply(0.4)), egui::StrokeKind::Inside);
            continue;
        }
        // Shaded, a note is as bright as it is loud.
        let fill = color.gamma_multiply(if set.velocity_shade { 0.4 + 0.6 * n.vel.clamp(0.0, 1.0) } else { 1.0 });
        // A muted note is hollow and dim, in the grid and in the lane.
        let ink = if n.muted { fill } else { t::TEXT_DARK() };
        if n.muted {
            g.rect_filled(nr, 3.0, fill.gamma_multiply(0.12));
            g.rect_stroke(nr, 3.0, line(fill.gamma_multiply(0.7)), egui::StrokeKind::Inside);
        } else {
            widgets::raised(&g, nr, 3.0, fill, false);
        }
        if app.piano.selected.contains(&i) {
            g.rect_stroke(nr, 3.0, Stroke::new(1.5, egui::Color32::WHITE), egui::StrokeKind::Inside);
        }
        let inside = g.with_clip_rect(nr.intersect(grid));
        // Named where there is room for the name.
        if nr.width() > 26.0 && key_h >= 10.0 {
            inside.text(nr.left_center() + vec2(3.0, 0.0), Align2::LEFT_CENTER, name(), font((key_h - 4.0).clamp(8.0, 11.0)), ink);
        }
        if n.slide {
            // A ramp at the note's end: this one bends the notes it meets.
            let (right, mid, s) = (nr.right() - 3.0, nr.center().y, 3.5);
            inside.add(Shape::convex_polygon(vec![pos2(right - 2.0 * s, mid + s), pos2(right, mid - s), pos2(right, mid + s)], ink, Stroke::NONE));
        }
        if n.porta {
            // A tab in the note's top corner where it starts: this one glides in from the note before.
            let (left, top, s) = (nr.left() + 1.0, nr.top() + 1.0, (key_h * 0.5).clamp(4.0, 7.0));
            inside.add(Shape::convex_polygon(vec![pos2(left, top), pos2(left + s, top), pos2(left, top + s)], ink, Stroke::NONE));
        }
>>>>>>> 0af1bfcd1e28567f1970bfdafb92eea58a83d032
    }
    let lanes = lane_rows(lane);

    let mut report: Option<PianoRollOutput> = None;
    let mut axis: Option<TimeAxis> = None;
    let mut fired: Vec<Pick> = Vec::new();
    let mut unhandled: Vec<craft::ui::runtime::commands::Fired> = Vec::new();
    let mut keyed: Vec<GridCommand> = Vec::new();
    let View { view, top_key, cursor, anchor, .. } = &mut app.piano;
    let body = crate::widgets::built_apart(|| Stack::new().sizing(Sizing::Fill).command_scope(<PianoCommand as CommandSet>::SCOPE)).show(ui, |ui, cx| {
        #[cfg(test)]
        crate::tests_stack::diag_probe("piano roll body");
        for command in PianoCommand::ALL {
            cx.publish(command, CommandState::new().enabled(true));
        }
        for command in GridCommand::ALL {
            cx.publish(command, CommandState::new().enabled(true));
        }
        cx.publish(EditCommands::SelectAll, CommandState::new().enabled(true));
        cx.publish(EditCommands::Delete, CommandState::new().enabled(true));
        // Each command is taken once, whichever run of the body takes it.
        while let Some((command, _)) = cx.take_command::<PianoCommand>() {
            eprintln!("DIAG a_note_opens_its_properties_and_the_tools_keep_to_the_time_selection: took {command:?}");
            fired.push(command.pick(step, bar, grid));
        }
        while let Some((command, _)) = cx.take_command::<GridCommand>() {
            keyed.push(command);
        }
        let raw: Vec<String> = ui.input(|i| i.events.iter().filter(|e| matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))).map(|e| format!("{e:?}")).collect());
        if !raw.is_empty() {
            eprintln!(
                "DIAG the_grid_keys_are_commands_one_undo_step_each_rebound_like_any_and_the_grids_only_on_it: pass events {raw:?} unclaimed {} keyed {keyed:?} holds {:?} sizing {}",
                craft::ui::runtime::keys::unclaimed_events(ui.ctx()).len(),
                [craft::keymap::Key::Equals, craft::keymap::Key::Insert, craft::keymap::Key::Delete].map(|k| craft::ui::runtime::keys::focus_holds(ui.ctx(), craft::keymap::Chord::plain(k))),
                ui.is_sizing_pass()
            );
        }
        while let Some((command, taken)) = cx.take_command::<EditCommands>() {
            match command {
                EditCommands::SelectAll => fired.push(Pick::SelectAll),
                EditCommands::Delete => fired.push(Pick::Erase),
                // Undo, Redo and the rest are the app's.
                _ => unhandled.push(taken),
            }
        }
<<<<<<< HEAD
        let timeline = TimelineView::new("Piano roll", Bind::bound(&mut *view), grid::format(), end)
            .divisions(Arc::clone(&divisions))
            .time_keys(TimeKeys::Cells)
            .follow(FollowMode::Page, playing, playhead)
            .marks(&marks[..]);
        let timeline = match fit_span {
            Some(range) => timeline.show_range(range),
            None => timeline,
=======
    }
    // A click that closes the menu does nothing else.
    let menu_open = resp.context_menu_opened();
    // Held on a note's right edge, a drag across a grid line resizes however short it is: zoomed
    // out, a grid cell is narrower than a drag otherwise has to go. A resize under way is not
    // pressed again (by the drag that starts late, or by its release as a click).
    // The press is taken from the frame's own events, with the notes as they are then
    // ([`View::resize_list`]): a whole short gesture can come in one frame, after which there is no
    // press origin, and the resize must work on the notes that were pressed. Escape, or the notes
    // changing, before the pointer crosses a line lets go of the press, its release included.
    // The button's events are taken in order, each release with its own press: the release of
    // the press held before this frame, the press made in it, and that press's own release.
    let resizing = matches!(app.piano.drag, Some(Drag::Resize { .. }));
    let down = ui.input(|i| i.pointer.primary_down());
    // Escape goes with the press it comes during: the one held from before this frame (until its
    // release), or the one made in it (until its own).
    let (mut before, mut press_event, mut after) = (None, None, None);
    let (mut escaped_held, mut escaped_new) = (false, false);
    ui.input(|i| {
        for e in &i.raw.events {
            match e {
                egui::Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers } => match (*pressed, press_event.is_some()) {
                    (true, _) => (press_event, after, escaped_new) = (Some((*pos, *modifiers)), None, false),
                    (false, true) => after = after.or(Some((*pos, *modifiers))),
                    (false, false) => before = before.or(Some((*pos, *modifiers))),
                },
                egui::Event::Key { key: Key::Escape, pressed: true, .. } => match (press_event.is_some(), before.is_some(), after.is_some()) {
                    (true, _, false) => escaped_new = true,
                    (false, false, _) => escaped_held = true,
                    _ => {}
                },
                _ => {}
            }
        }
    });
    // A press at `at` on the right edge of one of `list` (the channel's notes as the press finds
    // them), for a tool that resizes, and what it takes hold of with the selection `view` has.
    let (ctx, layer) = (ui.ctx().clone(), ui.layer_id());
    let edge_press_at = |at: Pos2, modifiers: Modifiers, list: &[Note], view: &View| {
        let mine = !modifiers.command && matches!(tool, Tool::Draw | Tool::Paint | Tool::Select) && grid.contains(at) && ctx.layer_id_at(at) == Some(layer);
        let (index, _) = list.iter().enumerate().rev().find(|(_, n)| note_rect(n).contains(at)).filter(|(_, n)| mine && on_end(at, n))?;
        let selected = view.pressed(index, modifiers.shift);
        let group = if selected.contains(&index) { selected.clone() } else { vec![index] };
        Some(EdgePress { at, index, within: (channel, pattern), selected, group, notes: (ch.id, list.to_vec()) })
    };
    // A gesture held from before this frame (a resize, or a press waiting on an edge) is finished
    // first, with its own release. A press that follows it in the frame is taken after that,
    // below, on the notes as it left them.
    let deferred = press_event.filter(|_| resizing || app.piano.edge_press.is_some());
    if let Some((at, modifiers)) = press_event.filter(|_| deferred.is_none()) {
        // A new press: what the one before it let go of is done with.
        app.piano.resize_dropped = false;
        app.piano.edge_press = edge_press_at(at, modifiers, notes, &app.piano);
    }
    // The release of the press waiting on an edge, where it was let go and with which modifiers,
    // and whether Escape came during that press.
    let (released, escaped) = if press_event.is_some() && deferred.is_none() { (after, escaped_new) } else { (before, escaped_held) };
    if app.piano.edge_press.is_some() && !resizing {
        let same = app.piano.edge_press.as_ref().is_some_and(|press| press.within == (channel, pattern) && press.notes.0 == ch.id && press.notes.1 == *notes);
        if escaped || !same {
            (app.piano.edge_press, app.piano.resize_dropped) = (None, true);
        }
    }
    // A release snaps by the Alt it was made with; the pointer while held, by the Alt held now.
    let step = released.map_or(snap_to, |(_, modifiers): (Pos2, Modifiers)| snap_with(modifiers.alt));
    let pointer = released.map(|(pos, _)| pos).or_else(|| resp.interact_pointer_pos()).or_else(|| ui.input(|i| i.pointer.interact_pos()));
    let crossed =
        |press: &EdgePress| resp.drag_started_by(PointerButton::Primary) || pointer.is_some_and(|pos| nearest_on(pos.x, step) != nearest_on(press.at.x, step));
    let edge_drag = !resizing && (down || released.is_some()) && app.piano.edge_press.as_ref().is_some_and(crossed);
    if let Some(press) = if edge_drag { app.piano.edge_press.take() } else { None } {
        app.piano.resizing = press.group.iter().filter_map(|&j| Some((j, press.notes.1.get(j)?.clone()))).collect();
        (app.piano.selected, app.piano.resize_list) = (press.selected, press.notes);
        app.piano.drag = Some(Drag::Resize { index: press.index, press_origin: press.at, within: press.within });
    }
    // A press whose resize was let go of without a release (Escape) does nothing more, its release included.
    let primary_press = !menu_open && !resizing && !edge_drag && !app.piano.resize_dropped && (resp.drag_started_by(PointerButton::Primary) || resp.clicked());
    // A press on an edge let go without crossing a line is a click on the note it pressed, where
    // it pressed it, however far the pointer went from there.
    let edge_click = app.piano.edge_press.as_ref().filter(|_| released.is_some()).map(|press| press.at);
    let pressed_at = edge_click.or(origin).or(resp.interact_pointer_pos()).filter(|_| primary_press);
    let key = app.drag_key("note");
    if let Some(origin) = pressed_at {
        let on_note = note_at(origin);
        // Alt+click, or the second click of a double-click, on a note opens its properties. The first
        // click of a double-click on empty space drew the note the second lands on: that one is not
        // asked about.
        let twice = std::mem::replace(&mut app.piano.on_note, on_note.is_some()) && resp.double_clicked();
        let asked = !ctrl && !shift && (twice || alt && resp.clicked());
        match (tool, on_note) {
            _ if ctrl => {
                if resp.drag_started() {
                    app.piano.drag = Some(Drag::Select { origin });
                }
            }
            (Tool::Draw | Tool::Paint | Tool::Select, Some((i, _))) if asked => {
                app.piano.selected = app.piano.group(i);
                pick = Some(Pick::Props);
            }
            _ if ghost_at(origin).is_some() => drop(app.exec("channel.select", json!({"channel": ghost_at(origin)}))),
            (Tool::Select, None) => {
                if resp.drag_started() {
                    app.piano.drag = Some(Drag::Select { origin });
                } else {
                    app.piano.selected.clear();
                }
            }
            // Handled with the drag below: every note the pointer crosses goes.
            (Tool::Delete, _) | (Tool::Slice | Tool::Mute, None) => {}
            // A selected note takes the selection with it.
            (Tool::Mute, Some((i, _))) => {
                app.exec("note.mute", json!({"channel": channel, "indexes": app.piano.group(i)}));
            }
            (Tool::Slice, Some((i, n))) => {
                // On the grid when that falls inside the note, where the pointer is otherwise.
                let (exact, snapped) = (tick_of(origin.x) as u32, nearest(origin.x));
                let tick = if snapped > n.start && snapped < n.start.saturating_add(n.len) { snapped } else { exact };
                app.exec("note.slice", json!({"channel": channel, "indexes": [i], "tick": tick}));
            }
            (_, Some((i, n))) => {
                app.piano.selected = app.piano.pressed(i, shift);
                if resp.drag_started() {
                    app.piano.drag = Some(if on_end(origin, n) {
                        app.piano.resizing = app.piano.group(i).into_iter().filter_map(|j| Some((j, notes.get(j)?.clone()))).collect();
                        app.piano.resize_list = (ch.id, notes.clone());
                        Drag::Resize { index: i, press_origin: origin, within: (channel, pattern) }
                    } else {
                        Drag::Move { index: i, grab: tick_of(origin.x) - n.start as f32 }
                    });
                }
            }
            (_, None) => {
                let (start, pitch) = (snap(tick_of(origin.x), snap_to), in_key(key_of(origin.y)));
                let painting = tool == Tool::Paint && resp.drag_started();
                let mut params = json!({"channel": channel, "start": start, "key": pitch, "len": app.piano.note_len, "slide": set.slide, "porta": set.porta});
                if painting {
                    // The whole run is one undo step.
                    params["drag"] = json!(key);
                }
                // A stamp is one undo step too, and stays selected so a drag moves all of it.
                let added = if stamping {
                    (params["kind"], params["scale"]) = (json!(set.stamp), json!(run_scale));
                    app.piano.selected = app.exec("note.stamp", params).map(|made| indexes_of(&made)).unwrap_or_default();
                    app.piano.selected.first().copied()
                } else {
                    app.piano.selected.clear();
                    app.exec("note.add", params).and_then(|v| v["index"].as_u64()).map(|i| i as usize)
                };
                if resp.drag_started() {
                    app.piano.drag = if painting {
                        Some(Drag::Paint { origin: start, lo: 0, hi: 0 })
                    } else {
                        added.map(|index| Drag::Move { index, grab: tick_of(origin.x) - start as f32 })
                    };
                }
            }
        }
    }
    let dragged_to = resp.interact_pointer_pos().filter(|_| resp.dragged_by(PointerButton::Primary));
    if tool == Tool::Delete
        && !ctrl
        && let Some((i, _)) = pressed_at.or(dragged_to.filter(|_| !menu_open)).and_then(note_at)
    {
        app.piano.selected.clear();
        let mut params = json!({"channel": channel, "index": i});
        if !resp.clicked() {
            params["drag"] = json!(key);
        }
        app.exec("note.remove", params);
    }
    // The note that sounds while the pointer is held, and how hard: a note's own velocity.
    let mut held_note = None;
    if let (Some(drag), Some(pos)) = (app.piano.drag, resp.interact_pointer_pos().filter(|_| resp.dragged())) {
        match drag {
            Drag::Move { index, grab } => {
                let (start, pitch) = (snap(tick_of(pos.x) - grab + snap_to as f32 / 2.0, snap_to), in_key(key_of(pos.y)));
                held_note = Some(((channel, pitch), notes.get(index).map(|n| n.vel)));
                let group = app.piano.selected.clone();
                match notes.get(index) {
                    // A selected note drags the whole selection by the same amount.
                    Some(n) if group.len() > 1 && group.contains(&index) => {
                        let (dstart, dkey) = (i64::from(start) - i64::from(n.start), i64::from(pitch) - i64::from(n.key));
                        if dstart != 0 || dkey != 0 {
                            app.exec("note.edit", json!({"channel": channel, "indexes": group, "dstart": dstart, "dkey": dkey, "drag": key}));
                        }
                    }
                    _ => {
                        app.exec("note.set", json!({"channel": channel, "index": index, "start": start, "key": pitch, "drag": key}));
                    }
                }
            }
            // Previewed (and committed) below, on the frame it is let go too.
            Drag::Resize { .. } => {}
            Drag::Select { origin } => {
                let band = Rect::from_two_pos(origin, pos);
                g.rect_filled(band, 2.0, t::ACCENT().gamma_multiply(0.15));
                g.rect_stroke(band, 2.0, line(t::ACCENT()), egui::StrokeKind::Inside);
                app.piano.selected = notes.iter().enumerate().filter(|(_, n)| note_rect(n).intersects(band)).map(|(i, _)| i).collect();
            }
            Drag::Paint { origin, mut lo, mut hi } => {
                // One note per note length (or grid step, when that is longer), at the pointer's pitch.
                let (len, pitch) = (app.piano.note_len, in_key(key_of(pos.y)));
                let step = i64::from(len.max(snap_to).max(1));
                let reached = ((tick_of(pos.x) - origin as f32) / step as f32).floor() as i64;
                held_note = Some(((channel, pitch), None));
                for _ in 0..PAINT_BURST {
                    let at = if reached > hi {
                        hi += 1;
                        hi
                    } else if reached < lo {
                        lo -= 1;
                        lo
                    } else {
                        break;
                    };
                    let start = i64::from(origin).saturating_add(at.saturating_mul(step));
                    if start >= 0 {
                        app.exec(
                            "note.add",
                            json!({"channel": channel, "start": start, "key": pitch, "len": len, "slide": set.slide, "porta": set.porta, "drag": key}),
                        );
                    }
                }
                app.piano.drag = Some(Drag::Paint { origin, lo, hi });
            }
        }
    } else if !ctrl
        && matches!(tool, Tool::Draw | Tool::Paint | Tool::Select)
        && resp.is_pointer_button_down_on()
        && let Some(pos) = resp.interact_pointer_pos()
        && ui.input(|i| i.pointer.primary_down())
    {
        // A note under the pointer sounds as it is; the tools that draw sound the key they are on.
        held_note = match note_at(pos) {
            Some((_, n)) => Some(((channel, n.key), Some(n.vel))),
            None => (tool != Tool::Select).then(|| ((channel, in_key(key_of(pos.y))), None)),
>>>>>>> 0af1bfcd1e28567f1970bfdafb92eea58a83d032
        };
        let mut shown = timeline.show(ui, |ui, _| {
            let ruler = TimelineRuler::new("Ruler", Bind::given(playhead))
                .automation_key("piano.ruler")
                .tooltip("Ruler: click to place the step-edit cursor, drag to select a stretch of time for the note tools and Select all. The flag marks the pattern's end")
                .sweeps(&sweeps)
                .in_out(in_out)
                .snap(&targets);
            let keys = PianoKeys::new("Keys", 0..=127).names(&names).held(&held).automation_key("piano.keys").tooltip("Keyboard: press to hear a note");
            let corner = Button::new(lane.names().0).automation_key("piano.lane.kind").tooltip("What the lane's stems edit, and the tools that shape it: an LFO, scaling");
            let roll = PianoRoll::new("Piano roll", &rolled[..], Bind::bound(&mut *top_key))
                .automation_key("piano")
                // Its editing keys are the grid's commands (`GridCommand`), rebound like any.
                .edit_keys(EditKeys::Commands)
                .sizing(Sizing::Fill)
                .ghosts(&ghosts[..])
                .ghosts_pickable(!set.ghost_lock)
                .selection(&selection[..])
                .tool(note_tool(set.tool))
                .key_height(set.key_height)
                .snap(&targets)
                .levels(levels.clone())
                .cursor(Bind::bound(&mut *cursor))
                .cursor_anchor(Bind::bound(&mut *anchor))
                .shade_by_level(set.velocity_shade)
                .keys(keys)
                .ruler(ruler)
                .lane_corner(corner)
                .places(&places);
            let roll = match scale {
                Some(scale) => roll.scale(scale),
                None => roll,
            };
            let roll = match fit_keys.clone() {
                Some(keys) => roll.show_keys(keys),
                None => roll,
            };
            let roll = roll.show(ui);
            let env = Env::of(ui);
            Some((roll, time_axis(&env.view())))
        });
        shown.settle(|_, out| (report, axis) = out.take().map_or((None, None), |(roll, shown_axis)| (Some(roll), shown_axis)));
        if let Some(roll) = &report {
            let menu = Menu::context("Note tools", &roll.response).automation_key("piano.menu").show(ui, |ui, _| tools_menu(ui, grid, menu_scale));
            fired.extend(menu.inner.flatten());
            if let Some(corner) = &roll.lane_corner {
                let menu =
                    Menu::new("Lane").rows_key(Some("piano.menu".into())).opened_by(&corner.response, Trigger::Press).show(ui, |ui, _| menu_rows(ui, &lanes));
                fired.extend(menu.inner.flatten());
            }
        }
    });
    // A pattern or a MIDI file from the browser, dropped on the grid: under the ruler, from where
    // its time starts.
    let zone = body.output.rect.intersect(ui.clip_rect());
    let axis = axis.unwrap_or_else(|| TimeAxis::new(app.piano.view, grid::format(), end));
    let ruler = report.as_ref().and_then(|roll| roll.ruler.as_ref()).map(|ruler| ruler.playhead.response.rect);
    let landing = ruler.map_or(Rect::NOTHING, |ruler| Rect::from_min_max(pos2(axis.time_rect(ruler).left(), ruler.bottom()), zone.max).intersect(zone));
    let target = PianoDrop { project: &project, channel, pattern, grid: landing, axis, targets: &targets };
    let dropped = drag::zone_target(ui, ui.scope_id().with("piano.drop"), DropZone::new(ui.layer_id(), zone), &target);
    for command in keyed {
        grid_command(app, ui.ctx(), command, (channel, pattern), (step, bar));
    }

    if let Some(mut out) = report {
        if let Some(ruler) = out.ruler.take() {
            let swept = ruler.in_out.as_ref().and_then(|event| event.value()).filter(|band| band.grab == RangeGrab::Sweep).map(|band| band.range);
            if let Some(range) = swept {
                let (a, b) = (ticks(range.start), ticks(range.end()));
                app.session.view.piano.range = (a != b).then_some((a.min(b), a.max(b)));
            }
            // A click on the ruler places the step cursor (where step edit writes the next played note).
            if let Some((RulerSpan::InOut, t)) = ruler.sweep_click {
                app.exec("options.stepEdit", json!({"at": ticks(t)}));
                app.session.view.piano.range = None;
            }
        }
        applied(app, out, (channel, notes), &set);
    }
    for pick in fired {
        run(app, pick);
    }
    for taken in &unhandled {
        app.run_fired(taken);
    }
    if let Some(((command, params), _)) = dropped {
        app.exec(command, params);
    }
}

/// Runs what the roll reported on `notes` (as this pass showed them) of `channel`, through the
/// `note.*` commands.
fn applied(app: &mut LoopcraftApp, out: PianoRollOutput, (channel, notes): (usize, &[Note]), set: &loopcraft_engine::pianoroll::State) {
    match out.select {
        Some(SelectionChange::Set(ids)) => app.piano.selected = ids.into_iter().map(|id| id as usize).collect(),
        Some(SelectionChange::Toggle(id)) => {
            let selected = &mut app.piano.selected;
            match selected.iter().position(|i| *i as u64 == id) {
                Some(at) => drop(selected.remove(at)),
                None => selected.push(id as usize),
            }
        }
        Some(SelectionChange::Clear) => app.piano.selected.clear(),
        _ => {}
    }
    if let Some(event) = out.edit {
        // The roll previews a resize while it is held; it lands once, when let go of intact.
        if let EditEvent::Commit { after: NoteEdit::Resize { notes, dlen, least, .. }, .. } = &event {
            resize(app, channel, notes, *dlen, *least);
        }
        let mut events = EditEvents::new();
        events.push(event);
        for (edit, key) in crate::gesture::steps(&events, "note") {
            edited(app, channel, edit, key);
        }
    }
    if let Some(event) = out.level {
        let mut events = EditEvents::new();
        events.push(event);
        let lane = app.piano.lane;
        for ((id, frac), key) in crate::gesture::steps(&events, lane.names().1) {
            // Near the centre line, pan and pitch settle on it.
            let frac = if lane.bipolar() && (frac - 0.5).abs() < 0.05 { 0.5 } else { frac };
            let (command, mut params) = lane.set(id as usize, frac);
            params["channel"] = json!(channel);
            if let Some(key) = key {
                params["drag"] = json!(key);
            }
            app.exec(command, params);
        }
    }
    // A key drawn to: on the highlighted scale, when notes snap to it.
    let highlighted = set.highlighted();
    let in_key = |key: u8| match highlighted.filter(|_| set.snap_to_scale) {
        Some((_, tones)) => nearest_in_scale(key, set.root, tones),
        None => key,
    };
    let stamping = set.tool == Tool::Draw && !set.stamp.is_empty();
    let run_scale = highlighted.map_or("major", |(name, _)| name);
    for (t, key, press) in out.place {
        let mut params = json!({"channel": channel, "start": ticks(t), "key": in_key(key), "len": app.piano.note_len});
        if stamping {
            // A stamp is one undo step, and stays selected so a drag moves all of it.
            (params["kind"], params["scale"]) = (json!(set.stamp), json!(run_scale));
            app.piano.selected = app.exec("note.stamp", params).map(|made| indexes_of(&made)).unwrap_or_default();
        } else {
            // Every cell of one press, a paint stroke's first included, is one undo step.
            if set.tool != Tool::Paint {
                app.piano.selected.clear();
            }
            params["drag"] = json!(gesture::drag_key("place", press));
            app.exec("note.add", params);
        }
    }
    if let Some(id) = out.open {
        app.piano.selected = app.piano.group(id as usize);
        open_props(app, notes);
    }
    if !out.erase.is_empty() {
        app.piano.selected.clear();
        let indexes: Vec<usize> = out.erase.iter().map(|id| *id as usize).collect();
        app.exec("note.removeMany", json!({"channel": channel, "indexes": indexes}));
    }
    // A selected note takes the selection with it.
    if let Some(id) = out.mute {
        app.exec("note.mute", json!({"channel": channel, "indexes": app.piano.group(id as usize)}));
    }
    if let Some((id, t)) = out.slice {
        app.exec("note.slice", json!({"channel": channel, "indexes": [id], "tick": ticks(t)}));
    }
    if let Some(other) = out.ghost.filter(|_| !set.ghost_lock) {
        app.exec("channel.select", json!({"channel": other}));
    }
    // One note sounds at a time: a pressed note at its own velocity, a key of the gutter or the
    // grid at the channel's.
    match out.audition {
        Some(Some((key, note))) => app.preview(Some((channel, key)), note.and_then(|id| notes.get(id as usize)).map(|n| n.vel)),
        Some(None) => app.preview(None, None),
        None => {}
    }
    if let Some(height) = out.key_height {
        app.session.view.piano.key_height = height;
    }
}

/// Runs one step of a note edit; `key` is the drag's undo merge key, none for a step of its own.
fn edited(app: &mut LoopcraftApp, channel: usize, edit: NoteEdit, key: Option<String>) {
    // The roll reports the move since the press: under the drag's key the engine applies it to
    // the notes as the drag found them. A resize lands whole on its release ([`resize`]); its other
    // steps are the roll's preview.
    if let NoteEdit::Move { notes, dt, dkey } = edit {
        if notes.is_empty() {
            return;
        }
        let mut params = json!({"channel": channel, "indexes": notes, "dstart": delta(dt), "dkey": i64::from(dkey)});
        if let Some(key) = key {
            params["drag"] = json!(key);
        }
        app.exec("note.edit", params);
    }
}

/// Lands the resize the roll reports let go of: `dlen` more on each of `notes` (what it took hold
/// of: the selection when the grabbed note was in it, that note alone otherwise), as one command
/// and one undo step, none of them shorter than `least` (the grid cell at the grabbed note's
/// start). A note resized alone gives its new length to the notes placed next.
fn resize(app: &mut LoopcraftApp, channel: usize, notes: &[u64], dlen: Tick, least: Tick) {
    let dlen = delta(dlen);
    if notes.is_empty() || dlen == 0 {
        return;
    }
    let indexes: Vec<usize> = notes.iter().map(|id| *id as usize).collect();
    app.exec("note.edit", json!({"channel": channel, "indexes": indexes, "dlen": dlen, "shortest": delta(least).max(1)}));
    if let [note] = notes {
        let id = app.session.project.channels.get(channel).map(|ch| ch.id);
        let resized = id.and_then(|id| shown(&app.session.project, app.session.pattern, id)).and_then(|notes| notes.get(*note as usize)).map(|n| n.len);
        if let Some(len) = resized {
            app.piano.note_len = len;
        }
    }
    // The selection names the notes as the resize left them.
    app.piano.held.keep(&app.session.project);
}

#[cfg(test)]
mod tests {
    use egui::{Pos2, pos2};
    use loopcraft_engine::{Session, View};

    use super::*;
    use crate::rig::Rig;

    /// The piano roll alone on the desk, on the first channel of a new project. Alone, so that all
    /// of it stays on screen when another test makes the interface larger (the preferences are
    /// process-wide).
    fn rig() -> Rig {
        let mut session = Session::default();
        session.view = View { browser: false, channel_rack: false, mixer: false, playlist: false, piano_roll: true, ..View::default() };
        Rig::windows(session, 1.0 / 60.0, |app| app)
    }

    /// Where `key` at `tick` is on the grid: the key's row in the gutter, and the tick on the
    /// view's axis from the gutter's right edge, where the grid begins.
    fn cell(rig: &Rig, tick: u32, key: u8) -> Pos2 {
        let row = rig.rect(&format!("piano.keys.key{key}"));
        let view = &rig.app().piano;
        pos2(row.right() + (tick as f32 - view.scroll()) * view.px_per_tick(), row.center().y)
    }

    /// Where `tick` is on the ruler.
    fn on_ruler(rig: &Rig, tick: u32) -> Pos2 {
        let ruler = rig.rect("piano.ruler");
        let view = &rig.app().piano;
        pos2(ruler.left() + (tick as f32 - view.scroll()) * view.px_per_tick(), ruler.center().y)
    }

    /// A key pressed with `modifiers` held (`"shift"`, `"ctrl"`, `"alt"`).
    fn press(rig: &mut Rig, key: &str, modifiers: &[&str]) {
        let mut params = json!({"key": key});
        for held in modifiers {
            params[*held] = json!(true);
        }
        rig.send("ui.key", params);
    }

    /// The selected channel's notes, in stored order.
    fn notes(rig: &Rig) -> Vec<Note> {
        let session = &rig.app().session;
        let id = session.project.channels[session.channel].id;
        session.project.patterns[0].notes.get(&id).cloned().unwrap_or_default()
    }

    fn steps(rig: &Rig) -> usize {
        rig.app().session.history().0.len()
    }

    /// What a step of the number `field` of the note tool `tool` changes it by.
    fn step_of(tool: &str, field: &str) -> f64 {
        let fields = pianotools::tool(tool).map_or(&[][..], |tool| tool.fields);
        match fields.iter().find(|(key, ..)| *key == field).map(|(.., input)| *input) {
            Some(pianotools::Input::Number(.., step)) => step,
            _ => panic!("{tool} has no number {field}"),
        }
    }

    /// Types `value` over what the dialog's field `field` holds.
    fn type_into(rig: &mut Rig, field: &str, value: f64) {
        rig.click(&format!("piano.dialog.{field}"));
        press(rig, "A", &["ctrl"]);
        rig.text(&value.to_string());
        // Tab leaves the field with its value; Enter would also be the dialog's OK.
        rig.key("Tab");
    }

    /// Picks `option` (`keep`, `on`, `off`) of the dialog's choice `field`.
    fn choose(rig: &mut Rig, field: &str, option: &str) {
        rig.click(&format!("piano.dialog.{field}"));
        rig.click(&format!("piano.dialog.{field}.{option}"));
    }

    #[test]
    fn the_stamp_draws_a_chord_as_one_step_and_drawn_notes_snap_to_the_scale() {
        let mut rig = rig();
        rig.click("piano.stamp");
        rig.click("piano.stamp.8");
        let (chord, intervals) = CHORDS[7];
        assert_eq!(rig.app().session.view.piano.stamp, chord);
        let before = steps(&rig);
        rig.click_at(cell(&rig, 100, 72), json!({}));
        let laid = notes(&rig);
        assert_eq!(laid.len(), intervals.len() + 1, "the whole chord at once");
        assert!(laid.iter().all(|n| n.start == laid[0].start && n.len == laid[0].len), "the chord's notes share a start and a length");
        assert!(laid[0].start <= 100, "the chord starts on the grid at or before the click");
        let keys: Vec<u8> = laid.iter().map(|n| n.key).collect();
        let wanted: Vec<u8> = [0].iter().chain(intervals).map(|i| 72 + i).collect();
        assert_eq!(keys, wanted, "the clicked key and the chord's intervals above it");
        assert_eq!(steps(&rig), before + 1, "one undo step");
        assert_eq!(rig.app().piano.selected, (0..laid.len()).collect::<Vec<_>>(), "and the chord stays selected");

        // The run goes up the highlighted scale; with Snap on, from the nearest key of it.
        rig.click("piano.stamp");
        rig.click(&format!("piano.stamp.{}", CHORDS.len() + 1));
        rig.click("piano.scale.kind");
        rig.click("piano.scale.kind.1");
        rig.click("piano.scale.snap");
        let piano = &rig.app().session.view.piano;
        assert!(piano.snap_to_scale && piano.scale == SCALES[0].0);
        let major = SCALES[0].1;
        let first = laid.len();
        rig.click_at(cell(&rig, 400, 73), json!({}));
        let run: Vec<u8> = notes(&rig)[first..].iter().map(|n| n.key).collect();
        assert!(run.len() > 1, "a run of notes");
        assert_eq!(run[0], nearest_in_scale(73, 0, major), "the run starts on the scale key nearest the click");
        assert!(run.windows(2).all(|pair| pair[0] < pair[1]), "the run climbs: {run:?}");
        assert!(run.iter().all(|key| in_scale(*key, 0, major)), "every key of the run is in C major: {run:?}");

        rig.click("piano.stamp");
        rig.click("piano.stamp.0");
        rig.click_at(cell(&rig, 800, 78), json!({}));
        assert_eq!(notes(&rig).last().map(|n| n.key), Some(77), "F# is not in C major: the note lands on F");
    }

    #[test]
    fn a_note_opens_its_properties_and_the_tools_keep_to_the_time_selection() {
        let mut rig = rig();
        for start in [0, 96, 192, 288] {
            rig.run("note.add", json!({"start": start, "key": 72, "len": 48}));
        }
        // Alt+click: the note's own values, to set.
<<<<<<< HEAD
        let own = notes(&rig)[1].clone();
        rig.click_at(rig.rect("piano.note1").center(), json!({"alt": true}));
        let dialog = rig.app().session.view.piano.dialog.clone().expect("the properties are open");
        assert_eq!((dialog.tool.as_str(), &dialog.params["start"], &dialog.params["muted"]), (PROPS, &json!(own.start), &json!(false)));
        let before = steps(&rig);
        type_into(&mut rig, "velocity", f64::from(own.vel) - step_of(PROPS, "velocity"));
        type_into(&mut rig, "len", f64::from(own.len) + step_of(PROPS, "len"));
        choose(&mut rig, "slide", "on");
        rig.click("piano.dialog.go");
        let changed = notes(&rig)[1].clone();
        assert!(changed.vel < own.vel && changed.len > own.len && changed.slide, "velocity lower, length longer, slide on");
        assert_eq!((rig.app().session.view.piano.dialog.is_none(), steps(&rig)), (true, before + 1), "as one undo step");

        // With a stretch of time selected on the ruler (and no notes), the tools and Select all
        // keep to it.
        rig.h.state_mut().piano.selected.clear();
        rig.drag(on_ruler(&rig, 80), on_ruler(&rig, 230));
        let range = rig.app().session.view.piano.range.expect("the drag selects time");
        let inside = in_range(&notes(&rig), range);
        assert_eq!(inside, [1, 2], "the time selection holds the notes at 96 and 192");
        assert_eq!(rig.app().note_targets(), Some(inside.clone()));
        // The Select tool's click on empty grid puts the focus in the roll without drawing.
        rig.click("piano.tool.select");
        rig.click_at(cell(&rig, 600, 80), json!({}));
        let starts: Vec<u32> = notes(&rig).iter().map(|n| n.start).collect();
        press(&mut rig, "ArrowRight", &["shift"]);
        let moved: Vec<u32> = notes(&rig).iter().map(|n| n.start).collect();
        assert!(moved[1] > starts[1] && moved[1] - starts[1] == moved[2] - starts[2], "the notes in the time selection move a grid step later");
        assert_eq!((moved[0], moved[3]), (starts[0], starts[3]), "the notes outside it stay");
        press(&mut rig, "A", &["ctrl"]);
        assert_eq!(rig.app().piano.selected, in_range(&notes(&rig), range), "Select all keeps to the selected time");
=======
        click_cell(&mut h, 100.0, 60, Modifiers::ALT);
        let dialog = h.state().session.view.piano.dialog.clone().expect("the properties are open");
        assert_eq!((dialog.tool.as_str(), &dialog.params["start"], &dialog.params["muted"]), (PROPS, &json!(96), &json!(false)));
        click(&mut h, "piano.dialog.velocity.less");
        click(&mut h, "piano.dialog.len.more");
        click(&mut h, "piano.dialog.slide.1");
        click(&mut h, "piano.dialog.porta.1");
        click(&mut h, "piano.dialog.go");
        let session = &h.state().session;
        let note = &session.project.patterns[0].notes[&session.project.channels[0].id][1];
        assert_eq!((note.vel, note.len, note.slide, note.porta), (0.73, 54, true, true));
        assert_eq!((session.view.piano.dialog.is_none(), session.history().0.last()), (true, Some(&"Note properties")));
>>>>>>> 0af1bfcd1e28567f1970bfdafb92eea58a83d032

        // Several notes: amounts to change them by, from the menu.
        rig.h.state_mut().piano.selected = vec![0, 3];
        rig.click("piano.tools");
        rig.click("piano.menu.props");
        let opened = rig.app().session.view.piano.dialog.as_ref().map(|d| (d.tool.clone(), d.params["relative"].clone()));
        assert_eq!(opened, Some((PROPS_MANY.to_string(), json!(true))));
        let before = notes(&rig);
        type_into(&mut rig, "start", step_of(PROPS_MANY, "start"));
        choose(&mut rig, "muted", "on");
        eprintln!(
            "DIAG a_note_opens_its_properties_and_the_tools_keep_to_the_time_selection: before Enter focus {:?} dialog {:?}",
            rig.focused(),
            rig.app().session.view.piano.dialog
        );
        press(&mut rig, "Enter", &[]);
        eprintln!(
            "DIAG a_note_opens_its_properties_and_the_tools_keep_to_the_time_selection: after Enter focus {:?} dialog {:?} status {:?}",
            rig.focused(),
            rig.app().session.view.piano.dialog,
            rig.app().status
        );
        let after = notes(&rig);
        for i in [0, 3] {
            assert!(after[i].start > before[i].start && after[i].muted, "selected note {i} later and muted");
        }
        for i in [1, 2] {
            assert_eq!((after[i].start, after[i].muted), (before[i].start, before[i].muted), "note {i} unselected, unchanged");
        }
        // The quick tools and a tool's dialog, by key with the focus in the roll (a click on a
        // selected note keeps the selection) and from the menu.
        rig.click_at(rig.rect("piano.note0").center(), json!({}));
        let count = notes(&rig).len();
        press(&mut rig, "U", &["ctrl"]);
        assert_eq!(notes(&rig).len(), count + 2, "the two selected notes are chopped in two");
        press(&mut rig, "R", &["alt"]);
        assert_eq!(rig.app().session.view.piano.dialog.as_ref().map(|d| d.tool.as_str()), Some("randomize"));
        press(&mut rig, "Escape", &[]);
        rig.h.state_mut().piano.selected.clear();
        rig.h.state_mut().session.view.piano.range = None;
        let count = notes(&rig).len();
        rig.click("piano.tools");
        rig.click("piano.menu.dialog.thin");
        rig.click("piano.dialog.go");
        assert!(notes(&rig).len() < count && rig.app().session.view.piano.dialog.is_none(), "thinning took notes out");

        // The selection names notes by their place. When the notes change behind the roll (here
        // one goes and another comes, which leaves as many as before) it lets go of them.
        rig.h.state_mut().piano.selected = vec![0, 1];
        rig.frames(1);
        assert_eq!(rig.app().piano.selected, [0, 1]);
        let count = notes(&rig).len();
        rig.run("note.remove", json!({"index": 0}));
        rig.run("note.add", json!({"start": 960, "key": 84}));
        assert!(notes(&rig).len() == count && rig.app().piano.selected.is_empty());
    }

    #[test]
<<<<<<< HEAD
    fn a_shift_arrow_moves_the_keyboard_cursor_while_it_shows_and_the_selection_otherwise() {
        let mut rig = rig();
        for start in [0, 96] {
            rig.run("note.add", json!({"start": start, "key": 60, "len": 48}));
=======
    fn the_slide_and_porta_switches_draw_their_notes_and_the_tools_menu_flips_them() {
        let mut h = harness();
        let kinds = |h: &Harness<'_, LoopcraftApp>| {
            let session = &h.state().session;
            session.project.patterns[0].notes[&session.project.channels[0].id].iter().map(|n| (n.slide, n.porta)).collect::<Vec<_>>()
        };
        let porta = |h: &Harness<'_, LoopcraftApp>| kinds(h).iter().map(|k| k.1).collect::<Vec<_>>();
        click(&mut h, "piano.porta");
        assert!(h.state().session.view.piano.porta);
        click_cell(&mut h, 100.0, 60, Modifiers::NONE);
        // Painted notes too, every one of the run.
        click(&mut h, "piano.tool.paint");
        let (from, to) = (cell(&h, 200.0, 62), cell(&h, 300.0, 62));
        drag(&mut h, from, to);
        let painted = porta(&h);
        assert!(painted.len() > 2 && painted.iter().all(|on| *on), "{painted:?}");
        click(&mut h, "piano.tool.draw");
        click(&mut h, "piano.porta");
        click_cell(&mut h, 500.0, 64, Modifiers::NONE);
        assert_eq!(porta(&h).last(), Some(&false), "switched off, plain notes again");
        // The note tools flip the selection.
        h.state_mut().piano.selected = vec![0];
        click(&mut h, "piano.tools");
        click(&mut h, "piano.menu.porta");
        assert_eq!(porta(&h).first(), Some(&false));
        assert_eq!(h.state().session.history().0.last(), Some(&"Portamento notes"));
        // Slide, next to Porta, draws slide notes; the two take over from each other.
        h.state_mut().piano.selected.clear();
        click(&mut h, "piano.porta");
        click(&mut h, "piano.slide");
        let set = &h.state().session.view.piano;
        assert!(set.slide && !set.porta, "one kind of note at a time");
        click_cell(&mut h, 700.0, 66, Modifiers::NONE);
        assert_eq!(kinds(&h).last(), Some(&(true, false)));
        click(&mut h, "piano.porta");
        let set = &h.state().session.view.piano;
        assert!(!set.slide && set.porta);
    }

    #[test]
    fn ghost_notes_are_grabbed_only_when_unlocked_and_the_strip_switches_channel() {
        let mut h = harness();
        h.state_mut().exec("note.add", json!({"channel": 2, "start": 96, "key": 64, "len": 96}));
        h.run_steps(2);
        // Locked, a click on a ghost draws through it.
        click_cell(&mut h, 120.0, 64, Modifiers::NONE);
        assert_eq!((h.state().session.channel, notes(&h)), (0, vec![(120, 48, 64)]));
        click(&mut h, "piano.ghosts.lock");
        assert!(!h.state().session.view.piano.ghost_lock);
        click_cell(&mut h, 180.0, 64, Modifiers::NONE);
        assert_eq!((h.state().session.channel, notes(&h)), (2, vec![(96, 96, 64)]), "unlocked, it edits the ghost's channel");
        click(&mut h, "piano.channel");
        click(&mut h, "piano.channel.1");
        assert_eq!(h.state().session.channel, 1);
        // The view: key rows grow within their limits, and the pattern is zoomed to fit.
        for _ in 0..8 {
            click(&mut h, "piano.view");
            click(&mut h, "piano.view.taller");
>>>>>>> 0af1bfcd1e28567f1970bfdafb92eea58a83d032
        }
        rig.h.state_mut().piano.selected = vec![0, 1];
        // Tab brings the keyboard to the roll: its cursor shows, and Shift and an arrow are the
        // cursor's, which selects from where it stood.
        for _ in 0..40 {
            if rig.focused().as_deref() == Some("piano") {
                break;
            }
            rig.key("Tab");
        }
        assert_eq!(rig.focused().as_deref(), Some("piano"), "Tab reaches the roll");
        let (starts, cursor) = (notes(&rig).iter().map(|n| n.start).collect::<Vec<_>>(), rig.app().piano.cursor);
        press(&mut rig, "ArrowRight", &["shift"]);
        assert_eq!(notes(&rig).iter().map(|n| n.start).collect::<Vec<_>>(), starts, "no note moved");
        assert!(rig.app().piano.cursor.0 > cursor.0, "the cursor went a step later");
        assert_eq!(rig.app().piano.selected, [0], "and selects the note it swept over");
    }

    /// Guards how a resize lands: once, on release, as one `note.edit` on every note it took hold
    /// of (the whole selection, each by as much), one undo step, and never shorter than a grid cell.
    #[test]
    fn a_resize_lands_once_on_the_whole_selection_and_stops_at_a_grid_cell() {
        let mut rig = rig();
        for (start, key) in [(0, 60), (192, 64)] {
            rig.run("note.add", json!({"start": start, "key": key, "len": 96}));
        }
        rig.h.state_mut().piano.selected = vec![0, 1];
        rig.frames(1);
        // The first note's right edge, dragged out to the second note's start.
        let edge = |rig: &Rig| {
            let note = rig.rect("piano.note0");
            pos2(note.right() - 1.0, note.center().y)
        };
        let before = steps(&rig);
        rig.drag(edge(&rig), cell(&rig, 192, 60));
        let lens: Vec<u32> = notes(&rig).iter().map(|n| n.len).collect();
        assert!(lens[0] > 96 && lens[0] == lens[1], "both selected notes grew, by as much: {lens:?}");
        assert_eq!(steps(&rig), before + 1, "as one undo step");
        // Alone, and dragged back onto its start, the grabbed note keeps a grid cell.
        rig.h.state_mut().piano.selected.clear();
        rig.frames(1);
        rig.drag(edge(&rig), cell(&rig, 0, 60));
        let cell_len = rig.app().snap_grid(STEP, rig.app().session.project.bar_ticks()).max(1);
        assert_eq!(notes(&rig).iter().map(|n| n.len).collect::<Vec<_>>(), [cell_len, lens[1]], "the other note is left alone");
    }
}
