//! The mixer: a strip per insert (name, mute, pan, fader, meter, and at its foot the send it
//! receives from the selected insert) and the selected insert's effect rack on the right.

use std::f32::consts::FRAC_PI_2;

use egui::{Align2, Pos2, Rect, Response, Sense, Ui, pos2, vec2};
use loopcraft_engine::Session;
use serde_json::{Value, json};

use crate::theme::{self as t, font, line};
use crate::{LoopcraftApp, PluginTarget, widgets};

const STRIP_W: f32 = 38.0;
const MASTER_W: f32 = 50.0;
const FX_W: f32 = 190.0;
const SLOTS: usize = 10;
/// Height of the routing row at the foot of a strip.
const SEND_H: f32 = 28.0;

/// Fader travel ↔ gain: 80% of the travel is unity, the top is about +4 dB.
pub(crate) fn fader_to_gain(pos: f32) -> f32 {
    (pos.clamp(0.0, 1.0) / 0.8).powi(2)
}

pub(crate) fn gain_to_fader(gain: f32) -> f32 {
    (gain.max(0.0).sqrt() * 0.8).clamp(0.0, 1.0)
}

pub fn insert_name(session: &Session, i: usize) -> String {
    match session.project.mixer.get(i) {
        Some(ins) if !ins.name.is_empty() => ins.name.clone(),
        _ if i == 0 => "Master".into(),
        _ => format!("Insert {i}"),
    }
}

/// A right-click menu of commands on the control `id`, whose response is `resp` (label, command,
/// parameters): the one picked, if any. Agents click an item as `<id>.menu.<label>`, the label
/// spelled as [`widgets::menu_id`] has it.
pub(crate) fn menu<const N: usize>(
    app: &mut LoopcraftApp,
    resp: &Response,
    id: &str,
    items: impl FnOnce() -> [(&'static str, &'static str, Value); N],
) -> Option<(&'static str, Value)> {
    let mut picked = None;
    resp.context_menu(|ui| {
        let menu = format!("{id}.menu");
        for (label, command, params) in items() {
            if widgets::menu_item(app, ui, &menu, &widgets::menu_id(label), label, true) {
                picked = Some((command, params));
            }
        }
    });
    picked
}

/// What every control of a parameter offers on a right-click: an automation clip of `target`,
/// and a hardware controller for it.
pub(crate) fn target_items(target: Value) -> [(&'static str, &'static str, Value); 2] {
    [
        ("Create automation clip", "automation.add", json!({"target": target, "place": true})),
        ("Link to controller…", "controller.learn", json!({"target": target})),
    ]
}

/// The right-click menu of the control `id` (painted earlier this frame) over `target`.
pub(crate) fn target_menu(app: &mut LoopcraftApp, ui: &Ui, id: &str, target: Value) {
    if let Some((command, params)) = ui.ctx().read_response(egui::Id::new(id)).and_then(|resp| menu(app, &resp, id, || target_items(target))) {
        app.exec(command, params);
    }
}

pub fn show(app: &mut LoopcraftApp, ui: &mut Ui) {
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, Sense::hover());
    ui.painter().rect_filled(rect, 0.0, t::MIXER());
    let (strips, fx) = rect.split_left_right_at_x(rect.right() - FX_W);
    let count = app.session.project.mixer.len();
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(strips));
    egui::ScrollArea::horizontal().id_salt("mixer.strips").auto_shrink(false).show(&mut child, |ui| {
        let (area, _) = ui.allocate_exact_size(vec2(MASTER_W + 6.0 + STRIP_W * count.saturating_sub(1) as f32, strips.height() - 12.0), Sense::hover());
        for i in 0..count {
            let x = if i == 0 { area.left() } else { area.left() + MASTER_W + 6.0 + STRIP_W * (i - 1) as f32 };
            let strip_rect = Rect::from_min_size(pos2(x, area.top()), vec2(if i == 0 { MASTER_W } else { STRIP_W }, area.height()));
            if ui.is_rect_visible(strip_rect) {
                strip(app, ui, i, strip_rect);
            }
        }
    });
    effects(app, ui, fx);
}

fn strip(app: &mut LoopcraftApp, ui: &Ui, i: usize, rect: Rect) {
    let project = app.session.project.clone();
    let Some(ins) = project.mixer.get(i) else { return };
    let p = ui.painter().clone();
    let selected = app.session.insert == i;
    let id = |what: &str| format!("mixer.{i}.{what}");
    let base = if selected { t::MIXER_SELECTED() } else { t::MIXER() };
    widgets::shade(&p, rect.shrink2(vec2(0.5, 0.0)), widgets::tint(base, 0.05), widgets::tint(base, -0.1));
    p.line_segment([rect.left_top() + vec2(1.0, 0.0), rect.left_bottom() + vec2(1.0, 0.0)], line(egui::Color32::from_white_alpha(22)));
    p.line_segment([rect.right_top(), rect.right_bottom()], line(t::BORDER()));

    let head = Rect::from_min_size(rect.min, vec2(rect.width(), 86.0));
    let head_resp = widgets::hit(
        app,
        ui,
        &id("select"),
        head,
        Sense::click(),
        "Mixer track: click to select and see its effects, double-click to rename, right-click for more",
    );
    if head_resp.clicked() {
        app.exec("mixer.select", json!({"insert": i}));
    }
    let (mut rename, mut color) = (head_resp.double_clicked(), None);
    head_resp.context_menu(|ui| {
        let menu = id("menu");
        rename |= widgets::menu_item(app, ui, &menu, "rename", "Rename…", true);
        color = widgets::color_menu(app, ui, &menu, ins.color, "Mixer track colour");
    });
    if rename {
        let name = insert_name(&app.session, i);
        app.ask("Rename mixer track", &name, "mixer.set", json!({"insert": i}));
    }
    if let Some(color) = color {
        app.exec("mixer.set", json!({"insert": i, "color": color}));
    }
    widgets::raised(
        &p,
        Rect::from_min_size(rect.min, vec2(rect.width(), 16.0)).shrink(1.0),
        2.0,
        if selected { t::LED().gamma_multiply(0.8) } else { t::rgb_of(ins.color).gamma_multiply(0.8) },
        false,
    );
    p.text(pos2(rect.center().x, rect.top() + 8.0), Align2::CENTER_CENTER, if i == 0 { "M".to_string() } else { i.to_string() }, font(10.0), t::TEXT());
    let galley = p.layout_no_wrap(insert_name(&app.session, i), font(11.0), if project.insert_audible(i) { t::TEXT() } else { t::TEXT_DIM() });
    // Rotated a quarter turn: reads bottom to top.
    let text_pos = pos2(rect.center().x - galley.size().y / 2.0, (head.bottom() - 2.0).min(rect.top() + 20.0 + galley.size().x.min(64.0)));
    p.with_clip_rect(head).add(egui::epaint::TextShape::new(text_pos, galley, t::TEXT()).with_angle(-FRAC_PI_2));

    let cx = rect.center().x;
    let resp = widgets::led(
        app,
        ui,
        &id("mute"),
        Rect::from_center_size(pos2(cx, head.bottom() + 9.0), vec2(13.0, 13.0)),
        project.insert_audible(i),
        "Mute / solo: click to mute, right-click to solo",
    );
    if resp.clicked() {
        app.exec("mixer.set", json!({"insert": i, "muted": !ins.muted}));
    }
    if resp.secondary_clicked() && i > 0 {
        app.exec("mixer.set", json!({"insert": i, "solo": !ins.solo}));
    }
    if let Some(v) = widgets::knob(
        app,
        ui,
        &id("pan"),
        Rect::from_center_size(pos2(cx, head.bottom() + 32.0), vec2(26.0, 26.0)),
        (ins.pan + 1.0) / 2.0,
        0.5,
        "Mixer track panning",
    ) {
        let key = app.drag_key(&id("pan"));
        app.exec("mixer.set", json!({"insert": i, "pan": v * 2.0 - 1.0, "drag": key}));
    }
    target_menu(app, ui, &id("pan"), json!({"type": "insert-pan", "insert": i}));

    let travel = Rect::from_min_max(pos2(rect.left() + 5.0, head.bottom() + 52.0), pos2(rect.right() - 5.0, rect.bottom() - SEND_H));
    if travel.height() < 20.0 {
        return;
    }
    send(app, ui, i, pos2(cx, rect.bottom() - SEND_H / 2.0));
    let slot = Rect::from_min_max(pos2(travel.left() + 6.0, travel.top()), pos2(travel.left() + 9.0, travel.bottom()));
    widgets::sunken(&p, slot.expand2(vec2(1.0, 0.0)), 1.0, t::FADER_SLOT());
    // Scale marks every 6 dB, longer at unity.
    for db in [6.0f32, 0.0, -6.0, -12.0, -18.0, -24.0, -36.0, -48.0] {
        let y = travel.bottom() - 5.0 - (travel.height() - 10.0) * gain_to_fader(10f32.powf(db / 20.0));
        let len = if db == 0.0 { 5.0 } else { 3.0 };
        p.line_segment([pos2(slot.left() - 2.0 - len, y), pos2(slot.left() - 2.0, y)], line(t::TEXT_DIM().gamma_multiply(if db == 0.0 { 0.9 } else { 0.45 })));
    }
    let meter = Rect::from_min_max(pos2(travel.right() - 9.0, travel.top()), travel.right_bottom());
    widgets::meter(&p, meter, app.meters.get(i).copied().unwrap_or_default());
    if i == 0 {
        // The master's meter carries a dB scale, in the room its wider strip leaves beside the fader.
        for db in [0.0f32, 6.0, 12.0, 18.0, 24.0, 36.0] {
            let y = meter.bottom() - 1.0 - (meter.height() - 2.0) * widgets::meter_frac(-db);
            p.line_segment([pos2(meter.left() - 3.0, y), pos2(meter.left() - 1.0, y)], line(t::TEXT_DIM().gamma_multiply(0.6)));
            p.text(pos2(meter.left() - 4.0, y), Align2::RIGHT_CENTER, db.to_string(), font(8.0), t::TEXT_DIM());
        }
    }
    let fader = Rect::from_min_max(travel.min, pos2(travel.right() - 11.0, travel.bottom()));
    let db = 20.0 * ins.volume.max(1e-5).log10();
    let reading =
        if ins.volume < 1e-4 { "Mixer track volume: -inf dB".to_string() } else { format!("Mixer track volume: {db:+.1} dB (drag; double-click for 0 dB)") };
    let resp = widgets::hit(app, ui, &id("volume"), fader, Sense::click_and_drag(), &reading);
    let tools = || {
        let [automate, link] = target_items(json!({"type": "insert-volume", "insert": i}));
        [automate, link, ("Reset this track", "mixer.reset", json!({"insert": i}))]
    };
    if let Some((command, params)) = menu(app, &resp, &id("volume"), tools) {
        app.exec(command, params);
    }
    let pos = gain_to_fader(ins.volume);
    let cap = Rect::from_center_size(pos2(slot.center().x, travel.bottom() - 5.0 - (travel.height() - 10.0) * pos), vec2(15.0, 13.0));
    let cap_color = widgets::tint(if i == 0 { t::LED() } else { t::FADER_CAP() }, 0.3 * widgets::hover(&p, &resp));
    p.rect_filled(cap.translate(vec2(0.0, 2.0)), 2.0, egui::Color32::from_black_alpha(80));
    widgets::raised(&p, cap, 2.0, cap_color, false);
    for dy in [-2.5, 0.0, 2.5] {
        p.line_segment([cap.left_center() + vec2(2.5, dy), cap.right_center() + vec2(-2.5, dy)], line(widgets::tint(cap_color, -0.45)));
    }
    let new = if resp.double_clicked() {
        Some(0.8)
    } else {
        resp.interact_pointer_pos().filter(|_| resp.dragged()).map(|ptr| (travel.bottom() - 5.0 - ptr.y) / (travel.height() - 10.0))
    };
    if let Some(pos) = new {
        let key = app.drag_key(&id("volume"));
        app.exec("mixer.set", json!({"insert": i, "volume": fader_to_gain(pos), "drag": key}));
    }
}

/// The routing control at the foot of strip `i`: how much of the selected insert it receives (its
/// light is the accent colour when that feeds the sidechain bus), or on the master whether the
/// selected insert feeds it. Right-click for the routing menu. The selected strip and the master's
/// own selection show none.
fn send(app: &mut LoopcraftApp, ui: &Ui, i: usize, center: Pos2) {
    let from = app.session.insert;
    let project = app.session.project.clone();
    let Some(src) = project.mixer.get(from).filter(|_| from != 0 && from != i) else { return };
    let id = format!("mixer.{i}.send");
    let name = insert_name(&app.session, from);
    let only = || ("Route to this track only", "mixer.routeTo", json!({"insert": from, "to": i}));
    if i == 0 {
        let lamp = Rect::from_center_size(center, vec2(13.0, 13.0));
        let resp = widgets::led(app, ui, &id, lamp, src.to_master, &format!("{name} to master: click to switch the route on or off, right-click for routing"));
        if resp.clicked() {
            app.exec("mixer.route", json!({"insert": from, "to_master": !src.to_master}));
        }
        if let Some((command, params)) = menu(app, &resp, &id, || [only()]) {
            app.exec(command, params);
        }
        return;
    }
    let (level, keyed) = src.sends.iter().find(|s| s.to == i).map_or((0.0, false), |s| (s.level, s.sidechain));
    let knob = Rect::from_center_size(center - vec2(5.0, 0.0), vec2(20.0, 20.0));
    let kind = if keyed { "Sidechain" } else { "Send" };
    let hint = format!("{kind} from {name}: click to connect, drag for the level, down to zero to disconnect, right-click for routing");
    let turned = widgets::knob(app, ui, &id, knob, level, 1.0, &hint);
    widgets::light(ui.painter(), center + vec2(12.0, 0.0), 2.5, if keyed { t::ACCENT() } else { t::LED() }, level > 0.0);
    let Some(resp) = ui.ctx().read_response(egui::Id::new(id.as_str())) else { return };
    // A plain send is the sidechain switched off: either way the send is made when it is missing.
    let sidechain = |on: bool| json!({"insert": from, "to": i, "on": on});
    let routes = || [only(), ("Sidechain to this track", "mixer.sidechain", sidechain(true)), ("Send to this track", "mixer.sidechain", sidechain(false))];
    if let Some((command, params)) = menu(app, &resp, &id, routes) {
        app.exec(command, params);
    } else if level == 0.0 && resp.clicked() {
        app.exec("mixer.send", json!({"insert": from, "to": i, "level": 1.0}));
    } else if let Some(v) = turned {
        let key = app.drag_key(&id);
        app.exec("mixer.send", json!({"insert": from, "to": i, "level": v, "drag": key}));
    }
}

fn effects(app: &mut LoopcraftApp, ui: &Ui, rect: Rect) {
    let project = app.session.project.clone();
    let insert = app.session.insert;
    let Some(ins) = project.mixer.get(insert) else { return };
    let p = ui.painter().with_clip_rect(rect);
    p.rect_filled(rect, 0.0, t::INSET());
    p.line_segment([rect.left_top(), rect.left_bottom()], line(t::BORDER()));
    widgets::label(
        &p,
        Rect::from_min_size(rect.min + vec2(8.0, 2.0), vec2(rect.width() - 16.0, 20.0)),
        &format!("Mixer – {}", insert_name(&app.session, insert)),
        11.0,
        t::TEXT(),
    );
    for s in 0..SLOTS {
        let row = Rect::from_min_size(rect.min + vec2(6.0, 26.0 + 23.0 * s as f32), vec2(rect.width() - 12.0, 21.0));
        if row.bottom() > rect.bottom() {
            break;
        }
        let id = format!("mixer.slot{s}");
        let slot = ins.effects.get(s);
        let name = Rect::from_min_max(row.min + vec2(20.0, 0.0), row.max);
        let resp = widgets::hit(
            app,
            ui,
            &id,
            name,
            Sense::click(),
            if slot.is_some() { "Effect: click to open, right-click to move or remove" } else { "Empty slot: click to add an effect" },
        );
        if slot.is_some() {
            widgets::button_face(&p, row, &resp, t::BUTTON(), false);
        } else {
            widgets::sunken(&p, row, 2.0, if resp.hovered() { t::WINDOW() } else { t::INSET_DARK() });
        }
        match slot {
            Some(fx) => {
                let led = Rect::from_center_size(pos2(row.left() + 10.0, row.center().y), vec2(11.0, 11.0));
                if widgets::led(app, ui, &format!("{id}.enabled"), led, fx.enabled, "Switch this effect on or off").clicked() {
                    app.exec("mixer.effect", json!({"insert": insert, "slot": s, "enabled": !fx.enabled}));
                }
                widgets::label(&p, name.shrink2(vec2(4.0, 0.0)), fx.plugin.kind.label(), 11.0, if fx.enabled { t::TEXT() } else { t::TEXT_DIM() });
                if resp.clicked() {
                    app.open_plugin(PluginTarget::Effect(insert, s));
                }
                let moves = || {
                    [
                        ("Move up", "mixer.moveEffect", json!({"insert": insert, "slot": s, "to": s.saturating_sub(1)})),
                        ("Move down", "mixer.moveEffect", json!({"insert": insert, "slot": s, "to": s + 1})),
                        ("Remove", "mixer.removeEffect", json!({"insert": insert, "slot": s})),
                    ]
                };
                if let Some((command, params)) = menu(app, &resp, &id, moves) {
                    // Slot numbers shift: any open editors for this track would point at the wrong effect.
                    app.plugin_windows.retain(|w| !matches!(w, PluginTarget::Effect(i, _) if *i == insert));
                    app.exec(command, params);
                }
            }
            None => {
                widgets::label(&p, name.shrink2(vec2(4.0, 0.0)), &format!("Slot {}", s + 1), 11.0, t::TEXT_DIM().gamma_multiply(0.7));
                let mut kind = None;
                egui::Popup::menu(&resp).show(|ui| {
                    for k in loopcraft_engine::workspace::visible_kinds().iter().filter(|k| !k.is_generator()) {
                        if widgets::menu_item(app, ui, &format!("{id}.menu"), k.id(), k.label(), true) {
                            kind = Some(*k);
                        }
                    }
                });
                if let Some(k) = kind {
                    app.exec("mixer.addEffect", json!({"insert": insert, "kind": k.id()}));
                }
            }
        }
    }
}
