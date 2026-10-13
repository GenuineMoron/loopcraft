//! Plugin editor windows. One generic editor serves every instrument and effect: it lays out a
//! knob (or a stepped selector) per entry of the plugin's parameter table. A plugin that plays a
//! file adds a display of it to click on: the sampler its waveform with the play and loop regions,
//! the slicer its waveform with the cuts, the SoundFont player the preset it plays. The parametric
//! equalizer adds its response curve with a handle per band, the spectrum analyser what it measures.
//! An instrument's window ends in a strip that opens on its channel's note settings (polyphony, cut
//! groups, arpeggiator, echoes, timing, tuning and levels), laid out from their table the same way.

use std::sync::Arc;

use egui::{Align2, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use loopcraft_dsp::{AudioBuffer, gain_to_db};
use loopcraft_project::{ChannelSettings, ParamDesc, Plugin, PluginKind, Project, analyser, parametric_eq as peq, sampler, soundfont};
use serde_json::{Value, json};

use crate::theme::{self as t, font, line};
use crate::{FileDialog, LoopcraftApp, PluginTarget, mixer, widgets};

const CELL: egui::Vec2 = vec2(74.0, 76.0);
const COLUMNS: usize = 6;
const PRESET_ROW: f32 = 28.0;
/// The bar that opens and closes a channel's settings.
const STRIP_ROW: f32 = 28.0;
const WAVE_H: f32 = 66.0;
const EQ_H: f32 = 150.0;
/// The equalizer display's axes: 20 Hz–20 kHz on a logarithmic scale, ±18 dB.
const EQ_HZ: (f32, f32) = (20.0, 20000.0);
const EQ_DB: f32 = 18.0;
/// The sample rate the curve is drawn for: across the audible band it looks alike at any real one.
const EQ_RATE: f32 = 48000.0;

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
            .show(ctx, |ui| editor(app, ui, &project, target, plugin));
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

/// What an automation clip of parameter `param` (its index) of `target` drives.
fn automation_target(project: &Project, target: PluginTarget, param: usize) -> Value {
    match target {
        PluginTarget::Channel(i) => json!({"type": "channel-param", "channel": project.channels.get(i).map(|c| c.id), "param": param}),
        PluginTarget::Effect(i, s) => json!({"type": "effect-param", "insert": i, "slot": s, "param": param}),
    }
}

/// Sets one parameter of `target` through its command; `id` names the control, so a drag on it
/// is one undo step.
fn set_param(app: &mut LoopcraftApp, target: PluginTarget, id: &str, param: &str, value: f32) {
    let (command, mut params) = param_command(target);
    params["param"] = json!(param);
    params["value"] = json!(value);
    params["drag"] = json!(app.drag_key(id));
    app.exec(command, params);
}

/// Column and row of each of `count` knobs: rows as long as `shape` says, and where it says
/// nothing (or no more), rows of `columns`.
fn grid(shape: &[usize], columns: usize, count: usize) -> Vec<(usize, usize)> {
    let mut lengths = shape.iter().copied().chain(std::iter::repeat(columns));
    let mut cells = Vec::with_capacity(count);
    for row in 0.. {
        let Some(length) = lengths.next().filter(|_| cells.len() < count) else { break };
        cells.extend((0..length.max(1).min(count - cells.len())).map(|column| (column, row)));
    }
    cells
}

fn editor(app: &mut LoopcraftApp, ui: &mut Ui, project: &Project, target: PluginTarget, plugin: &Plugin) {
    let params = plugin.kind.params();
    let (filed, eq, measured) = (plugin.kind.takes_sample(), plugin.kind == PluginKind::ParametricEq, plugin.kind == PluginKind::Analyser);
    // The equalizer's table is a row per property, so each column of knobs is a band.
    let cells = grid(plugin.kind.rows(), if eq { peq::BANDS } else { COLUMNS }, params.len());
    let (columns, rows) = cells.iter().fold((0, 0), |(columns, rows), (column, row)| (columns.max(column + 1), rows.max(row + 1)));
    // What sits between the preset row and the knobs.
    let display = if filed {
        WAVE_H + 6.0
    } else if eq || measured {
        EQ_H + 6.0
    } else {
        0.0
    };
    // An instrument's window ends in its channel's settings: a bar, and under it, when open, their knobs.
    let channel = match target {
        PluginTarget::Channel(i) => project.channels.get(i).map(|ch| (i, &ch.settings)),
        PluginTarget::Effect(..) => None,
    };
    let open = channel.is_some() && app.session.view.channel_settings;
    let settings = ChannelSettings::FIELDS;
    let strip = match channel {
        Some(_) if open => STRIP_ROW + CELL.y * settings.len().div_ceil(COLUMNS) as f32,
        Some(_) => STRIP_ROW,
        None => 0.0,
    };
    let width = CELL.x * if open { columns.max(COLUMNS) } else { columns.max(4) } as f32 + 12.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, CELL.y * rows as f32 + PRESET_ROW + display + strip + 12.0), Sense::hover());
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

    if filed {
        let wave = Rect::from_min_size(pos2(rect.left() + 6.0, top), vec2(rect.width() - 12.0, WAVE_H));
        let (what, a, tip) = match plugin.kind {
            PluginKind::SoundFont => ("SoundFont", "a SoundFont", "SoundFont: click to load an .sf2 file"),
            _ => ("Sample", "a sample", "Sample: click to load an audio file"),
        };
        let resp = widgets::hit(app, ui, &format!("{tag}.sample"), wave, Sense::click(), tip);
        widgets::lcd(&p, wave, "", 10.0, t::TEXT(), Align2::LEFT_TOP);
        let inner = wave.shrink(3.0);
        let shown = if plugin.kind == PluginKind::SoundFont {
            app.session.soundfont(&plugin.sample).map(|sf| {
                // The preset the knob picks: its place in the file and its name.
                let index = (plugin.get(soundfont::PRESET).round() as usize).min(sf.presets.len().saturating_sub(1));
                let name = sf.preset(index).map_or("", |preset| preset.name.as_str());
                p.text(wave.center(), Align2::CENTER_CENTER, format!("{} / {}  {name}", index + 1, sf.presets.len()), t::display(13.0), t::TEXT());
            })
        } else {
            app.session.sample(&plugin.sample).map(|buf| {
                waveform(&p, inner, buf);
                match plugin.kind {
                    PluginKind::Sampler => sample_regions(&p, inner, plugin),
                    _ => slice_marks(&p, inner, &app.session.slice_frames(plugin), buf.frames()),
                }
            })
        };
        if shown.is_none() {
            let hint = if plugin.sample.is_empty() { format!("Click to load {a}") } else { format!("{what} not found — click to replace") };
            p.text(wave.center(), Align2::CENTER_CENTER, hint, font(11.0), t::TEXT_DIM());
        }
        let file = std::path::Path::new(&plugin.sample).file_name().and_then(|f| f.to_str()).unwrap_or("");
        p.text(wave.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, file, font(10.0), t::ACCENT());
        if resp.clicked()
            && let PluginTarget::Channel(i) = target
            && let Some(path) = app.pick(FileDialog::ImportAudio)
        {
            app.exec("channel.sample", json!({"channel": i, "path": path}));
        }
        // A sampler's sample opens in the audio editor.
        let edit = Rect::from_min_size(wave.right_top() + vec2(-46.0, 4.0), vec2(42.0, 18.0));
        if let (PluginKind::Sampler, PluginTarget::Channel(i), Some(())) = (plugin.kind, target, shown)
            && widgets::text_button(
                app,
                ui,
                &format!("{tag}.edit"),
                edit,
                "Edit",
                false,
                "Open the sample in the audio editor: trim, fade, reverse, normalise…",
            )
        {
            app.exec("audio.edit", json!({"channel": i}));
        }
    }
    let plot = Rect::from_min_size(pos2(rect.left() + 6.0, top), vec2(rect.width() - 12.0, EQ_H));
    if eq {
        equalizer(app, ui, plot, target, &tag, plugin);
    }
    if measured && let PluginTarget::Effect(insert, slot) = target {
        spectrum(app, ui, plot, (insert, slot), plugin);
    }
    top += display;

    for (i, (d, (column, row))) in params.iter().zip(cells).enumerate() {
        let cell = Rect::from_min_size(pos2(rect.left() + 6.0 + CELL.x * column as f32, top + CELL.y * row as f32), CELL);
        let id = format!("{tag}.{}", d.id);
        if let Some(v) = control(app, ui, cell, &id, d, plugin.get(i), false, Some(automation_target(project, target, i))) {
            set_param(app, target, &id, d.id, v);
        }
    }

    let Some((index, channel)) = channel else { return };
    top += CELL.y * rows as f32;
    let bar = Rect::from_min_size(pos2(rect.left() + 6.0, top + 4.0), vec2(rect.width() - 12.0, STRIP_ROW - 6.0));
    let hint = "Channel settings: polyphony, cut groups, arpeggiator, echoes, timing, tuning and levels. Click to show or hide";
    let resp = widgets::hit(app, ui, &format!("{tag}.channel"), bar, Sense::click(), hint);
    widgets::button_face(&p, bar, &resp, t::BUTTON(), false);
    p.text(bar.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, "CHANNEL", t::display(10.5), t::TEXT_DIM());
    // What the bar says while closed: the layer, if the channel is one, else what is in there.
    let layered: Vec<&str> = channel.layer.iter().filter_map(|id| project.channels.iter().find(|c| c.id == *id)).map(|c| c.name.as_str()).collect();
    let summary = match (layered.is_empty(), open) {
        (false, _) => format!("Layer: {}", layered.join(", ")),
        (true, true) => "Hide".to_string(),
        (true, false) => "Polyphony, cut, arpeggio, echo, time, tuning".to_string(),
    };
    p.with_clip_rect(bar).text(bar.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, summary, font(10.5), t::TEXT());
    if resp.clicked() {
        app.exec("view.channelSettings", json!({}));
    }
    if !open {
        return;
    }
    top += STRIP_ROW;
    for (n, field) in settings.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(rect.left() + 6.0 + CELL.x * (n % COLUMNS) as f32, top + CELL.y * (n / COLUMNS) as f32), CELL);
        let id = format!("{tag}.channel.{}", field.desc.id);
        if let Some(v) = control(app, ui, cell, &id, &field.desc, (field.get)(channel), field.whole, None) {
            app.exec("channel.settings", json!({"channel": index, field.desc.id: v, "drag": app.drag_key(&id)}));
        }
    }
}

/// One cell of a grid of parameters: a knob (for a stepped parameter, a selector) over its name
/// and value. Returns the new value while it is being changed. `whole` values show and step as
/// whole numbers; `driven` is what an automation clip of the parameter would drive, if it can
/// have one.
fn control(app: &mut LoopcraftApp, ui: &mut Ui, cell: Rect, id: &str, d: &ParamDesc, value: f32, whole: bool, driven: Option<Value>) -> Option<f32> {
    let p = ui.painter().clone();
    let mut new = None;
    let shown = if d.choices.is_empty() {
        // A range of many octaves (a frequency in Hz) turns logarithmically.
        let octaves = if d.min > 0.0 && d.max / d.min >= 500.0 { (d.max / d.min).log2() } else { 0.0 };
        let norm = |v: f32| if octaves > 0.0 { (v / d.min).log2() / octaves } else { (v - d.min) / (d.max - d.min).max(1e-9) };
        let knob = Rect::from_center_size(pos2(cell.center().x, cell.top() + 22.0), vec2(34.0, 34.0));
        let automate = if driven.is_some() { ", right-click to automate or link a controller" } else { "" };
        new = widgets::knob(app, ui, id, knob, norm(value), norm(d.default), &format!("{}: drag, double-click to reset{automate}", d.name))
            .map(|n| if octaves > 0.0 { d.min * 2f32.powf(n * octaves) } else { d.min + n * (d.max - d.min) });
        if let Some(driven) = driven {
            mixer::target_menu(app, ui, id, driven);
        }
        if whole || value.abs() >= 100.0 { format!("{value:.0}") } else { format!("{value:.2}") }
    } else {
        let selector = Rect::from_center_size(pos2(cell.center().x, cell.top() + 22.0), vec2(CELL.x - 8.0, 22.0));
        let resp = widgets::hit(app, ui, id, selector, Sense::click(), "Click for the next choice, right-click for the previous");
        let (count, value) = (d.choices.len() as f32, if whole { value.round() } else { value });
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
    new
}

/// The sampler's regions over its waveform: what lies outside start–end is dimmed, the loop is a
/// tinted band.
fn sample_regions(p: &egui::Painter, rect: Rect, plugin: &Plugin) {
    let ((start, end), (from, to)) = sampler::regions(plugin);
    let x = |fraction: f32| rect.left() + rect.width() * fraction;
    let band = |a: f32, b: f32| Rect::from_min_max(pos2(x(a), rect.top()), pos2(x(b), rect.bottom()));
    for outside in [band(0.0, start), band(end, 1.0)] {
        p.rect_filled(outside, 0.0, t::INSET_DARK().gamma_multiply(0.8));
    }
    let mode = plugin.get(sampler::LOOP) as usize;
    if mode > 0 {
        let looped = band(from, to);
        p.rect_filled(looped, 0.0, t::ACCENT().gamma_multiply(0.2));
        for edge in [looped.left(), looped.right()] {
            p.vline(edge, rect.y_range(), line(t::ACCENT()));
        }
        let label = if mode == 2 { "PING-PONG" } else { "LOOP" };
        p.with_clip_rect(rect).text(looped.center_bottom() - vec2(0.0, 1.0), Align2::CENTER_BOTTOM, label, font(8.5), t::ACCENT());
    }
    for (edge, label, align) in [(x(start), "S", Align2::LEFT_BOTTOM), (x(end), "E", Align2::RIGHT_BOTTOM)] {
        p.vline(edge, rect.y_range(), line(t::TEXT()));
        p.text(pos2(edge + if align == Align2::LEFT_BOTTOM { 3.0 } else { -3.0 }, rect.bottom() - 1.0), align, label, font(8.5), t::TEXT());
    }
}

/// The slicer's cuts over its waveform: a line where every slice but the first starts.
fn slice_marks(p: &egui::Painter, rect: Rect, slices: &[(usize, usize)], frames: usize) {
    for (from, _) in slices.iter().skip(1) {
        p.vline(rect.left() + rect.width() * *from as f32 / frames.max(1) as f32, rect.y_range(), line(t::ACCENT()));
    }
}

fn grid_line(strength: f32) -> Stroke {
    line(t::TEXT_DIM().gamma_multiply(strength))
}

/// The frequency axis the equalizer and the analyser share: draws the display's face in `rect`
/// with a line and a label per decade, and returns the plot inside it and where a frequency
/// falls across that.
fn hz_axis(p: &egui::Painter, rect: Rect) -> (Rect, impl Fn(f32) -> f32) {
    widgets::lcd(p, rect, "", 10.0, t::TEXT(), Align2::LEFT_TOP);
    let plot = rect.shrink(9.0);
    let x_of = move |hz: f32| plot.left() + plot.width() * (hz / EQ_HZ.0).log2() / (EQ_HZ.1 / EQ_HZ.0).log2();
    for (hz, label) in [(100.0, "100"), (1000.0, "1k"), (10000.0, "10k")] {
        p.vline(x_of(hz), plot.y_range(), grid_line(0.22));
        p.text(pos2(x_of(hz) + 3.0, rect.bottom() - 2.0), Align2::LEFT_BOTTOM, label, font(8.5), t::TEXT_DIM());
    }
    (plot, x_of)
}

/// The spectrum analyser's display: the level by frequency of what passes through the effect,
/// as the renderer last measured it, from full scale at the top down over the effect's range.
fn spectrum(app: &LoopcraftApp, ui: &Ui, rect: Rect, (insert, slot): (usize, usize), plugin: &Plugin) {
    let p = ui.painter().clone();
    let (plot, x_of) = hz_axis(&p, rect);
    let range = plugin.get(analyser::RANGE);
    let y_of = |db: f32| plot.top() - (db / range).clamp(-1.0, 0.0) * plot.height();
    for db in (1..).map(|n| n as f32 * -20.0).take_while(|db| *db > -range) {
        p.hline(plot.x_range(), y_of(db), grid_line(0.22));
        p.text(pos2(rect.left() + 3.0, y_of(db) - 1.0), Align2::LEFT_BOTTOM, format!("{db:.0}"), font(8.5), t::TEXT_DIM());
    }
    let (levels, rate) = app.session.with_renderer(|r| (r.spectrum(insert, slot).map(<[f32]>::to_vec), r.sample_rate()));
    let Some(levels) = levels else { return };
    let bin_hz = rate / 2.0 / levels.len().max(1) as f32;
    // A point per bin where the bins are sparse; where they crowd, the loudest of each pixel.
    let mut trace: Vec<Pos2> = Vec::new();
    for (bin, level) in levels.iter().enumerate().skip(1) {
        let at = pos2(x_of(bin as f32 * bin_hz), y_of(gain_to_db(*level)));
        match trace.last_mut() {
            _ if !plot.x_range().contains(at.x) => {}
            Some(last) if at.x - last.x < 1.0 => last.y = last.y.min(at.y),
            _ => trace.push(at),
        }
    }
    p.add(Shape::line(trace, Stroke::new(1.5, t::LED())));
    // The display falls back after the sound has stopped: keep drawing until it is down.
    if levels.iter().any(|level| gain_to_db(*level) > -range) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    }
}

/// The parametric equalizer's display: the summed response of its bands, and a handle per band
/// to drag (frequency across, gain up and down; the wheel or Shift+drag sets Q).
fn equalizer(app: &mut LoopcraftApp, ui: &Ui, rect: Rect, target: PluginTarget, tag: &str, plugin: &Plugin) {
    let p = ui.painter().clone();
    let (plot, x_of) = hz_axis(&p, rect);
    let octaves = (EQ_HZ.1 / EQ_HZ.0).log2();
    let hz_at = |fraction: f32| EQ_HZ.0 * 2f32.powf(octaves * fraction.clamp(0.0, 1.0));
    let y_of = |db: f32| plot.center().y - (db / EQ_DB).clamp(-1.0, 1.0) * plot.height() / 2.0;

    for db in [-12.0, 0.0, 12.0] {
        p.hline(plot.x_range(), y_of(db), grid_line(if db == 0.0 { 0.5 } else { 0.22 }));
        p.text(
            pos2(rect.left() + 3.0, y_of(db) - 1.0),
            Align2::LEFT_BOTTOM,
            if db == 0.0 { "0".to_string() } else { format!("{db:+.0}") },
            font(8.5),
            t::TEXT_DIM(),
        );
    }

    let response = loopcraft_engine::presets::eq_response(plugin, EQ_RATE);
    let steps = ((plot.width() / 2.0) as usize).max(1);
    let curve: Vec<Pos2> = (0..=steps).map(|i| i as f32 / steps as f32).map(|f| pos2(plot.left() + plot.width() * f, y_of(response(hz_at(f))))).collect();
    p.add(Shape::line(curve, Stroke::new(1.8, t::ACCENT())));

    let (shift, wheel) = ui.input(|i| (i.modifiers.shift, i.smooth_scroll_delta.y));
    for n in 0..peq::BANDS {
        let (freq, gain, q) = (peq::FREQ + n, peq::GAIN + n, peq::Q + n);
        let centre = pos2(x_of(plugin.get(freq)), y_of(plugin.get(gain)));
        let id = format!("{tag}.band{}", n + 1);
        let hint = "Drag: frequency and gain. Wheel or Shift+drag: Q. Double-click: reset the band";
        let resp = widgets::hit(app, ui, &id, Rect::from_center_size(centre, vec2(18.0, 18.0)), Sense::click_and_drag(), hint);
        let near = widgets::hover(&p, &resp);
        p.circle_filled(centre + vec2(0.0, 1.5), 7.5, t::BORDER().gamma_multiply(0.6));
        p.circle_filled(centre, 7.5, t::BORDER());
        p.circle_filled(centre, 6.5, widgets::tint(t::LED(), 0.35 * near));
        p.text(centre, Align2::CENTER_CENTER, (n + 1).to_string(), font(9.5), t::TEXT_DARK());

        let mut set = |index: usize, value: f32| {
            if let Some(d) = plugin.kind.params().get(index) {
                set_param(app, target, &id, d.id, value);
            }
        };
        let default = |index: usize| plugin.kind.params().get(index).map_or(0.0, |d| d.default);
        if resp.double_clicked() {
            for index in [freq, gain, q] {
                set(index, default(index));
            }
        } else if resp.dragged() && shift {
            if resp.drag_delta().y != 0.0 {
                set(q, plugin.get(q) * 2f32.powf(-resp.drag_delta().y / 40.0));
            }
        } else if resp.dragged()
            && let Some(at) = resp.interact_pointer_pos()
        {
            set(freq, hz_at((at.x - plot.left()) / plot.width()));
            set(gain, ((plot.center().y - at.y) / (plot.height() / 2.0)).clamp(-1.0, 1.0) * EQ_DB);
        } else if resp.hovered() && wheel != 0.0 {
            set(q, plugin.get(q) * 2f32.powf(wheel / 120.0));
        }
    }
}

/// Min/max envelope of the first channel of `buf` across `rect`.
pub fn waveform(p: &egui::Painter, rect: Rect, buf: &Arc<AudioBuffer>) {
    waveform_from(p, rect, buf, false);
}

/// The lowest and highest sample of `buf`'s first channel under each of `columns` pixel columns:
/// made when a sample is first drawn at a width, not every frame.
fn envelope(ctx: &egui::Context, buf: &Arc<AudioBuffer>, columns: usize) -> Arc<Vec<(f32, f32)>> {
    let made = || {
        let samples = buf.channels.first().map_or(&[][..], Vec::as_slice);
        let per = (samples.len() / columns).max(1);
        let column = |chunk: &[f32]| chunk.iter().fold((0.0f32, 0.0f32), |(lo, hi), s| (lo.min(*s), hi.max(*s)));
        (Arc::clone(buf), Arc::new(samples.chunks(per).take(columns).map(column).collect()))
    };
    widgets::cached(ctx, "waveform.envelope", (Arc::as_ptr(buf) as usize, columns), made).1
}

/// [`waveform`], drawn from the right edge back when `mirrored`: the samples as they play reversed.
pub fn waveform_from(p: &egui::Painter, rect: Rect, buf: &Arc<AudioBuffer>, mirrored: bool) {
    let envelope = envelope(p.ctx(), buf, rect.width().max(1.0) as usize);
    let seen = p.clip_rect().x_range().expand(1.0);
    let y = |v: f32| rect.center().y - v.clamp(-1.0, 1.0) * rect.height() / 2.0;
    // The columns in sight, in one go.
    p.extend(envelope.iter().enumerate().filter_map(|(x, (lo, hi))| {
        let px = if mirrored { rect.right() - 1.0 - x as f32 } else { rect.left() + x as f32 };
        seen.contains(px).then(|| Shape::line_segment([pos2(px, y(*hi) - 0.5), pos2(px, y(*lo) + 0.5)], Stroke::new(1.0, t::LED())))
    }));
}

impl LoopcraftApp {
    pub(crate) fn pick(&mut self, dialog: FileDialog) -> Option<String> {
        self.picker.as_mut().and_then(|pick| pick(dialog))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knobs_fill_rows_of_six_unless_the_table_has_its_own_shape() {
        assert_eq!(grid(&[], 6, 8), [(0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (5, 0), (0, 1), (1, 1)]);
        assert!(grid(&[], 6, 0).is_empty());
        // Whatever a shape leaves out goes on in rows of the usual length; one it has too much of is cut.
        assert_eq!(grid(&[2, 0], 3, 6), [(0, 0), (1, 0), (0, 1), (0, 2), (1, 2), (2, 2)]);
        assert_eq!(grid(&[4, 4], 6, 5), [(0, 0), (1, 0), (2, 0), (3, 0), (0, 1)]);
        for kind in PluginKind::ALL {
            let (shape, count) = (kind.rows(), kind.params().len());
            assert!(shape.is_empty() || shape.iter().sum::<usize>() == count, "{kind:?}: the rows cover the table");
            let cells = grid(shape, COLUMNS, count);
            assert_eq!(cells.len(), count, "{kind:?}");
            if shape.is_empty() {
                assert!(cells.iter().enumerate().all(|(i, cell)| *cell == (i % COLUMNS, i / COLUMNS)), "{kind:?}");
            }
        }
        // The multiband compressor: a row per band, then the crossovers and the timing.
        let cells = grid(PluginKind::Multiband.rows(), COLUMNS, PluginKind::Multiband.params().len());
        assert_eq!((cells[8], cells[9], cells[12]), ((2, 2), (0, 3), (3, 3)));
    }
}
