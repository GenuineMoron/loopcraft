//! The playlist: the pattern picker, the song's tracks with their headers and clip lanes, the bar
//! ruler, the marker and tempo lanes and the overview, on one time axis. The tool strip in the
//! panel's header ([`tools`]) picks what the pointer does in the lanes; the panel's own keys (the
//! clipboard, duplicate, crossfade, split, the cell cursor's moves) work while the focus is in it.
//!
//! Ctrl+drag on the ruler sets the loop region and Shift+drag selects time (a click with either
//! clears it); a right-click on the selected time opens its menu, anywhere else on the ruler it
//! adds a marker. An audio clip stretches with Shift on its end and slides what it plays under it
//! with Ctrl+Alt in its body.

<<<<<<< HEAD
use std::cell::Cell;
use std::sync::Arc;

use craft::behavior::ScrollPos;
use craft::behavior::geometry::SnapSuspend;
use craft::keymap::Mods;
use craft::time::{Tick, TimeRange};
use craft::timeline::ui::cell_cursor::{self, CellMove};
use craft::timeline::ui::stack::{LANE, Tracks};
use craft::timeline::ui::{
    AltWheel, ClipLane, ClipMenu, DivisionLook, DropHover, DropPreview, HeaderColumns, HeaderLayout, Overlay, RangeGrab, RulerSpan, TimeKeys,
    TimelineDropLayer, TimelineRow, TimelineRuler, TimelineRulerResponse, TimelineTool, TimelineView, TimelineWords, TopStrip, TrackRow, TrackStack,
};
use craft::timeline::{ClipId, FollowMode, SnapTargets, TimeDivisions, TimeView, TrackId, TrackInfo, TrackKind, ValueLineInfo, snap_floor};
use craft::ui::contract::overlay::Anchor;
use craft::ui::contract::{
    Bind, CollectionEvent, CollectionResponse, CommandSet, Commands as _, Entry, Props as _, Show as _, ShowCollection as _, ShowContainer as _, Sizing,
};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::menu::{Menu, MenuRow, menu_rows};
use craft::ui::runtime::commands::{CommandScope, CommandState, EditCommands};
use craft::ui::runtime::env::{Env, with_env};
use egui::{Pos2, Rect, Response, Ui, Vec2};
use loopcraft_engine::Held;
use loopcraft_project::{ClipSource, MAX_TICK, Project};
=======
use egui::{Align2, Key, Modifiers, PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use loopcraft_engine::{Held, prefs};
use loopcraft_project::{CLIP_GAIN_DB, Channel, ClipSource, FadeCurve, Project, Section, TRACK_H, TRACK_HEIGHTS, Track};
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
use serde_json::{Value, json};

use crate::grid::{self, MusicGrid};
use crate::widgets::built_apart;
use crate::{DragPayload, LoopcraftApp, markerlane, overview, tempolane};

pub(crate) use loopcraft_engine::views::Tool;

mod clips;
mod strip;
mod tracks;

/// The playlist panel's command scope: its own chords and the standard edit keys go to it while
/// the focus is inside it.
pub(crate) const SCOPE: CommandScope = CommandScope::new("playlist");

/// The points a tick of song is drawn across in a new playlist.
const ZOOM_AT_START: f64 = 0.165;

/// The ruler's sweeps: Ctrl (the platform's command key) drags the loop region, Shift the time
/// selection.
const SWEEPS: [(Mods, RulerSpan); 2] = [(Mods::CMD, RulerSpan::WorkArea), (Mods::SHIFT, RulerSpan::InOut)];

/// The selected time's menu: its rows' labels and the commands they run through
/// [`LoopcraftApp::time_command`]; an empty label is a separator.
const TIME_MENU: [(&str, &str); 11] = [
    ("Cut", "playlist.cutTime"),
    ("Copy", "playlist.copyTime"),
    ("Paste", "playlist.pasteTime"),
    ("Delete", "playlist.deleteTime"),
    ("", ""),
    ("Insert silence", "playlist.insertSilence"),
    ("Loop", "playlist.loopSelection"),
    ("Select clips", "playlist.selectClipsInTime"),
    ("Zoom", "playlist.zoomSelection"),
    ("", ""),
    ("Deselect", "playlist.selectTime"),
];

/// The playlist's own chords, taken in [`SCOPE`]. Ctrl is the platform's command key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, CommandSet)]
#[command(prefix = "playlist", scope = "playlist")]
enum PlaylistCommand {
    #[command(label = "Duplicate selected clips", default = "Cmd+D", default = "Cmd+B")]
    DuplicateSelected,
    #[command(label = "Crossfade selected clips", default = "Cmd+F")]
    CrossfadeSelected,
    #[command(label = "Split selected clips at the playhead", default = "Cmd+E")]
    SplitSelected,
    #[command(label = "Paste time at the playhead", default = "Cmd+Shift+V")]
    PasteTimeHere,
    #[command(label = "Move clips a cell earlier", default = "Alt+ArrowLeft")]
    NudgeEarlier,
    #[command(label = "Move clips a cell later", default = "Alt+ArrowRight")]
    NudgeLater,
    #[command(label = "Move clips a bar earlier", default = "Cmd+Alt+ArrowLeft")]
    NudgeBarEarlier,
    #[command(label = "Move clips a bar later", default = "Cmd+Alt+ArrowRight")]
    NudgeBarLater,
    #[command(label = "Move clips a track up", default = "Alt+ArrowUp")]
    NudgeUp,
    #[command(label = "Move clips a track down", default = "Alt+ArrowDown")]
    NudgeDown,
    #[command(label = "Lengthen clips by a cell", default = "Equal", default = "Shift+Equal")]
    Lengthen,
    #[command(label = "Shorten clips by a cell", default = "Minus")]
    Shorten,
}

impl PlaylistCommand {
    const ALL: [PlaylistCommand; 12] = [
        PlaylistCommand::DuplicateSelected,
        PlaylistCommand::CrossfadeSelected,
        PlaylistCommand::SplitSelected,
        PlaylistCommand::PasteTimeHere,
        PlaylistCommand::NudgeEarlier,
        PlaylistCommand::NudgeLater,
        PlaylistCommand::NudgeBarEarlier,
        PlaylistCommand::NudgeBarLater,
        PlaylistCommand::NudgeUp,
        PlaylistCommand::NudgeDown,
        PlaylistCommand::Lengthen,
        PlaylistCommand::Shorten,
    ];
}

/// The standard edit commands the panel takes for its clips.
const EDITS: [EditCommands; 5] = [EditCommands::Cut, EditCommands::Copy, EditCommands::Paste, EditCommands::SelectAll, EditCommands::Delete];

/// A command the panel's scope took this pass.
#[derive(Clone, Copy)]
enum Fired {
    Edit(EditCommands),
    Own(PlaylistCommand),
}

/// The track menu while it is open: the track, where it hangs, and whether it opened from the
/// colour strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TrackMenu {
    /// The track's index.
    pub track: usize,
    /// Where the menu hangs.
    pub at: Rect,
    /// It opened from the colour strip.
    pub colour: bool,
}

/// The clip menu while it is open: the clip, the song position it was opened at and where it hangs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ClipMenuAt {
    /// The clip's index.
    pub clip: usize,
    /// The song position the menu was opened at.
    pub at: Tick,
    /// Where the menu hangs.
    pub rect: Rect,
}

/// What the playlist keeps between passes.
pub(crate) struct View {
    /// The time axis, bound to the timeline and its overview.
    pub view: TimeView,
    /// The keyboard's cell cursor: a time and a track (`TrackId` is the track's index).
    pub cursor: (Tick, TrackId),
    /// How far the tracks are scrolled down (`TrackStack::scroll`).
    pub track_scroll: ScrollPos,
    /// The automation clip a click on the grid places, instead of the selected pattern.
    pub source: Option<usize>,
    /// Selected clip indexes, valid for the clips of the project `held` keeps.
    pub selected: Vec<usize>,
    /// The key of the clip move or trim in progress, and how far it has been applied (ticks, tracks).
    pub dragged: Option<(String, i64, i64)>,
    /// The key of the Alt+wheel turn over a track header in progress, and the pointed track's height when it began.
    pub turn: Option<(String, f32)>,
    /// The project whose clips the selection names: kept by the commands that leave the clips in
    /// their places ([`LoopcraftApp::clip_command`]), so that anything else that changes the
    /// clips (a delete, an undo, a command from elsewhere) lets the selection go.
    held: Held,
    /// Where a selection made with Shift and the cell cursor began (a tick and a track).
    anchor: Option<(u32, usize)>,
    /// The open track menu.
    pub track_menu: Option<TrackMenu>,
    /// The open clip menu.
    pub clip_menu: Option<ClipMenuAt>,
    /// Where the selected time's menu hangs while it is open.
    time_menu: Option<Pos2>,
}

impl Default for View {
    fn default() -> Self {
        View {
            view: TimeView::new(Tick::ZERO, ZOOM_AT_START / grid::tick(1.0).seconds()),
            cursor: (Tick::ZERO, TrackId(0)),
            track_scroll: ScrollPos::default(),
            source: None,
            selected: Vec::new(),
            dragged: None,
            turn: None,
            held: Held::default(),
            anchor: None,
            track_menu: None,
            clip_menu: None,
            time_menu: None,
        }
    }
}

impl View {
    /// The first tick the grid shows.
    pub fn scroll(&self) -> f32 {
        grid::app_tick(self.view.start)
    }

    /// Points a tick.
    pub fn px_per_tick(&self) -> f32 {
        (self.view.points_per_second * grid::tick(1.0).seconds()) as f32
    }
}

impl LoopcraftApp {
    /// Runs a command that leaves the clips in place or adds some, keeping the selection: on the
    /// clips the command reports having made, else where it was.
    pub(crate) fn clip_command(&mut self, command: &str, params: Value) -> Option<Value> {
        let result = self.exec(command, params)?;
        // New clips go to the end of the list, so the selected indexes still hold.
        self.playlist.held.keep(&self.session.project);
        if let Some(made) = result["clips"].as_array() {
            self.playlist.selected = made.iter().filter_map(Value::as_u64).map(|i| i as usize).collect();
        }
        Some(result)
    }

    /// Places the picker's choice (the selected pattern, or an automation clip) on a track.
    pub(crate) fn place_clip(&mut self, track: usize, start: u32, drag: Option<&str>) -> Option<usize> {
        let mut params = json!({"track": track, "start": start});
        if let Some(automation) = self.playlist.source {
            params["automation"] = json!(automation);
        }
        if let Some(key) = drag {
            params["drag"] = json!(key);
        }
        self.clip_command("playlist.addClip", params)?["clip"].as_u64().map(|i| i as usize)
    }

    /// Runs a command on the selected time. One that takes time out of the song renumbers the
    /// clips, so the clip selection goes; the others keep it, or hand over the clips they name.
    pub(crate) fn time_command(&mut self, command: &str) {
        if matches!(command, "playlist.cutTime" | "playlist.deleteTime") {
            self.playlist.selected.clear();
        }
        self.clip_command(command, json!({}));
    }
}

/// What `playlist.crossfade` is asked to cross over: one clip with its neighbours, or several with each other.
pub(super) fn crossing(clips: &[usize]) -> Value {
    if let [one] = clips { json!({"clip": one}) } else { json!({"clips": clips}) }
}

<<<<<<< HEAD
=======
/// A row of the pattern picker: its colour as a tab at the left end; filled under the pointer;
/// chosen, outlined in the accent with a mark at the edge of the list.
fn picked(p: &egui::Painter, picker: Rect, row: Rect, selected: bool, hovered: bool, color: egui::Color32) {
    if selected || hovered {
        p.rect_filled(row, t::RADIUS_SMALL, t::WINDOW_TITLE());
    }
    p.rect_filled(Rect::from_min_size(row.min + vec2(5.0, 9.0), vec2(3.0, row.height() - 18.0)), 1.5, color);
    if selected {
        p.rect_stroke(row, t::RADIUS_SMALL, Stroke::new(1.0, t::ACCENT()), StrokeKind::Inside);
        let y = row.center().y;
        p.add(Shape::convex_polygon(
            vec![pos2(picker.left(), y), pos2(picker.left() + 6.0, y - 5.0), pos2(picker.left() + 6.0, y + 5.0)],
            t::ACCENT(),
            Stroke::NONE,
        ));
    }
}

/// What [`track_menu`] answers for Rename…: a command no command has.
const RENAME: &str = "";

/// Opens a pattern for editing and brings its editor forward: what a double-click on a pattern clip
/// or a picker row (or Enter on one) does. One with notes the channel rack cannot edit as steps
/// (melodic notes, or steps past the last button a row has) opens in the piano roll, on the first
/// channel that has such notes; one the rack can edit opens there, unless the user always wants the
/// piano roll (then on the first channel with notes). Without notes on any channel the selected one
/// stays. A rack whose group filter hides every channel with notes in the pattern shows them all.
fn open_pattern(app: &mut LoopcraftApp, project: &Project, index: usize) {
    app.playlist.source = None;
    app.exec("pattern.select", json!({"pattern": index}));
    let notes = project.patterns.get(index).map(|pat| &pat.notes);
    let of = |ch: &Channel| notes.and_then(|n| n.get(&ch.id)).filter(|n| !n.is_empty());
    // How many step buttons a rack row has: once for the pattern, not for every channel it plays.
    let steps = rack::steps_of(project, index);
    let melodic = project.channels.iter().position(|ch| of(ch).is_some_and(|n| !rack::fits(steps, n)));
    let played: Vec<usize> = project.channels.iter().enumerate().filter(|(_, ch)| of(ch).is_some()).map(|(i, _)| i).collect();
    if let Some(channel) = melodic.or_else(|| played.first().copied()) {
        app.exec("channel.select", json!({"channel": channel}));
    }
    if melodic.is_some() || prefs::always_piano_roll() {
        app.show_window(crate::Panel::PianoRoll);
        return;
    }
    if !played.is_empty() && !rack::shown(&app.session).iter().any(|i| played.contains(i)) {
        app.exec("channel.filter", json!({}));
    }
    app.show_window(crate::Panel::Rack);
}

/// The hints of a picker row and of its open key, `piano` when the user always wants the piano roll
/// (see [`open_pattern`]). The row's gesture to open comes first, so that a narrow hint bar still
/// shows it and what it does.
fn open_hints(piano: bool) -> (&'static str, &'static str) {
    if piano {
        ("Pattern: double-click (or Enter) to open it in the piano roll, click (or Space) to select it for placing", "Open for editing in the piano roll")
    } else {
        (
            "Pattern: double-click (or Enter) to open its editor, click (or Space) to select it for placing",
            "Open for editing: in the channel rack when it is only steps, else in the piano roll",
        )
    }
}

/// The menu of track `i` (`playlist.track<i>.menu.<item>`), from a right-click on its name or a
/// click on its menu key: the command chosen and its parameters ([`RENAME`] to rename it).
fn track_menu(app: &mut LoopcraftApp, ui: &mut Ui, project: &Project, i: usize, track: &Track) -> Option<(&'static str, Value)> {
    let menu = format!("playlist.track{i}.menu");
    let on = |key: &str, value: Value| json!({"track": i, key: value});
    let mut action = None;
    if widgets::menu_item(app, ui, &menu, "rename", "Rename…", true) {
        action = Some((RENAME, Value::Null));
    }
    if let Some(color) = widgets::color_menu(app, ui, &menu, track.color, "Track colour") {
        action = Some(("playlist.track", on("color", json!(color))));
    }
    let last = i + 1 == project.tracks.len();
    let armed = app.session.view.arrange.armed == Some(i);
    for (item, label, enabled, command, params) in [
        ("", "", true, "", Value::Null),
        ("mute", if track.muted { "Unmute" } else { "Mute" }, true, "playlist.track", on("muted", json!(!track.muted))),
        ("solo", "Solo", true, "playlist.soloTrack", json!({"track": i})),
        ("arm", "Arm for recording", !armed, "playlist.armTrack", json!({"track": i})),
        ("lock", if track.locked { "Unlock from content" } else { "Lock to content" }, true, "playlist.track", on("locked", json!(!track.locked))),
        // A frozen track plays one audio clip in place of its clips, which wait behind it.
        if project.clips.iter().any(|c| c.track == i && c.audio.frozen != 0) {
            ("unfreeze", "Unfreeze", true, "playlist.unfreezeTrack", json!({"track": i}))
        } else {
            ("freeze", "Freeze to audio", true, "playlist.freezeTrack", json!({"track": i, "background": true}))
        },
        ("", "", true, "", Value::Null),
        ("insert", "Insert track above", true, "playlist.insertTrack", json!({"track": i})),
        ("delete", "Delete track", project.tracks.len() > 1, "playlist.deleteTrack", json!({"track": i})),
        ("moveUp", "Move up", i > 0, "playlist.moveTrack", on("to", json!(i.saturating_sub(1)))),
        ("moveDown", "Move down", !last, "playlist.moveTrack", on("to", json!(i + 1))),
        ("", "", true, "", Value::Null),
    ] {
        if item.is_empty() {
            ui.separator();
        } else if widgets::menu_item(app, ui, &menu, item, label, enabled) {
            action = Some((command, params));
        }
    }
    // The heights by name; Alt+wheel over the track gives any other.
    let entry = widgets::sub_menu(ui, "Height", |ui| {
        for (name, points) in TRACK_HEIGHTS {
            let label = format!("{}{}", name.get(..1).unwrap_or_default().to_uppercase(), name.get(1..).unwrap_or_default());
            let row = widgets::MenuRow::new(label.as_str()).mark(widgets::Mark::Radio(track.height == points));
            if widgets::menu_entry(app, ui, &menu, name, &label, row, true) {
                action = Some(("playlist.trackHeight", json!({"track": i, "height": points})));
            }
        }
    });
    widgets::submenu(app, ui, &format!("{menu}.height"), "Height", &entry);
    action
}

/// The notches the wheel turned this frame with Alt held (a line of scrolling is one; up is more),
/// and whether Shift was held too.
fn alt_wheel(ui: &Ui) -> (f32, bool) {
    let line = ui.ctx().options(|o| o.input_options.line_scroll_speed).max(1.0);
    ui.input(|i| {
        i.events.iter().fold((0.0, false), |(sum, every), event| match event {
            egui::Event::MouseWheel { unit, delta, modifiers, .. } if modifiers.alt => {
                let turned = delta.x + delta.y;
                let notches = match unit {
                    egui::MouseWheelUnit::Line => turned,
                    egui::MouseWheelUnit::Point => turned / line,
                    egui::MouseWheelUnit::Page => turned * 3.0,
                };
                (sum + notches, every || modifiers.shift)
            }
            _ => (sum, every),
        })
    })
}

>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
pub(crate) fn clip_name(project: &Project, source: &ClipSource) -> (String, [u8; 3]) {
    match source {
        ClipSource::Pattern { index } => project.patterns.get(*index).map_or(("?".into(), [90, 90, 90]), |p| (p.name.clone(), p.color)),
        ClipSource::Audio { channel } => project.channels.iter().find(|c| c.id == *channel).map_or(("?".into(), [90, 90, 90]), |c| (c.name.clone(), c.color)),
        ClipSource::Automation { index } => project.automation.get(*index).map_or(("?".into(), [90, 90, 90]), |a| (a.name.clone(), a.color)),
    }
}

/// Framework time of song position `t`.
fn at(t: u32) -> Tick {
    grid::tick(t as f32)
}

/// The song position of framework time `t`, held to the ticks a clip can have.
fn ticks(t: Tick) -> u32 {
    grid::app_tick(t).round().clamp(0.0, MAX_TICK as f32) as u32
}

/// Slip's chord, Ctrl+Alt (Ctrl is the platform's command key): held over a clip's body, it slides
/// what the clip plays under it.
const SLIP: Mods = Mods { cmd: true, alt: true, ..Mods::NONE };

/// The lane for the strip's `tool`: the slicer cuts, the others select and move. Stretch (Shift on
/// an end) and Slip ([`SLIP`] in the body) are modifiers of the pointer tools, and tools of the
/// lane, which takes them at its own press; Slip's chord is the more specific, so it goes first.
fn with_tool<'a>(lane: ClipLane<'a>, tool: Tool) -> ClipLane<'a> {
    match tool {
        Tool::Slice => lane.tool(TimelineTool::Razor),
        Tool::Draw | Tool::Select => {
            lane.tool(TimelineTool::Selection).modifier_tool(SLIP, TimelineTool::Slip).modifier_tool(Mods::SHIFT, TimelineTool::RateStretch)
        }
        _ => lane.tool(TimelineTool::Selection),
    }
}

/// The clips on `track` at `tick` (frozen originals left out), with the groups they are in.
fn clips_at(project: &Project, track: usize, tick: u32) -> Vec<usize> {
    let under = project.clips.iter().enumerate().filter(|(_, c)| !c.frozen_original() && c.track == track && (c.start..c.end()).contains(&tick));
    loopcraft_engine::workspace::grouped(project, under.map(|(i, _)| i).collect())
}

/// The playlist panel's header controls: the tool strip and the pattern picker's switches.
pub(crate) fn tools(app: &mut LoopcraftApp, ui: &mut Ui) {
    strip::tools(app, ui);
}

/// The playlist panel's body: the picker beside the overview, the ruler, the marker and tempo
/// lanes and the tracks, in the panel's command scope.
pub(crate) fn show(app: &mut LoopcraftApp, ui: &mut Ui) {
    let project = app.session.project.clone();
    // The selection names clips by index: it holds only while no clip left or changed place.
    if app.playlist.held.stale(&project, |then, now| then.clips == now.clips) {
        app.playlist.selected.clear();
        app.playlist.clip_menu = None;
    }
    // Patterns ▸ Select in playlist: the engine names the clips, the selection is kept here.
    if let Some(clips) = app.session.view.composer.select.take() {
        app.playlist.selected = clips;
    }
<<<<<<< HEAD
=======

    // The tools in the title bar (the one in hand is view state: `inspect` shows it), then the follow toggle.
    let strip = app.dock.bar;
    let rect = full;
    let key_at = |slot: f32| Rect::from_center_size(pos2(strip.left() + 11.0 + 22.0 * slot, strip.center().y), vec2(21.0, 21.0));
    for (slot, (tool, name, hint)) in TOOLS.into_iter().enumerate() {
        let active = app.session.view.arrange.tool == tool;
        if widgets::strip_button(app, ui, &p, &format!("playlist.tool.{name}"), key_at(slot as f32), Some(widgets::tool_icon(tool)), active, hint).clicked() {
            app.session.view.arrange.tool = tool;
        }
    }
    let follow = app.session.record.auto_scroll;
    let hint = "Follow the playhead: scroll along while the song plays";
    if widgets::strip_button(app, ui, &p, "playlist.follow", key_at(TOOLS.len() as f32 + 0.4), Some(Icon::Follow), follow, hint).clicked() {
        app.exec("options.autoScroll", json!({}));
    }
    // The zooms, then the switch of the tempo and signature lane: keys with a caption.
    let lane_on = app.session.view.arrange.tempo_lane;
    let captioned = [
        ("playlist.zoom.fit", "FIT", "Zoom to fit the song", "playlist.zoomFit", false),
        ("playlist.zoom.selection", "SEL", "Zoom to the selected clips or time", "playlist.zoomSelection", false),
        (
            "playlist.tempoLane",
            "BPM",
            "Tempo and time signature lane: the tempo along the song and its changes of signature, under the ruler",
            "playlist.tempoLane",
            lane_on,
        ),
    ];
    let keys = captioned.len() as f32;
    for (n, (id, caption, label, command, on)) in captioned.into_iter().enumerate() {
        let key = Rect::from_min_size(key_at(TOOLS.len() as f32 + 1.6).min + vec2(33.0 * n as f32, 0.0), vec2(31.0, 21.0));
        let resp = widgets::strip_button(app, ui, &p, id, key, None, on, &widgets::shortcut_hint(label, command));
        p.text(key.center(), Align2::CENTER_CENTER, caption, font(10.5), if on { t::TEXT_DARK() } else { t::TEXT_DIM() });
        if resp.clicked() {
            app.exec(command, json!({"clips": app.playlist.selected}));
        }
        app.dock.tools_end(key.right() + 4.0, strip.right());
    }
    let key = Rect::from_min_size(key_at(TOOLS.len() as f32 + 1.6).min + vec2(33.0 * keys + 6.0, 0.0), vec2(44.0, 21.0));
    // (Where the bar has room for it: the window keys come first.)
    if key.right() <= strip.right() {
        arrangements(app, ui, &p, key, &project);
        app.dock.tools_end(key.right() + 4.0, strip.right());
    }
    let tool = app.session.view.arrange.tool;
    let (ctrl, shift, alt) = ui.input(|i| (i.modifiers.command, i.modifiers.shift, i.modifiers.alt));

    // Pattern picker. To the keyboard its rows are one Tab stop, walked by Up and Down, as are the
    // track headers (a column each for the name, the padlock, the arm light and the mute light).
    // (The grid keeps the room it needs: a narrow playlist has a narrower picker.)
    let picker = Rect::from_min_size(rect.min, vec2((rect.width() - HEAD_W - 400.0).clamp(PICK_MIN, PICK_W), rect.height()));
    let (listed, headed) = (egui::Id::new("playlist.picker"), egui::Id::new("playlist.heads"));
    let item = |row: usize| focus::Cell::at(listed, 0, row).stop(listed);
    p.rect_filled(picker, 0.0, t::INSET());
    let (row_hint, key_hint) = open_hints(prefs::always_piano_roll());
    for (i, pat) in project.patterns.iter().enumerate() {
        let row = Rect::from_min_size(picker.min + vec2(6.0, 6.0 + PICK_ROW * i as f32), vec2(picker.width() - 12.0, PICK_ROW - 3.0));
        if row.bottom() > picker.bottom() {
            break;
        }
        // From the keyboard Space selects the focused row, as a click does, and Enter opens it, as a
        // double-click does. (Which key pressed it is read before the press spends the key.)
        let enter = ui.input(|i| i.modifiers.is_none() && i.key_pressed(Key::Enter));
        let resp = widgets::hit(app, ui, &format!("playlist.pattern{i}"), row, Sense::click(), row_hint);
        app.focus.cell(ui, resp.id, item(i));
        let selected = app.session.pattern == i && app.playlist.source.is_none();
        // To a screen reader the row is the pattern by name, a button that is pressed while the
        // pattern is the one selected for placing (pressing it selects it).
        widgets::access(app, ui, resp.id, |node| {
            node.set_label(pat.name.as_str());
            node.set_toggled(selected.into());
        });
        picked(&p, picker, row, selected, resp.contains_pointer(), t::rgb_of(pat.color));
        // The key at its right end opens it, as a double-click does: a control of its own, so that
        // assistive technology, which presses a row, can open one as well as select it.
        let key = Rect::from_center_size(pos2(row.right() - PICK_ROW / 2.0, row.center().y), vec2(20.0, 20.0));
        let name = Rect::from_min_max(row.min + vec2(15.0, 0.0), pos2(key.left() - 2.0, row.bottom()));
        widgets::label(&p, name, &pat.name, 13.5, if selected { t::TEXT() } else { t::TEXT_DIM() });
        let lit = selected || resp.contains_pointer();
        let open =
            widgets::bare_button(app, ui, &format!("playlist.pattern{i}.open"), key, Icon::Draw, false, if lit { t::TEXT() } else { t::TEXT_DIM() }, key_hint);
        app.focus.cell(ui, open.id, focus::Cell::at(listed, 1, i).stop(listed));
        widgets::access(app, ui, open.id, |node| node.set_label(format!("Open {} for editing", pat.name)));
        let keyed = resp.clicked() && !resp.clicked_by(PointerButton::Primary);
        if resp.double_clicked() || keyed && enter || open.clicked() {
            open_pattern(app, &project, i);
        } else if resp.clicked() {
            app.playlist.source = None;
            app.exec("pattern.select", json!({"pattern": i}));
        }
    }
    // Automation clips follow the patterns in the picker.
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
    app.playlist.source = app.playlist.source.filter(|i| *i < project.automation.len());

    let bar = project.bar_ticks();
    let divisions: Arc<dyn TimeDivisions> = Arc::new(MusicGrid::song(&project, app.session.view.snap));
    let platform = craft::keymap::egui::platform(ui.ctx());
    let mods = craft::ui::runtime::pointer::mods(ui.ctx());
    let mut targets = SnapTargets::new();
    targets.grid(Arc::clone(&divisions));
    // Alt takes edits off the grid.
    targets.suspend(SnapSuspend::Alt.is_held(mods, platform));
    let tool = app.session.view.arrange.tool;

    // In pattern mode the playlist shows no playhead.
    let song_mode = app.session.song_mode;
    let song_tick = app.transport.tick as u32;
    let playhead = song_mode.then(|| at(song_tick));
    let follow = if song_mode && app.session.record.auto_scroll { FollowMode::Page } else { FollowMode::None };
    let playing = app.transport.playing;
    let end = at(project.song_len().saturating_add(bar.saturating_mul(8)));
    let show_range = app.session.view.arrange.show.take().map(|(from, to)| TimeRange::from_bounds(at(from), at(to.max(from.saturating_add(1)))));
    let lane_on = app.session.view.arrange.tempo_lane;
    let marks = markerlane::shown(&project, lane_on);
    let time = app.session.view.arrange.time;
    let in_out = time.map_or((None, None), |(from, to)| (Some(at(from)), Some(at(to) - at(1))));
    let loop_range = app.session.loop_range.map(|(from, to)| TimeRange::from_bounds(at(from), at(to)));
    let selection: Vec<ClipId> = app.playlist.selected.iter().map(|i| ClipId(*i as u64)).collect();
    let track_rows = tracks::rows(&project, app.session.view.arrange.armed);
    let infos: Vec<TrackInfo<'_>> = track_rows.infos();
    let rows: Vec<TrackId> = infos.iter().map(|track| track.id).collect();
    let cursor_before = app.playlist.cursor;

<<<<<<< HEAD
    // Where a drop would land: the grid line under the pointer over a lane, else (over a header)
    // the playhead in song mode or the song's start.
    let landing: Cell<Option<(usize, u32)>> = Cell::new(None);
    let rule = |hover: &DropHover<'_, DragPayload>| -> Option<DropPreview> {
        let track = hover.track?;
        let start = if hover.in_lane {
            ticks(hover.at)
        } else if song_mode {
            song_tick
=======
    // Track headers and row separators. The track whose header a drag out of the browser is over.
    let mut dropped_on_head = None;
    let h = p.with_clip_rect(heads);
    for (i, track) in project.tracks.iter().enumerate() {
        let (y, tall) = (y_of(i), h_of(i));
        if y > grid.bottom() {
            break;
        }
        if y + tall < grid.top() {
            continue;
        }
        // A header is a block of its own, with a gap to the next and to the grid.
        let head = Rect::from_min_size(pos2(heads.left() + 1.0, y + 1.5), vec2(HEAD_W - 12.0, tall - 3.0));
        let near = f32::from(u8::from(ui.rect_contains_pointer(head.intersect(heads))));
        h.rect_filled(head, t::RADIUS_SMALL, widgets::mix(t::TRACK_HEADER(), t::HAIRLINE(), 0.25 * near));
        h.rect_filled(Rect::from_min_size(head.min + vec2(3.0, 4.0), vec2(3.0, (tall - 11.0).max(4.0))), 1.5, t::rgb_of(track.color));
        // A track two lines tall has its name on the first and, on the second, its menu key, the
        // padlock, the arm light and the mute light. A shorter one keeps the name and the mute light.
        let two = tall >= TWO_LINES;
        let led_at = if two { head.right_bottom() - vec2(14.0, 12.0) } else { head.right_center() - vec2(14.0, 0.0) };
        let (arm_at, lock_at) = (led_at - vec2(18.0, 0.0), led_at - vec2(34.0, 0.0));
        let name_rect =
            Rect::from_min_max(head.min, pos2(head.right() - if two { 6.0 } else { ONE_LINE_NAME }, if two { head.top() + 22.0 } else { head.bottom() }));
        let name = if track.name.is_empty() { format!("Track {}", i + 1) } else { track.name.clone() };
        let lettering = if track.muted { t::TEXT_DIM().gamma_multiply(0.6) } else { t::TEXT_DIM() };
        widgets::label(&h, name_rect.with_min_x(head.left() + 9.0).with_min_y(head.top() + 1.0), &name, 14.0, lettering);
        let name_rect = name_rect.intersect(heads);
        // (Columns in the order laid out, without a gap where a track has no padlock.)
        let slot = |col: usize| focus::Cell::at(headed, col, i).stop(headed);
        let after_lock = usize::from(track.locked);
        let id = format!("playlist.track{i}");
        // The track's whole row of the header column (the gaps around the block and the strip up
        // to the grid too) takes a drag out of the browser. It only senses the pointer, so the name
        // and the keys over it, laid out after it, keep their clicks.
        let whole_head = Rect::from_min_size(pos2(heads.left(), y), vec2(heads.width(), tall)).intersect(heads);
        if whole_head.is_positive() {
            let hint = "Track header: drop a sound, a pattern or an automation clip from the browser here to place it on this track at the playhead";
            let resp = widgets::hit(app, ui, &format!("{id}.head"), whole_head, Sense::hover(), hint);
            if app.drag.is_some() && resp.contains_pointer() {
                dropped_on_head = Some(i);
            }
        }
        let mut chosen: Option<(&str, Value)> = None;
        if name_rect.is_positive() {
            let resp =
                widgets::hit(app, ui, &format!("{id}.name"), name_rect, Sense::click(), "Track: double-click (or Enter) to rename, right-click for its menu");
            if app.drag.is_some() && resp.contains_pointer() {
                dropped_on_head = Some(i);
            }
            app.focus.cell(ui, resp.id, slot(0));
            // (A press from the keyboard is no click of the mouse: Enter renames, as a double-click does.)
            if resp.double_clicked() || resp.clicked() && !resp.clicked_by(PointerButton::Primary) {
                chosen = Some((RENAME, Value::Null));
            }
            resp.context_menu(|ui| chosen = track_menu(app, ui, &project, i, track).or(chosen.take()));
        }
        // The menu key: the same menu from a click.
        let more = Rect::from_min_size(pos2(head.left() + 9.0, led_at.y - 7.0), vec2(20.0, 14.0));
        if two && heads.contains_rect(more) {
            let resp = widgets::hit(
                app,
                ui,
                &format!("{id}.more"),
                more,
                Sense::click(),
                "Track menu: rename, colour, mute, solo, lock, freeze, height, insert, delete, move",
            );
            app.focus.cell(ui, resp.id, slot(1));
            let ink = widgets::mix(t::TEXT_DIM(), t::TEXT(), widgets::hover(&h, &resp));
            for dot in [-4.0, 0.0, 4.0] {
                h.circle_filled(more.center() + vec2(dot, 0.0), 1.3, ink);
            }
            egui::Popup::menu(&resp).show(|ui| chosen = track_menu(app, ui, &project, i, track).or(chosen.take()));
        }
        match chosen {
            Some((RENAME, _)) => app.ask("Rename track", &name, "playlist.track", json!({"track": i})),
            Some((command, params)) => drop(app.exec(command, params)),
            None => {}
        }
        // A track locked to its content wears a padlock; a click takes it off.
        let lock = Rect::from_center_size(lock_at, vec2(11.0, 11.0));
        if two && track.locked && heads.contains(lock.center()) {
            let hint = "Locked to its content: it takes only clips of what it already holds. Click to unlock";
            let resp = widgets::hit(app, ui, &format!("playlist.track{i}.lock"), lock, Sense::click(), hint);
            app.focus.cell(ui, resp.id, slot(2));
            widgets::padlock(&h, lock, widgets::mix(t::ACCENT(), t::TEXT(), widgets::hover(&h, &resp)));
            if resp.clicked() {
                app.exec("playlist.track", json!({"track": i, "locked": false}));
            }
        }
        // The record-arm light: audio takes go to the one track that wears it lit.
        let arm = Rect::from_center_size(arm_at, vec2(11.0, 11.0));
        if two && heads.contains(arm.center()) {
            let hint = "Arm this track for recording: audio takes land on it, named after it. One track at a time";
            let resp = widgets::hit(app, ui, &format!("playlist.track{i}.arm"), arm, Sense::click(), hint);
            app.focus.cell(ui, resp.id, slot(2 + after_lock));
            widgets::light(&h, arm.center(), if resp.is_pointer_button_down_on() { 2.3 } else { 3.0 }, t::RECORD(), app.session.view.arrange.armed == Some(i));
            if resp.clicked() {
                app.exec("playlist.armTrack", json!({"track": i}));
            }
        }
        let led = Rect::from_center_size(led_at, egui::Vec2::splat(17.0));
        if heads.contains(led.center()) {
            let hint = "Mute / unmute this track; right-click to solo (again brings the others back)";
            let resp = widgets::led(app, ui, &format!("playlist.track{i}.mute"), led, !track.muted, hint);
            app.focus.cell(ui, resp.id, slot(3 + after_lock));
            if resp.clicked() {
                app.exec("playlist.track", json!({"track": i, "muted": !track.muted}));
            }
            if resp.secondary_clicked() {
                app.exec("playlist.soloTrack", json!({"track": i}));
            }
        }
        g.line_segment([pos2(grid.left(), y + tall), pos2(grid.right(), y + tall)], line(t::GRID_LINE()));
    }

    // Alt+wheel over a track's header or the grid makes the track taller or shorter, a notch at a
    // time; with Shift too, every track. One turn of the wheel is one undo step.
    let (notches, every) = alt_wheel(ui);
    let rows = heads.union(grid);
    if notches != 0.0
        && let Some(pos) = ui.input(|i| i.pointer.hover_pos()).filter(|pos| rows.contains(*pos) && ui.rect_contains_pointer(rows))
    {
        let (now, (last, carry)) = (ui.input(|i| i.time), app.playlist.wheel);
        let carry = if now - last > WHEEL_GESTURE {
            app.gesture += 1;
            notches
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
        } else {
            0
        };
        hover.payload.on_playlist(track.0 as usize, start)?;
        landing.set(Some((track.0 as usize, start)));
        Some(DropPreview::outline(track, TimeRange::from_bounds(at(start), at(start.saturating_add(bar)))))
    };

    let mut fired: Vec<Fired> = Vec::new();
    let mut stack_out: Option<CollectionResponse<TrackId, craft::timeline::ui::stack::TrackEvent>> = None;
    let mut ruler_out: Option<TimelineRulerResponse> = None;
    let mut dropped: Option<craft::timeline::ui::TimelineDrop<DragPayload>> = None;
    let mut view = app.playlist.view;
    let mut cursor = app.playlist.cursor;
    let mut scroll = app.playlist.track_scroll;
    let overlay = Overlay::default();

    with_env(
        ui,
        |overrides| {
            overrides.values.set(HeaderLayout::NameAbove);
        },
        |ui| {
            let words = Env::of(ui).words::<TimelineWords>();
            let header = HeaderColumns::measure(ui, &infos, None, 0.0);
            built_apart(|| Stack::new().sizing(Sizing::Fill).command_scope(SCOPE)).show(ui, |ui, cx| {
                built_apart(|| Row::new().sizing(Sizing::Fill)).show(ui, |ui, _| {
                    strip::picker(app, ui, &project);
                    built_apart(|| Stack::new().sizing(Sizing::Fill)).show(ui, |ui, _| {
                        #[cfg(test)]
                        crate::tests_stack::diag_probe("playlist timeline stack body");
                        overview::show(app, ui, &project, (ui.available_width() - header.extent()).max(0.0));
                        // The overview may have moved the view: the timeline starts from where it left it.
                        (view, cursor, scroll) = (app.playlist.view, app.playlist.cursor, app.playlist.track_scroll);
                        let timeline = built_apart(|| {
                            let timeline = TimelineView::new("Playlist", Bind::bound(&mut view), grid::format(), end)
                                .lanes()
                                .header_extent(header.extent())
                                .divisions(Arc::clone(&divisions))
                                .division_look(DivisionLook::Phrases)
                                .alt_wheel(AltWheel::Pane)
                                .time_keys(TimeKeys::Cells)
                                .follow(follow, playing, playhead)
                                .overlay(&overlay)
                                .track_key("playlist.grid");
                            match show_range {
                                Some(range) => timeline.show_range(range),
                                None => timeline,
                            }
                        });
                        timeline.show(ui, |ui, _| {
                            #[cfg(test)]
                            crate::tests_stack::diag_probe("playlist timeline body");
                            TopStrip::new(header.extent()).show(ui, |ui, _| {
                                Stack::new().show(ui, |_, _| {});
                                Stack::new().fill_width().show(ui, |ui, _| {
                                    let mut ruler = TimelineRuler::new("Song position", Bind::given(playhead.unwrap_or(Tick::ZERO)))
                                        .hide_playhead(playhead.is_none())
                                        .automation_key("playlist.ruler")
                                        .sweeps(&SWEEPS)
                                        .snap(&targets)
                                        .in_out(in_out);
                                    if let Some(range) = loop_range {
                                        ruler = ruler.work_area(range);
                                    }
                                    ruler_out = Some(ruler.show(ui));
                                    if !marks.is_empty() {
                                        markerlane::show(app, ui, &project, &marks);
                                    }
                                    if lane_on {
                                        tempolane::show(app, ui, &project);
                                    }
                                });
                            });
                            let datas: Vec<clips::ClipLaneData> = (0..infos.len()).map(|track| clips::lane_data(app, &project, track)).collect();
                            let lanes: Vec<_> = datas.iter().map(|data| (data.clips(), data.content())).collect();
                            // Closures of a concrete type (no drop code), so the rows can borrow them for the data's own borrow.
                            let lines: Vec<_> = datas.iter().map(|data| move |id| data.line_of(id)).collect();
                            let source = Tracks::new(&infos);
                            let columns = header.for_tracks(&infos);
                            let stack = built_apart(|| {
                                TrackStack::new("Tracks", &columns, &words)
                                    .tracks(&infos)
                                    .scroll(Bind::bound(&mut scroll))
                                    .cursor(Bind::bound(&mut cursor))
                                    .automation_key("playlist.tracks")
                            });
                            let out = stack.show_items(ui, &source, &mut |key, icx| {
                                let row = infos.iter().position(|track| track.id == *key).unwrap_or(0);
                                let (clips, content) = &lanes[row];
                                let lane = with_tool(ClipLane::new(clips), tool)
                                    .track(*key)
                                    .snap(Some(&targets))
                                    .selection(&selection)
                                    .panel_key(Some("playlist"))
                                    .clip_menu(ClipMenu::NameBand)
                                    .content(content.clone())
                                    .lines(&lines[row], None);
                                TrackRow::new(&infos[row], icx.cells().to_vec(), lane, false, false).automation_key(format!("playlist.track{row}"))
                            });
                            // The rows as they were laid out, for the drop layer and the view's overlay.
                            let area = out.response.rect;
                            let shown: Vec<TimelineRow> = out
                                .shown
                                .iter()
                                .filter_map(|row| {
                                    let lane = row.cells.iter().find(|(column, _)| *column == LANE)?.1;
                                    let kind = infos.iter().find(|track| track.id == row.key).map_or(TrackKind::Audio, |track| track.kind);
                                    Some(TimelineRow::new(row.key, kind, row.rect, row.rect.intersect(area), lane.left()))
                                })
                                .collect();
                            overlay.panes(area, shown.first().map_or(area.left() + header.extent(), |row| row.lane_left));
                            let layer = TimelineDropLayer::new(&rule, area, &shown, &targets, &overlay).show(ui);
                            #[cfg(test)]
                            {
                                let test = "a_browser_item_dropped_on_a_track_header_lands_on_that_track_at_the_playhead";
                                let ours = std::thread::current().name().is_some_and(|name| name.ends_with(test));
                                let carried = ours && craft::ui::runtime::drag::active::<DragPayload>(ui.ctx()).is_some();
                                if ours && (carried || layer.drop.is_some() || landing.get().is_some()) {
                                    eprintln!(
                                        "DIAG {test}: carried {carried}, drop {}, landing {:?}, area {area:?}, rows {}, pointer {:?}",
                                        layer.drop.is_some(),
                                        landing.get(),
                                        shown.len(),
                                        ui.ctx().pointer_latest_pos()
                                    );
                                }
                            }
                            // A release goes to one run of the body.
                            if layer.drop.is_some() {
                                dropped = layer.drop;
                            }
                            stack_out = Some(out);
                        });
                        app.playlist.view = view;
                    });
                });
                // Taken once whichever run of the body takes it, after the tracks showed, so a paste
                // reads the row under the pointer of this pass.
                for command in PlaylistCommand::ALL {
                    cx.publish(command, CommandState::new().enabled(true));
                }
                for command in EDITS {
                    cx.publish(command, CommandState::new().enabled(true));
                }
                while let Some((command, _)) = cx.take_command::<PlaylistCommand>() {
                    fired.push(Fired::Own(command));
                }
                while let Some((command, _)) = cx.take_command::<EditCommands>() {
                    if EDITS.contains(&command) {
                        fired.push(Fired::Edit(command));
                    }
                }
            });
        },
    );
    (app.playlist.view, app.playlist.cursor, app.playlist.track_scroll) = (view, cursor, scroll);

    let hovered = stack_out.as_ref().and_then(|out| out.hovered).map(|track| track.0 as usize);
    let stack_response = stack_out.as_ref().map(|out| out.response.clone());
    if let Some(out) = stack_out {
        lane_events(app, &project, out, mods.shift);
    }
<<<<<<< HEAD
    if cursor_before != app.playlist.cursor {
        cursor_moved(app, &project, cursor_before, &*divisions, mods);
    }
    let ruler_response = ruler_out.as_ref().map(|ruler| ruler.playhead.response.clone());
    if let Some(ruler) = ruler_out {
        ruler_events(app, ui, ruler, &targets);
    }
    for command in fired {
        run(app, &project, command, hovered, (&*divisions, &rows));
    }
    if let (Some(drop), Some((track, start))) = (dropped, landing.get())
        && let Some((command, params)) = drop.payload.on_playlist(track, start)
    {
        app.exec(command, params);
    }
    menus(app, ui, &project, stack_response.as_ref(), ruler_response.as_ref());
}

/// Hands each track's event to the header and lane hosts, and takes the cell cursor's Enter and
/// Insert and the stack's menu requests.
fn lane_events(app: &mut LoopcraftApp, project: &Project, out: CollectionResponse<TrackId, craft::timeline::ui::stack::TrackEvent>, shift: bool) {
    for event in out.events {
        match event {
            CollectionEvent::Item(track, event) => {
                let row = track.0 as usize;
                tracks::events(app, project, &event, row);
                clips::events(app, project, &event, row, shift);
                // Enter and Insert on the cell cursor select the clips under it, else place the
                // picker's choice there.
                if let Some(t) = event.activate_at {
                    let under = clips_at(project, row, ticks(t));
                    if under.is_empty() {
                        app.playlist.selected.clear();
                        app.place_clip(row, ticks(t), None);
                    } else {
                        app.playlist.selected = under;
                    }
                }
            }
            CollectionEvent::Toggle(edit) => tracks::toggled(app, project, &edit),
            CollectionEvent::ContextMenu(request) => {
                let at = request.pointer.unwrap_or(request.at);
                app.playlist.track_menu = Some(TrackMenu { track: request.key.0 as usize, at: Rect::from_min_size(at, Vec2::ZERO), colour: false });
=======

    // Playhead (the playlist follows song mode only).
    if app.session.song_mode {
        let x = x_of(app.transport.tick as f32);
        if x >= grid.left() && x <= grid.right() {
            // A flag on the ruler: a right triangle off the line, with a hairline of shadow.
            let flag = |dx: f32, dy: f32| vec![pos2(x + dx, ruler.top() + dy), pos2(x + 9.0 + dx, ruler.top() + dy), pos2(x + dx, ruler.top() + 9.0 + dy)];
            p.add(Shape::convex_polygon(flag(1.0, 1.0), egui::Color32::from_black_alpha(120), Stroke::NONE));
            p.line_segment([pos2(x, ruler.top()), pos2(x, grid.bottom())], Stroke::new(1.5, t::PLAYHEAD()));
            p.add(Shape::convex_polygon(flag(0.0, 0.0), t::PLAYHEAD(), Stroke::NONE));
        }
    }

    // Ruler: click or drag to move the song position. It is no Tab stop: all it does, it does where
    // the pointer is (the keyboard moves the song position with the transport's keys).
    let resp = widgets::hit(
        app,
        ui,
        "playlist.ruler",
        ruler,
        Sense::CLICK | Sense::DRAG,
        "Song position: click or drag (Alt: off the grid). Ctrl+drag sets the loop region, Shift+drag selects time (right-click it to cut, copy, paste or delete it); Ctrl+click and Shift+click clear them. Right-click adds a time marker",
    );
    // The range a modifier drags out, as the commands that set and clear it.
    let span = if ctrl {
        Some(("transport.loop", "transport.clearLoop"))
    } else if shift {
        Some(("playlist.selectTime", "playlist.selectTime"))
    } else {
        None
    };
    if let (Some((set, _)), true) = (span, resp.drag_started_by(PointerButton::Primary)) {
        app.playlist.ruler_from = ui.input(|i| i.pointer.press_origin()).map(|origin| (nearest(origin.x), set));
    }
    if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.dragged_by(PointerButton::Primary)) {
        match (app.playlist.ruler_from, span) {
            (Some((from, set)), _) => {
                let to = nearest(pos.x);
                if to != from {
                    app.exec(set, json!({"start": from.min(to), "end": from.max(to)}));
                }
            }
            (None, Some((_, clear))) => {
                if resp.clicked() {
                    app.exec(clear, json!({}));
                }
            }
            (None, None) => {
                app.exec("transport.seek", json!({"tick": on_grid(tick_of(pos.x))}));
            }
        }
    }
    if resp.drag_stopped() {
        app.playlist.ruler_from = None;
    }
    // A right-click on the selected time opens its menu; anywhere else it drops a marker.
    let clicked_at = resp.interact_pointer_pos().filter(|_| resp.secondary_clicked()).map(|pos| tick_of(pos.x));
    let on_time = clicked_at.is_some_and(|at| time.is_some_and(|(from, to)| at >= from as f32 && at < to as f32));
    if let Some(at) = clicked_at.filter(|_| !on_time) {
        app.exec("marker.add", json!({"tick": on_grid(at)}));
    }
    let open = if on_time {
        Some(egui::SetOpenCommand::Bool(true))
    } else if resp.clicked() || resp.secondary_clicked() {
        Some(egui::SetOpenCommand::Bool(false))
    } else {
        None
    };
    let mut action = None;
    egui::Popup::context_menu(&resp).open_memory(open).show(|ui| {
        for (label, command) in [
            ("Cut", "playlist.cutTime"),
            ("Copy", "playlist.copyTime"),
            ("Paste", "playlist.pasteTime"),
            ("Delete", "playlist.deleteTime"),
            ("", ""),
            ("Insert silence", "playlist.insertSilence"),
            ("Loop", "playlist.loopSelection"),
            ("Select clips", "playlist.selectClipsInTime"),
            ("Zoom", "playlist.zoomSelection"),
            ("", ""),
            ("Deselect", "playlist.selectTime"),
        ] {
            if label.is_empty() {
                ui.separator();
            } else if widgets::menu_item(app, ui, "playlist.ruler.menu", &widgets::menu_id(label), label, true) {
                action = Some(command);
            }
        }
    });
    if let Some(command) = action {
        app.time_command(command);
    }
    if !marks.is_empty() {
        let head = Rect::from_min_max(pos2(picker.right(), marked.top()), marked.left_bottom());
        markerlane::show(app, ui, &project, &tempolane::Place { lane: marked, head, scroll, ppt }, &marks, grid.bottom(), &nearest);
    }

    // Grid: what the pointer does depends on the tool; Ctrl+drag on empty space always selects.
    let hint = TOOLS.iter().find(|(t, ..)| *t == tool).map_or("", |(.., hint)| hint);
    let resp = widgets::hit(
        app,
        ui,
        "playlist.grid",
        grid,
        Sense::click_and_drag(),
        &format!(
            "{hint}. Alt: off the grid. Right-click deletes a clip, Alt+right-click opens its menu. Shift+click adds to the selection, Shift+drag copies, Ctrl+click slices, Ctrl+drag on empty space selects. On an audio clip Shift+drag on its end stretches it and Ctrl+Alt+drag slides what it plays. Ctrl+X, C, V cut, copy and paste; Ctrl+B duplicates, Ctrl+E splits at the playhead, Ctrl+F crossfades"
        ),
    );
    // The grid is a drawing: a screen reader is told what is on it, and of each clip in sight as an item of a list.
    widgets::access(app, ui, resp.id, |node| {
        node.set_label(format!("Playlist, {} clips on {} tracks, {} selected", project.clips.len(), project.tracks.len(), app.playlist.selected.len()));
    });
    // Something dragged out of the browser, over the grid (`playlist.grid`) or a track's header
    // (`playlist.track<n>.head`, or its name over it): the track and the grid line it would land
    // on. On a header it lands on that track at the playhead (the song's: in pattern mode it stands at the start).
    if app.drag.is_some()
        && let Some(pos) = ui.ctx().pointer_latest_pos()
    {
        let over_grid = resp.contains_pointer() && grid.contains(pos);
        let place = match (over_grid, dropped_on_head) {
            (true, _) => Some((track_of(pos.y), on_grid(tick_of(pos.x)))),
            (false, Some(track)) => Some((track, on_grid(if app.session.song_mode { app.transport.tick as f32 } else { 0.0 }))),
            (false, None) => None,
        };
        if let Some((track, start)) = place
            && app.offer_drop(|payload| payload.on_playlist(track, start))
        {
            let landing = Rect::from_min_size(pos2(x_of(start as f32), y_of(track)), vec2((bar as f32 * ppt).max(24.0), h_of(track)));
            p.with_clip_rect(grid).rect_stroke(landing.shrink(1.0), 2.0, Stroke::new(1.5, t::ACCENT()), egui::StrokeKind::Inside);
        }
    }
    // The keyboard's cursor, while the grid has the keyboard: kept in sight, ringed in the focus
    // colour, and told to a screen reader as where it stands ("track 2, bar 2 beat 3").
    let keys = app.focus.canvas(ui, &resp);
    let cell = match app.snap_grid(project.beat_ticks(), bar) {
        1 => project.beat_ticks(),
        cell => cell,
    };
    if !keys.is_empty() {
        keyboard(app, &keys, (cell, bar));
        let ((tick, track), view) = (app.playlist.cursor, &mut app.playlist);
        let (tick, top) = (tick as f32, tops.get(track).copied().unwrap_or(0.0));
        view.scroll = view.scroll.min(tick).max(tick + cell as f32 - grid.width() / ppt).max(0.0);
        view.scroll_y = view.scroll_y.min(top).max(top + h_of(track) - grid.height()).clamp(0.0, max_scroll_y);
        ui.ctx().request_repaint();
    }
    if resp.has_focus() {
        let (tick, track) = app.playlist.cursor;
        let at = Rect::from_min_max(pos2(x_of(tick as f32), y_of(track)), pos2(x_of(tick.saturating_add(cell) as f32), y_of(track) + h_of(track)));
        g.rect_stroke(at, 2.0, Stroke::new(2.0, t::FOCUS()), StrokeKind::Inside);
        widgets::access(app, ui, resp.id, |node| node.set_value(format!("track {}, {}", track + 1, focus::beat_place(tick, project.beat_ticks(), bar))));
    }
    let clip_at = |pos: Pos2| project.clips.iter().enumerate().rev().find(|(_, c)| shown(c) && clip_rect(c).contains(pos)).map(|(i, c)| (i, clip_rect(c), c));
    // An automation clip is drawn in, not moved about: under the pencil the hint says how.
    if tool == Tool::Draw && resp.hover_pos().and_then(clip_at).is_some_and(|(.., clip)| matches!(clip.source, ClipSource::Automation { .. })) {
        app.hint = "Automation clip: click to add a point, drag a point, drag the middle of a stretch to bend it. Right-click a point for its menu; double-click opens the curve's editor".into();
    }
    // Picking a clip picks the group it is in.
    let with_group = |clips: Vec<usize>| loopcraft_engine::workspace::grouped(&project, clips);
    // What of an automation curve is under a position: (clip, automation clip, the point or handle).
    let point_at = |pos: Pos2| {
        let (i, cr, c) = clip_at(pos)?;
        let ClipSource::Automation { index } = c.source else { return None };
        Some((i, index, autocurve::hit(&curve_of(c, cr), project.automation.get(index)?, pos)?))
    };
    // A click that closes the menu does nothing else.
    let menu_open = resp.context_menu_opened();
    let key = app.drag_key("clip");
    let pressed_at = ui.input(|i| i.pointer.press_origin()).filter(|_| !menu_open && resp.drag_started_by(PointerButton::Primary));
    if let Some(origin) = pressed_at {
        let point = point_at(origin).filter(|_| tool == Tool::Draw && !ctrl);
        app.playlist.drag = match (tool, clip_at(origin)) {
            _ if point.is_some() => point.map(|(clip, automation, hit)| Drag::Curve { clip, automation, hit }),
            (Tool::Paint, _) if !ctrl => {
                // The whole run is one undo step.
                app.playlist.selected.clear();
                let (track, start) = (track_of(origin.y), on_grid(tick_of(origin.x)));
                let laid = app.place_clip(track, start, Some(&key));
                let step = laid.and_then(|clip| app.session.project.clips.get(clip)).map(|c| c.len.max(1));
                step.map(|step| Drag::Paint { origin: start, step, last: (track, 0) })
            }
            // The pencil on empty space places a clip and keeps hold of it.
            (Tool::Draw, None) if !ctrl => {
                app.playlist.selected.clear();
                let clip = app.place_clip(track_of(origin.y), on_grid(tick_of(origin.x)), Some(&key));
                clip.map(|clip| Drag::Move { clip, grab: tick_of(origin.x) - on_grid(tick_of(origin.x)) as f32 })
            }
            (Tool::Draw | Tool::Select, Some((i, cr, c))) => {
                let grab = tick_of(origin.x) - c.start as f32;
                if !shift && !app.playlist.selected.contains(&i) {
                    app.playlist.selected = with_group(vec![i]);
                }
                let audio = matches!(c.source, ClipSource::Audio { .. });
                Some(match edge_at(origin.x, cr) {
                    // Shift on the end of an audio clip stretches what it plays, where a plain drag uncovers more of it.
                    Some(false) if shift && audio => Drag::Stretch { clip: i },
                    Some(left) => Drag::Resize { clip: i, left },
                    // Ctrl+Alt slides what an audio clip plays under it.
                    None if ctrl && alt && audio => Drag::Slip { clip: i, grab: tick_of(origin.x), offset: c.offset },
                    None if shift => {
                        // Shift-drag leaves the clip where it is and carries off a copy.
                        let copy = app.clip_command("playlist.duplicateClip", json!({"clip": i})).and_then(|v| v["clip"].as_u64()).map_or(i, |n| n as usize);
                        app.clip_command("playlist.setClip", json!({"clip": copy, "start": c.start}));
                        app.playlist.selected = vec![copy];
                        Drag::Move { clip: copy, grab }
                    }
                    None => Drag::Move { clip: i, grab },
                })
            }
            (Tool::Select, None) => Some(Drag::Band { origin }),
            (_, None) if ctrl => Some(Drag::Band { origin }),
            _ => None,
        };
    }
    if let (Some(drag), Some(pos)) = (app.playlist.drag, resp.interact_pointer_pos().filter(|_| resp.dragged())) {
        match drag {
            Drag::Curve { clip, automation, hit } => {
                if let Some(c) = project.clips.get(clip) {
                    autocurve::drag(app, &curve_of(c, clip_rect(c)), automation, hit, pos, 1, &key);
                }
            }
            Drag::Move { clip, grab } => {
                let (start, track) = (nearest(pos.x - grab * ppt), track_of(pos.y));
                let group = &app.playlist.selected;
                match project.clips.get(clip) {
                    // A selected clip drags the whole selection by the same amount.
                    Some(c) if group.len() > 1 && group.contains(&clip) => {
                        let (dstart, dtrack) = (i64::from(start) - i64::from(c.start), track as i64 - c.track as i64);
                        if dstart != 0 || dtrack != 0 {
                            let params = json!({"clips": group, "dstart": dstart, "dtrack": dtrack, "drag": key});
                            app.clip_command("playlist.moveClips", params);
                        }
                    }
                    _ => {
                        app.clip_command("playlist.setClip", json!({"clip": clip, "start": start, "track": track, "drag": key}));
                    }
                }
            }
            Drag::Resize { clip, left } => {
                if let Some(c) = project.clips.get(clip) {
                    let (at, least) = (nearest(pos.x), snap_to.min(c.len));
                    // From the start, the clip gives up or takes back what it plays, which stays
                    // where it is: no earlier than the start of its source.
                    let start = if left { at.clamp(c.start.saturating_sub(c.offset), c.end().saturating_sub(least)) } else { c.start };
                    let len = if left { c.end().saturating_sub(start) } else { at.saturating_sub(start).max(snap_to) };
                    if (start, len) != (c.start, c.len) {
                        let offset = c.offset.saturating_add(start).saturating_sub(c.start);
                        app.clip_command("playlist.setClip", json!({"clip": clip, "start": start, "len": len, "offset": offset, "drag": key}));
                    }
                }
            }
            // shortcut: each step of the drag rounds the clip's offset and fades to a tick; stretch
            // from where the gesture began if a long drag is seen to creep.
            Drag::Stretch { clip } => {
                let stretched = project.clips.get(clip).map(|c| (c.len, nearest(pos.x).saturating_sub(c.start).max(snap_to)));
                if let Some((_, len)) = stretched.filter(|(was, len)| was != len) {
                    app.clip_command("playlist.clipProps", json!({"clip": clip, "len": len, "drag": key}));
                }
            }
            Drag::Slip { clip, grab, offset } => {
                if let Some(c) = project.clips.get(clip) {
                    // No further than the sample goes: it starts no later than the clip and ends no earlier.
                    let room = app.session.clip_audio(c).map_or(0.0, |audio| audio.ticks() as f32 - c.len as f32).max(0.0);
                    let to = (offset as f32 - (tick_of(pos.x) - grab)).clamp(0.0, room).round() as u32;
                    if to != c.offset {
                        app.clip_command("playlist.setClip", json!({"clip": clip, "offset": to, "drag": key}));
                    }
                }
            }
            Drag::Band { origin } => {
                let band = Rect::from_two_pos(origin, pos);
                g.rect_filled(band, 2.0, t::ACCENT().gamma_multiply(0.15));
                g.rect_stroke(band, 2.0, line(t::ACCENT()), StrokeKind::Inside);
                let inside = project.clips.iter().enumerate().filter(|(_, c)| shown(c) && clip_rect(c).intersects(band));
                app.playlist.selected = with_group(inside.map(|(i, _)| i).collect());
            }
            Drag::Paint { origin, step, last } => {
                // One clip per clip length on the pointer's track, for every step it crossed.
                let (track, reached) = (track_of(pos.y), ((tick_of(pos.x) - origin as f32) / step as f32).floor() as i64);
                let (mut at, mut moved) = (last.1, track != last.0);
                for _ in 0..PAINT_BURST {
                    if at != reached {
                        at += (reached - at).signum();
                    } else if !moved {
                        break;
                    }
                    moved = false;
                    // Back over what is already laid adds nothing.
                    if let Ok(start) = u32::try_from(i64::from(origin).saturating_add(at.saturating_mul(i64::from(step))))
                        && !app.session.project.clips.iter().any(|c| c.track == track && c.start == start)
                    {
                        app.place_clip(track, start, Some(&key));
                    }
                }
                app.playlist.drag = Some(Drag::Paint { origin, step, last: (track, at) });
            }
        }
    }
    if resp.drag_stopped() {
        app.playlist.drag = None;
    }
    // The delete tool takes every clip the pointer crosses.
    let swept =
        resp.interact_pointer_pos().filter(|_| tool == Tool::Delete && !ctrl && !menu_open && (resp.clicked() || resp.dragged_by(PointerButton::Primary)));
    if let Some((i, ..)) = swept.and_then(clip_at) {
        let mut params = json!({"clips": [i]});
        if !resp.clicked() {
            params["drag"] = json!(key);
        }
        app.exec("playlist.removeClips", params);
    }
    if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.clicked() && !menu_open) {
        // A second click in quick succession (a third counts the click before the pair with it). Only
        // the click before it can have added the point it takes back.
        let twice = resp.double_clicked() || resp.triple_clicked();
        if !twice {
            app.curves.added = None;
        }
        match (tool, clip_at(pos)) {
            // Ctrl-click (or the slice tool) cuts the clip at the grid line nearest the pointer.
            (_, Some((i, ..))) if ctrl || tool == Tool::Slice => {
                app.clip_command("playlist.sliceClip", json!({"clip": i, "tick": nearest(pos.x)}));
            }
            (_, Some((i, ..))) if shift => {
                let selected = &mut app.playlist.selected;
                match selected.iter().position(|s| *s == i) {
                    Some(at) => drop(selected.remove(at)),
                    None => selected.push(i),
                }
            }
            (Tool::Mute, Some((i, ..))) => {
                app.clip_command("playlist.muteClips", json!({"clips": [i]}));
            }
            (Tool::Select, hit) => app.playlist.selected = with_group(hit.map(|(i, ..)| i).into_iter().collect()),
            (Tool::Draw | Tool::Paint, Some((i, cr, c))) => {
                if !app.playlist.selected.contains(&i) {
                    app.playlist.selected = with_group(vec![i]);
                }
                match c.source {
                    // A double-click opens the pattern in its editor.
                    ClipSource::Pattern { index } if twice => open_pattern(app, &project, index),
                    ClipSource::Pattern { index } => {
                        app.playlist.source = None;
                        app.exec("pattern.select", json!({"pattern": index}));
                    }
                    // An audio clip opens what it plays in the audio editor.
                    ClipSource::Audio { channel } if twice => {
                        if let Some(at) = project.channels.iter().position(|ch| ch.id == channel) {
                            app.exec("audio.edit", json!({"channel": at}));
                        }
                    }
                    // A double-click opens the curve in the automation editor; the point its first click added goes again.
                    ClipSource::Automation { index } if twice => {
                        if let Some((automation, point)) = app.curves.added.take() {
                            app.exec("automation.removePoint", json!({"automation": automation, "index": point}));
                        }
                        app.exec("automation.edit", json!({"automation": index}));
                    }
                    // A click on an automation clip adds a point there.
                    ClipSource::Automation { index } if point_at(pos).is_none() => {
                        let curve = curve_of(c, cr);
                        let added = app.exec("automation.point", json!({"automation": index, "tick": curve.tick(pos.x), "value": curve.level(pos.y)}));
                        app.curves.added = added.and_then(|out| Some((index, out["index"].as_u64()? as usize)));
                    }
                    _ => {}
                }
            }
            (Tool::Draw | Tool::Paint, None) if !ctrl => {
                app.playlist.selected.clear();
                app.place_clip(track_of(pos.y), on_grid(tick_of(pos.x)), None);
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
            }
            _ => {}
        }
    }
}

/// The cell cursor moved from `before` by a key: with Shift it selects the clips between where the
/// selection began and where it stands; without, a selection made that way lets go.
fn cursor_moved(app: &mut LoopcraftApp, project: &Project, before: (Tick, TrackId), divisions: &dyn TimeDivisions, mods: Mods) {
    let (tick, track) = (ticks(app.playlist.cursor.0), app.playlist.cursor.1.0 as usize);
    if mods.shift {
        let from = *app.playlist.anchor.get_or_insert((ticks(before.0), before.1.0 as usize));
        let cell = ticks(divisions.cell_at(app.playlist.cursor.0).duration).max(1);
        let (first, last, rows) = (from.0.min(tick), from.0.max(tick).saturating_add(cell), from.1.min(track)..=from.1.max(track));
        let inside = project.clips.iter().enumerate().filter(|(_, c)| !c.frozen_original() && rows.contains(&c.track) && c.start < last && c.end() > first);
        app.playlist.selected = loopcraft_engine::workspace::grouped(project, inside.map(|(i, _)| i).collect());
    } else if app.playlist.anchor.take().is_some() {
        app.playlist.selected.clear();
    }
}

/// The ruler's sweeps, clicks, scrub and right-click.
fn ruler_events(app: &mut LoopcraftApp, ui: &Ui, ruler: TimelineRulerResponse, targets: &SnapTargets) {
    // A plain press scrubs, to the grid line at or before the pointer.
    if let Some(t) = ruler.playhead.events.value() {
        app.exec("transport.seek", json!({"tick": ticks(snap_floor(targets, *t))}));
    }
    if let Some(range) = ruler.work_area.as_ref().and_then(|event| event.value()) {
        let (from, to) = (ticks(range.start), ticks(range.end()));
        // A sweep that has not left its start sets nothing.
        if from != to {
            app.exec("transport.loop", json!({"start": from.min(to), "end": from.max(to)}));
        }
    }
    let swept = ruler.in_out.as_ref().and_then(|event| event.value()).filter(|band| band.grab == RangeGrab::Sweep).map(|band| band.range);
    if let Some(range) = swept {
        let (from, to) = (ticks(range.start), ticks(range.end()));
        if from != to {
            app.exec("playlist.selectTime", json!({"start": from.min(to), "end": from.max(to)}));
        }
    }
    match ruler.sweep_click {
        Some((RulerSpan::WorkArea, _)) => drop(app.exec("transport.clearLoop", json!({}))),
        Some((RulerSpan::InOut, _)) => drop(app.exec("playlist.selectTime", json!({}))),
        _ => {}
    }
    // A right-click on the selected time opens its menu; anywhere else it drops a marker.
    if let Some(t) = ruler.context {
        let tick = ticks(t);
        let on_time = app.session.view.arrange.time.is_some_and(|(from, to)| tick >= from && tick < to);
        if on_time {
            let rect = ruler.playhead.response.rect;
            app.playlist.time_menu = Some(craft::ui::runtime::pointer::hover_point_in(ui.ctx(), rect).unwrap_or(rect.center()));
        } else {
            app.exec("marker.add", json!({"tick": ticks(snap_floor(targets, t))}));
        }
    }
}

/// Runs a command the panel's scope took. `hovered` is the row under the pointer; `rows` are the
/// tracks in the cursor's order.
fn run(app: &mut LoopcraftApp, project: &Project, command: Fired, hovered: Option<usize>, (divisions, rows): (&dyn TimeDivisions, &[TrackId])) {
    let group = app.playlist.selected.clone();
    let has_time = app.session.view.arrange.time.is_some();
    let (cursor_tick, cursor_track) = (ticks(app.playlist.cursor.0), app.playlist.cursor.1.0 as usize);
    // What the keys that move and lengthen clips take: the selection, else the clips under the cursor.
    let taken = if group.is_empty() { clips_at(project, cursor_track, cursor_tick) } else { group.clone() };
    let playhead = app.transport.tick as u32;
    match command {
        Fired::Edit(EditCommands::SelectAll) => app.playlist.selected = (0..project.clips.len()).collect(),
        Fired::Edit(EditCommands::Delete) => {
            app.playlist.selected.clear();
            if !group.is_empty() {
                app.exec("playlist.removeClips", json!({"clips": group}));
            } else if has_time {
                app.time_command("playlist.deleteTime");
            } else if !taken.is_empty() {
                app.exec("playlist.removeClips", json!({"clips": taken}));
            }
        }
        Fired::Edit(edit @ (EditCommands::Cut | EditCommands::Copy)) => {
            let (clips, of_time) = if edit == EditCommands::Cut { ("cut", "cut") } else { ("copy", "copy") };
            if !group.is_empty() {
                app.exec(&format!("playlist.{clips}Clips"), json!({"clips": group}));
            } else if has_time {
                app.time_command(&format!("playlist.{of_time}Time"));
            }
        }
        // The clips land at the playhead, on the first selected clip's track, else the one under
        // the pointer, else the cursor's.
        Fired::Edit(EditCommands::Paste) => {
            let first = group.first().and_then(|first| project.clips.get(*first)).map(|c| c.track);
            let track = first.or(hovered).unwrap_or(cursor_track);
            app.clip_command("playlist.pasteClips", json!({"at": app.transport.tick, "track": track}));
        }
        Fired::Edit(_) => {}
        // The copies follow the span the selection covers, and take the selection.
        Fired::Own(PlaylistCommand::DuplicateSelected) if !group.is_empty() => drop(app.clip_command("playlist.duplicateClips", json!({"clips": group}))),
        Fired::Own(PlaylistCommand::CrossfadeSelected) if !group.is_empty() => drop(app.clip_command("playlist.crossfade", crossing(&group))),
        Fired::Own(PlaylistCommand::SplitSelected) if !group.is_empty() => {
            drop(app.clip_command("playlist.split", json!({"clips": group, "tick": playhead})));
        }
        Fired::Own(PlaylistCommand::PasteTimeHere) => app.time_command("playlist.pasteTime"),
        Fired::Own(own @ (PlaylistCommand::Lengthen | PlaylistCommand::Shorten)) => {
            // A grid of single ticks lengthens by a beat.
            let cell = match ticks(divisions.cell_at(app.playlist.cursor.0).duration) {
                0 | 1 => project.beat_ticks(),
                cell => cell,
            };
            let by = if own == PlaylistCommand::Shorten { -i64::from(cell) } else { i64::from(cell) };
            // One command for every clip: one press is one undo step.
            if !taken.is_empty() {
                app.clip_command("playlist.setClip", json!({"clips": taken, "dlen": by, "least": cell}));
            }
        }
        Fired::Own(own) => {
            let step = match own {
                PlaylistCommand::NudgeEarlier => CellMove::Prev,
                PlaylistCommand::NudgeLater => CellMove::Next,
                PlaylistCommand::NudgeBarEarlier => CellMove::PrevMajor,
                PlaylistCommand::NudgeBarLater => CellMove::NextMajor,
                PlaylistCommand::NudgeUp => CellMove::Up,
                PlaylistCommand::NudgeDown => CellMove::Down,
                _ => return,
            };
            let (to, row) = cell_cursor::step(app.playlist.cursor.0, app.playlist.cursor.1, step, divisions, rows);
            let (dstart, dtrack) = (i64::from(ticks(to)) - i64::from(cursor_tick), row.0 as i64 - cursor_track as i64);
            // Clips that cannot go there stay, and the cursor with them.
            if !taken.is_empty() && app.clip_command("playlist.moveClips", json!({"clips": taken, "dstart": dstart, "dtrack": dtrack})).is_none() {
                return;
            }
            app.playlist.selected = taken;
            app.playlist.cursor = (to, row);
        }
    }
}

/// The open track, clip and time menus, each hung from what it opened over and let go of when it
/// closes.
fn menus(app: &mut LoopcraftApp, ui: &mut Ui, project: &Project, stack: Option<&Response>, ruler: Option<&Response>) {
    if let (Some(menu), Some(opener)) = (app.playlist.track_menu, stack) {
        let mut open = true;
        let shown = Menu::context("Track", opener)
            .automation_key(format!("playlist.track{}.menu", menu.track))
            .anchor(Anchor::Rect(menu.at))
            .open(Bind::bound(&mut open))
            .show(ui, |ui, _| tracks::menu(app, ui, project, menu.track));
        if !open || shown.output.closed.is_some() {
            app.playlist.track_menu = None;
        }
    }
    if let (Some(menu), Some(opener)) = (app.playlist.clip_menu, stack) {
        let mut open = true;
        let shown = Menu::context("Clip", opener)
            .automation_key("playlist.menu")
            .anchor(Anchor::Rect(menu.rect))
            .open(Bind::bound(&mut open))
            .show(ui, |ui, _| clips::menu(app, ui, project, menu.clip, menu.at));
        if !open || shown.output.closed.is_some() {
            app.playlist.clip_menu = None;
        }
    }
    if let (Some(point), Some(opener)) = (app.playlist.time_menu, ruler) {
        let rows: Vec<MenuRow<&'static str>> = TIME_MENU
            .iter()
            .map(|(label, command)| match *label {
                "" => MenuRow::Entry(Entry::separator()),
                label => MenuRow::Entry(Entry::new(*command, label).key(crate::widgets::menu_id(label))),
            })
            .collect();
        let mut open = true;
        let shown = Menu::context("Selected time", opener)
            .automation_key("playlist.ruler.menu")
            .anchor(Anchor::Point(point))
            .open(Bind::bound(&mut open))
            .show(ui, |ui, _| menu_rows(ui, &rows));
        if !open || shown.output.closed.is_some() {
            app.playlist.time_menu = None;
        }
        if let Some(command) = shown.inner.flatten() {
            app.playlist.time_menu = None;
            app.time_command(command);
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::{Pos2, vec2};
    use loopcraft_engine::Session;
    use loopcraft_project::FadeCurve;

    use super::*;
    use crate::rig::Rig;

    /// The automation key of clip `i`: the lane keys a clip `<panel>.clip.<id>` under its
    /// `panel_key`, and the clip's id is its index.
    fn clip_key(i: usize) -> String {
        format!("playlist.clip.{i}")
    }

    /// A key pressed with `modifiers` held (`"shift"`, `"ctrl"`, `"alt"`).
    fn press(rig: &mut Rig, key: &str, modifiers: &[&str]) {
        let mut params = json!({"key": key});
        for held in modifiers {
            params[*held] = json!(true);
        }
        rig.send("ui.key", params);
    }

    /// A drag from `from` by `by` with `modifiers` held.
    fn drag_with(rig: &mut Rig, from: Pos2, by: Vec2, modifiers: &[&str]) {
        let mut params = json!({"from": [from.x, from.y], "to": [from.x + by.x, from.y + by.y]});
        for held in modifiers {
            params[*held] = json!(true);
        }
        rig.send("ui.drag", params);
    }

    /// Types `value` into the hosted dialog's number field `field`.
    fn type_into(rig: &mut Rig, field: &str, value: f64) {
        let key = format!("piano.dialog.{field}");
        assert!(rig.has(&key), "no '{key}' in the dialog: {:?}", rig.keys("piano.dialog"));
        rig.click(&key);
        press(rig, "A", &["ctrl"]);
        rig.text(&value.to_string());
        rig.key("Enter");
    }

    /// The control `key`, which must be on screen.
    fn on_screen(rig: &Rig, key: &str) -> Rect {
        assert!(rig.has(key), "no '{key}' on screen: {:?}", rig.keys("playlist."));
        rig.rect(key)
    }

    fn clips(rig: &Rig) -> Vec<(usize, u32, u32, u32)> {
        rig.app().session.project.clips.iter().map(|c| (c.track, c.start, c.len, c.offset)).collect()
    }

    /// The clipboard keys inside the playlist's scope, and the selection that rides out a drag of
    /// its own clip and an edit of something else but lets go when the clips change behind it.
    #[test]
    fn edges_resize_the_ruler_selects_time_and_the_clipboard_keys_work_on_clips() {
        let mut session = Session::default();
        session.view.browser = false;
        session.execute("playlist.addClip", &json!({"start": 384})).unwrap();
<<<<<<< HEAD
        let mut rig = Rig::with(session, 1.0 / 60.0);
        let beat = rig.app().playlist.px_per_tick() * 96.0;
=======
        let (tx, rx) = std::sync::mpsc::channel();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1400.0, 860.0)).build_eframe(|_| LoopcraftApp::new(session).with_control(rx));
        // A control request, then the frames its pointer events take to play back.
        let mut send = |method: &str, params: Value| {
            let (reply, replies) = std::sync::mpsc::channel();
            tx.send(ControlRequest::new(method, params, reply)).unwrap();
            for _ in 0..24 {
                for event in h.state_mut().take_synthetic_input() {
                    h.event(event);
                }
                h.step();
            }
            let reply = replies.try_recv().unwrap();
            assert_eq!(reply["ok"], true, "{method}: {reply}");
            let app = h.state();
            let rect = |id: &str| app.last_widgets.iter().rev().find(|(widget, _)| widget == id).map(|(_, rect)| *rect);
            let clips: Vec<_> = app.session.project.clips.iter().map(|c| (c.track, c.start, c.len, c.offset)).collect();
            (clips, app.session.view.arrange.time, app.playlist.selected.clone(), rect("playlist.clip0"), rect("playlist.ruler"))
        };
        let (.., clip, ruler) = send("ui.widgets", json!({}));
        let (clip, ruler, beat) = (clip.unwrap(), ruler.unwrap(), View::default().px_per_tick * 96.0);
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4

        // Copy and paste are the playlist's: the copy lands at the playhead and is selected.
        assert!(rig.has("playlist.tool.select"));
        rig.click("playlist.tool.select");
        on_screen(&rig, &clip_key(0));
        rig.click(&clip_key(0));
        press(&mut rig, "C", &["ctrl"]);
        press(&mut rig, "V", &["ctrl"]);
        assert_eq!((clips(&rig), rig.app().playlist.selected.clone()), (vec![(0, 384, 384, 0), (0, 0, 384, 0)], vec![1]));
        press(&mut rig, "B", &["ctrl"]);
        let after = clips(&rig);
        assert_eq!((after.len(), after[2], rig.app().playlist.selected.clone()), (3, (0, 384, 384, 0), vec![2]), "Ctrl+B duplicates to the right");
        press(&mut rig, "X", &["ctrl"]);
        assert_eq!(clips(&rig).len(), 2, "Ctrl+X takes the selected clip away");

        // The selection names clips by their place: it rides out a drag of its own clip and an
        // edit of something else.
        rig.click(&clip_key(0));
        let selected = rig.app().playlist.selected.clone();
        let middle = on_screen(&rig, &clip_key(0)).center();
        rig.drag(middle, middle + vec2(beat, 0.0));
        let (dragged, moved) = (rig.app().playlist.selected.clone(), clips(&rig)[0].1);
        rig.run("mixer.set", json!({"insert": 1, "volume": 0.5}));
        assert_eq!((selected, dragged, rig.app().playlist.selected.clone(), moved), (vec![0], vec![0], vec![0], 480));
        // When the clips change behind the playlist (one goes and another comes, which leaves as
        // many as before) it lets go of them.
        rig.run("playlist.removeClip", json!({"clip": 0}));
        rig.run("playlist.addClip", json!({"start": 1536}));
        assert!(rig.app().session.project.clips.len() == 2 && rig.app().playlist.selected.is_empty());
    }

    /// What the host decides for an audio clip: stretch and slip from the modifiers, the handles'
    /// commands, crossfade, split, and the dialog its menu opens.
    #[test]
    fn an_audio_clip_is_stretched_slipped_faded_and_crossed_over_by_hand() {
        let mut session = Session::default();
        session.view.browser = false;
        // Ten seconds of a tone: 2080 ticks at 130 BPM.
        let tone = (0..80_000).map(|i| (i as f32 * 0.05).sin() * 0.4).collect();
        session.add_sample("take.wav", loopcraft_dsp::AudioBuffer { sample_rate: 8000, channels: vec![tone] });
        let channel = session.execute("channel.add", &json!({"kind": "sampler", "sample": "take.wav"})).unwrap()["channel"].clone();
        session.execute("playlist.addClip", &json!({"audio": channel, "start": 384, "len": 768})).unwrap();
<<<<<<< HEAD
        let mut rig = Rig::with(session, 1.0 / 60.0);
        let beat = rig.app().playlist.px_per_tick() * 96.0;
        let audio = |rig: &Rig, i: usize| rig.app().session.project.clips[i].clone();
        let clip = on_screen(&rig, &clip_key(0));
        // Below the handles, which sit in the upper half of the clip.
=======
        let (tx, rx) = std::sync::mpsc::channel();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1400.0, 860.0)).build_eframe(|_| LoopcraftApp::new(session).with_control(rx));
        // A control request and the frames its pointer events take; then the clips, and where a control is.
        let mut send = |method: &str, params: Value, id: &str| {
            let (reply, replies) = std::sync::mpsc::channel();
            tx.send(ControlRequest::new(method, params, reply)).unwrap();
            for _ in 0..24 {
                // (A frame's events together: the two clicks of a double-click stay close.)
                let events = h.state_mut().take_synthetic_input();
                h.input_mut().events.extend(events);
                h.step();
            }
            let reply = replies.try_recv().unwrap();
            assert_eq!(reply["ok"], true, "{method}: {reply}");
            let app = h.state();
            let rect = app.last_widgets.iter().rev().find(|(widget, _)| widget == id).map(|(_, rect)| *rect);
            (app.session.project.clips.clone(), rect.unwrap_or(Rect::NOTHING), app.session.view.piano.dialog.is_some())
        };
        let drag = |from: Pos2, by: egui::Vec2, keys: &str| {
            let mut params = json!({"from": [from.x, from.y], "to": [from.x + by.x, from.y + by.y]});
            for key in keys.split_whitespace() {
                params[key] = json!(true);
            }
            params
        };
        let run = |command: &str, params: Value| json!({"command": command, "params": params});
        let beat = View::default().px_per_tick * 96.0;
        let (_, clip, _) = send("ui.widgets", json!({}), "playlist.clip0");

        // Shift on the end stretches: the clip is two beats longer and plays what it played, slower.
        // (Below the handles, which sit in the upper half of the clip.)
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4
        let (end, middle) = (clip.right_bottom() - vec2(2.0, 8.0), clip.center() + vec2(30.0, 8.0));

        // Shift on the end stretches: longer, from where it began, playing what it played, slower;
        // undo takes it back.
        let before = audio(&rig, 0);
        drag_with(&mut rig, end, vec2(2.0 * beat, 0.0), &["shift"]);
        let stretched = audio(&rig, 0);
        assert!(
            stretched.start == before.start && stretched.len > before.len && stretched.offset == before.offset && stretched.audio.stretch > 1.0,
            "{stretched:?}"
        );
        rig.run("edit.undo", json!({}));
        assert_eq!((audio(&rig, 0).len, audio(&rig, 0).audio.stretch), (before.len, before.audio.stretch));

        // Ctrl+Alt slides the sample under the clip: left to hear what comes later, and no further than there is.
        drag_with(&mut rig, middle, vec2(-2.0 * beat, 0.0), &["ctrl", "alt"]);
        let slipped = audio(&rig, 0);
        assert!((slipped.start, slipped.len) == (384, 768) && slipped.offset.abs_diff(192) <= 1, "{slipped:?}");
        drag_with(&mut rig, middle, vec2(-400.0, 0.0), &["ctrl", "alt"]);
        assert_eq!(audio(&rig, 0).offset, 2080 - 768, "the sample ends where the clip does");
        drag_with(&mut rig, middle, vec2(400.0, 0.0), &["ctrl", "alt"]);
        assert_eq!((audio(&rig, 0).start, audio(&rig, 0).offset), (384, 0));

        // The gain handle: down is quieter, a double click is back at 0 dB.
        let gain = format!("{}.gain", clip_key(0));
        let handle = on_screen(&rig, &gain).center();
        rig.drag(handle, handle + vec2(0.0, 20.0));
        assert!(audio(&rig, 0).audio.gain < 0.0, "{}", audio(&rig, 0).audio.gain);
        on_screen(&rig, &gain);
        rig.double_click(&gain);
        assert_eq!(audio(&rig, 0).audio.gain, 0.0);

        // A fade handle sets the fade's length; with Alt it bends the fade and keeps the length.
        let fade = format!("{}.fadeIn", clip_key(0));
        let handle = on_screen(&rig, &fade).center();
        rig.drag(handle, handle + vec2(2.0 * beat, 0.0));
        let length = audio(&rig, 0).audio.fade_in;
        assert!(length > 0, "the fade in is longer");
        let handle = on_screen(&rig, &fade).center();
        drag_with(&mut rig, handle, vec2(0.0, -12.0), &["alt"]);
        let bent = audio(&rig, 0).audio;
        assert!(bent.curve_in != FadeCurve::Linear && bent.fade_in == length, "{bent:?}");

        // Ctrl+F crosses the selected clip over into the one that overlaps it; Ctrl+E cuts it at the playhead.
        rig.run("playlist.duplicateClip", json!({"clip": 0}));
        rig.run("playlist.setClip", json!({"clip": 1, "start": 960}));
        rig.click(&clip_key(0));
        press(&mut rig, "F", &["ctrl"]);
        let (a, b) = (audio(&rig, 0).audio, audio(&rig, 1).audio);
        assert_eq!((a.fade_out, a.curve_out, b.fade_in, b.curve_in), (192, FadeCurve::EqualPower, 192, FadeCurve::EqualPower));
        let playhead = 600;
        rig.run("transport.seek", json!({"tick": playhead}));
        press(&mut rig, "E", &["ctrl"]);
        // The clip ends at the playhead, and the cut-off part begins there, playing on from where
        // the first part stops.
        let cut = clips(&rig);
        assert!(cut.len() == 3 && cut[0].1 + cut[0].2 == playhead && cut[2].1 == playhead && cut[2].3 == cut[0].3 + cut[0].2, "{cut:?}");

        // The menu's Pitch opens the dialog on what the clip has; Apply runs it.
        let menu = format!("{}.menu", clip_key(1));
        on_screen(&rig, &menu);
        rig.click(&menu);
        on_screen(&rig, "playlist.menu.pitch");
        rig.click("playlist.menu.pitch");
        assert!(rig.app().session.view.piano.dialog.is_some(), "the pitch and stretch dialog");
        let unpitched = audio(&rig, 1);
        type_into(&mut rig, "transpose", 1.0);
        type_into(&mut rig, "stretch", 1.05);
        assert!(rig.has("piano.dialog.go"), "no 'piano.dialog.go' in the dialog: {:?}", rig.keys("piano.dialog"));
        rig.click("piano.dialog.go");
        // A stretch above 1 plays the clip slower, so it lasts longer.
        let pitched = audio(&rig, 1);
        assert!(
            rig.app().session.view.piano.dialog.is_none()
                && pitched.audio.transpose == 1.0
                && (pitched.audio.stretch - 1.05).abs() < 1e-6
                && pitched.len > unpitched.len,
            "{pitched:?}"
        );
    }
}
