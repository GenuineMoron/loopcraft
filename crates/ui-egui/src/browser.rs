//! The browser: the current project's patterns and channels, and the plugin database. Clicking an
//! instrument adds a channel; clicking an effect adds it to the selected mixer track.

use egui::{Rect, Ui};
use loopcraft_project::PluginKind;
use serde_json::{Value, json};

use crate::LoopcraftApp;
use crate::theme::{self as t, line};

pub fn show(app: &mut LoopcraftApp, ui: &mut Ui, rect: Rect) {
    ui.painter().rect_filled(rect, 0.0, t::INSET());
    ui.painter().line_segment([rect.right_top(), rect.right_bottom()], line(t::BORDER()));
    let project = app.session.project.clone();
    let mut action: Option<(&str, Value)> = None;
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(6.0)));
    egui::ScrollArea::vertical().id_salt("browser").auto_shrink(false).show(&mut inner, |ui| {
        let mut row = |ui: &mut Ui, app: &mut LoopcraftApp, id: String, text: &str, selected: bool, command: &'static str, params: Value| {
            let resp = ui.selectable_label(selected, text);
            app.register(&id, resp.rect);
            if resp.clicked() {
                action = Some((command, params));
            }
        };
        let section = |title: &str| egui::CollapsingHeader::new(egui::RichText::new(title).color(t::TEXT()).strong()).default_open(true);
        ui.label(egui::RichText::new("BROWSER").color(t::ACCENT()).small());
        section("Current project").show(ui, |ui| {
            section("Patterns").show(ui, |ui| {
                for (i, pat) in project.patterns.iter().enumerate() {
                    row(ui, app, format!("browser.pattern{i}"), &pat.name, app.session.pattern == i, "pattern.select", json!({"pattern": i}));
                }
            });
            section("Channels").show(ui, |ui| {
                for (i, ch) in project.channels.iter().enumerate() {
                    row(ui, app, format!("browser.channel{i}"), &ch.name, app.session.channel == i, "channel.select", json!({"channel": i}));
                }
            });
        });
        section("Plugin database").show(ui, |ui| {
            for (title, generators, command) in [("Generators", true, "channel.add"), ("Effects", false, "mixer.addEffect")] {
                section(title).show(ui, |ui| {
                    for kind in PluginKind::ALL.iter().filter(|k| k.is_generator() == generators) {
                        row(ui, app, format!("browser.plugin.{}", kind.id()), kind.label(), false, command, json!({"kind": kind.id()}));
                    }
                });
            }
        });
    });
    if let Some((command, params)) = action {
        app.exec(command, params);
    }
}
