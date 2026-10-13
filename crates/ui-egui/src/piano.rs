//! The piano roll for the selected channel in the selected pattern. The strip along the top picks
//! the tool (draw, paint, delete, select, slice) and the scale to highlight; with the draw tool,
//! click to add a note, drag to move, drag the right edge to resize. Right-click deletes a note,
//! or opens the note tools on empty space; the lane at the bottom edits velocity. Other channels'
//! notes show through as ghosts.

use egui::{Align2, Color32, Key, Modifiers, PointerButton, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, pos2, vec2};
use loopcraft_engine::pianoroll::{CHORDS, SCALES, in_scale};
use loopcraft_project::{Note, STEP};
use serde_json::{Value, json};

use crate::theme::{self as t, font, line};
use crate::{BEAT, LoopcraftApp, snap, widgets};

const KEYS_W: f32 = 64.0;
const TOOLS_H: f32 = 26.0;
const RULER_H: f32 = 18.0;
const KEY_H: f32 = 13.0;
const VEL_H: f32 = 64.0;
const EDGE: f32 = 5.0;
const WHITE_KEY: Color32 = Color32::from_rgb(214, 220, 224);
const BLACK_KEY: Color32 = Color32::from_rgb(40, 48, 54);
const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
/// The most notes the paint tool lays down in one frame, however far the pointer jumped.
const PAINT_BURST: usize = 64;

/// What the pointer does on the grid.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Tool {
    #[default]
    Draw,
    Paint,
    Delete,
    Select,
    Slice,
}

/// Each tool with its automation name and hint.
const TOOLS: [(Tool, &str, &str); 5] = [
    (Tool::Draw, "draw", "Draw: click to add a note, drag to move it or its right edge to resize"),
    (Tool::Paint, "paint", "Paint: drag to lay down a run of notes on the snap grid"),
    (Tool::Delete, "delete", "Delete: click or drag over notes to remove them"),
    (Tool::Select, "select", "Select: drag a box around notes, click one to pick it"),
    (Tool::Slice, "slice", "Slice: click a note to cut it in two"),
];

#[derive(Clone, Copy)]
enum Drag {
    Move {
        index: usize,
        grab: f32,
    },
    Resize {
        index: usize,
    },
    /// Rubber-band selection from this corner.
    Select {
        origin: Pos2,
    },
    /// A run of notes from the tick `origin`, laid so far over the steps `lo..=hi` from it.
    Paint {
        origin: u32,
        lo: i64,
        hi: i64,
    },
}

pub(crate) struct View {
    pub px_per_tick: f32,
    pub scroll: f32,
    /// The key in the top row.
    pub top_key: f32,
    /// Length given to new notes: the last length drawn or resized to.
    pub note_len: u32,
    drag: Option<Drag>,
    /// The note sounding while the pointer is held (channel, key).
    previewing: Option<(usize, u8)>,
    /// Selected note indexes, valid for `selected_in` (channel, pattern).
    pub selected: Vec<usize>,
    selected_in: (usize, usize),
    pub tool: Tool,
    /// The highlighted scale: 0 is off, otherwise one more than its place in `SCALES`.
    pub scale: usize,
    /// The highlighted scale's root, 0 (C) to 11 (B).
    pub root: u8,
}

impl Default for View {
    fn default() -> Self {
        View {
            px_per_tick: 1.0,
            scroll: 0.0,
            top_key: 84.0,
            note_len: STEP * 2,
            drag: None,
            previewing: None,
            selected: Vec::new(),
            selected_in: (0, 0),
            tool: Tool::default(),
            scale: 0,
            root: 0,
        }
    }
}

impl View {
    /// The highlighted scale as its command name and tones; `None` when off.
    fn highlighted(&self) -> Option<(&'static str, &'static [u8])> {
        SCALES.get(self.scale.checked_sub(1)?).copied()
    }
}

fn is_black(key: i32) -> bool {
    matches!(key.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}

pub fn key_name(key: u8) -> String {
    format!("{}{}", NOTE_NAMES[usize::from(key % 12)], key / 12)
}

/// A command name as a label: `harmonic-minor` → `Harmonic minor`.
fn title(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars.map(|c| if c == '-' { ' ' } else { c })).collect()).unwrap_or_default()
}

/// Original line-art glyphs for the tools, drawn from primitives in the manner of `widgets::icon`.
fn tool_glyph(p: &egui::Painter, tool: Tool, rect: Rect, color: Color32) {
    let (c, s) = (rect.center(), rect.width().min(rect.height()) * 0.5);
    let at = |x: f32, y: f32| pos2(c.x + x * s, c.y + y * s);
    let stroke = Stroke::new(1.5, color);
    let seg = |a: Pos2, b: Pos2| {
        p.line_segment([a, b], stroke);
    };
    match tool {
        // A pencil, point down.
        Tool::Draw => {
            p.add(Shape::closed_line(vec![at(0.4, -0.8), at(0.8, -0.4), at(-0.25, 0.65), at(-0.8, 0.8), at(-0.65, 0.25)], stroke));
            seg(at(-0.65, 0.25), at(-0.25, 0.65));
        }
        // A brush: a handle and a head of bristles.
        Tool::Paint => {
            seg(at(0.8, -0.8), at(0.0, 0.0));
            p.add(Shape::convex_polygon(vec![at(-0.2, -0.2), at(0.2, 0.2), at(-0.45, 0.8), at(-0.8, 0.45)], color, Stroke::NONE));
        }
        Tool::Delete => {
            seg(at(-0.6, -0.6), at(0.6, 0.6));
            seg(at(-0.6, 0.6), at(0.6, -0.6));
        }
        // The corners of a selection box.
        Tool::Select => {
            for (x, y) in [(-0.75, -0.6), (0.75, -0.6), (0.75, 0.6), (-0.75, 0.6)] {
                seg(at(x, y), at(x * 0.4, y));
                seg(at(x, y), at(x, y * 0.3));
            }
        }
        // A note cut in two by a blade.
        Tool::Slice => {
            for (x0, x1) in [(-0.85, -0.25), (0.25, 0.85)] {
                p.rect_filled(Rect::from_min_max(at(x0, -0.22), at(x1, 0.22)), 1.0, color);
            }
            seg(at(0.0, -0.8), at(0.0, 0.8));
        }
    }
}

/// A key in the tool strip, lit while `active`; the caller paints what is on it.
fn strip_button(app: &mut LoopcraftApp, ui: &Ui, p: &egui::Painter, id: &str, rect: Rect, active: bool, hint: &str) -> Response {
    let resp = widgets::hit(app, ui, id, rect, Sense::click(), hint);
    widgets::button_face(p, rect, &resp, t::BUTTON(), active);
    resp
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

impl LoopcraftApp {
    fn preview(&mut self, note: Option<(usize, u8)>) {
        if self.piano.previewing == note {
            return;
        }
        if let Some((channel, key)) = self.piano.previewing.take() {
            self.exec("channel.noteOff", json!({"channel": channel, "key": key}));
        }
        if let Some((channel, key)) = note {
            self.exec("channel.noteOn", json!({"channel": channel, "key": key}));
            self.piano.previewing = note;
        }
    }

    /// Runs a note command on the selection (every note when nothing is selected) and keeps the
    /// selection on what it made.
    fn note_tool(&mut self, command: &str, mut params: Value) {
        let chosen = !self.piano.selected.is_empty();
        if chosen {
            params["indexes"] = json!(self.piano.selected);
        }
        let Some(result) = self.exec(command, params).filter(|_| chosen) else { return };
        let Some(made) = result["indexes"].as_array() else { return };
        // A command that removed notes renumbered the rest: only what it made is still known.
        if result["removed"].as_u64().unwrap_or(0) > 0 {
            self.piano.selected.clear();
        }
        self.piano.selected.extend(made.iter().filter_map(Value::as_u64).map(|i| i as usize));
    }
}

pub fn show(app: &mut LoopcraftApp, ui: &mut Ui) {
    let project = app.session.project.clone();
    let (channel, pattern) = (app.session.channel, app.session.pattern);
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, Sense::hover());
    let p = ui.painter().with_clip_rect(rect);
    p.rect_filled(rect, 0.0, t::WINDOW());
    let Some(ch) = project.channels.get(channel) else {
        p.text(rect.center(), Align2::CENTER_CENTER, "Add a channel to edit its notes", font(12.0), t::TEXT_DIM());
        return;
    };
    let no_notes = Vec::new();
    let pat = project.patterns.get(pattern);
    let notes: &Vec<Note> = pat.and_then(|pat| pat.notes.get(&ch.id)).unwrap_or(&no_notes);

    let strip = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + TOOLS_H));
    let ruler = Rect::from_min_max(pos2(rect.left() + KEYS_W, strip.bottom()), pos2(rect.right(), strip.bottom() + RULER_H));
    let lane = Rect::from_min_max(pos2(ruler.left(), rect.bottom() - VEL_H), rect.max);
    let grid = Rect::from_min_max(ruler.left_bottom(), lane.right_top());
    let keys = Rect::from_min_max(pos2(rect.left(), grid.top()), grid.left_bottom());
    let (ppt, scroll, top_key) = (app.piano.px_per_tick, app.piano.scroll, app.piano.top_key);
    // The grid the note tools work on: the snap grid, or steps when snap is off.
    let tool_grid = match app.snap_grid(STEP, project.bar_ticks()) {
        1 => STEP,
        grid => grid,
    };
    let (ctrl, shift, alt) = ui.input(|i| (i.modifiers.command, i.modifiers.shift, i.modifiers.alt));
    // Alt places freely.
    let snap_to = if alt { 1 } else { app.snap_grid(STEP, project.bar_ticks()) };
    let x_of = |tick: f32| grid.left() + (tick - scroll) * ppt;
    let tick_of = |x: f32| scroll + (x - grid.left()) / ppt;
    let y_of = |key: f32| grid.top() + (top_key - key) * KEY_H;
    let key_of = |y: f32| (top_key - ((y - grid.top()) / KEY_H).floor()).clamp(0.0, 127.0) as u8;
    let note_rect = |n: &Note| {
        Rect::from_min_max(pos2(x_of(n.start as f32), y_of(f32::from(n.key)) + 1.0), pos2(x_of((n.start + n.len) as f32) - 1.0, y_of(f32::from(n.key)) + KEY_H))
    };

    // Corner: which channel is being edited.
    widgets::label(&p, Rect::from_min_max(pos2(rect.left() + 6.0, ruler.top()), pos2(keys.right(), ruler.bottom())), &ch.name, 11.0, t::ACCENT());
    widgets::label(&p, Rect::from_min_max(pos2(rect.left() + 6.0, lane.top()), pos2(keys.right(), lane.top() + 18.0)), "Velocity", 10.0, t::TEXT_DIM());

    // Tool strip: the tools, then the scale to highlight.
    p.line_segment([strip.left_bottom(), strip.right_bottom()], line(t::BORDER()));
    let mut x = strip.left() + 6.0;
    let mut cell = |w: f32| {
        let r = Rect::from_min_size(pos2(x, strip.top() + 3.0), vec2(w, TOOLS_H - 6.0));
        x += w + 2.0;
        r
    };
    for (tool, name, hint) in TOOLS {
        let (r, active) = (cell(24.0), app.piano.tool == tool);
        let resp = strip_button(app, ui, &p, &format!("piano.tool.{name}"), r, active, hint);
        tool_glyph(&p, tool, Rect::from_center_size(r.center(), egui::Vec2::splat(12.0)), if active { t::TEXT_DARK() } else { t::TEXT() });
        if resp.clicked() {
            app.piano.tool = tool;
        }
    }
    cell(8.0);
    let (root, highlighted) = (app.piano.root, app.piano.highlighted());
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
        let resp = strip_button(app, ui, &p, id, r, false, hint);
        p.with_clip_rect(r).text(r.center(), Align2::CENTER_CENTER, caption, font(11.0), if highlighted.is_some() { t::ACCENT() } else { t::TEXT() });
        resp
    });
    if let Some(next) = cycled(&scale_keys[0], usize::from(root), NOTE_NAMES.len()) {
        app.piano.root = next as u8;
    }
    if let Some(next) = cycled(&scale_keys[1], app.piano.scale, SCALES.len() + 1) {
        app.piano.scale = next;
    }
    let tool = app.piano.tool;

    // Rows and keyboard.
    let g = p.with_clip_rect(grid);
    let k = p.with_clip_rect(keys);
    g.rect_filled(grid, 0.0, t::GRID());
    let rows = (grid.height() / KEY_H).ceil() as i32 + 1;
    for row in 0..rows {
        let key = top_key as i32 - row;
        if !(0..=127).contains(&key) {
            continue;
        }
        let y = y_of(key as f32);
        if is_black(key) {
            g.rect_filled(Rect::from_min_max(pos2(grid.left(), y), pos2(grid.right(), y + KEY_H)), 0.0, t::GRID_BLACK_KEY());
        }
        // The highlighted scale tints its rows, the root's most.
        let in_key = highlighted.is_some_and(|(_, tones)| in_scale(key as u8, root, tones));
        if in_key {
            let strength = if key % 12 == i32::from(root) { 0.24 } else { 0.12 };
            g.rect_filled(Rect::from_min_max(pos2(grid.left(), y), pos2(grid.right(), y + KEY_H)), 0.0, t::ACCENT().gamma_multiply(strength));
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
            g.line_segment([pos2(grid.left(), y + KEY_H), pos2(grid.right(), y + KEY_H)], line(t::GRID_BAR()));
        }
        let key_rect = Rect::from_min_size(pos2(keys.left(), y), vec2(KEYS_W, KEY_H));
        let sounding = app.piano.previewing == Some((channel, key as u8));
        // White rows span the keyboard; black keys are shorter and sit on top, like the real thing.
        let white = key_rect.shrink2(vec2(0.0, 0.5));
        k.rect_filled(white, 0.0, key_color(sounding && !is_black(key), WHITE_KEY));
        k.rect_filled(Rect::from_min_max(pos2(white.right() - 3.0, white.top()), white.max), 0.0, egui::Color32::from_black_alpha(40));
        if is_black(key) {
            let black = Rect::from_min_size(white.min, vec2(KEYS_W * 0.62, white.height()));
            widgets::raised(&k, black, 1.0, key_color(sounding, BLACK_KEY), false);
        }
        if key % 12 == 0 {
            k.text(key_rect.right_center() - vec2(4.0, 0.0), Align2::RIGHT_CENTER, key_name(key as u8), font(9.0), t::TEXT_DARK());
        }
    }

    // Time lines and ruler.
    let r = p.with_clip_rect(ruler);
    r.rect_filled(ruler, 0.0, t::RULER());
    let bar = project.bar_ticks();
    let first = (scroll / STEP as f32).floor().max(0.0) as u32;
    for step in first..first + (grid.width() / (STEP as f32 * ppt)).ceil() as u32 + 1 {
        let tick = step * STEP;
        let x = x_of(tick as f32);
        let color = if tick.is_multiple_of(bar) {
            t::GRID_BAR()
        } else if tick.is_multiple_of(BEAT) {
            t::GRID_LINE().gamma_multiply(0.8)
        } else if STEP as f32 * ppt > 7.0 {
            t::GRID_LINE()
        } else {
            continue;
        };
        g.line_segment([pos2(x, grid.top()), pos2(x, grid.bottom())], line(color));
        if tick.is_multiple_of(bar) {
            r.text(pos2(x + 3.0, ruler.center().y), Align2::LEFT_CENTER, (tick / bar + 1).to_string(), font(10.0), t::TEXT());
        }
    }

    // Ghost notes, then this channel's notes.
    if let Some(pat) = pat {
        for n in pat.notes.iter().filter(|(id, _)| **id != ch.id).flat_map(|(_, ns)| ns) {
            g.rect_filled(note_rect(n), 2.0, t::TEXT_DIM().gamma_multiply(0.22));
        }
    }
    if app.piano.selected_in != (channel, pattern) {
        app.piano.selected.clear();
        app.piano.selected_in = (channel, pattern);
    }
    app.piano.selected.retain(|i| *i < notes.len());
    let color = t::rgb_of(ch.color).gamma_multiply(1.35);
    let v = p.with_clip_rect(lane);
    v.rect_filled(lane, 0.0, t::INSET());
    v.line_segment([lane.left_top(), lane.right_top()], line(t::BORDER()));
    for (i, n) in notes.iter().enumerate() {
        let nr = note_rect(n);
        app.register(&format!("piano.note{i}"), nr.intersect(grid));
        widgets::raised(&g, nr, 3.0, color.gamma_multiply(0.55 + 0.45 * n.vel), false);
        if app.piano.selected.contains(&i) {
            g.rect_stroke(nr, 3.0, Stroke::new(1.5, egui::Color32::WHITE), egui::StrokeKind::Inside);
        }
        if nr.width() > 26.0 {
            g.with_clip_rect(nr.intersect(grid)).text(nr.left_center() + vec2(3.0, 0.0), Align2::LEFT_CENTER, key_name(n.key), font(9.0), t::TEXT_DARK());
        }
        let x = x_of(n.start as f32);
        let top = lane.bottom() - (lane.height() - 6.0) * n.vel;
        v.line_segment([pos2(x, lane.bottom()), pos2(x, top)], Stroke::new(2.0, color));
        v.circle_filled(pos2(x, top), 3.0, color);
    }

    // Playhead (pattern mode: the pattern is what plays).
    if !app.session.song_mode && app.transport.playing {
        let x = x_of(app.transport.tick as f32);
        if x >= grid.left() {
            p.line_segment([pos2(x, ruler.top()), pos2(x, lane.bottom())], Stroke::new(1.0, t::PLAYHEAD()));
        }
    }

    // Keyboard: press to audition.
    let key_resp = widgets::hit(app, ui, "piano.keys", keys, Sense::drag(), "Keyboard: press to hear a note");
    let held_key = key_resp.interact_pointer_pos().filter(|_| key_resp.is_pointer_button_down_on()).map(|pos| (channel, key_of(pos.y)));

    // Grid: what the pointer does depends on the tool; Ctrl+drag always selects.
    let hint = TOOLS.iter().find(|(t, ..)| *t == tool).map_or("", |(.., hint)| hint);
    let resp = widgets::hit(
        app,
        ui,
        "piano.grid",
        grid,
        Sense::click_and_drag(),
        &format!(
            "{hint}. Right-click a note to delete it, empty space for the note tools. Ctrl+drag selects, Shift+click adds to the selection, Alt ignores snap"
        ),
    );
    let note_at = |pos: Pos2| notes.iter().enumerate().rev().find(|(_, n)| note_rect(n).contains(pos));
    let origin = ui.input(|i| i.pointer.press_origin());
    // A click that closes the menu does nothing else.
    let menu_open = resp.context_menu_opened();
    let primary_press = !menu_open && (resp.drag_started_by(PointerButton::Primary) || resp.clicked());
    let pressed_at = origin.or(resp.interact_pointer_pos()).filter(|_| primary_press);
    let key = app.drag_key("note");
    if let Some(origin) = pressed_at {
        match (tool, note_at(origin)) {
            _ if ctrl => {
                if resp.drag_started() {
                    app.piano.drag = Some(Drag::Select { origin });
                }
            }
            (Tool::Select, None) => {
                if resp.drag_started() {
                    app.piano.drag = Some(Drag::Select { origin });
                } else {
                    app.piano.selected.clear();
                }
            }
            // Handled with the drag below: every note the pointer crosses goes.
            (Tool::Delete, _) | (Tool::Slice, None) => {}
            (Tool::Slice, Some((i, n))) => {
                // On the grid when that falls inside the note, where the pointer is otherwise.
                let (exact, snapped) = (tick_of(origin.x) as u32, snap(tick_of(origin.x) + snap_to as f32 / 2.0, snap_to));
                let tick = if snapped > n.start && snapped < n.start.saturating_add(n.len) { snapped } else { exact };
                app.exec("note.slice", json!({"channel": channel, "indexes": [i], "tick": tick}));
            }
            (_, Some((i, n))) => {
                let selected = &mut app.piano.selected;
                match (shift, selected.iter().position(|s| *s == i)) {
                    (true, Some(at)) => drop(selected.remove(at)),
                    (true, None) => selected.push(i),
                    (false, Some(_)) => {}
                    (false, None) => *selected = vec![i],
                }
                if resp.drag_started() {
                    let resize = origin.x > note_rect(n).right() - EDGE;
                    app.piano.drag = Some(if resize { Drag::Resize { index: i } } else { Drag::Move { index: i, grab: tick_of(origin.x) - n.start as f32 } });
                }
            }
            (_, None) => {
                app.piano.selected.clear();
                let (start, pitch) = (snap(tick_of(origin.x), snap_to), key_of(origin.y));
                let painting = tool == Tool::Paint && resp.drag_started();
                let mut params = json!({"channel": channel, "start": start, "key": pitch, "len": app.piano.note_len});
                if painting {
                    // The whole run is one undo step.
                    params["drag"] = json!(key);
                }
                let added = app.exec("note.add", params).and_then(|v| v["index"].as_u64()).map(|i| i as usize);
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
    let mut held_note = None;
    if let (Some(drag), Some(pos)) = (app.piano.drag, resp.interact_pointer_pos().filter(|_| resp.dragged())) {
        match drag {
            Drag::Move { index, grab } => {
                let (start, pitch) = (snap(tick_of(pos.x) - grab + snap_to as f32 / 2.0, snap_to), key_of(pos.y));
                held_note = Some((channel, pitch));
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
            Drag::Resize { index } => {
                let start = notes.get(index).map_or(0, |n| n.start);
                let len = snap(tick_of(pos.x) + snap_to as f32 / 2.0, snap_to).saturating_sub(start).max(snap_to);
                app.piano.note_len = len;
                app.exec("note.set", json!({"channel": channel, "index": index, "len": len, "drag": key}));
            }
            Drag::Select { origin } => {
                let band = Rect::from_two_pos(origin, pos);
                g.rect_filled(band, 2.0, t::ACCENT().gamma_multiply(0.15));
                g.rect_stroke(band, 2.0, line(t::ACCENT()), egui::StrokeKind::Inside);
                app.piano.selected = notes.iter().enumerate().filter(|(_, n)| note_rect(n).intersects(band)).map(|(i, _)| i).collect();
            }
            Drag::Paint { origin, mut lo, mut hi } => {
                // One note per note length (or grid step, when that is longer), at the pointer's pitch.
                let (len, pitch) = (app.piano.note_len, key_of(pos.y));
                let step = i64::from(len.max(snap_to).max(1));
                let reached = ((tick_of(pos.x) - origin as f32) / step as f32).floor() as i64;
                held_note = Some((channel, pitch));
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
                        app.exec("note.add", json!({"channel": channel, "start": start, "key": pitch, "len": len, "drag": key}));
                    }
                }
                app.piano.drag = Some(Drag::Paint { origin, lo, hi });
            }
        }
    } else if !ctrl
        && matches!(tool, Tool::Draw | Tool::Paint)
        && resp.is_pointer_button_down_on()
        && let Some(pos) = resp.interact_pointer_pos()
        && ui.input(|i| i.pointer.primary_down())
    {
        held_note = Some((channel, key_of(pos.y)));
    }
    if resp.drag_stopped() {
        app.piano.drag = None;
    }
    let on_note = resp.interact_pointer_pos().filter(|_| resp.secondary_clicked()).and_then(note_at).map(|(i, _)| i);
    if let Some(i) = on_note {
        // Right-clicking one of several selected notes deletes them all.
        let group = std::mem::take(&mut app.piano.selected);
        app.exec("note.removeMany", json!({"channel": channel, "indexes": if group.contains(&i) { group } else { vec![i] }}));
    }

    // Note tools: a right-click on empty space opens them; they act on the selection.
    let open = if resp.secondary_clicked() {
        Some(egui::SetOpenCommand::Bool(on_note.is_none()))
    } else if resp.clicked() {
        Some(egui::SetOpenCommand::Bool(false))
    } else {
        None
    };
    let mut action: Option<(&str, Value)> = None;
    let mut select_all = false;
    egui::Popup::context_menu(&resp).open_memory(open).show(|ui| {
        let mut item = |ui: &mut Ui, id: &str, label: &str| {
            let button = ui.button(label);
            app.register(&format!("piano.menu.{id}"), button.rect);
            if button.clicked() {
                ui.close();
            }
            button.clicked()
        };
        if item(ui, "quantize", "Quantize") {
            action = Some(("note.quantize", json!({"grid": tool_grid})));
        }
        if item(ui, "legato", "Legato") {
            action = Some(("note.legato", json!({})));
        }
        ui.menu_button("Chord", |ui| {
            for (kind, _) in CHORDS {
                if item(ui, &format!("chord.{kind}"), &title(kind)) {
                    action = Some(("note.chord", json!({"kind": kind})));
                }
            }
        });
        if item(ui, "arpeggiate", "Arpeggiate") {
            action = Some(("note.arpeggiate", json!({"grid": tool_grid})));
        }
        if item(ui, "strum", "Strum") {
            action = Some(("note.strum", json!({"amount": STEP / 4})));
        }
        ui.menu_button("Flip", |ui| {
            for (axis, label) in [("time", "In time"), ("pitch", "In pitch")] {
                if item(ui, &format!("flip.{axis}"), label) {
                    action = Some(("note.flip", json!({"axis": axis})));
                }
            }
        });
        match highlighted {
            Some((kind, _)) => {
                if item(ui, "scale", &format!("Snap to {} {}", NOTE_NAMES.get(usize::from(root)).copied().unwrap_or_default(), title(kind).to_lowercase())) {
                    action = Some(("note.scale", json!({"root": root, "kind": kind})));
                }
            }
            None => drop(ui.add_enabled(false, egui::Button::new("Snap to scale (pick a scale above)"))),
        }
        ui.separator();
        select_all = item(ui, "selectAll", "Select all");
    });
    if let Some((command, params)) = action {
        app.note_tool(command, params);
    }

    if ui.rect_contains_pointer(rect) && !ui.ctx().egui_wants_keyboard_input() {
        let pressed = |modifiers: Modifiers, key: Key| ui.input_mut(|i| i.consume_key(modifiers, key));
        select_all |= pressed(Modifiers::COMMAND, Key::A);
        if pressed(Modifiers::NONE, Key::Delete) || pressed(Modifiers::NONE, Key::Backspace) {
            let group = std::mem::take(&mut app.piano.selected);
            if !group.is_empty() {
                app.exec("note.removeMany", json!({"channel": channel, "indexes": group}));
            }
        }
        if pressed(Modifiers::COMMAND, Key::Q) {
            app.note_tool("note.quantize", json!({"grid": tool_grid}));
        }
        if pressed(Modifiers::COMMAND, Key::L) {
            app.note_tool("note.legato", json!({}));
        }
        // Ctrl moves by an octave, Shift by a semitone.
        for (modifiers, key, dkey) in [
            (Modifiers::COMMAND, Key::ArrowUp, 12),
            (Modifiers::COMMAND, Key::ArrowDown, -12),
            (Modifiers::SHIFT, Key::ArrowUp, 1),
            (Modifiers::SHIFT, Key::ArrowDown, -1),
        ] {
            if pressed(modifiers, key) {
                app.note_tool("note.edit", json!({"dkey": dkey}));
            }
        }
    }
    if select_all {
        app.piano.selected = (0..notes.len()).collect();
    }
    app.preview(held_key.or(held_note));

    // Velocity lane: drag near a note's stem.
    let resp = widgets::hit(app, ui, "piano.velocity", lane, Sense::click_and_drag(), "Velocity: drag a note's handle up or down");
    if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.dragged())
        && let Some((i, _)) =
            notes.iter().enumerate().map(|(i, n)| (i, (x_of(n.start as f32) - pos.x).abs())).filter(|(_, d)| *d < 10.0).min_by(|a, b| a.1.total_cmp(&b.1))
    {
        let key = app.drag_key("velocity");
        app.exec("note.set", json!({"channel": channel, "index": i, "vel": (lane.bottom() - pos.y) / (lane.height() - 6.0), "drag": key}));
    }

    if rect.contains(ui.input(|i| i.pointer.hover_pos()).unwrap_or(Pos2::ZERO)) && ui.rect_contains_pointer(rect) {
        let (delta, zoom) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
        let view = &mut app.piano;
        if zoom != 1.0 {
            view.px_per_tick = (view.px_per_tick * zoom).clamp(0.05, 8.0);
        }
        view.scroll = (view.scroll - delta.x / ppt).max(0.0);
        view.top_key = (view.top_key + delta.y / KEY_H).clamp((grid.height() / KEY_H).min(127.0), 127.0);
    }
}
