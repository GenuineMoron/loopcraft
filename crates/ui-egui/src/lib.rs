//! The LoopCraft egui frontend. A thin shell over [`loopcraft_engine::Session`]: panels read the
//! project and dispatch commands; nothing here owns document state. The same [`LoopcraftApp`] runs
//! in the desktop app, the web app and the headless snapshot harness, and is fully drivable through
//! [`ControlRequest`]s (commands, state inspection, synthetic pointer and keyboard input).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::sync::mpsc::{Receiver, Sender};

use egui::{Align2, Rect, Sense, pos2, vec2};
use loopcraft_engine::{COMMANDS, LINKS, Session};
use loopcraft_project::{PPQ, PluginKind, STEP};
use serde_json::{Value, json};

mod browser;
mod control;
mod mixer;
mod piano;
mod playlist;
mod plugin;
mod rack;
pub mod theme;
mod widgets;

use theme as t;
use widgets::Icon;

/// One request on the control channel; the reply is `{"ok": true, "result": …}` or
/// `{"ok": false, "error": "…"}`.
pub struct ControlRequest {
    pub method: String,
    pub params: Value,
    pub reply: Sender<Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileDialog {
    Open,
    Save,
    ExportWav,
    ImportAudio,
    ImportMidi,
    ExportMidi,
}

/// Supplied by the host (native dialogs on desktop); returns the chosen path.
pub type FilePicker = Box<dyn FnMut(FileDialog) -> Option<String>>;

/// A plugin whose editor window is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PluginTarget {
    Channel(usize),
    Effect(usize, usize),
}

#[derive(Default)]
pub(crate) struct Transport {
    pub playing: bool,
    pub tick: f64,
}

pub struct LoopcraftApp {
    pub session: Session,
    control: Option<Receiver<ControlRequest>>,
    synthetic: Vec<egui::Event>,
    /// Pending `ui.screenshot` requests: path and where to answer.
    shots: Vec<(String, Sender<Value>)>,
    /// Automation ids and rects of the controls painted this frame / last frame.
    widgets: Vec<(String, Rect)>,
    last_widgets: Vec<(String, Rect)>,
    picker: Option<FilePicker>,
    styled: bool,
    /// Hint-bar text set by the hovered control; shown one frame later.
    pub(crate) hint: String,
    hint_shown: String,
    /// Last command error, shown in the hint bar until the next hint.
    pub(crate) status: String,
    pub(crate) transport: Transport,
    /// Smoothed mixer meters.
    pub(crate) meters: Vec<[f32; 2]>,
    /// Bumped at the start of every drag: the undo-merge key of continuous edits.
    pub(crate) gesture: u64,
    pub(crate) plugin_windows: Vec<PluginTarget>,
    pub(crate) piano: piano::View,
    pub(crate) playlist: playlist::View,
}

impl LoopcraftApp {
    pub fn new(session: Session) -> Self {
        LoopcraftApp {
            session,
            control: None,
            synthetic: Vec::new(),
            shots: Vec::new(),
            widgets: Vec::new(),
            last_widgets: Vec::new(),
            picker: None,
            styled: false,
            hint: String::new(),
            hint_shown: String::new(),
            status: String::new(),
            transport: Transport::default(),
            meters: Vec::new(),
            gesture: 0,
            plugin_windows: Vec::new(),
            piano: piano::View::default(),
            playlist: playlist::View::default(),
        }
    }

    pub fn with_control(mut self, rx: Receiver<ControlRequest>) -> Self {
        self.control = Some(rx);
        self
    }

    pub fn with_file_picker(mut self, picker: FilePicker) -> Self {
        self.picker = Some(picker);
        self
    }

    /// Synthetic input queued by the control channel (the headless harness feeds it itself).
    pub fn take_synthetic_input(&mut self) -> Vec<egui::Event> {
        let n = self.synthetic.iter().position(control::is_pointer).map_or(self.synthetic.len(), |i| i + 1);
        self.synthetic.drain(..n).collect()
    }

    pub(crate) fn register(&mut self, id: &str, rect: Rect) {
        self.widgets.push((id.to_string(), rect));
    }

    /// Runs a command; an error lands in the hint bar instead of interrupting the user.
    pub(crate) fn exec(&mut self, id: &str, params: Value) -> Option<Value> {
        match self.session.execute(id, &params) {
            Ok(v) => {
                self.status.clear();
                Some(v)
            }
            Err(e) => {
                self.status = e.to_string();
                None
            }
        }
    }

    /// Undo-merge key for the drag in progress.
    pub(crate) fn drag_key(&self, what: &str) -> String {
        format!("{what}#{}", self.gesture)
    }

    /// Menu-style invocation: commands that need a path ask the host's file dialog first.
    pub fn invoke(&mut self, id: &str) {
        let dialog = match id {
            "file.open" => Some(FileDialog::Open),
            "file.saveAs" => Some(FileDialog::Save),
            "file.save" if self.session.path.is_none() => Some(FileDialog::Save),
            "file.export" => Some(FileDialog::ExportWav),
            "file.importSample" => Some(FileDialog::ImportAudio),
            "file.importMidi" => Some(FileDialog::ImportMidi),
            "file.exportMidi" => Some(FileDialog::ExportMidi),
            _ => None,
        };
        let params = match dialog {
            None => json!({}),
            Some(d) => match self.picker.as_mut().and_then(|pick| pick(d)) {
                Some(path) => json!({"path": path}),
                None => return,
            },
        };
        self.exec(id, params);
    }

    pub(crate) fn open_plugin(&mut self, target: PluginTarget) {
        if !self.plugin_windows.contains(&target) {
            self.plugin_windows.push(target);
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let typing = ctx.egui_wants_keyboard_input();
        let mut bound: Vec<(egui::KeyboardShortcut, &str)> = COMMANDS.iter().filter_map(|c| Some((control::parse_shortcut(c.shortcut)?, c.id))).collect();
        // Most modifiers first: Ctrl+Shift+Z must win over Ctrl+Z.
        bound.sort_by_key(|(s, _)| std::cmp::Reverse(u8::from(s.modifiers.shift) + u8::from(s.modifiers.alt) + u8::from(s.modifiers.command)));
        for (shortcut, id) in bound {
            if (typing && !shortcut.modifiers.command) || !ctx.input_mut(|i| i.consume_shortcut(&shortcut)) {
                continue;
            }
            self.invoke(id);
        }
    }

    fn begin_frame(&mut self, ctx: &egui::Context) {
        let dark = self.session.view.dark;
        if !self.styled || dark != theme::is_dark() {
            if !self.styled {
                theme::install_fonts(ctx);
            }
            theme::set_dark(dark);
            theme::install(ctx);
            self.styled = true;
        }
        self.last_widgets = std::mem::take(&mut self.widgets);
        self.hint_shown = std::mem::take(&mut self.hint);
        let (playing, tick, peaks) = self.session.with_renderer(|r| (r.playing, r.pos_ticks(), r.peaks.clone()));
        self.transport = Transport { playing, tick };
        self.meters.resize(peaks.len(), [0.0; 2]);
        for (m, p) in self.meters.iter_mut().zip(&peaks) {
            for (m, p) in m.iter_mut().zip(p) {
                *m = if playing { p.max(*m * 0.86) } else { *m * 0.86 };
            }
        }
        if playing || self.meters.iter().flatten().any(|m| *m > 1e-3) {
            ctx.request_repaint();
        }
    }

    fn menus(&mut self, ui: &mut egui::Ui) {
        let mut chosen: Option<&'static str> = None;
        let mut add_kind: Option<PluginKind> = None;
        let mut item = |ui: &mut egui::Ui, c: &'static loopcraft_engine::Command, label: &str| {
            if ui.add(egui::Button::new(label).shortcut_text(c.shortcut)).clicked() {
                chosen = Some(c.id);
                ui.close();
            }
        };
        egui::MenuBar::new().ui(ui, |ui| {
            for top in ["File", "Edit", "Add", "Patterns", "View", "Options", "Tools", "Help"] {
                ui.menu_button(top.to_uppercase(), |ui| {
                    let mut subs: Vec<&str> = Vec::new();
                    for c in COMMANDS {
                        let Some(rest) = c.menu.strip_prefix(top).and_then(|r| r.strip_prefix('/')) else { continue };
                        match rest.split_once('/') {
                            None => item(ui, c, rest),
                            Some((sub, _)) if !subs.contains(&sub) => {
                                subs.push(sub);
                                ui.menu_button(sub, |ui| {
                                    for c in COMMANDS {
                                        if let Some(leaf) = c
                                            .menu
                                            .strip_prefix(top)
                                            .and_then(|r| r.strip_prefix('/'))
                                            .and_then(|r| r.strip_prefix(sub))
                                            .and_then(|r| r.strip_prefix('/'))
                                        {
                                            item(ui, c, leaf);
                                        }
                                    }
                                });
                            }
                            Some(_) => {}
                        }
                    }
                    if top == "Add" {
                        for kind in PluginKind::ALL.iter().filter(|k| k.is_generator()) {
                            if ui.button(kind.label()).clicked() {
                                add_kind = Some(*kind);
                                ui.close();
                            }
                        }
                    }
                    if top == "Help" {
                        for (_, label, url) in LINKS {
                            if ui.button(*label).clicked() {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(*url));
                                ui.close();
                            }
                        }
                    }
                });
            }
        });
        if let Some(id) = chosen {
            self.invoke(id);
        }
        if let Some(kind) = add_kind {
            self.exec("channel.add", json!({"kind": kind.id()}));
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let p = ui.painter().clone();
        widgets::shade(&p, rect, widgets::tint(t::TOOLBAR(), 0.07), widgets::tint(t::TOOLBAR(), -0.1));
        p.line_segment([rect.left_top() + vec2(0.0, 0.5), rect.right_top() + vec2(0.0, 0.5)], t::line(widgets::tint(t::TOOLBAR(), 0.2)));
        p.line_segment([rect.left_bottom(), rect.right_bottom()], t::line(t::BORDER()));
        let row = |i: usize| Rect::from_min_size(pos2(rect.left() + 6.0, rect.top() + 4.0 + 29.0 * i as f32), vec2(rect.width() - 12.0, 26.0));
        let (top, bottom) = (row(0), row(1));
        let project = self.session.project.clone();

        let mut menu_ui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(top.min, vec2(330.0, top.height()))));
        self.menus(&mut menu_ui);

        // Row 1: transport.
        let mut x = top.left() + 336.0;
        let mut slot = |w: f32| {
            let r = Rect::from_min_size(pos2(x, top.top()), vec2(w, top.height()));
            x += w + 4.0;
            r
        };
        let mode = slot(46.0);
        let resp = widgets::hit(self, ui, "transport.mode", mode, Sense::click(), "Pattern / song mode (L)");
        widgets::sunken(&p, mode, 3.0, t::INSET_DARK());
        for (i, (text, on)) in [("PAT", !self.session.song_mode), ("SONG", self.session.song_mode)].into_iter().enumerate() {
            let half = Rect::from_min_size(pos2(mode.left(), mode.top() + 13.0 * i as f32), vec2(mode.width(), 13.0)).shrink(1.0);
            if on {
                widgets::raised(&p, half, 2.0, t::ACCENT(), false);
            }
            p.text(half.center(), Align2::CENTER_CENTER, text, t::font(9.0), if on { t::TEXT_DARK() } else { t::TEXT_DIM() });
        }
        if resp.clicked() {
            self.exec("transport.mode", json!({}));
        }
        let playing = self.transport.playing;
        if widgets::icon_button(self, ui, "transport.play", slot(30.0), Icon::Play, playing, t::LED(), "Play / pause (Space)").clicked() {
            self.exec("transport.play", json!({}));
        }
        if widgets::icon_button(self, ui, "transport.stop", slot(30.0), Icon::Stop, false, t::TEXT(), "Stop").clicked() {
            self.exec("transport.stop", json!({}));
        }
        widgets::icon_button(self, ui, "transport.record", slot(30.0), Icon::Record, false, t::RECORD(), "Record");

        let tempo = slot(78.0);
        let resp = widgets::hit(self, ui, "transport.tempo", tempo, Sense::click_and_drag(), "Tempo: drag up or down");
        widgets::lcd(&p, tempo, &format!("{:.3}", project.tempo), 14.0, t::ACCENT(), Align2::RIGHT_CENTER);
        if let Some(d) = widgets::drag_amount(ui, &resp, 1.0) {
            let key = self.drag_key("tempo");
            self.exec("transport.tempo", json!({"bpm": project.tempo + d * 0.5, "drag": key}));
        }

        let (bar_ticks, tick) = (f64::from(project.bar_ticks()), self.transport.tick);
        let time = format!("{}:{:02}:{:02}", (tick / bar_ticks) as u32 + 1, ((tick % bar_ticks) / f64::from(STEP)) as u32 + 1, (tick % f64::from(STEP)) as u32);
        widgets::lcd(&p, slot(112.0), &time, 20.0, t::TEXT(), Align2::RIGHT_CENTER);

        let master = Rect::from_min_max(pos2(top.right() - 150.0, top.top()), top.right_bottom());
        widgets::lcd(&p, master, "", 10.0, t::TEXT(), Align2::LEFT_CENTER);
        widgets::meter(
            &p,
            Rect::from_min_size(master.min + vec2(6.0, 4.0), vec2(10.0, master.height() - 8.0)),
            self.meters.first().copied().unwrap_or_default(),
        );
        let voices = self.session.with_renderer(|r| r.voice_count());
        p.text(
            master.right_center() - vec2(8.0, 0.0),
            Align2::RIGHT_CENTER,
            format!("{voices} voices   {} Hz", self.session.with_renderer(|r| r.sample_rate()) as u32),
            t::font(10.0),
            t::TEXT_DIM(),
        );

        // Row 2: hint bar, window buttons, pattern selector.
        let hint = Rect::from_min_size(bottom.min, vec2(300.0, bottom.height()));
        let (text, color) = if self.status.is_empty() { (self.hint_shown.as_str(), t::TEXT_DIM()) } else { (self.status.as_str(), t::RECORD()) };
        widgets::lcd(&p, hint, text, 11.0, color, Align2::LEFT_CENTER);

        let mut x = bottom.left() + 336.0;
        let mut slot = |w: f32| {
            let r = Rect::from_min_size(pos2(x, bottom.top()), vec2(w, bottom.height()));
            x += w + 4.0;
            r
        };
        let v = self.session.view.clone();
        for (id, glyph, open, hint) in [
            ("view.playlist", Icon::Playlist, v.playlist, "View playlist (F5)"),
            ("view.pianoRoll", Icon::PianoRoll, v.piano_roll, "View piano roll (F7)"),
            ("view.channelRack", Icon::Rack, v.channel_rack, "View channel rack (F6)"),
            ("view.mixer", Icon::Mixer, v.mixer, "View mixer (F9)"),
            ("view.browser", Icon::Browser, v.browser, "View browser (Alt+F8)"),
        ] {
            if widgets::icon_button(self, ui, id, slot(30.0), glyph, open, t::TEXT(), hint).clicked() {
                self.exec(id, json!({}));
            }
        }
        x += 12.0;
        let mut slot = |w: f32| {
            let r = Rect::from_min_size(pos2(x, bottom.top()), vec2(w, bottom.height()));
            x += w + 2.0;
            r
        };
        if widgets::icon_button(self, ui, "pattern.prev", slot(18.0), Icon::Left, false, t::TEXT(), "Previous pattern").clicked() {
            self.exec("pattern.select", json!({"delta": -1}));
        }
        let name = slot(170.0);
        let resp = widgets::hit(self, ui, "pattern.picker", name, Sense::click(), "Pattern selector: click to pick, F4 for a new pattern");
        widgets::lcd(&p, name, project.patterns.get(self.session.pattern).map_or("", |pat| pat.name.as_str()), 12.0, t::TEXT(), Align2::LEFT_CENTER);
        let mut pick = None;
        egui::Popup::menu(&resp).show(|ui| {
            for (i, pat) in project.patterns.iter().enumerate() {
                if ui.selectable_label(i == self.session.pattern, &pat.name).clicked() {
                    pick = Some(i);
                    ui.close();
                }
            }
        });
        if let Some(i) = pick {
            self.exec("pattern.select", json!({"pattern": i}));
        }
        if widgets::icon_button(self, ui, "pattern.next", slot(18.0), Icon::Right, false, t::TEXT(), "Next pattern").clicked() {
            self.exec("pattern.select", json!({"delta": 1}));
        }
        if widgets::icon_button(self, ui, "pattern.add", slot(24.0), Icon::Plus, false, t::TEXT(), "New pattern (F4)").clicked() {
            self.exec("pattern.add", json!({}));
        }
    }

    fn windows(&mut self, ctx: &egui::Context, ws: Rect) {
        let frame = egui::Frame::new().fill(t::WINDOW()).stroke(t::line(t::BORDER())).corner_radius(4).shadow(ctx.global_style().visuals.window_shadow);
        let split = ws.top() + (ws.height() * 0.56).round();
        let window = |title: &'static str, default: Rect| egui::Window::new(title).default_rect(default).constrain_to(ws).collapsible(false).frame(frame);
        let view = self.session.view.clone();
        let mut open = view.clone();
        if view.playlist {
            window("Playlist", Rect::from_min_max(ws.min + vec2(8.0, 8.0), pos2(ws.right() - 8.0, split)))
                .open(&mut open.playlist)
                .min_size([320.0, 160.0])
                .show(ctx, |ui| playlist::show(self, ui));
        }
        if view.channel_rack {
            window("Channel rack", Rect::from_min_size(pos2(ws.left() + 8.0, split + 8.0), vec2(rack::WIDTH, 100.0)))
                .open(&mut open.channel_rack)
                .resizable(false)
                .show(ctx, |ui| rack::show(self, ui));
        }
        if view.mixer {
            window("Mixer", Rect::from_min_max(pos2(ws.left() + rack::WIDTH + 24.0, split + 8.0), ws.max - vec2(8.0, 8.0)))
                .open(&mut open.mixer)
                .min_size([320.0, 220.0])
                .show(ctx, |ui| mixer::show(self, ui));
        }
        if view.piano_roll {
            window("Piano roll", ws.shrink2(vec2(70.0, 50.0))).open(&mut open.piano_roll).min_size([320.0, 200.0]).show(ctx, |ui| piano::show(self, ui));
        }
        self.session.view = open;
        plugin::show_windows(self, ctx, ws, frame);
    }

    fn frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.shortcuts(&ctx);
        let full = ui.max_rect();
        let (bar, mut ws) = full.split_top_bottom_at_y(full.top() + t::TOOLBAR_H);
        widgets::shade(ui.painter(), ws, t::WORKSPACE(), widgets::tint(t::WORKSPACE(), -0.12));
        if self.session.view.browser {
            let (side, rest) = ws.split_left_right_at_x(ws.left() + t::BROWSER_W);
            ws = rest;
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(side));
            browser::show(self, &mut child, side);
        }
        self.toolbar(ui, bar);
        self.windows(&ctx, ws);
    }
}

impl eframe::App for LoopcraftApp {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        let events = self.take_synthetic_input();
        raw_input.events.extend(events);
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.begin_frame(ctx);
        self.drain_control(ctx);
        self.collect_screenshots(ctx);
        if !self.synthetic.is_empty() {
            ctx.request_repaint();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame(ui);
    }
}

/// Ticks per pixel-independent helpers shared by the playlist and the piano roll.
pub(crate) fn snap(tick: f32, grid: u32) -> u32 {
    ((tick.max(0.0) / grid as f32).floor() as u32).saturating_mul(grid)
}

pub(crate) const BEAT: u32 = PPQ;
