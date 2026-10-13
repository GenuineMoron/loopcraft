//! The settings window (Options ▸ Audio / General / Theme settings) and the part of the app that
//! follows the preferences: UI scale, autosave interval and, through the host, the audio devices.
//!
//! The window owns no settings. Every control sends `options.set`, so a person, an agent and the
//! saved file all go through the same validation; what the engine then holds is applied here once
//! per change (see [`sync`]), whether it came from this window or from a command.

use egui::{Align2, Rect, Sense, Ui, pos2, vec2};
use loopcraft_engine::Theme;
use loopcraft_engine::prefs::{self, Tab};
use serde_json::{Value, json};

use crate::theme as t;
use crate::{AudioSettingsHost, LoopcraftApp, widgets};

const SIZE: egui::Vec2 = vec2(480.0, 318.0);
const PAD: f32 = 12.0;
const ROW: f32 = 30.0;
const LABEL_W: f32 = 124.0;
/// How long the test tone sounds, in seconds.
const TONE: f64 = 0.4;

pub(crate) struct State {
    host: Option<Box<dyn AudioSettingsHost>>,
    /// The preferences revision that has been applied; `None` applies them on the next frame.
    seen: Option<u64>,
    /// The audio settings last handed to the host, and what it opened (or why it could not).
    applied: Option<Value>,
    opened: Option<Result<String, String>>,
    /// Device names, listed when the Audio tab opens and on Rescan.
    devices: Option<[Vec<String>; 2]>,
    /// Seconds between recovery copies.
    pub autosave_secs: f64,
    /// The test tone that is sounding: when to end it, and its channel.
    tone: Option<(f64, usize)>,
    /// The default tempo while its display is being dragged; committed on release.
    tempo_drag: Option<f64>,
}

impl State {
    /// Follows the preferences from the next change on; what is saved is not applied (the
    /// snapshot harness and tests look the same on every machine).
    pub fn new() -> Self {
        State {
            host: None,
            seen: Some(prefs::revision()),
            applied: None,
            opened: None,
            devices: None,
            autosave_secs: f64::from(prefs::Prefs::default().autosave_secs),
            tone: None,
            tempo_drag: None,
        }
    }

    /// For hosts with a real user: the saved preferences apply from the first frame, audio included.
    pub fn attach(&mut self, host: Box<dyn AudioSettingsHost>) {
        self.host = Some(host);
        self.seen = None;
    }

    pub fn persistent(&self) -> bool {
        self.host.is_some()
    }
}

/// Applies the preferences when they have changed, and ends a test tone that has run its time.
fn sync(app: &mut LoopcraftApp, ctx: &egui::Context) {
    if let Some((_, channel)) = app.settings.tone.filter(|(until, _)| app.now >= *until) {
        app.settings.tone = None;
        app.exec("channel.noteOff", json!({"channel": channel, "key": loopcraft_project::ROOT_KEY}));
    }
    let revision = prefs::revision();
    if app.settings.seen == Some(revision) {
        return;
    }
    app.settings.seen = Some(revision);
    let prefs = app.session.prefs();
    ctx.set_zoom_factor(prefs.ui_scale as f32);
    app.settings.autosave_secs = f64::from(prefs.autosave_secs);
    let audio = json!([prefs.output_device, prefs.input_device, prefs.buffer_size, prefs.sample_rate]);
    if app.settings.applied.as_ref() == Some(&audio) {
        return;
    }
    let Some(host) = app.settings.host.as_mut() else { return };
    let opened = host.apply(&prefs);
    if let Err(e) = &opened {
        // The app runs on, silent, and says why.
        app.status = format!("No audio: {e}");
    }
    app.settings.applied = Some(audio);
    app.settings.opened = Some(opened);
}

pub fn show(app: &mut LoopcraftApp, ctx: &egui::Context, workspace: Rect, frame: egui::Frame) {
    sync(app, ctx);
    let Some(tab) = app.session.view.settings else {
        // Listed again the next time the window opens: devices come and go.
        app.settings.devices = None;
        return;
    };
    let mut open = true;
    egui::Window::new("Settings")
        .id(egui::Id::new("settings"))
        .open(&mut open)
        .default_pos(workspace.center() - SIZE / 2.0)
        .constrain_to(workspace)
        .collapsible(false)
        .resizable(false)
        .frame(frame)
        .show(ctx, |ui| body(app, ui, tab));
    if !open {
        app.session.view.settings = None;
    }
}

/// A push button with a caption. Returns whether it was clicked.
fn button(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, caption: &str, active: bool, hint: &str) -> bool {
    let resp = widgets::hit(app, ui, id, rect, Sense::click(), hint);
    let p = ui.painter();
    widgets::button_face(p, rect, &resp, t::BUTTON(), active);
    let down = vec2(0.0, if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 });
    p.text(rect.center() + down, Align2::CENTER_CENTER, caption, t::display(12.0), if active { t::TEXT_DARK() } else { t::TEXT() });
    resp.clicked()
}

/// The rows of a tab: a caption on the left, the control's rect on the right.
struct Rows {
    left: f32,
    right: f32,
    y: f32,
}

impl Rows {
    fn next(&mut self, ui: &Ui, caption: &str) -> Rect {
        let row = Rect::from_min_max(pos2(self.left, self.y), pos2(self.right, self.y + ROW - 6.0));
        self.y += ROW;
        widgets::label(ui.painter(), row, caption, 12.0, t::TEXT());
        Rect::from_min_max(pos2(row.left() + LABEL_W, row.top()), row.max)
    }
}

/// A drop-down over the setting `key`: shows the choice that matches the current value and sends
/// the picked one. Each entry registers as `<id>.<n>`.
fn choice(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, key: &str, current: &Value, options: &[(String, Value)], hint: &str) {
    let resp = widgets::hit(app, ui, id, rect, Sense::click(), hint);
    let p = ui.painter();
    widgets::button_face(p, rect, &resp, t::BUTTON(), false);
    let value = &current[key];
    // A device that is saved but not plugged in keeps its name on show.
    let shown = options.iter().find(|o| &o.1 == value).map_or_else(|| format!("{} (not connected)", value.as_str().unwrap_or("?")), |o| o.0.clone());
    widgets::label(p, Rect::from_min_max(rect.min + vec2(8.0, 0.0), rect.max - vec2(20.0, 0.0)), &shown, 12.0, t::TEXT());
    let tip = rect.right_center() - vec2(12.0, -2.5);
    p.add(egui::Shape::convex_polygon(vec![tip - vec2(4.0, 5.0), tip + vec2(4.0, -5.0), tip], t::TEXT_DIM(), egui::Stroke::NONE));
    let mut picked = None;
    egui::Popup::menu(&resp).show(|ui| {
        for (n, (name, option)) in options.iter().enumerate() {
            let item = ui.selectable_label(option == value, name);
            app.register(&format!("{id}.{n}"), item.rect);
            if item.clicked() {
                picked = Some(option);
                ui.close();
            }
        }
    });
    if let Some(option) = picked {
        app.exec("options.set", json!({key: option}));
    }
}

/// An on/off light over the boolean setting `key`.
fn toggle(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, key: &str, current: &Value, hint: &str) {
    let on = current[key] == true;
    let lamp = Rect::from_min_size(rect.min, vec2(rect.height(), rect.height()));
    if widgets::led(app, ui, id, lamp, on, hint).clicked() {
        app.exec("options.set", json!({key: !on}));
    }
}

fn numbers(values: &[u32], default: &str, unit: &str) -> Vec<(String, Value)> {
    values.iter().map(|v| (if *v == 0 { default.to_string() } else { format!("{v} {unit}") }, json!(v))).collect()
}

fn devices(names: &[String]) -> Vec<(String, Value)> {
    std::iter::once(("System default".to_string(), json!(""))).chain(names.iter().map(|n| (n.clone(), json!(n)))).collect()
}

fn audio(app: &mut LoopcraftApp, ui: &Ui, rows: &mut Rows, current: &Value) {
    if app.settings.devices.is_none() {
        app.settings.devices = Some(app.settings.host.as_ref().map(|h| [h.outputs(), h.inputs()]).unwrap_or_default());
    }
    let [outputs, inputs] = app.settings.devices.as_ref().map(|d| d.each_ref().map(|names| devices(names))).unwrap_or_default();
    choice(app, ui, "settings.audio.output", rows.next(ui, "Output device"), "output_device", current, &outputs, "The device LoopCraft plays through");
    choice(app, ui, "settings.audio.input", rows.next(ui, "Input device"), "input_device", current, &inputs, "The device audio is recorded from");
    let sizes = numbers(&[0, 64, 128, 256, 512, 1024, 2048, 4096], "Device default", "frames");
    choice(
        app,
        ui,
        "settings.audio.buffer",
        rows.next(ui, "Buffer size"),
        "buffer_size",
        current,
        &sizes,
        "Smaller is more immediate, larger is safer from crackle",
    );
    let rates = numbers(&[0, 44100, 48000, 88200, 96000], "Device default", "Hz");
    choice(
        app,
        ui,
        "settings.audio.rate",
        rows.next(ui, "Sample rate"),
        "sample_rate",
        current,
        &rates,
        "The rate asked of the device; it may offer only its own",
    );

    // What is actually open, which is not always what was asked for.
    let p = ui.painter().clone();
    let display = Rect::from_min_max(pos2(rows.left, rows.y), pos2(rows.right, rows.y + 54.0));
    rows.y += 62.0;
    widgets::lcd(&p, display, "", 11.0, t::TEXT(), Align2::LEFT_TOP);
    app.register("settings.audio.opened", display);
    let (text, color) = match (&app.settings.host, &app.settings.opened) {
        (None, _) => ("This version of LoopCraft plays through the system's own output.\nAudio devices cannot be chosen here.".to_string(), t::TEXT_DIM()),
        (_, Some(Ok(opened))) => (opened.clone(), t::LED()),
        (_, Some(Err(e))) => (format!("No audio\n{e}"), t::RECORD()),
        (_, None) => ("The output is not open yet".to_string(), t::TEXT_DIM()),
    };
    for (n, line) in text.lines().take(3).enumerate() {
        let at = Rect::from_min_size(display.min + vec2(8.0, 5.0 + 15.0 * n as f32), vec2(display.width() - 16.0, 15.0));
        widgets::label(&p, at, line, 11.0, if n == 0 { color } else { t::TEXT() });
    }

    let (tone, rescan) = Rect::from_min_size(pos2(rows.left, rows.y), vec2(rows.right - rows.left, 24.0)).split_left_right_at_fraction(0.5);
    let sounding = app.settings.tone.is_some();
    if button(app, ui, "settings.audio.test", tone.shrink2(vec2(3.0, 0.0)), "Test tone", sounding, "Plays a short note on the selected channel") && !sounding {
        let channel = app.session.channel;
        if app.exec("channel.noteOn", json!({"channel": channel, "key": loopcraft_project::ROOT_KEY})).is_some() {
            app.settings.tone = Some((app.now + TONE, channel));
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(TONE));
        }
    }
    if button(app, ui, "settings.audio.rescan", rescan.shrink2(vec2(3.0, 0.0)), "Rescan devices", false, "Lists the devices again and reopens the output") {
        (app.settings.devices, app.settings.applied, app.settings.seen) = (None, None, None);
    }
}

fn general(app: &mut LoopcraftApp, ui: &Ui, rows: &mut Rows, current: &Value) {
    let scales: Vec<(String, Value)> = [0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0].iter().map(|s| (format!("{:.0}%", s * 100.0), json!(s))).collect();
    choice(app, ui, "settings.general.scale", rows.next(ui, "Interface scale"), "ui_scale", current, &scales, "The size of everything on screen");
    let every: Vec<(String, Value)> =
        [5u32, 15, 30, 60, 120, 300].iter().map(|s| (if *s < 60 { format!("Every {s} seconds") } else { format!("Every {} min", s / 60) }, json!(s))).collect();
    choice(
        app,
        ui,
        "settings.general.autosave",
        rows.next(ui, "Recovery copy"),
        "autosave_secs",
        current,
        &every,
        "How often unsaved work is copied for recovery",
    );

    let display = rows.next(ui, "Tempo of new projects");
    let display = Rect::from_min_size(display.min, vec2(96.0, display.height()));
    let resp = widgets::hit(app, ui, "settings.general.tempo", display, Sense::click_and_drag(), "Tempo of new projects: drag up or down");
    let tempo = app.settings.tempo_drag.or(current["default_tempo"].as_f64()).unwrap_or_default();
    widgets::lcd(ui.painter(), display, &format!("{tempo:.0} BPM"), 13.0, t::TEXT(), Align2::CENTER_CENTER);
    if let Some(d) = widgets::drag_amount(ui, &resp, 1.0) {
        app.settings.tempo_drag = Some(tempo + f64::from(d) * 0.5);
    }
    // One write when the drag ends, not one per pixel.
    if !resp.dragged()
        && let Some(tempo) = app.settings.tempo_drag.take()
    {
        app.exec("options.set", json!({"default_tempo": tempo.round()}));
    }

    toggle(
        app,
        ui,
        "settings.general.typingKeyboard",
        rows.next(ui, "Typing keyboard"),
        "typing_keyboard",
        current,
        "The computer keyboard plays the selected channel",
    );
    toggle(app, ui, "settings.general.metronome", rows.next(ui, "Metronome"), "metronome", current, "A click on every beat while playing");
}

fn themes(app: &mut LoopcraftApp, ui: &Ui, area: Rect) {
    const THEMES: [(Theme, &str, &str); 3] = [(Theme::Slate, "slate", "Slate"), (Theme::Dark, "dark", "Dark"), (Theme::Light, "light", "Light")];
    let p = ui.painter().clone();
    let active = t::current();
    let width = area.width() / THEMES.len() as f32;
    for (n, (theme, id, name)) in THEMES.into_iter().enumerate() {
        let cell = Rect::from_min_size(pos2(area.left() + width * n as f32, area.top()), vec2(width, 132.0)).shrink(5.0);
        let resp = widgets::hit(app, ui, &format!("settings.theme.{id}"), cell, Sense::click(), &format!("Use the {name} theme"));
        // The swatch is painted in its own theme's tokens: borrow them for a moment.
        t::set(theme);
        let (window, bar, inset, accent, led, text) = (t::WINDOW(), t::TOOLBAR(), t::INSET_DARK(), t::ACCENT(), t::LED(), t::TEXT());
        t::set(active);
        widgets::raised(&p, cell, 4.0, window, resp.is_pointer_button_down_on());
        let face = cell.shrink(5.0);
        p.rect_filled(Rect::from_min_size(face.min, vec2(face.width(), 16.0)), 2.0, bar);
        let well = Rect::from_min_max(face.min + vec2(0.0, 22.0), face.max - vec2(0.0, 26.0));
        p.rect_filled(well, 2.0, inset);
        for step in 0..4 {
            let key = Rect::from_min_size(well.min + vec2(8.0 + 26.0 * step as f32, 10.0), vec2(20.0, well.height() - 20.0));
            p.rect_filled(key, 2.0, if step % 2 == 0 { accent } else { bar });
        }
        p.circle_filled(pos2(face.right() - 10.0, face.top() + 8.0), 3.5, led);
        p.text(pos2(face.center().x, face.bottom() - 11.0), Align2::CENTER_CENTER, name, t::display(13.0), text);
        if theme == active {
            p.rect_stroke(cell.expand(2.0), 5.0, egui::Stroke::new(2.0, t::ACCENT()), egui::StrokeKind::Outside);
        }
        if resp.clicked() {
            app.exec("options.set", json!({"theme": id}));
        }
    }
}

fn body(app: &mut LoopcraftApp, ui: &mut Ui, tab: Tab) {
    let (rect, _) = ui.allocate_exact_size(SIZE, Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, egui::CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, t::RACK());
    let inner = rect.shrink(PAD);

    for (n, other) in Tab::ALL.into_iter().enumerate() {
        let (id, caption) = (other.id(), ["Audio", "General", "Theme"].get(n).copied().unwrap_or_default());
        let at = Rect::from_min_size(inner.min + vec2(92.0 * n as f32, 0.0), vec2(88.0, 24.0));
        if button(app, ui, &format!("settings.tab.{id}"), at, caption, other == tab, &format!("{caption} settings")) {
            app.exec(&format!("options.{id}"), json!({}));
        }
    }

    let panel = Rect::from_min_max(inner.min + vec2(0.0, 32.0), inner.max - vec2(0.0, 32.0));
    widgets::sunken(&p, panel, 4.0, t::INSET());
    let area = panel.shrink(10.0);
    let mut rows = Rows { left: area.left(), right: area.right(), y: area.top() };
    let current = json!(app.session.prefs());
    match tab {
        Tab::Audio => audio(app, ui, &mut rows, &current),
        Tab::General => general(app, ui, &mut rows, &current),
        Tab::Theme => themes(app, ui, area),
    }

    let foot = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 24.0), inner.max);
    if button(app, ui, "settings.reset", Rect::from_min_size(foot.min, vec2(130.0, 24.0)), "Reset to defaults", false, "Puts every setting back as it came") {
        app.exec("options.reset", json!({}));
    }
    if button(app, ui, "settings.close", Rect::from_min_max(pos2(foot.right() - 88.0, foot.top()), foot.max), "Close", false, "Close the settings") {
        app.session.view.settings = None;
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    /// A host that notes which output it was asked for; the one called "gone" cannot be opened.
    struct Host(Rc<RefCell<Vec<String>>>);

    impl AudioSettingsHost for Host {
        fn outputs(&self) -> Vec<String> {
            vec!["Speakers".into()]
        }

        fn inputs(&self) -> Vec<String> {
            Vec::new()
        }

        fn apply(&mut self, prefs: &prefs::Prefs) -> Result<String, String> {
            self.0.borrow_mut().push(prefs.output_device.clone());
            if prefs.output_device == "gone" {
                Err("no such device".into())
            } else {
                Ok("Speakers
48000 Hz, 2 ch"
                    .into())
            }
        }
    }

    #[test]
    fn preferences_reach_the_host_once_per_change_and_a_failed_device_is_a_message() {
        // Never the real user folder.
        let dir = std::env::temp_dir().join(format!("loopcraft-ui-prefs-{}", std::process::id()));
        loopcraft_engine::autosave::set_data_dir(dir.clone());
        let ctx = egui::Context::default();
        let calls = Rc::new(RefCell::new(Vec::new()));
        let mut app = LoopcraftApp::new(loopcraft_engine::Session::default());

        // Without a host nothing saved is applied, but a change still is.
        sync(&mut app, &ctx);
        app.exec("options.set", json!({"ui_scale": 1.25, "autosave_secs": 60, "theme": "dark"}));
        sync(&mut app, &ctx);
        assert_eq!((app.settings.autosave_secs, &app.settings.opened), (60.0, &None));

        // A host gets the saved settings on the first frame, then only what changes the audio.
        app = LoopcraftApp::new(loopcraft_engine::Session::default()).with_audio_settings(Box::new(Host(calls.clone())));
        assert_eq!(app.session.view.theme, Theme::Dark, "the saved theme is back");
        sync(&mut app, &ctx);
        sync(&mut app, &ctx);
        app.exec("options.set", json!({"metronome": true}));
        sync(&mut app, &ctx);
        assert_eq!(
            (calls.borrow().as_slice(), &app.settings.opened),
            (
                &[String::new()][..],
                &Some(Ok("Speakers
48000 Hz, 2 ch"
                    .into()))
            )
        );

        app.exec("options.set", json!({"output_device": "gone"}));
        sync(&mut app, &ctx);
        assert_eq!(calls.borrow().len(), 2);
        assert!(app.status.contains("No audio: no such device") && matches!(app.settings.opened, Some(Err(_))));

        // The test tone ends by itself.
        app.exec("channel.noteOn", json!({"key": loopcraft_project::ROOT_KEY}));
        app.settings.tone = Some((1.0, 0));
        app.now = 2.0;
        sync(&mut app, &ctx);
        assert!(app.settings.tone.is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
