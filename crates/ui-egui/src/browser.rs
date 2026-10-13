//! The browser: tabs over a tree of the current project and the plugin database. Rows are bare
//! lettering with a small icon; the row under the pointer lights up. Clicking a folder opens or
//! closes it, an instrument adds a channel, an effect goes onto the selected mixer track.

use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use loopcraft_project::PluginKind;
use serde_json::{Value, json};

use crate::theme::{self as t, font, line};
use crate::{LoopcraftApp, widgets};

const TABS: [&str; 3] = ["ALL", "PROJECT", "PLUGINS"];
const ROW: f32 = 23.0;
const INDENT: f32 = 15.0;
/// Section tints: each kind of content keeps its colour down the tree.
const PROJECT: Color32 = Color32::from_rgb(232, 156, 132);
const PATTERNS: Color32 = Color32::from_rgb(150, 212, 160);
const CHANNELS: Color32 = Color32::from_rgb(236, 196, 120);
const PLUGINS: Color32 = Color32::from_rgb(196, 166, 232);
const EFFECTS: Color32 = Color32::from_rgb(132, 190, 236);

#[derive(Clone, Copy, PartialEq)]
enum Glyph {
    Folder { open: bool },
    Pattern,
    Channel,
    Generator,
    Effect,
}

/// A small original pictogram at `c`, about 12 px across.
fn glyph(p: &egui::Painter, kind: Glyph, c: Pos2, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    match kind {
        Glyph::Folder { open } => {
            let body = Rect::from_center_size(c + vec2(0.0, 1.0), vec2(12.0, 8.0));
            p.rect_filled(Rect::from_min_size(body.left_top() - vec2(0.0, 2.5), vec2(5.5, 3.5)), 1.0, color);
            if open {
                p.rect_filled(body, 1.5, color);
            } else {
                p.rect_stroke(body, 1.5, stroke, egui::StrokeKind::Inside);
            }
        }
        Glyph::Pattern => {
            for (i, w) in [8.0, 5.0, 10.0].into_iter().enumerate() {
                p.rect_filled(Rect::from_min_size(c + vec2(-5.0 + i as f32 * 1.5, -4.5 + i as f32 * 3.5), vec2(w, 2.0)), 0.5, color);
            }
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
        Glyph::Effect => {
            let points: Vec<Pos2> =
                [(-6.0, 0.0), (-3.5, -4.0), (-1.0, 4.0), (1.5, -4.0), (4.0, 4.0), (6.0, 0.0)].into_iter().map(|(x, y)| c + vec2(x, y)).collect();
            p.add(egui::Shape::line(points, stroke));
        }
    }
}

/// One row of the tree. The lettering and icon ease towards white under the pointer and step
/// down a pixel while pressed.
fn row(app: &mut LoopcraftApp, ui: &mut Ui, id: &str, depth: usize, kind: Glyph, text: &str, tint: Color32, selected: bool, bold: bool) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    let resp = widgets::hit(app, ui, id, rect, Sense::click(), "");
    let p = ui.painter();
    let lit = ui.ctx().animate_bool_with_time(resp.id.with("lit"), resp.hovered(), 0.1);
    let down = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };
    if selected {
        p.rect_filled(rect.shrink2(vec2(0.0, 1.0)), 3.0, Color32::from_white_alpha(16));
        p.rect_filled(Rect::from_min_size(rect.left_top() + vec2(0.0, 3.0), vec2(2.5, rect.height() - 6.0)), 1.0, tint);
    }
    let color = widgets::mix(tint, Color32::WHITE, if selected { 0.75 } else { lit * 0.8 });
    let x = rect.left() + 8.0 + depth as f32 * INDENT;
    glyph(p, kind, pos2(x + 7.0, rect.center().y + down), color);
    let face = if bold { t::display(13.5) } else { font(13.0) };
    p.with_clip_rect(rect).text(pos2(x + 20.0, rect.center().y + down), egui::Align2::LEFT_CENTER, text, face, color);
    resp.clicked()
}

/// A folder row: returns whether it is open, toggling on click.
fn folder(app: &mut LoopcraftApp, ui: &mut Ui, key: &'static str, depth: usize, title: &str, tint: Color32) -> bool {
    let open = !app.browser_closed.contains(&key);
    if row(app, ui, &format!("browser.folder.{key}"), depth, Glyph::Folder { open }, title, tint, false, true) {
        if open {
            app.browser_closed.push(key);
        } else {
            app.browser_closed.retain(|k| *k != key);
        }
    }
    open
}

pub fn show(app: &mut LoopcraftApp, ui: &mut Ui, rect: Rect) {
    let p = ui.painter().clone();
    p.rect_filled(rect, 0.0, t::BROWSER());
    p.line_segment([rect.right_top(), rect.right_bottom()], line(t::BORDER()));

    let header = Rect::from_min_size(rect.min, vec2(rect.width(), 22.0));
    widgets::shade(&p, header, widgets::tint(t::WINDOW_TITLE(), 0.05), widgets::tint(t::WINDOW_TITLE(), -0.06));
    p.text(header.left_center() + vec2(10.0, 0.0), egui::Align2::LEFT_CENTER, "Browser", t::display(13.0), t::TEXT());
    let tabs = Rect::from_min_size(header.left_bottom(), vec2(rect.width(), 26.0));
    p.rect_filled(tabs, 0.0, t::INSET());
    let mut x = tabs.left() + 6.0;
    for (i, name) in TABS.into_iter().enumerate() {
        let active = app.browser_tab == i;
        let width = p.layout_no_wrap(name.to_string(), t::display(11.5), t::TEXT()).size().x + 14.0;
        let r = Rect::from_min_size(pos2(x, tabs.top() + 3.0), vec2(width, 20.0));
        let resp = widgets::hit(app, ui, &format!("browser.tab.{}", name.to_lowercase()), r, Sense::click(), "Browser tab");
        let lit = ui.ctx().animate_bool_with_time(resp.id.with("lit"), resp.hovered() || active, 0.1);
        if active {
            p.rect_stroke(r, 3.0, Stroke::new(1.2, t::ACCENT()), egui::StrokeKind::Inside);
        }
        let down = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };
        p.text(r.center() + vec2(0.0, down), egui::Align2::CENTER_CENTER, name, t::display(11.5), widgets::mix(t::TEXT_DIM(), t::TEXT(), lit));
        if resp.clicked() {
            app.browser_tab = i;
        }
        x = r.right() + 4.0;
    }

    let project = app.session.project.clone();
    let tab = app.browser_tab;
    let mut action: Option<(&str, Value)> = None;
    let body = Rect::from_min_max(tabs.left_bottom() + vec2(0.0, 4.0), rect.max - vec2(1.0, 4.0));
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(body));
    egui::ScrollArea::vertical().id_salt("browser").auto_shrink(false).show(&mut inner, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if tab != 2 && folder(app, ui, "project", 0, "Current project", PROJECT) {
            if folder(app, ui, "patterns", 1, "Patterns", PATTERNS) {
                for (i, pat) in project.patterns.iter().enumerate() {
                    if row(app, ui, &format!("browser.pattern{i}"), 2, Glyph::Pattern, &pat.name, PATTERNS, app.session.pattern == i, false) {
                        action = Some(("pattern.select", json!({"pattern": i})));
                    }
                }
            }
            if folder(app, ui, "channels", 1, "Channels", CHANNELS) {
                for (i, ch) in project.channels.iter().enumerate() {
                    if row(app, ui, &format!("browser.channel{i}"), 2, Glyph::Channel, &ch.name, CHANNELS, app.session.channel == i, false) {
                        action = Some(("channel.select", json!({"channel": i})));
                    }
                }
            }
        }
        if tab != 1 && folder(app, ui, "plugins", 0, "Plugin database", PLUGINS) {
            for (key, title, tint, generators, icon, command) in [
                ("generators", "Generators", PLUGINS, true, Glyph::Generator, "channel.add"),
                ("effects", "Effects", EFFECTS, false, Glyph::Effect, "mixer.addEffect"),
            ] {
                if folder(app, ui, key, 1, title, tint) {
                    for kind in PluginKind::ALL.iter().filter(|k| k.is_generator() == generators) {
                        if row(app, ui, &format!("browser.plugin.{}", kind.id()), 2, icon, kind.label(), tint, false, false) {
                            action = Some((command, json!({"kind": kind.id()})));
                        }
                    }
                }
            }
        }
    });
    if let Some((command, params)) = action {
        app.exec(command, params);
    }
}
