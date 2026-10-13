//! The channel rack: one row per instrument with mute, pan, volume, mixer routing, the channel
//! button and the step sequencer (or a miniature of the piano roll when the channel has melodic
//! notes), and under the rows the graph editor: a bar per step of the selected channel.

use egui::{Align2, Pos2, Rect, Response, Sense, Ui, pos2, vec2};
use loopcraft_project::{Note, Project, ROOT_KEY, STEP};
use serde_json::json;

use crate::theme::{self as t, font};
use crate::widgets::{self, Icon};
use crate::{LoopcraftApp, PluginTarget, mixer};

pub const WIDTH: f32 = 500.0;
const ROW: f32 = 28.0;
const STEPS_X: f32 = 226.0;
/// The most steps a row shows (four bars of 4/4); longer patterns are edited in the piano roll.
const MAX_STEPS: u32 = 64;

const GRAPH_H: f32 = 76.0;

/// How a row's steps fall into the time signature: steps to the beat and to the bar.
#[derive(Clone, Copy)]
struct Beats {
    beat: u32,
    bar: u32,
}

impl Beats {
    fn of(project: &Project) -> Self {
        Beats { beat: (project.beat_ticks() / STEP).max(1), bar: (project.bar_ticks() / STEP).max(1) }
    }

    /// Left edge of a step's button: a gap sets the beats apart.
    fn x(self, step: u32) -> f32 {
        STEPS_X + step as f32 * 15.0 + (step / self.beat) as f32 * 5.0
    }

    /// Whether the step is in the second shade: the beats of a bar alternate, and every bar
    /// starts on the first.
    fn alt(self, step: u32) -> bool {
        step % self.bar / self.beat % 2 == 1
    }
}

/// The row's lit steps as a bit mask, when its notes are steps: none longer than a step and no
/// two in one cell, at any key and however late within the cell. `None` means melodic notes,
/// which the row shows as a miniature of the piano roll.
fn step_mask(notes: &[Note]) -> Option<u64> {
    notes.iter().try_fold(0u64, |mask, n| {
        // Steps past the last one a row can show have no bit, and nothing to collide with.
        let bit = 1u64.checked_shl(n.start / STEP).unwrap_or(0);
        (n.len <= STEP && mask & bit == 0).then_some(mask | bit)
    })
}

/// What the graph editor's bars edit.
#[derive(Clone, Copy, Default, PartialEq)]
enum Graph {
    #[default]
    Velocity,
    Pan,
    Pitch,
    Shift,
}

impl Graph {
    const ALL: [Graph; 4] = [Graph::Velocity, Graph::Pan, Graph::Pitch, Graph::Shift];

    /// The label, and the `step.set` parameter it stands for.
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Graph::Velocity => ("Velocity", "velocity"),
            Graph::Pan => ("Pan", "pan"),
            Graph::Pitch => ("Pitch", "pitch"),
            Graph::Shift => ("Shift", "shift"),
        }
    }

    /// Whether bars grow from a centre line.
    fn bipolar(self) -> bool {
        matches!(self, Graph::Pan | Graph::Pitch)
    }

    /// The note's value as a fraction of the bar's height.
    fn frac(self, n: &Note) -> f32 {
        match self {
            Graph::Velocity => n.vel,
            Graph::Pan => (n.pan + 1.0) / 2.0,
            Graph::Pitch => (f32::from(n.key) - f32::from(ROOT_KEY) + 24.0) / 48.0,
            Graph::Shift => (n.start % STEP) as f32 / STEP as f32,
        }
        .clamp(0.0, 1.0)
    }

    /// A height on the bar as the parameter's own value.
    fn value(self, frac: f32) -> f32 {
        match self {
            Graph::Velocity | Graph::Shift => frac,
            Graph::Pan => frac * 2.0 - 1.0,
            Graph::Pitch => (frac * 48.0 - 24.0).round(),
        }
    }
}

/// A held pointer button, for gestures that paint across a group of controls (the step buttons,
/// the graph's bars): egui gives a press to the control it began on, so the others ask here.
#[derive(Clone, Copy)]
struct Press {
    pos: Pos2,
    /// Where the pointer was a frame ago: a fast drag paints everything it passed.
    from: Pos2,
    started: f64,
    secondary: bool,
}

impl Press {
    fn read(ui: &Ui) -> Option<Press> {
        ui.input(|i| {
            let (pos, started) = (i.pointer.latest_pos()?, i.pointer.press_start_time()?);
            Some(Press { pos, from: pos - i.pointer.delta(), started, secondary: i.pointer.secondary_down() })
        })
    }

    /// Whether the press began on a control of `group`. Ask for each control of the group.
    fn began_on(self, ui: &Ui, group: &'static str, resp: &Response) -> bool {
        let id = egui::Id::new(group);
        if resp.is_pointer_button_down_on() {
            ui.data_mut(|d| d.insert_temp(id, self.started));
        }
        ui.data(|d| d.get_temp::<f64>(id)) == Some(self.started)
    }

    /// Whether this frame's movement passed over `rect`.
    fn swept(self, rect: Rect) -> bool {
        Rect::from_two_pos(self.from, self.pos).intersects(rect)
    }

    /// The height at which the pointer is in, or this frame crossed the middle of, the column `x`.
    fn crossing(self, x: egui::Rangef) -> Option<f32> {
        let along = (x.center() - self.from.x) / (self.pos.x - self.from.x);
        if x.contains(self.pos.x) {
            Some(self.pos.y)
        } else {
            // Not a number when the pointer stood still, which no range contains.
            (0.0..1.0).contains(&along).then(|| egui::lerp(self.from.y..=self.pos.y, along))
        }
    }

    /// The undo key of the gesture: everything one press paints is one step.
    fn key(self, group: &str) -> String {
        format!("{group}#{}", self.started)
    }
}

/// A small key with a caption; lit when `active`.
fn text_button(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, text: &str, active: bool, hint: &str) -> Response {
    let resp = widgets::hit(app, ui, id, rect, Sense::click(), hint);
    let p = ui.painter();
    widgets::button_face(p, rect, &resp, t::BUTTON(), active);
    let sink = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };
    p.text(rect.center() + vec2(0.0, sink), Align2::CENTER_CENTER, text, t::display(11.5), if active { t::TEXT_DARK() } else { t::TEXT() });
    resp
}

/// What the open graph editor adds to the height the rack wants.
pub fn graph_height(ctx: &egui::Context) -> f32 {
    if ctx.data(|d| d.get_temp::<bool>(egui::Id::new("rack.graph"))).unwrap_or(false) { GRAPH_H } else { 0.0 }
}

pub fn show(app: &mut LoopcraftApp, ui: &mut Ui) {
    let project = app.session.project.clone();
    let pattern = app.session.pattern;
    let panel = ui.clip_rect();
    widgets::shade(ui.painter(), panel, widgets::tint(t::RACK(), 0.07), widgets::tint(t::RACK(), -0.1));
    // One button per sixteenth of the pattern's length, which is whole bars of the time signature;
    // the panel scrolls when that is wide.
    let beats = Beats::of(&project);
    let steps = (project.pattern_len(pattern) / STEP).clamp(1, MAX_STEPS);
    let width = WIDTH.max(beats.x(steps) + 10.0);
    // The graph editor is view state of this panel alone, kept in egui's memory under the toggle's
    // id: whether it is open (a `bool`) and what it edits (a `Graph`). The toggle is painted in the
    // footer but its click is read here, so the panel is sized for the strip in the same frame.
    let graph_id = egui::Id::new("rack.graph");
    let (was_open, kind) = ui.data(|d| (d.get_temp::<bool>(graph_id).unwrap_or(false), d.get_temp::<Graph>(graph_id).unwrap_or_default()));
    let graph_open = was_open != ui.ctx().read_response(graph_id).is_some_and(|r| r.clicked());
    let mut graph_kind = kind;
    let rows = project.channels.len() as f32 * ROW;
    let (rect, _) = ui.allocate_exact_size(vec2(width, rows + if graph_open { GRAPH_H } else { 0.0 } + 38.0), Sense::hover());
    let p = ui.painter().clone();
    let no_notes = Vec::new();
    let notes_of = |id: u32| project.patterns.get(pattern).and_then(|pat| pat.notes.get(&id)).unwrap_or(&no_notes);
    let press = Press::read(ui);
    if graph_open != was_open {
        ui.data_mut(|d| d.insert_temp(graph_id, graph_open));
        if graph_open {
            // The dock sizes the rack for its rows, so bring the strip and the footer into view.
            ui.scroll_to_rect(Rect::from_x_y_ranges(ui.clip_rect().x_range(), rect.bottom() - GRAPH_H - 38.0..=rect.bottom()), Some(egui::Align::BOTTOM));
        }
    }

    for (i, ch) in project.channels.iter().enumerate() {
        let cy = rect.top() + 6.0 + ROW * (i as f32 + 0.5);
        if i > 0 {
            let y = cy - ROW / 2.0;
            p.line_segment([pos2(rect.left() + 6.0, y), pos2(rect.right() - 6.0, y)], egui::Stroke::new(1.0, egui::Color32::from_black_alpha(34)));
            p.line_segment([pos2(rect.left() + 6.0, y + 1.0), pos2(rect.right() - 6.0, y + 1.0)], egui::Stroke::new(1.0, egui::Color32::from_white_alpha(16)));
        }
        let cell = |x: f32, w: f32, h: f32| Rect::from_min_size(pos2(rect.left() + x, cy - h / 2.0), vec2(w, h));
        let id = |what: &str| format!("rack.{i}.{what}");

        let resp = widgets::led(app, ui, &id("mute"), cell(8.0, 14.0, 14.0), project.channel_audible(i), "Mute / solo: click to mute, right-click to solo");
        if resp.clicked() {
            app.exec("channel.set", json!({"channel": i, "muted": !ch.muted}));
        }
        if resp.secondary_clicked() {
            app.exec("channel.set", json!({"channel": i, "solo": !ch.solo}));
        }
        if let Some(v) = widgets::knob(app, ui, &id("pan"), cell(27.0, 20.0, 20.0), (ch.pan + 1.0) / 2.0, 0.5, "Channel panning") {
            let key = app.drag_key(&id("pan"));
            app.exec("channel.set", json!({"channel": i, "pan": v * 2.0 - 1.0, "drag": key}));
        }
        mixer::target_menu(app, ui, &id("pan"), json!({"type": "channel-pan", "channel": ch.id}));
        if let Some(v) = widgets::knob(app, ui, &id("volume"), cell(49.0, 20.0, 20.0), ch.volume, 0.78, "Channel volume") {
            let key = app.drag_key(&id("volume"));
            app.exec("channel.set", json!({"channel": i, "volume": v, "drag": key}));
        }
        mixer::target_menu(app, ui, &id("volume"), json!({"type": "channel-volume", "channel": ch.id}));

        let route = cell(72.0, 24.0, 18.0);
        let resp = widgets::hit(app, ui, &id("insert"), route, Sense::click_and_drag(), "Target mixer track: drag up or down");
        widgets::lcd(&p, route, &if ch.insert == 0 { "—".to_string() } else { ch.insert.to_string() }, 10.0, t::TEXT(), Align2::CENTER_CENTER);
        if let Some(d) = widgets::drag_amount(ui, &resp, 8.0) {
            // Accumulate sub-step drags in egui's per-widget memory so slow drags still move.
            let acc = ui.data_mut(|data| {
                let acc = data.get_temp_mut_or_default::<f32>(resp.id);
                *acc += d;
                let whole = acc.trunc();
                *acc -= whole;
                whole
            });
            let target = (ch.insert as f32 + acc).clamp(0.0, project.mixer.len().saturating_sub(1) as f32) as usize;
            if target != ch.insert {
                let key = app.drag_key(&id("insert"));
                app.exec("channel.set", json!({"channel": i, "insert": target, "drag": key}));
            }
        }

        let name = cell(100.0, 112.0, 22.0);
        let resp = widgets::hit(app, ui, &id("name"), name, Sense::click(), "Channel: click to open the instrument, right-click for more");
        widgets::button_face(&p, name, &resp, t::RACK_BUTTON(), false);
        p.rect_filled(Rect::from_min_size(name.min, vec2(4.0, name.height())), egui::CornerRadius { nw: 3, sw: 3, ne: 0, se: 0 }, t::rgb_of(ch.color));
        p.with_clip_rect(name.shrink(2.0)).text(
            name.center() + vec2(2.0, 1.0),
            Align2::CENTER_CENTER,
            &ch.name,
            font(11.0),
            egui::Color32::from_black_alpha(110),
        );
        let sink = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };
        p.with_clip_rect(name.shrink(2.0)).text(
            name.center() + vec2(2.0, 1.0 + sink),
            Align2::CENTER_CENTER,
            &ch.name,
            t::display(12.5),
            egui::Color32::from_black_alpha(150),
        );
        p.with_clip_rect(name.shrink(2.0)).text(name.center() + vec2(2.0, sink), Align2::CENTER_CENTER, &ch.name, t::display(12.5), t::TEXT());
        if resp.clicked() {
            app.exec("channel.select", json!({"channel": i}));
            app.open_plugin(PluginTarget::Channel(i));
        }
        let mut action: Option<(&str, serde_json::Value)> = None;
        let mut rename = false;
        resp.context_menu(|ui| {
            let menu = id("menu");
            // The channels layered under this one, by index, and with the selected one added.
            let layer: Vec<usize> = ch.settings.layer.iter().filter_map(|child| project.channels.iter().position(|c| c.id == *child)).collect();
            let layered: Vec<usize> = layer.iter().copied().chain([app.session.channel]).collect();
            rename = widgets::menu_item(app, ui, &menu, "rename", "Rename…", true);
            if let Some(color) = widgets::color_menu(app, ui, &menu, ch.color, "Channel colour") {
                action = Some(("channel.set", json!({"channel": i, "color": color})));
            }
            for (label, command, params) in [
                ("", "", json!(null)),
                ("Piano roll", "view.pianoRoll", json!({"open": true})),
                ("", "", json!(null)),
                ("Fill each 2 steps", "channel.fillSteps", json!({"channel": i, "every": 2})),
                ("Fill each 4 steps", "channel.fillSteps", json!({"channel": i, "every": 4})),
                ("Rotate left", "step.rotate", json!({"channel": i, "by": -1})),
                ("Rotate right", "step.rotate", json!({"channel": i, "by": 1})),
                ("Randomize", "step.randomize", json!({"channel": i, "density": 0.4})),
                ("", "", json!(null)),
                ("Copy steps", "step.copyRow", json!({"channel": i})),
                ("Paste steps", "step.pasteRow", json!({"channel": i})),
                ("Clear steps", "step.clear", json!({"channel": i})),
                ("Clear notes in this pattern", "note.clear", json!({"channel": i})),
                ("", "", json!(null)),
                ("Layer selected channel under this one", "channel.layer", json!({"channel": i, "children": layered})),
                ("Clear layer", "channel.layer", json!({"channel": i, "children": []})),
                ("", "", json!(null)),
                ("Route to free mixer track", "channel.routeToFree", json!({"channel": i})),
                ("Move up", "channel.moveUp", json!({"channel": i})),
                ("Move down", "channel.moveDown", json!({"channel": i})),
                ("Clone", "channel.clone", json!({"channel": i})),
                ("Delete", "channel.remove", json!({"channel": i})),
            ] {
                if label.is_empty() {
                    ui.separator();
                } else if widgets::menu_item(app, ui, &menu, &widgets::menu_id(label), label, true) {
                    action = Some((command, params));
                }
            }
        });
        if rename {
            app.ask("Rename channel", &ch.name, "channel.set", json!({"channel": i}));
        }
        if let Some((command, params)) = action {
            app.exec("channel.select", json!({"channel": i}));
            app.exec(command, params);
        }

        let selected = app.session.channel == i;
        let select = cell(215.0, 6.0, 20.0);
        if widgets::hit(app, ui, &id("select"), select, Sense::click(), "Channel selector").clicked() {
            app.exec("channel.select", json!({"channel": i}));
        }
        widgets::sunken(&p, select, 2.0, t::INSET_DARK());
        if selected {
            p.rect_filled(select.expand(2.0), 3.0, t::LED().gamma_multiply(0.18));
            p.rect_filled(select.shrink(1.0), 1.0, t::LED());
        }

        let notes = notes_of(ch.id);
        if let Some(mask) = step_mask(notes) {
            for step in 0..steps {
                let r = cell(beats.x(step), 13.0, 20.0);
                let on = mask >> step & 1 == 1;
                let resp = widgets::hit(
                    app,
                    ui,
                    &id(&format!("step{step}")),
                    r,
                    Sense::click(),
                    "Step: click or drag across to switch on, with the right button to switch off",
                );
                let color = match (on, beats.alt(step)) {
                    (true, false) => t::STEP_A_ON(),
                    (true, true) => t::STEP_B_ON(),
                    (false, false) => t::STEP_A(),
                    (false, true) => t::STEP_B(),
                };
                if on {
                    p.rect_filled(r.expand(2.0), 4.0, color.gamma_multiply(0.14));
                }
                widgets::raised(&p, r, 2.5, widgets::tint(color, 0.16 * widgets::hover(&p, &resp)), resp.is_pointer_button_down_on());
                // A held button paints every step it passes; a click too quick to be seen held still counts.
                let painted = press.filter(|d| d.began_on(ui, "rack.steps", &resp) && d.swept(r));
                let want = painted.map(|d| !d.secondary).or_else(|| (resp.clicked() || resp.secondary_clicked()).then(|| resp.clicked()));
                if want.is_some_and(|want| want != on) {
                    app.exec("channel.step", json!({"channel": i, "step": step, "on": want, "drag": painted.map(|d| d.key("steps"))}));
                }
            }
        } else {
            let r = Rect::from_min_max(cell(STEPS_X, 0.0, 22.0).min, pos2(rect.right() - 8.0, cy + 11.0));
            let resp = widgets::hit(app, ui, &id("notes"), r, Sense::click(), "Click to edit these notes in the piano roll");
            widgets::sunken(&p, r, 2.0, t::INSET());
            mini_notes(&p, r.shrink(2.0), notes, project.pattern_len(pattern), t::rgb_of(ch.color).gamma_multiply(1.4));
            if resp.clicked() {
                app.exec("channel.select", json!({"channel": i}));
                app.exec("view.pianoRoll", json!({"open": true}));
            }
        }
    }

    if graph_open {
        let strip = Rect::from_min_max(pos2(rect.left() + 8.0, rect.top() + 10.0 + rows), pos2(rect.right() - 8.0, rect.top() + rows + GRAPH_H));
        let (label, param) = graph_kind.names();
        let kind = Rect::from_min_size(pos2(rect.left() + 100.0, strip.top()), vec2(112.0, 22.0));
        let resp = text_button(app, ui, "rack.graph.kind", kind, label, false, "What the graph's bars edit");
        egui::Popup::menu(&resp).show(|ui| {
            for g in Graph::ALL {
                let (label, param) = g.names();
                if widgets::menu_item(app, ui, "rack.graph.kind.menu", param, label, true) {
                    graph_kind = g;
                }
            }
        });
        let channel = app.session.channel;
        let ch = project.channels.get(channel);
        if let Some(ch) = ch {
            widgets::label(&p, Rect::from_min_size(kind.left_bottom() + vec2(2.0, 4.0), vec2(kind.width(), 14.0)), &ch.name, 10.0, t::TEXT_DIM());
        }
        let notes = ch.map_or(&no_notes, |ch| notes_of(ch.id));
        for step in 0..steps {
            let r = Rect::from_min_max(pos2(rect.left() + beats.x(step), strip.top()), pos2(rect.left() + beats.x(step) + 13.0, strip.bottom()));
            let resp =
                widgets::hit(app, ui, &format!("rack.graph.bar{step}"), r, Sense::click(), "Graph: click or drag across the bars to set each step's value");
            widgets::sunken(&p, r, 2.0, t::INSET_DARK());
            let inner = r.shrink(2.0);
            if graph_kind.bipolar() {
                p.line_segment([inner.left_center(), inner.right_center()], t::line(t::TEXT_DIM().gamma_multiply(0.45)));
            }
            let Some(note) = notes.iter().find(|n| n.start / STEP == step) else { continue };
            let frac = graph_kind.frac(note);
            let (y, base) = (inner.bottom() - frac * inner.height(), if graph_kind.bipolar() { inner.center().y } else { inner.bottom() });
            let color = widgets::tint(if beats.alt(step) { t::STEP_B_ON() } else { t::STEP_A_ON() }, 0.2 * widgets::hover(&p, &resp));
            p.rect_filled(Rect::from_two_pos(pos2(inner.left(), base), pos2(inner.right(), y)), 0.0, color.gamma_multiply(0.55));
            // The cap marks the value even where the bar has no height: silence, centre, on the grid.
            p.rect_filled(
                Rect::from_center_size(pos2(inner.center().x, y.clamp(inner.top() + 1.0, inner.bottom() - 1.0)), vec2(inner.width(), 2.0)),
                0.0,
                color,
            );
            // Only the column counts, so a sweep above or below the strip pins the value.
            let painted = press.filter(|d| !d.secondary && d.began_on(ui, "rack.bars", &resp));
            let at = painted.and_then(|d| d.crossing(r.x_range())).or_else(|| resp.clicked().then(|| resp.interact_pointer_pos()).flatten().map(|at| at.y));
            let value = at.map(|y| graph_kind.value(((inner.bottom() - y) / inner.height()).clamp(0.0, 1.0)));
            if let Some(value) = value.filter(|v| (v - graph_kind.value(frac)).abs() > 1e-4) {
                let mut params = json!({"channel": channel, "step": step, "drag": painted.map(|d| d.key("bars"))});
                params[param] = json!(value);
                app.exec("step.set", params);
            }
        }
    }

    let swing = Rect::from_center_size(pos2(rect.left() + 20.0, rect.bottom() - 16.0), vec2(20.0, 20.0));
    if let Some(v) = widgets::knob(app, ui, "rack.swing", swing, project.swing, 0.0, "Swing: how late every second step plays") {
        let key = app.drag_key("swing");
        app.exec("transport.swing", json!({"amount": v, "drag": key}));
    }
    p.text(swing.right_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, "Swing", font(10.0), t::TEXT_DIM());
    let toggle = Rect::from_center_size(pos2(rect.left() + 156.0, rect.bottom() - 16.0), vec2(112.0, 20.0));
    text_button(app, ui, "rack.graph", toggle, "Graph editor", graph_open, "Graph editor: velocity, pan, pitch and shift of the selected channel's steps");
    if graph_kind != kind {
        ui.data_mut(|d| d.insert_temp(graph_id, graph_kind));
    }
    let bars = project.pattern_len(pattern) / project.bar_ticks().max(1);
    let length = Rect::from_center_size(pos2(rect.left() + WIDTH / 2.0 + 62.0, rect.bottom() - 16.0), vec2(60.0, 18.0));
    widgets::lcd(&p, length, &format!("{bars} bar{}", if bars == 1 { "" } else { "s" }), 10.0, t::TEXT_DIM(), Align2::CENTER_CENTER);
    let add = Rect::from_center_size(pos2(rect.left() + WIDTH / 2.0, rect.bottom() - 16.0), vec2(40.0, 20.0));
    let resp = widgets::icon_button(app, ui, "rack.add", add, Icon::Plus, false, t::TEXT(), "Add a channel");
    let mut kind = None;
    egui::Popup::menu(&resp).show(|ui| {
        for k in loopcraft_engine::workspace::visible_kinds().iter().filter(|k| k.is_generator()) {
            if widgets::menu_item(app, ui, "rack.add.menu", k.id(), k.label(), true) {
                kind = Some(*k);
            }
        }
    });
    if let Some(k) = kind {
        app.exec("channel.add", json!({"kind": k.id()}));
    }
}

/// Notes drawn to fit `rect`: time across, pitch (over the notes' own range) up.
pub fn mini_notes(p: &egui::Painter, rect: Rect, notes: &[Note], len: u32, color: egui::Color32) {
    let (lo, hi) = notes.iter().fold((127u8, 0u8), |(lo, hi), n| (lo.min(n.key), hi.max(n.key)));
    let span = f32::from(hi.saturating_sub(lo)).max(1.0) + 1.0;
    let h = (rect.height() / span).clamp(1.0, 4.0);
    let p = p.with_clip_rect(rect);
    for n in notes {
        let x = rect.left() + rect.width() * n.start as f32 / len.max(1) as f32;
        let w = (rect.width() * n.len as f32 / len.max(1) as f32 - 1.0).max(1.5);
        let y = rect.bottom() - (f32::from(n.key.saturating_sub(lo)) + 1.0) / span * rect.height();
        p.rect_filled(Rect::from_min_size(pos2(x, y), vec2(w, h)), 0.0, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loopcraft_engine::Session;

    #[test]
    fn steps_group_and_shade_by_the_beats_of_the_bar() {
        let mut project = Project::default();
        let groups = |project: &Project, steps: u32| {
            let beats = Beats::of(project);
            // The shade of each step, and how many gaps come before the last one.
            ((0..steps).map(|step| u8::from(beats.alt(step))).collect::<Vec<_>>(), ((beats.x(steps - 1) - beats.x(0) - (steps - 1) as f32 * 15.0) / 5.0) as u32)
        };
        assert_eq!(groups(&project, 16), (vec![0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0, 1, 1, 1, 1], 3));
        // 3/4: three beats of four steps, and the second bar starts on the first shade again.
        project.beats_per_bar = 3;
        assert_eq!(groups(&project, 24).0, [[0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0]; 2].concat());
        // 6/8: six beats of two steps.
        (project.beats_per_bar, project.beat_unit) = (6, 8);
        assert_eq!(groups(&project, 12), (vec![0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1], 5));
        // A beat unit no file should hold still draws.
        project.beat_unit = 0;
        assert_eq!(groups(&project, 4).1, 0);
    }

    #[test]
    fn a_bar_of_three_four_shows_twelve_steps_and_the_row_menu_goes_by_id() {
        let mut session = Session::default();
        session.view.browser = false;
        session.execute("pattern.timeSignature", &json!({"numerator": 3, "denominator": 4})).unwrap();
        session.execute("channel.step", &json!({"channel": 0, "step": 11})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1400.0, 860.0)).build_eframe(|_| LoopcraftApp::new(session));
        h.run_steps(3);
        let has = |h: &egui_kittest::Harness<'_, LoopcraftApp>, id: &str| h.state().widgets.iter().any(|(w, _)| w == id);
        assert!(has(&h, "rack.0.step11") && !has(&h, "rack.0.step12"));

        // What `ui.click` does with an id: a click in the middle of the rect registered under it.
        let click = |h: &mut egui_kittest::Harness<'_, LoopcraftApp>, id: &str, button: egui::PointerButton| {
            let at = h.state().widgets.iter().rev().find(|(w, _)| w == id).unwrap_or_else(|| panic!("no control '{id}' on screen")).1.center();
            h.event(egui::Event::PointerMoved(at));
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton { pos: at, button, pressed, modifiers: egui::Modifiers::NONE });
            }
            h.run_steps(3);
        };
        click(&mut h, "rack.0.name", egui::PointerButton::Secondary);
        assert!(has(&h, "rack.0.menu.rename") && has(&h, "rack.0.menu.color") && has(&h, "rack.0.menu.clearNotesInThisPattern"));
        click(&mut h, "rack.0.menu.rotateRight", egui::PointerButton::Primary);
        let project = &h.state().session.project;
        let starts: Vec<u32> = project.patterns[0].notes[&project.channels[0].id].iter().map(|n| n.start).collect();
        assert_eq!(starts, [0], "the last step of the 3/4 bar wraps to the first");
        assert!(!has(&h, "rack.0.menu.rotateRight"), "choosing an item closes the menu");
    }
}
