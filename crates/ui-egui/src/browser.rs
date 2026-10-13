//! The browser: tabs over a tree of the current project and the plugin database. Clicking an
//! instrument adds a channel; clicking an effect adds it to the selected mixer track.

use egui::{Color32, Rect, Sense, Ui, pos2, vec2};
use loopcraft_project::PluginKind;
use serde_json::{Value, json};

use crate::theme::{self as t, line};
use crate::{LoopcraftApp, widgets};

const TABS: [&str; 3] = ["ALL", "PROJECT", "PLUGINS"];
/// Section tints: each kind of content keeps its colour down the tree.
const PROJECT: Color32 = Color32::from_rgb(232, 156, 132);
const PATTERNS: Color32 = Color32::from_rgb(156, 214, 150);
const CHANNELS: Color32 = Color32::from_rgb(236, 196, 120);
const PLUGINS: Color32 = Color32::from_rgb(190, 160, 226);
const EFFECTS: Color32 = Color32::from_rgb(132, 190, 232);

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
        let galley = p.layout_no_wrap(name.to_string(), t::display(11.5), if app.browser_tab == i { t::TEXT() } else { t::TEXT_DIM() });
        let r = Rect::from_min_size(pos2(x, tabs.top() + 3.0), vec2(galley.size().x + 14.0, 20.0));
        let resp = widgets::hit(app, ui, &format!("browser.tab.{}", name.to_lowercase()), r, Sense::click(), "Browser tab");
        if app.browser_tab == i {
            p.rect_stroke(r, 3.0, egui::Stroke::new(1.2, t::ACCENT()), egui::StrokeKind::Inside);
        }
        p.galley(r.center() - galley.size() / 2.0, galley, t::TEXT());
        if resp.clicked() {
            app.browser_tab = i;
        }
        x = r.right() + 4.0;
    }

    let project = app.session.project.clone();
    let tab = app.browser_tab;
    let mut action: Option<(&str, Value)> = None;
    let body = Rect::from_min_max(tabs.left_bottom() + vec2(6.0, 6.0), rect.max - vec2(6.0, 6.0));
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(body));
    egui::ScrollArea::vertical().id_salt("browser").auto_shrink(false).show(&mut inner, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        let mut row = |ui: &mut Ui, app: &mut LoopcraftApp, id: String, text: &str, color: Color32, selected: bool, command: &'static str, params: Value| {
            let resp = ui.selectable_label(selected, egui::RichText::new(text).color(color).size(12.5));
            app.register(&id, resp.rect);
            if resp.clicked() {
                action = Some((command, params));
            }
        };
        let section = |title: &str, color: Color32| egui::CollapsingHeader::new(egui::RichText::new(title).color(color).size(13.0).strong()).default_open(true);
        if tab != 2 {
            section("Current project", PROJECT).show(ui, |ui| {
                section("Patterns", PATTERNS).show(ui, |ui| {
                    for (i, pat) in project.patterns.iter().enumerate() {
                        row(ui, app, format!("browser.pattern{i}"), &pat.name, PATTERNS, app.session.pattern == i, "pattern.select", json!({"pattern": i}));
                    }
                });
                section("Channels", CHANNELS).show(ui, |ui| {
                    for (i, ch) in project.channels.iter().enumerate() {
                        row(ui, app, format!("browser.channel{i}"), &ch.name, CHANNELS, app.session.channel == i, "channel.select", json!({"channel": i}));
                    }
                });
            });
        }
        if tab != 1 {
            section("Plugin database", PLUGINS).show(ui, |ui| {
                for (title, color, generators, command) in [("Generators", PLUGINS, true, "channel.add"), ("Effects", EFFECTS, false, "mixer.addEffect")] {
                    section(title, color).show(ui, |ui| {
                        for kind in PluginKind::ALL.iter().filter(|k| k.is_generator() == generators) {
                            row(ui, app, format!("browser.plugin.{}", kind.id()), kind.label(), color, false, command, json!({"kind": kind.id()}));
                        }
                    });
                }
            });
        }
    });
    if let Some((command, params)) = action {
        app.exec(command, params);
    }
}
