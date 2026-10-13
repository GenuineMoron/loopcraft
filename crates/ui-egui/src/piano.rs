//! The piano roll for the selected channel in the selected pattern. Click to add a note, drag to
//! move, drag the right edge to resize, right-click to delete; the lane at the bottom edits
//! velocity. Other channels' notes show through as ghosts.

use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use loopcraft_project::{Note, STEP};
use serde_json::json;

use crate::theme::{self as t, font, line};
use crate::{BEAT, LoopcraftApp, snap, widgets};

const KEYS_W: f32 = 64.0;
const RULER_H: f32 = 18.0;
const KEY_H: f32 = 13.0;
const VEL_H: f32 = 64.0;
const EDGE: f32 = 5.0;
const WHITE_KEY: Color32 = Color32::from_rgb(214, 220, 224);
const BLACK_KEY: Color32 = Color32::from_rgb(40, 48, 54);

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
}

impl Default for View {
    fn default() -> Self {
        View { px_per_tick: 1.0, scroll: 0.0, top_key: 84.0, note_len: STEP * 2, drag: None, previewing: None, selected: Vec::new(), selected_in: (0, 0) }
    }
}

fn is_black(key: i32) -> bool {
    matches!(key.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}

pub fn key_name(key: u8) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", NAMES[usize::from(key % 12)], key / 12)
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

    let ruler = Rect::from_min_max(pos2(rect.left() + KEYS_W, rect.top()), pos2(rect.right(), rect.top() + RULER_H));
    let lane = Rect::from_min_max(pos2(ruler.left(), rect.bottom() - VEL_H), rect.max);
    let grid = Rect::from_min_max(ruler.left_bottom(), lane.right_top());
    let keys = Rect::from_min_max(pos2(rect.left(), grid.top()), grid.left_bottom());
    let (ppt, scroll, top_key) = (app.piano.px_per_tick, app.piano.scroll, app.piano.top_key);
    let snap_to = app.snap_grid(STEP, project.bar_ticks());
    let x_of = |tick: f32| grid.left() + (tick - scroll) * ppt;
    let tick_of = |x: f32| scroll + (x - grid.left()) / ppt;
    let y_of = |key: f32| grid.top() + (top_key - key) * KEY_H;
    let key_of = |y: f32| (top_key - ((y - grid.top()) / KEY_H).floor()).clamp(0.0, 127.0) as u8;
    let note_rect = |n: &Note| {
        Rect::from_min_max(pos2(x_of(n.start as f32), y_of(f32::from(n.key)) + 1.0), pos2(x_of((n.start + n.len) as f32) - 1.0, y_of(f32::from(n.key)) + KEY_H))
    };

    // Corner: which channel is being edited.
    widgets::label(&p, Rect::from_min_max(rect.min + vec2(6.0, 0.0), pos2(keys.right(), ruler.bottom())), &ch.name, 11.0, t::ACCENT());
    widgets::label(&p, Rect::from_min_max(pos2(rect.left() + 6.0, lane.top()), pos2(keys.right(), lane.top() + 18.0)), "Velocity", 10.0, t::TEXT_DIM());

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
        if key % 12 == 0 {
            g.line_segment([pos2(grid.left(), y + KEY_H), pos2(grid.right(), y + KEY_H)], line(t::GRID_BAR()));
        }
        let key_rect = Rect::from_min_size(pos2(keys.left(), y), vec2(KEYS_W, KEY_H));
        let sounding = app.piano.previewing == Some((channel, key as u8));
        // White rows span the keyboard; black keys are shorter and sit on top, like the real thing.
        let white = key_rect.shrink2(vec2(0.0, 0.5));
        k.rect_filled(white, 0.0, if sounding && !is_black(key) { t::ACCENT() } else { WHITE_KEY });
        k.rect_filled(Rect::from_min_max(pos2(white.right() - 3.0, white.top()), white.max), 0.0, egui::Color32::from_black_alpha(40));
        if is_black(key) {
            let black = Rect::from_min_size(white.min, vec2(KEYS_W * 0.62, white.height()));
            widgets::raised(&k, black, 1.0, if sounding { t::ACCENT() } else { BLACK_KEY }, false);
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

    // Grid: add, select, move, resize, delete.
    let resp = widgets::hit(
        app,
        ui,
        "piano.grid",
        grid,
        Sense::click_and_drag(),
        "Piano roll: click to add a note, drag to move or resize, right-click to delete. Ctrl+drag selects, Shift+click adds to the selection",
    );
    let note_at = |pos: Pos2| notes.iter().enumerate().rev().find(|(_, n)| note_rect(n).contains(pos));
    let (ctrl, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
    let origin = ui.input(|i| i.pointer.press_origin());
    let primary_press = resp.drag_started_by(egui::PointerButton::Primary) || resp.clicked();
    if primary_press && let Some(origin) = origin.or(resp.interact_pointer_pos()) {
        if ctrl {
            if resp.drag_started() {
                app.piano.drag = Some(Drag::Select { origin });
            }
        } else {
            let (index, grab, resize) = match note_at(origin) {
                Some((i, n)) => {
                    let selected = &mut app.piano.selected;
                    match (shift, selected.iter().position(|s| *s == i)) {
                        (true, Some(at)) => drop(selected.remove(at)),
                        (true, None) => selected.push(i),
                        (false, Some(_)) => {}
                        (false, None) => *selected = vec![i],
                    }
                    (Some(i), tick_of(origin.x) - n.start as f32, origin.x > note_rect(n).right() - EDGE)
                }
                None => {
                    app.piano.selected.clear();
                    let (start, key) = (snap(tick_of(origin.x), snap_to), key_of(origin.y));
                    let added = app.exec("note.add", json!({"channel": channel, "start": start, "key": key, "len": app.piano.note_len}));
                    (added.and_then(|v| v["index"].as_u64()).map(|i| i as usize), tick_of(origin.x) - start as f32, false)
                }
            };
            if let Some(index) = index.filter(|_| resp.drag_started()) {
                app.piano.drag = Some(if resize { Drag::Resize { index } } else { Drag::Move { index, grab } });
            }
        }
    }
    let mut held_note = None;
    if let (Some(drag), Some(pos)) = (app.piano.drag, resp.interact_pointer_pos().filter(|_| resp.dragged())) {
        let key = app.drag_key("note");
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
        }
    } else if !ctrl
        && resp.is_pointer_button_down_on()
        && let Some(pos) = resp.interact_pointer_pos()
        && ui.input(|i| i.pointer.primary_down())
    {
        held_note = Some((channel, key_of(pos.y)));
    }
    if resp.drag_stopped() {
        app.piano.drag = None;
    }
    if resp.secondary_clicked()
        && let Some((i, _)) = resp.interact_pointer_pos().and_then(note_at)
    {
        // Right-clicking one of several selected notes deletes them all.
        let group = std::mem::take(&mut app.piano.selected);
        app.exec("note.removeMany", json!({"channel": channel, "indexes": if group.contains(&i) { group } else { vec![i] }}));
    }
    if ui.rect_contains_pointer(rect) && !ui.ctx().egui_wants_keyboard_input() {
        let (delete, all) = ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::Delete) || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::A),
            )
        });
        if all {
            app.piano.selected = (0..notes.len()).collect();
        }
        if delete && !app.piano.selected.is_empty() {
            let group = std::mem::take(&mut app.piano.selected);
            app.exec("note.removeMany", json!({"channel": channel, "indexes": group}));
        }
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
