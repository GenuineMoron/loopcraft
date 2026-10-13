//! The channel rack: one row per instrument with mute, pan, volume, mixer routing, the channel
//! button and the step sequencer (or a miniature of the piano roll when the channel has melodic
//! notes).

use egui::{Align2, Rect, Sense, Ui, pos2, vec2};
use loopcraft_project::{Note, PluginKind, ROOT_KEY, STEP};
use serde_json::json;

use crate::theme::{self as t, font};
use crate::widgets::{self, Icon};
use crate::{LoopcraftApp, PluginTarget};

pub const WIDTH: f32 = 500.0;
const ROW: f32 = 28.0;
const STEPS_X: f32 = 226.0;
/// The most steps a row shows (four bars); longer patterns are edited in the piano roll.
const MAX_STEPS: u32 = 64;

fn is_step_note(n: &Note) -> bool {
    n.key == ROOT_KEY && n.start.is_multiple_of(STEP) && n.len <= STEP
}

pub fn show(app: &mut LoopcraftApp, ui: &mut Ui) {
    let project = app.session.project.clone();
    let pattern = app.session.pattern;
    let panel = ui.clip_rect();
    widgets::shade(ui.painter(), panel, widgets::tint(t::RACK(), 0.07), widgets::tint(t::RACK(), -0.1));
    // One button per sixteenth of the pattern's length; the panel scrolls when that is wide.
    let steps = (project.pattern_len(pattern) / STEP).clamp(16, MAX_STEPS);
    let width = WIDTH.max(STEPS_X + steps as f32 * 15.0 + (steps / 4) as f32 * 5.0 + 10.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, project.channels.len() as f32 * ROW + 38.0), Sense::hover());
    let p = ui.painter().clone();
    let no_notes = Vec::new();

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
        if let Some(v) = widgets::knob(app, ui, &id("volume"), cell(49.0, 20.0, 20.0), ch.volume, 0.78, "Channel volume") {
            let key = app.drag_key(&id("volume"));
            app.exec("channel.set", json!({"channel": i, "volume": v, "drag": key}));
        }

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
        p.with_clip_rect(name.shrink(2.0)).text(name.center() + vec2(2.0, sink), Align2::CENTER_CENTER, &ch.name, t::display(12.5), egui::Color32::WHITE);
        if resp.clicked() {
            app.exec("channel.select", json!({"channel": i}));
            app.open_plugin(PluginTarget::Channel(i));
        }
        let mut action: Option<(&str, serde_json::Value)> = None;
        let mut rename = false;
        resp.context_menu(|ui| {
            if ui.button("Rename…").clicked() {
                rename = true;
                ui.close();
            }
            for (label, command, params) in [
                ("Piano roll", "view.pianoRoll", json!({"open": true})),
                ("Fill each 2 steps", "channel.fillSteps", json!({"channel": i, "every": 2})),
                ("Fill each 4 steps", "channel.fillSteps", json!({"channel": i, "every": 4})),
                ("Route to free mixer track", "channel.routeToFree", json!({"channel": i})),
                ("Move up", "channel.moveUp", json!({"channel": i})),
                ("Move down", "channel.moveDown", json!({"channel": i})),
                ("Clone", "channel.clone", json!({"channel": i})),
                ("Delete", "channel.remove", json!({"channel": i})),
                ("Clear notes in this pattern", "note.clear", json!({"channel": i})),
            ] {
                if ui.button(label).clicked() {
                    action = Some((command, params));
                    ui.close();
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

        let notes = project.patterns.get(pattern).and_then(|pat| pat.notes.get(&ch.id)).unwrap_or(&no_notes);
        if notes.iter().all(is_step_note) {
            for step in 0..steps {
                let r = cell(STEPS_X + step as f32 * 15.0 + (step / 4) as f32 * 5.0, 13.0, 20.0);
                let on = notes.iter().any(|n| n.start == step * STEP);
                let resp = widgets::hit(app, ui, &id(&format!("step{step}")), r, Sense::click(), "Step: click to switch on, right-click to switch off");
                let alt = step / 4 % 2 == 1;
                let color = match (on, alt) {
                    (true, false) => t::STEP_A_ON(),
                    (true, true) => t::STEP_B_ON(),
                    (false, false) => t::STEP_A(),
                    (false, true) => t::STEP_B(),
                };
                if on {
                    p.rect_filled(r.expand(2.0), 4.0, color.gamma_multiply(0.14));
                }
                widgets::raised(&p, r, 2.5, widgets::tint(color, 0.16 * widgets::hover(&p, &resp)), resp.is_pointer_button_down_on());
                if resp.clicked() || resp.secondary_clicked() {
                    app.exec("channel.step", json!({"channel": i, "step": step, "on": resp.clicked()}));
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

    let swing = Rect::from_center_size(pos2(rect.left() + 20.0, rect.bottom() - 16.0), vec2(20.0, 20.0));
    if let Some(v) = widgets::knob(app, ui, "rack.swing", swing, project.swing, 0.0, "Swing: how late every second step plays") {
        let key = app.drag_key("swing");
        app.exec("transport.swing", json!({"amount": v, "drag": key}));
    }
    p.text(swing.right_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, "Swing", font(10.0), t::TEXT_DIM());
    let add = Rect::from_center_size(pos2(rect.left() + WIDTH / 2.0, rect.bottom() - 16.0), vec2(40.0, 20.0));
    let resp = widgets::icon_button(app, ui, "rack.add", add, Icon::Plus, false, t::TEXT(), "Add a channel");
    let mut kind = None;
    egui::Popup::menu(&resp).show(|ui| {
        for k in PluginKind::ALL.iter().filter(|k| k.is_generator()) {
            if ui.button(k.label()).clicked() {
                kind = Some(*k);
                ui.close();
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
