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
    /// The host window has no system frame: draw the window buttons and handle drag and resize.
    chrome: bool,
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
            chrome: false,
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

    /// For hosts that open the window without decorations: LoopCraft draws its own title bar.
    pub fn with_custom_chrome(mut self) -> Self {
        self.chrome = true;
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
        let mut params = match dialog {
            None => json!({}),
            Some(d) => match self.picker.as_mut().and_then(|pick| pick(d)) {
                Some(path) => json!({"path": path}),
                None => return,
            },
        };
        // Clipboard commands act on the piano roll's selection (every note when nothing is selected).
        let on_selection = matches!(id, "edit.copy" | "edit.cut" | "note.duplicate");
        if on_selection && !self.piano.selected.is_empty() {
            params["indexes"] = json!(self.piano.selected);
        }
        let result = self.exec(id, params);
        match id {
            "edit.cut" => self.piano.selected.clear(),
            "edit.paste" | "note.duplicate" => {
                if let Some(indexes) = result.as_ref().and_then(|r| r["indexes"].as_array()) {
                    self.piano.selected = indexes.iter().filter_map(|i| i.as_u64()).map(|i| i as usize).collect();
                }
            }
            _ => {}
        }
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
        let wanted = self.session.view.theme;
        if !self.styled || wanted != theme::current() {
            if !self.styled {
                theme::install_fonts(ctx);
            }
            theme::set(wanted);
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

    /// The title row: brand, menus, the project name and, with custom chrome, the window buttons.
    /// Its empty space drags the window; a double-click maximises.
    fn title_bar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let p = ui.painter().clone();
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if self.chrome {
            let drag = widgets::hit(self, ui, "window.titlebar", rect, Sense::click_and_drag(), "");
            if drag.double_clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            } else if drag.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        }
        p.circle_filled(pos2(rect.left() + 16.0, rect.center().y), 5.0, t::ACCENT());
        p.circle_filled(pos2(rect.left() + 16.0, rect.center().y), 2.0, t::APP_BAR());
        p.text(pos2(rect.left() + 28.0, rect.center().y), Align2::LEFT_CENTER, "LoopCraft", t::font(12.5), t::APP_BAR_TEXT());
        let mut menu_ui = ui.new_child(
            egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(rect.left() + 100.0, rect.top() + 4.0), pos2(rect.left() + 620.0, rect.bottom() - 2.0))),
        );
        // The bar is dark in every theme: its menus keep light text.
        let bar_hover = widgets::tint(t::APP_BAR(), 0.14);
        let visuals = menu_ui.visuals_mut();
        visuals.override_text_color = Some(t::APP_BAR_TEXT());
        for w in [&mut visuals.widgets.hovered, &mut visuals.widgets.open, &mut visuals.widgets.active] {
            w.weak_bg_fill = bar_hover;
            w.bg_fill = bar_hover;
        }
        self.menus(&mut menu_ui);

        let project = &self.session.project;
        let name = match (&self.session.path, project.title.is_empty()) {
            (Some(path), _) => std::path::Path::new(path).file_name().and_then(|f| f.to_str()).unwrap_or("Untitled").to_string(),
            (None, false) => project.title.clone(),
            (None, true) => "Untitled".to_string(),
        };
        let title = format!("{name}{}", if self.session.dirty { " •" } else { "" });
        if rect.width() > 1100.0 {
            p.text(rect.center(), Align2::CENTER_CENTER, title, t::font(12.0), t::APP_BAR_TEXT().gamma_multiply(0.7));
        }

        if !self.chrome {
            return;
        }
        const W: f32 = 46.0;
        for (i, (id, hint)) in [("window.minimize", "Minimize"), ("window.maximize", "Maximize / restore"), ("window.close", "Close")].into_iter().enumerate() {
            let r = Rect::from_min_max(pos2(rect.right() - W * (3 - i) as f32, rect.top()), pos2(rect.right() - W * (2 - i) as f32, rect.bottom()));
            let resp = widgets::hit(self, ui, id, r, Sense::click(), hint);
            let close = i == 2;
            if resp.hovered() {
                p.rect_filled(r, 0.0, if close { t::RECORD() } else { bar_hover });
            }
            let stroke = egui::Stroke::new(1.2, if resp.hovered() && close { egui::Color32::WHITE } else { t::APP_BAR_TEXT() });
            let (c, s) = (r.center(), 5.0);
            match i {
                0 => {
                    p.line_segment([c + vec2(-s, 0.0), c + vec2(s, 0.0)], stroke);
                }
                1 if maximized => {
                    p.rect_stroke(Rect::from_center_size(c + vec2(-1.0, 1.0), vec2(8.0, 8.0)), 1.0, stroke, egui::StrokeKind::Middle);
                    p.line_segment([c + vec2(-2.0, -5.0), c + vec2(5.0, -5.0)], stroke);
                    p.line_segment([c + vec2(5.0, -5.0), c + vec2(5.0, 2.0)], stroke);
                }
                1 => {
                    p.rect_stroke(Rect::from_center_size(c, vec2(2.0 * s, 2.0 * s)), 1.5, stroke, egui::StrokeKind::Middle);
                }
                _ => {
                    p.line_segment([c + vec2(-s, -s), c + vec2(s, s)], stroke);
                    p.line_segment([c + vec2(-s, s), c + vec2(s, -s)], stroke);
                }
            }
            if resp.clicked() {
                ctx.send_viewport_cmd(match i {
                    0 => egui::ViewportCommand::Minimized(true),
                    1 => egui::ViewportCommand::Maximized(!maximized),
                    _ => egui::ViewportCommand::Close,
                });
            }
        }
    }

    /// With custom chrome the window has no system frame: its edges resize it.
    fn resize_edges(&mut self, ctx: &egui::Context, full: Rect) {
        use egui::viewport::ResizeDirection as D;
        const EDGE: f32 = 5.0;
        let (pos, pressed, maximized) = ctx.input(|i| (i.pointer.hover_pos(), i.pointer.primary_pressed(), i.viewport().maximized.unwrap_or(false)));
        let Some(pos) = pos.filter(|_| self.chrome && !maximized) else { return };
        let (n, s, w, e) = (pos.y < full.top() + EDGE, pos.y > full.bottom() - EDGE, pos.x < full.left() + EDGE, pos.x > full.right() - EDGE);
        let (direction, cursor) = match (n, s, w, e) {
            (true, _, true, _) => (D::NorthWest, egui::CursorIcon::ResizeNwSe),
            (true, _, _, true) => (D::NorthEast, egui::CursorIcon::ResizeNeSw),
            (_, true, true, _) => (D::SouthWest, egui::CursorIcon::ResizeNeSw),
            (_, true, _, true) => (D::SouthEast, egui::CursorIcon::ResizeNwSe),
            (true, ..) => (D::North, egui::CursorIcon::ResizeVertical),
            (_, true, ..) => (D::South, egui::CursorIcon::ResizeVertical),
            (_, _, true, _) => (D::West, egui::CursorIcon::ResizeHorizontal),
            (_, _, _, true) => (D::East, egui::CursorIcon::ResizeHorizontal),
            _ => return,
        };
        ctx.set_cursor_icon(cursor);
        if pressed {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let p = ui.painter().clone();
        p.rect_filled(rect, 0.0, t::TOOLBAR());
        p.line_segment([rect.left_bottom(), rect.right_bottom()], t::line(t::BORDER()));
        let (title, tools) = rect.split_top_bottom_at_y(rect.top() + 30.0);
        p.rect_filled(title, 0.0, t::APP_BAR());
        self.title_bar(ui, title);
        let project = self.session.project.clone();

        // One row of controls, laid out left to right; `gap` opens a group.
        let (top, height) = (tools.top() + 5.0, 30.0);
        let mut x = tools.left() + 8.0;
        let mut slot = |w: f32, gap: f32| {
            x += gap;
            let r = Rect::from_min_size(pos2(x, top), vec2(w, height));
            x += w + 4.0;
            r
        };

        let mode = slot(52.0, 0.0);
        let resp = widgets::hit(self, ui, "transport.mode", mode, Sense::click(), "Pattern / song mode (L)");
        widgets::sunken(&p, mode, 6.0, t::INSET_DARK());
        for (i, (text, on)) in [("PAT", !self.session.song_mode), ("SONG", self.session.song_mode)].into_iter().enumerate() {
            let half = Rect::from_min_size(pos2(mode.left(), mode.top() + 15.0 * i as f32), vec2(mode.width(), 15.0)).shrink(2.0);
            if on {
                p.rect_filled(half, 4.0, t::ACCENT());
            }
            p.text(half.center(), Align2::CENTER_CENTER, text, t::font(9.0), if on { egui::Color32::WHITE } else { t::TEXT_DIM() });
        }
        if resp.clicked() {
            self.exec("transport.mode", json!({}));
        }
        let playing = self.transport.playing;
        if widgets::icon_button(self, ui, "transport.play", slot(34.0, 0.0), Icon::Play, playing, t::LED(), "Play (Space)").clicked() {
            self.exec("transport.play", json!({}));
        }
        if widgets::icon_button(self, ui, "transport.stop", slot(34.0, 0.0), Icon::Stop, false, t::TEXT(), "Stop").clicked() {
            self.exec("transport.stop", json!({}));
        }
        widgets::icon_button(self, ui, "transport.record", slot(34.0, 0.0), Icon::Record, false, t::RECORD(), "Record");
        let metronome = self.session.metronome;
        if widgets::icon_button(self, ui, "options.metronome", slot(34.0, 0.0), Icon::Metronome, metronome, t::TEXT(), "Metronome (Ctrl+M)").clicked() {
            self.exec("options.metronome", json!({}));
        }

        let tempo = slot(84.0, 8.0);
        let resp = widgets::hit(self, ui, "transport.tempo", tempo, Sense::click_and_drag(), "Tempo: drag up or down");
        widgets::lcd(&p, tempo, &format!("{:.3}", project.tempo), 14.0, t::ACCENT(), Align2::RIGHT_CENTER);
        if let Some(d) = widgets::drag_amount(ui, &resp, 1.0) {
            let key = self.drag_key("tempo");
            self.exec("transport.tempo", json!({"bpm": project.tempo + d * 0.5, "drag": key}));
        }
        let (bar_ticks, tick) = (f64::from(project.bar_ticks()), self.transport.tick);
        let time = format!("{}:{:02}:{:02}", (tick / bar_ticks) as u32 + 1, ((tick % bar_ticks) / f64::from(STEP)) as u32 + 1, (tick % f64::from(STEP)) as u32);
        widgets::lcd(&p, slot(112.0, 0.0), &time, 19.0, t::TEXT(), Align2::RIGHT_CENTER);

        let v = self.session.view.clone();
        for (i, (id, glyph, open, hint)) in [
            ("view.playlist", Icon::Playlist, v.playlist, "View playlist (F5)"),
            ("view.pianoRoll", Icon::PianoRoll, v.piano_roll, "View piano roll (F7)"),
            ("view.channelRack", Icon::Rack, v.channel_rack, "View channel rack (F6)"),
            ("view.mixer", Icon::Mixer, v.mixer, "View mixer (F9)"),
            ("view.browser", Icon::Browser, v.browser, "View browser (Alt+F8)"),
        ]
        .into_iter()
        .enumerate()
        {
            if widgets::icon_button(self, ui, id, slot(34.0, if i == 0 { 8.0 } else { 0.0 }), glyph, open, t::TEXT(), hint).clicked() {
                self.exec(id, json!({}));
            }
        }

        if widgets::icon_button(self, ui, "pattern.prev", slot(20.0, 8.0), Icon::Left, false, t::TEXT(), "Previous pattern").clicked() {
            self.exec("pattern.select", json!({"delta": -1}));
        }
        let name = slot(180.0, 0.0);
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
        if widgets::icon_button(self, ui, "pattern.next", slot(20.0, 0.0), Icon::Right, false, t::TEXT(), "Next pattern").clicked() {
            self.exec("pattern.select", json!({"delta": 1}));
        }
        if widgets::icon_button(self, ui, "pattern.add", slot(28.0, 0.0), Icon::Plus, false, t::TEXT(), "New pattern (F4)").clicked() {
            self.exec("pattern.add", json!({}));
        }

        // The right end: output meter and engine read-out; the hint bar takes what is left between.
        let master = Rect::from_min_max(pos2(tools.right() - 178.0, top), pos2(tools.right() - 8.0, top + height));
        widgets::lcd(&p, master, "", 10.0, t::TEXT(), Align2::LEFT_CENTER);
        widgets::meter(
            &p,
            Rect::from_min_size(master.min + vec2(6.0, 5.0), vec2(10.0, master.height() - 10.0)),
            self.meters.first().copied().unwrap_or_default(),
        );
        let (voices, rate) = self.session.with_renderer(|r| (r.voice_count(), r.sample_rate() as u32));
        p.text(master.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, format!("{voices} voices   {rate} Hz"), t::font(10.0), t::TEXT_DIM());
        let hint = Rect::from_min_max(pos2(x + 8.0, top), pos2(master.left() - 8.0, top + height));
        if hint.width() > 60.0 {
            let (text, color) = if self.status.is_empty() { (self.hint_shown.as_str(), t::TEXT_DIM()) } else { (self.status.as_str(), t::RECORD()) };
            widgets::lcd(&p, hint, text, 11.0, color, Align2::LEFT_CENTER);
        }
    }

    fn windows(&mut self, ctx: &egui::Context, ws: Rect) {
        let frame = egui::Frame::new().fill(t::WINDOW()).stroke(t::line(t::BORDER())).corner_radius(10).shadow(ctx.global_style().visuals.window_shadow);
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
        ui.painter().rect_filled(ws, 0.0, t::WORKSPACE());
        if self.session.view.browser {
            let (side, rest) = ws.split_left_right_at_x(ws.left() + t::BROWSER_W);
            ws = rest;
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(side));
            browser::show(self, &mut child, side);
        }
        self.toolbar(ui, bar);
        self.windows(&ctx, ws);
        self.resize_edges(&ctx, full);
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
