//! Plugin editor windows. One generic editor serves every instrument and effect: it lays out a
//! knob (or a stepped selector) per entry of the plugin's parameter table.

use egui::{Align2, Rect, Sense, Ui, pos2, vec2};
use loopcraft_project::{Plugin, PluginKind};
use serde_json::{Value, json};

use crate::theme::{self as t, font};
use crate::{FileDialog, LoopcraftApp, PluginTarget, mixer, widgets};

const CELL: egui::Vec2 = vec2(74.0, 76.0);
const COLUMNS: usize = 6;
const PRESET_ROW: f32 = 28.0;

pub fn show_windows(app: &mut LoopcraftApp, ctx: &egui::Context, workspace: Rect, frame: egui::Frame) {
    let project = app.session.project.clone();
    for (n, target) in app.plugin_windows.clone().into_iter().enumerate() {
        let (plugin, title) = match target {
            PluginTarget::Channel(i) => project.channels.get(i).map(|c| (&c.plugin, format!("{} ({})", c.name, c.plugin.kind.label()))),
            PluginTarget::Effect(i, s) => project
                .mixer
                .get(i)
                .and_then(|ins| ins.effects.get(s))
                .map(|fx| (&fx.plugin, format!("{} ({})", fx.plugin.kind.label(), mixer::insert_name(&app.session, i)))),
        }
        .unzip();
        let (Some(plugin), Some(title)) = (plugin, title) else {
            app.plugin_windows.retain(|w| *w != target);
            continue;
        };
        let mut open = true;
        egui::Window::new(title)
            .id(egui::Id::new(("plugin", format!("{target:?}"))))
            .open(&mut open)
            .default_pos(workspace.center() - vec2(220.0, 150.0) + vec2(24.0, 24.0) * n as f32)
            .constrain_to(workspace)
            .collapsible(false)
            .resizable(false)
            .frame(frame)
            .show(ctx, |ui| editor(app, ui, target, plugin));
        if !open {
            app.plugin_windows.retain(|w| *w != target);
        }
    }
}

/// The command that sets a parameter of `target`, without the `param`/`value` fields.
fn param_command(target: PluginTarget) -> (&'static str, Value) {
    match target {
        PluginTarget::Channel(i) => ("channel.param", json!({"channel": i})),
        PluginTarget::Effect(i, s) => ("mixer.effect", json!({"insert": i, "slot": s})),
    }
}

fn editor(app: &mut LoopcraftApp, ui: &mut Ui, target: PluginTarget, plugin: &Plugin) {
    let params = plugin.kind.params();
    let rows = params.len().div_ceil(COLUMNS);
    let sampler = plugin.kind == PluginKind::Sampler;
    let (rect, _) = ui.allocate_exact_size(
        vec2(CELL.x * COLUMNS.min(params.len()).max(4) as f32 + 12.0, CELL.y * rows as f32 + PRESET_ROW + if sampler { 84.0 } else { 12.0 }),
        Sense::hover(),
    );
    let p = ui.painter().clone();
    p.rect_filled(rect, egui::CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, t::RACK());
    let tag = format!("plugin.{target:?}");
    let mut top = rect.top() + 6.0;

    // Preset row: a menu of the factory presets for this kind of plugin.
    let presets: Vec<&'static str> = loopcraft_engine::presets::of(plugin.kind).map(|pr| pr.name).collect();
    let button = Rect::from_min_size(pos2(rect.left() + 6.0, top), vec2(rect.width() - 12.0, PRESET_ROW - 6.0));
    let resp = widgets::hit(app, ui, &format!("{tag}.presets"), button, Sense::click(), "Presets: click to choose one");
    widgets::button_face(&p, button, &resp, t::BUTTON(), false);
    p.text(button.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, "PRESETS", t::display(10.5), t::TEXT_DIM());
    p.text(button.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, format!("{} to choose from  ▾", presets.len()), font(10.5), t::TEXT());
    let mut chosen = None;
    egui::Popup::menu(&resp).show(|ui| {
        for name in &presets {
            if ui.button(*name).clicked() {
                chosen = Some(*name);
                ui.close();
            }
        }
        if presets.is_empty() {
            ui.label("No presets for this plugin yet");
        }
    });
    if let Some(name) = chosen {
        let (_, mut params) = param_command(target);
        params["name"] = json!(name);
        app.exec("preset.apply", params);
    }
    top += PRESET_ROW;

    if sampler {
        let wave = Rect::from_min_size(pos2(rect.left() + 6.0, top), vec2(rect.width() - 12.0, 66.0));
        let resp = widgets::hit(app, ui, &format!("{tag}.sample"), wave, Sense::click(), "Sample: click to load an audio file");
        widgets::lcd(&p, wave, "", 10.0, t::TEXT(), Align2::LEFT_TOP);
        match app.session.sample(&plugin.sample) {
            Some(buf) => waveform(&p, wave.shrink(3.0), buf.channels.first().map_or(&[][..], Vec::as_slice)),
            None => {
                p.text(
                    wave.center(),
                    Align2::CENTER_CENTER,
                    if plugin.sample.is_empty() { "Click to load a sample" } else { "Sample not found — click to replace" },
                    font(11.0),
                    t::TEXT_DIM(),
                );
            }
        }
        let file = std::path::Path::new(&plugin.sample).file_name().and_then(|f| f.to_str()).unwrap_or("");
        p.text(wave.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, file, font(10.0), t::ACCENT());
        if resp.clicked()
            && let PluginTarget::Channel(i) = target
            && let Some(path) = app.pick(FileDialog::ImportAudio)
        {
            app.exec("channel.sample", json!({"channel": i, "path": path}));
        }
        top += 72.0;
    }

    for (i, d) in params.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(rect.left() + 6.0 + CELL.x * (i % COLUMNS) as f32, top + CELL.y * (i / COLUMNS) as f32), CELL);
        let value = plugin.get(i);
        let id = format!("{tag}.{}", d.id);
        let mut new = None;
        let shown = if d.choices.is_empty() {
            let norm = |v: f32| (v - d.min) / (d.max - d.min).max(1e-9);
            let knob = Rect::from_center_size(pos2(cell.center().x, cell.top() + 22.0), vec2(34.0, 34.0));
            new = widgets::knob(app, ui, &id, knob, norm(value), norm(d.default), d.name).map(|n| d.min + n * (d.max - d.min));
            if value.abs() >= 100.0 { format!("{value:.0}") } else { format!("{value:.2}") }
        } else {
            let selector = Rect::from_center_size(pos2(cell.center().x, cell.top() + 22.0), vec2(CELL.x - 8.0, 22.0));
            let resp = widgets::hit(app, ui, &id, selector, Sense::click(), "Click for the next choice, right-click for the previous");
            let count = d.choices.len() as f32;
            if resp.clicked() {
                new = Some((value + 1.0) % count);
            }
            if resp.secondary_clicked() {
                new = Some((value + count - 1.0) % count);
            }
            let text = d.choices.get(value as usize).copied().unwrap_or("?");
            widgets::lcd(&p, selector, text, 10.0, t::ACCENT(), Align2::CENTER_CENTER);
            String::new()
        };
        p.text(pos2(cell.center().x, cell.top() + 48.0), Align2::CENTER_CENTER, d.name, font(10.0), t::TEXT());
        p.text(pos2(cell.center().x, cell.top() + 61.0), Align2::CENTER_CENTER, shown, font(9.0), t::TEXT_DIM());
        if let Some(v) = new {
            let (command, mut params) = param_command(target);
            params["param"] = json!(d.id);
            params["value"] = json!(v);
            params["drag"] = json!(app.drag_key(&id));
            app.exec(command, params);
        }
    }
}

/// Min/max envelope of `samples` across `rect`.
pub fn waveform(p: &egui::Painter, rect: Rect, samples: &[f32]) {
    let columns = rect.width().max(1.0) as usize;
    let per = (samples.len() / columns).max(1);
    for (x, chunk) in samples.chunks(per).take(columns).enumerate() {
        let (lo, hi) = chunk.iter().fold((0.0f32, 0.0f32), |(lo, hi), s| (lo.min(*s), hi.max(*s)));
        let px = rect.left() + x as f32;
        let y = |v: f32| rect.center().y - v.clamp(-1.0, 1.0) * rect.height() / 2.0;
        p.line_segment([pos2(px, y(hi) - 0.5), pos2(px, y(lo) + 0.5)], egui::Stroke::new(1.0, t::LED()));
    }
}

impl LoopcraftApp {
    pub(crate) fn pick(&mut self, dialog: FileDialog) -> Option<String> {
        self.picker.as_mut().and_then(|pick| pick(dialog))
    }
}
