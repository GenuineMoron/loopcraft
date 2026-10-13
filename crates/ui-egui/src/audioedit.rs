//! The audio editor: the sample of a sampler channel as a waveform under a time ruler, a drag
//! selection in frames, an audition with its play cursor, and a key for every edit.
//!
//! What it shows is `Session::view.audio_editor` (so `inspect` shows it too). It edits nothing
//! itself: a key runs `audio.apply` on the selection (or the whole file), which writes a new file
//! and points the channel at it, one step to undo.

use std::sync::Arc;

use egui::{Align2, Rect, Sense, Stroke, Ui, pos2, vec2};
use loopcraft_dsp::AudioBuffer;
use loopcraft_engine::audioedit::{OPS, State};
use loopcraft_project::{Channel, PPQ, Project};
use serde_json::{Value, json};

use crate::LoopcraftApp;
use crate::theme::{self as t, font, line};
use crate::widgets::{self, Icon};

const SIZE: egui::Vec2 = vec2(920.0, 372.0);
const PAD: f32 = 10.0;
const ROW: f32 = 24.0;
const GAP: f32 = 6.0;
const RULER_H: f32 = 18.0;
/// The closest view: eight pixels to a frame.
const MIN_ZOOM: f64 = 0.125;
/// Room a ruler label needs, and the least a bar must span to be marked and to be numbered.
const LABEL_PX: f64 = 64.0;
const BAR_PX: (f32, f32) = (6.0, 34.0);
/// The ruler's steps, in seconds.
const STEPS: [f64; 18] = [0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 120.0, 300.0, 600.0];
/// What the normalise and gain keys can be set to, in decibels.
const PEAKS_DB: [f32; 6] = [0.0, -0.3, -1.0, -3.0, -6.0, -12.0];
const GAINS_DB: [f32; 8] = [-12.0, -6.0, -3.0, -1.0, 1.0, 3.0, 6.0, 12.0];

/// What the window asks of the engine when its frame is done: a command and its parameters.
type Asked = Option<(&'static str, Value)>;

pub fn show(app: &mut LoopcraftApp, ctx: &egui::Context, workspace: Rect, frame: egui::Frame) {
    let shown = app.session.view.audio_editor.clone();
    let Some(id) = shown.channel else { return };
    let project = app.session.project.clone();
    // A sampler's sample, or that of the pad of a kit the editor was opened on.
    let file = |c: &loopcraft_project::Channel| app.session.sample(loopcraft_engine::audioedit::file_of(&c.plugin, shown.pad)?).cloned();
    let found = project.channels.iter().enumerate().find(|(_, c)| c.id == id);
    let Some((index, channel, buf)) = found.and_then(|(i, c)| Some((i, c, file(c)?))) else {
        // The channel went, or its sample did: there is nothing to show.
        app.exec("audio.edit", json!({"open": false}));
        return;
    };
    let (mut state, mut asked) = (shown.clone(), None);
    let open = widgets::window(app, ctx, egui::Id::new("audioedit"), "Audio editor", workspace.center() - SIZE / 2.0, workspace, frame, |app, ui| {
        asked = body(app, ui, &mut state, &project, (index, channel), &buf);
    });
    if state != shown {
        app.session.view.audio_editor = state;
    }
    if !open {
        asked = Some(("audio.edit", json!({"open": false})));
    }
    if let Some((command, params)) = asked {
        app.exec(command, params);
    }
}

fn db_label(db: f32) -> String {
    if db == 0.0 { "0 dB".into() } else { format!("{db:+} dB") }
}

/// A length in frames as seconds, to the millisecond.
fn secs_label(frames: usize, rate: f64) -> String {
    format!("{:.3} s", frames as f64 / rate)
}

/// Zooms to `fpp` frames a pixel (`fit` shows the whole file), keeping `frame` `px` pixels from
/// the left edge.
fn zoom(state: &mut State, fpp: f64, fit: f64, frame: f64, px: f64) {
    let fpp = fpp.clamp(MIN_ZOOM.min(fit), fit);
    state.zoom = if fpp >= fit { 0.0 } else { fpp };
    state.scroll = (frame - px * fpp).max(0.0);
}

/// The lowest and highest sample under each pixel column, for the first two channels. Made when
/// the audio or the view changes, not every frame.
fn peaks(ui: &Ui, buf: &Arc<AudioBuffer>, scroll: f64, fpp: f64, columns: usize) -> Arc<Vec<Vec<(f32, f32)>>> {
    type Key = (usize, usize, u64, u64, usize);
    let key: Key = (Arc::as_ptr(buf) as usize, buf.frames(), scroll.to_bits(), fpp.to_bits(), columns);
    let id = egui::Id::new("audioedit.peaks");
    if let Some((_, held)) = ui.data(|d| d.get_temp::<(Key, Arc<Vec<Vec<(f32, f32)>>>)>(id)).filter(|(of, _)| *of == key) {
        return held;
    }
    let column = |channel: &Vec<f32>, x: usize| {
        // Through the next column's first frame, so the trace has no gaps.
        let (from, to) = ((scroll + x as f64 * fpp) as usize, (scroll + (x + 1) as f64 * fpp).ceil() as usize + 1);
        let span = channel.get(from.min(channel.len())..to.min(channel.len())).unwrap_or(&[]);
        let first = span.first().copied().unwrap_or(0.0);
        span.iter().fold((first, first), |(lo, hi), s| (lo.min(*s), hi.max(*s)))
    };
    let made = Arc::new(buf.channels.iter().take(2).map(|channel| (0..columns).map(|x| column(channel, x)).collect()).collect());
    ui.data_mut(|d| d.insert_temp(id, (key, Arc::clone(&made))));
    made
}

fn body(app: &mut LoopcraftApp, ui: &mut Ui, state: &mut State, project: &Project, (index, channel): (usize, &Channel), buf: &Arc<AudioBuffer>) -> Asked {
    let (rect, _) = ui.allocate_exact_size(SIZE, Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, egui::CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, t::RACK());
    let inner = rect.shrink(PAD);
    let bar = Rect::from_min_size(inner.min, vec2(inner.width(), ROW));
    let settings = Rect::from_min_max(pos2(inner.left(), inner.bottom() - ROW), inner.max);
    let keys = settings.translate(vec2(0.0, -(ROW + GAP)));
    let well = Rect::from_min_max(pos2(inner.left(), bar.bottom() + GAP), pos2(inner.right(), keys.top() - GAP));
    let (ruler, wave) = well.shrink(1.0).split_top_bottom_at_y(well.top() + 1.0 + RULER_H);

    let (frames, rate) = (buf.frames(), f64::from(buf.sample_rate.max(1)));
    // An undo may have brought back a shorter file than the selection was made in.
    state.selection = state.selection.map(|(from, to)| (from.min(frames), to.min(frames))).filter(|(from, to)| from < to);
    let width = f64::from(wave.width().max(1.0));
    let fit = (frames as f64 / width).max(f64::MIN_POSITIVE);
    let fpp = if state.zoom > 0.0 { state.zoom.clamp(MIN_ZOOM.min(fit), fit) } else { fit };
    let scroll = state.scroll.clamp(0.0, (frames as f64 - width * fpp).max(0.0));
    state.scroll = scroll;
    let x_of = |frame: f64| wave.left() + ((frame - scroll) / fpp) as f32;
    let frame_of = |x: f32| (scroll + f64::from(x - wave.left()) * fpp).clamp(0.0, frames as f64);
    let mut asked: Asked = None;

    // The bar: audition, zoom, and what is being edited.
    let playing = app.session.with_renderer(|r| r.preview_pos());
    let key_at = |slot: f32, w: f32| Rect::from_min_size(pos2(bar.left() + slot, bar.top()), vec2(w, ROW));
    if widgets::icon_button(app, ui, "audioedit.play", key_at(0.0, 30.0), Icon::Play, playing.is_some(), t::TEXT(), "Play the selection, or the whole sample")
        .clicked()
    {
        // Its own range: the selection as the window has it, not as the session last saw it.
        let (from, to) = state.selection.unwrap_or((0, frames));
        asked = Some(("audio.preview", json!({"channel": index, "from": from, "to": to})));
    }
    if widgets::icon_button(app, ui, "audioedit.stop", key_at(34.0, 30.0), Icon::Stop, false, t::TEXT(), "Stop playing").clicked() {
        asked = Some(("audio.preview", json!({"stop": true})));
    }
    let centre = scroll + width * fpp / 2.0;
    for (slot, (id, caption, hint, to)) in
        [("zoomOut", "−", "Zoom out", fpp * 2.0), ("zoomIn", "+", "Zoom in", fpp / 2.0), ("fit", "Fit", "Show the whole sample", fit)].into_iter().enumerate()
    {
        if widgets::text_button(app, ui, &format!("audioedit.{id}"), key_at(78.0 + 34.0 * slot as f32, 30.0), caption, false, hint) {
            zoom(state, to, fit, centre, width / 2.0);
        }
    }
    let file = loopcraft_engine::audioedit::file_of(&channel.plugin, state.pad).unwrap_or("");
    let file = std::path::Path::new(file).file_name().and_then(|f| f.to_str()).unwrap_or("");
    let layout = match buf.channels.len() {
        1 => "mono".to_string(),
        2 => "stereo".to_string(),
        n => format!("{n} channels"),
    };
    let chosen = state
        .selection
        .map_or(String::new(), |(from, to)| format!("    selected {} – {} ({})", secs_label(from, rate), secs_label(to, rate), secs_label(to - from, rate)));
    let about = Rect::from_min_max(pos2(bar.left() + 190.0, bar.top()), bar.max);
    widgets::label(
        &p,
        about,
        &format!("{}  ·  {file}  ·  {} Hz  ·  {layout}  ·  {}{chosen}", channel.name, buf.sample_rate, secs_label(frames, rate)),
        12.0,
        t::TEXT(),
    );

    // The well: seconds along the ruler, the song's bars and the channels' traces under it.
    widgets::sunken(&p, well, 3.0, t::INSET_DARK());
    let r = p.with_clip_rect(ruler);
    r.rect_filled(ruler, 0.0, t::RULER());
    let step = STEPS.into_iter().find(|step| step * rate / fpp >= LABEL_PX).unwrap_or(600.0);
    let decimals = STEPS.iter().position(|s| *s == step).map_or(0, |n| 3usize.saturating_sub(n / 3));
    for n in (scroll / rate / step) as u64.. {
        let secs = n as f64 * step;
        let x = x_of(secs * rate);
        if x > ruler.right() || secs * rate > frames as f64 {
            break;
        }
        r.vline(x, ruler.y_range(), line(t::GRID_BAR()));
        r.text(pos2(x + 3.0, ruler.center().y), Align2::LEFT_CENTER, format!("{secs:.decimals$}"), font(10.0), t::TEXT_DIM());
    }
    let w = p.with_clip_rect(wave);
    let bar_frames = f64::from(project.bar_ticks()) * 60.0 / (f64::from(project.tempo.max(1.0)) * f64::from(PPQ)) * rate;
    let bar_px = (bar_frames / fpp) as f32;
    if bar_px >= BAR_PX.0 {
        for n in (scroll / bar_frames) as u64.. {
            let x = x_of(n as f64 * bar_frames);
            if x > wave.right() || n as f64 * bar_frames > frames as f64 {
                break;
            }
            w.vline(x, wave.y_range(), line(t::GRID_LINE()));
            if bar_px >= BAR_PX.1 {
                w.text(pos2(x + 3.0, wave.top() + 2.0), Align2::LEFT_TOP, format!("bar {}", n + 1), font(9.0), t::TEXT_DIM());
            }
        }
    }
    let traces = peaks(ui, buf, scroll, fpp, wave.width() as usize);
    let lane_h = wave.height() / traces.len().max(1) as f32;
    for (n, trace) in traces.iter().enumerate() {
        let lane = Rect::from_min_size(pos2(wave.left(), wave.top() + lane_h * n as f32), vec2(wave.width(), lane_h));
        let y = |v: f32| lane.center().y - v.clamp(-1.0, 1.0) * (lane_h / 2.0 - 2.0);
        w.hline(lane.x_range(), lane.center().y, line(t::GRID_BAR()));
        if n > 0 {
            w.hline(lane.x_range(), lane.top(), line(t::BORDER()));
        }
        for (x, (lo, hi)) in trace.iter().enumerate().take_while(|(x, _)| scroll + *x as f64 * fpp < frames as f64) {
            let px = lane.left() + x as f32 + 0.5;
            w.line_segment([pos2(px, y(*hi) - 0.5), pos2(px, y(*lo) + 0.5)], Stroke::new(1.0, t::LED()));
        }
    }
    if let Some((from, to)) = state.selection {
        let band = Rect::from_min_max(pos2(x_of(from as f64), wave.top()), pos2(x_of(to as f64), wave.bottom()));
        w.rect_filled(band, 0.0, t::ACCENT().gamma_multiply(0.22));
        for edge in [band.left(), band.right()] {
            w.vline(edge, wave.y_range(), line(t::ACCENT()));
        }
    }
    if let Some(at) = playing {
        let x = x_of(state.preview_from as f64 + at);
        if wave.x_range().contains(x) {
            p.vline(x, ruler.top()..=wave.bottom(), Stroke::new(1.0, t::PLAYHEAD()));
        }
        ui.ctx().request_repaint();
    }

    let hint = "Drag to select, click to clear the selection, double-click to select everything. Scroll to move along, Ctrl+scroll to zoom";
    let resp = widgets::hit(app, ui, "audioedit.wave", wave, Sense::click_and_drag(), hint);
    let anchor = resp.id.with("anchor");
    if resp.drag_started()
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        ui.data_mut(|d| d.insert_temp(anchor, frame_of(origin.x)));
    }
    if let (Some(pos), Some(from)) = (resp.interact_pointer_pos().filter(|_| resp.dragged()), ui.data(|d| d.get_temp::<f64>(anchor))) {
        let to = frame_of(pos.x);
        let (from, to) = (from.min(to).round() as usize, from.max(to).round() as usize);
        state.selection = (from < to).then_some((from, to));
    }
    if resp.double_clicked() {
        state.selection = Some((0, frames));
    } else if resp.clicked() {
        state.selection = None;
    }
    if let Some(pos) = resp.hover_pos() {
        let (delta, by) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
        if by != 1.0 {
            zoom(state, fpp / f64::from(by), fit, frame_of(pos.x), f64::from(pos.x - wave.left()));
        } else if delta != egui::Vec2::ZERO {
            state.scroll = (scroll - f64::from(delta.x + delta.y) * fpp).max(0.0);
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
    }

    // The keys: one for each edit.
    let pitch = (keys.width() + 4.0) / OPS.len().max(1) as f32;
    for (n, (op, caption, hint)) in OPS.iter().enumerate() {
        let key = Rect::from_min_size(keys.min + vec2(pitch * n as f32, 0.0), vec2(pitch - 4.0, ROW));
        if !widgets::text_button(app, ui, &format!("audioedit.op.{op}"), key, caption, false, hint) {
            continue;
        }
        if state.selection.is_none() && matches!(*op, "trim" | "delete") {
            app.status = format!("{caption}: drag over the waveform first to select what to {}", caption.to_lowercase());
            continue;
        }
        let (from, to) = state.selection.unwrap_or((0, frames));
        let db = if *op == "gain" { state.gain_db } else { state.normalize_db };
        let curve = if state.equal_power { "equalPower" } else { "linear" };
        asked = Some(("audio.apply", json!({"channel": index, "op": op, "from": from, "to": to, "db": db, "curve": curve})));
    }

    // What the fade, normalise and gain keys are set to.
    let mut left = settings.left();
    let mut choose = |app: &mut LoopcraftApp, key: &str, caption: &str, shown: &str, options: &[String], current: Option<usize>, hint: &str| {
        let text = p.text(pos2(left, settings.center().y), Align2::LEFT_CENTER, caption, font(12.0), t::TEXT_DIM());
        let drop = Rect::from_min_size(pos2(text.right() + 6.0, settings.top()), vec2(118.0, ROW));
        left = drop.right() + 16.0;
        let options: Vec<&str> = options.iter().map(String::as_str).collect();
        widgets::dropdown(app, ui, &format!("audioedit.{key}"), drop, shown, &options, current, hint)
    };
    let curves = ["Linear".to_string(), "Equal power".to_string()];
    let current = usize::from(state.equal_power);
    if let Some(n) = choose(app, "curve", "Fades", &curves[current], &curves, Some(current), "The shape the fade keys fade along") {
        state.equal_power = n == 1;
    }
    for (key, caption, levels, level, hint) in [
        ("peak", "Normalise to", &PEAKS_DB[..], &mut state.normalize_db, "The peak the Normalise key brings the selection to"),
        ("gain", "Gain", &GAINS_DB[..], &mut state.gain_db, "How much louder or quieter the Gain key makes the selection"),
    ] {
        let options: Vec<String> = levels.iter().map(|db| db_label(*db)).collect();
        let current = levels.iter().position(|db| db == level);
        if let Some(db) = choose(app, key, caption, &db_label(*level), &options, current, hint).and_then(|n| levels.get(n)) {
            *level = *db;
        }
    }
    let note = Rect::from_min_max(pos2(left, settings.top()), settings.max);
    p.with_clip_rect(note).text(note.right_center(), Align2::RIGHT_CENTER, "Every edit is a new file; undo points the channel back", font(11.0), t::TEXT_DIM());
    asked
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use loopcraft_engine::Session;

    use super::*;

    /// The app with a sampler channel playing a one-second stereo sample, "saved" in `dir`.
    fn harness(dir: &std::path::Path) -> (Harness<'static, LoopcraftApp>, usize) {
        let mut session = Session::default();
        session.path = Some(dir.join("song.loopproj").to_str().unwrap().to_string());
        session.view.browser = false;
        let wave = |phase: f32| (0..8000).map(|i| (i as f32 * 0.02 + phase).sin() * 0.5).collect();
        session.add_sample("pad.wav", AudioBuffer { sample_rate: 8000, channels: vec![wave(0.0), wave(1.0)] });
        let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_eframe(|_| LoopcraftApp::new(session));
        // The sample is in the bank already: nothing is read from disk.
        let added = h.state_mut().exec("channel.add", json!({"kind": "sampler", "name": "Pad", "sample": "pad.wav"})).unwrap();
        (h, added["channel"].as_u64().unwrap() as usize)
    }

    fn rect_of(h: &Harness<'_, LoopcraftApp>, id: &str) -> Rect {
        h.state().widgets.iter().rev().find(|w| w.0 == id).unwrap_or_else(|| panic!("no control '{id}' on screen")).1
    }

    fn press(h: &mut Harness<'_, LoopcraftApp>, at: egui::Pos2, pressed: bool) {
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
    }

    fn click(h: &mut Harness<'_, LoopcraftApp>, id: &str) {
        let at = rect_of(h, id).center();
        press(h, at, true);
        press(h, at, false);
        h.run_steps(2);
    }

    #[test]
    fn the_editor_selects_by_dragging_and_its_keys_edit_the_selection() {
        let dir = std::env::temp_dir().join(format!("loopcraft-audioedit-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (mut h, index) = harness(&dir);
        h.state_mut().exec("audio.edit", json!({"channel": index})).unwrap();
        h.run_steps(3);

        // A drag across the middle half of the waveform selects the middle half of the file.
        let wave = rect_of(&h, "audioedit.wave");
        let at = |fraction: f32| pos2(wave.left() + wave.width() * fraction, wave.center().y);
        press(&mut h, at(0.25), true);
        h.event(egui::Event::PointerMoved(at(0.5)));
        h.run_steps(2);
        press(&mut h, at(0.75), false);
        let (from, to) = h.state().session.view.audio_editor.selection.expect("a selection");
        assert!(from.abs_diff(2000) < 40 && to.abs_diff(6000) < 40, "{from}..{to}");

        // The settings are the session's, and a key edits what is selected: one step to undo.
        click(&mut h, "audioedit.zoomIn");
        assert!(h.state().session.view.audio_editor.zoom > 0.0);
        click(&mut h, "audioedit.fit");
        assert_eq!(h.state().session.view.audio_editor.zoom, 0.0);
        click(&mut h, "audioedit.op.trim");
        let session = &h.state().session;
        let sample = &session.project.channels[index].plugin.sample;
        assert!(sample.ends_with("pad edit 1.wav"), "{sample} ({})", h.state().status);
        assert_eq!((session.sample(sample).unwrap().frames(), session.view.audio_editor.selection), (to - from, None));
        assert_eq!(session.history().0.last(), Some(&"Edit audio"));

        // Trim wants a selection and says so; play auditions; the close button closes.
        click(&mut h, "audioedit.op.trim");
        assert!(h.state().status.contains("select") && h.state().session.project.channels[index].plugin.sample.ends_with("edit 1.wav"));
        click(&mut h, "audioedit.play");
        assert!(h.state().session.with_renderer(|r| r.preview_pos()).is_some());
        click(&mut h, "audioedit.stop");
        assert!(h.state().session.with_renderer(|r| r.preview_pos()).is_none());
        h.state_mut().exec("audio.edit", json!({"open": false}));
        h.run_steps(2);
        assert!(!h.state().widgets.iter().any(|w| w.0 == "audioedit.wave"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
