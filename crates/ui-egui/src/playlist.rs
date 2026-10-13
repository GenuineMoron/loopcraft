//! The playlist: the tool strip, the pattern picker, track headers, the bar ruler and the
//! arrangement grid. The strip picks what the pointer does (draw, paint, delete, mute, slice,
//! select); with the draw tool, click an empty cell to place the selected pattern, drag a clip to
//! move it, drag its right edge to resize it. Right-click deletes a clip; its menu button (or
//! Alt+right-click) opens the clip menu. Selected clips move, duplicate and go together.

use egui::{Align2, Color32, Key, Modifiers, PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use loopcraft_project::{ClipSource, Project};
use serde_json::{Value, json};

use crate::theme::{self as t, font, line};
use crate::{LoopcraftApp, rack, snap, widgets};

const PICK_W: f32 = 124.0;
const HEAD_W: f32 = 112.0;
const RULER_H: f32 = 18.0;
const TRACK_H: f32 = 36.0;
const EDGE: f32 = 6.0;
const TOOLS_H: f32 = 26.0;
/// Side of the menu button on a clip's title bar.
const MENU: f32 = 10.0;
/// Side of the fade handles at the top corners of an audio clip, and the gains its menu offers (dB).
const HANDLE: f32 = 7.0;
const CLIP_GAINS: [f32; 6] = [-12.0, -6.0, -3.0, 0.0, 3.0, 6.0];
/// The most clips the paint tool lays down in one frame, however far the pointer jumped.
const PAINT_BURST: usize = 64;

/// What the pointer does on the grid.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Tool {
    #[default]
    Draw,
    Paint,
    Delete,
    Mute,
    Slice,
    Select,
}

/// Each tool with its automation name and hint.
const TOOLS: [(Tool, &str, &str); 6] = [
    (Tool::Draw, "draw", "Draw: click to place the selected pattern, drag a clip to move it or its right edge to resize"),
    (Tool::Paint, "paint", "Paint: drag to lay copies of the selected pattern end to end along a track"),
    (Tool::Delete, "delete", "Delete: click or drag over clips to remove them"),
    (Tool::Mute, "mute", "Mute: click a clip to mute or unmute it"),
    (Tool::Slice, "slice", "Slice: click a clip to cut it in two at the grid"),
    (Tool::Select, "select", "Select: drag a box around clips, click one to pick it, drag the selection to move it"),
];

#[derive(Clone, Copy)]
enum Drag {
    /// Moving: the pointer's distance in ticks from the clip start.
    Move {
        clip: usize,
        grab: f32,
    },
    Resize {
        clip: usize,
    },
    /// Dragging a point of an automation clip.
    Point {
        clip: usize,
        automation: usize,
        index: usize,
    },
    /// Rubber-band selection from this corner.
    Band {
        origin: Pos2,
    },
    /// Clips `step` ticks apart from the tick `origin`, laid wherever the pointer goes; `last` is
    /// the track and step it was on.
    Paint {
        origin: u32,
        step: u32,
        last: (usize, i64),
    },
}

pub(crate) struct View {
    pub px_per_tick: f32,
    /// Left edge of the grid in ticks, top edge in pixels.
    pub scroll: f32,
    pub scroll_y: f32,
    drag: Option<Drag>,
    /// The automation clip a click on the grid places, instead of the selected pattern.
    pub source: Option<usize>,
    /// Selected clip indexes, valid while the project has `clip_count` clips.
    pub selected: Vec<usize>,
    /// The pointer was over the playlist last frame: its keys win over the app's shortcuts.
    pub hovered: bool,
    clip_count: usize,
    pub tool: Tool,
    /// The tick a Ctrl+drag on the ruler began at: the other end of the loop region being set.
    loop_from: Option<u32>,
    /// The clip the open clip menu is for, and the song position it was opened at.
    menu: Option<(usize, u32)>,
}

impl Default for View {
    fn default() -> Self {
        View {
            px_per_tick: 0.165,
            scroll: 0.0,
            scroll_y: 0.0,
            drag: None,
            source: None,
            selected: Vec::new(),
            hovered: false,
            clip_count: 0,
            tool: Tool::default(),
            loop_from: None,
            menu: None,
        }
    }
}

/// Original line-art glyphs for the strip, drawn from primitives in the manner of
/// `widgets::icon`: a tool, or (`None`) the follow-the-playhead toggle.
fn strip_glyph(p: &egui::Painter, tool: Option<Tool>, rect: Rect, color: Color32) {
    let (c, s) = (rect.center(), rect.width().min(rect.height()) * 0.5);
    let at = |x: f32, y: f32| pos2(c.x + x * s, c.y + y * s);
    let stroke = Stroke::new(1.5, color);
    let seg = |a: Pos2, b: Pos2| {
        p.line_segment([a, b], stroke);
    };
    match tool {
        // A pencil, point down.
        Some(Tool::Draw) => {
            p.add(Shape::closed_line(vec![at(0.35, -0.85), at(0.85, -0.35), at(-0.3, 0.6), at(-0.85, 0.85), at(-0.6, 0.3)], stroke));
            seg(at(0.05, -0.55), at(0.55, -0.05));
        }
        Some(Tool::Paint) => {
            widgets::brush(p, rect, color);
        }
        Some(Tool::Delete) => {
            seg(at(-0.6, -0.6), at(0.6, 0.6));
            seg(at(-0.6, 0.6), at(0.6, -0.6));
        }
        // A loudspeaker, crossed out.
        Some(Tool::Mute) => {
            p.add(Shape::closed_line(vec![at(-0.9, -0.25), at(-0.5, -0.25), at(-0.05, -0.7), at(-0.05, 0.7), at(-0.5, 0.25), at(-0.9, 0.25)], stroke));
            seg(at(0.3, -0.3), at(0.9, 0.3));
            seg(at(0.3, 0.3), at(0.9, -0.3));
        }
        // A clip cut in two by a blade.
        Some(Tool::Slice) => {
            for (x0, x1) in [(-0.9, -0.3), (0.3, 0.9)] {
                p.rect_filled(Rect::from_min_max(at(x0, -0.3), at(x1, 0.3)), 1.0, color);
            }
            seg(at(0.0, -0.85), at(0.0, 0.85));
        }
        // The corners of a selection box.
        Some(Tool::Select) => {
            for (x, y) in [(-0.8, -0.65), (0.8, -0.65), (0.8, 0.65), (-0.8, 0.65)] {
                seg(at(x, y), at(x * 0.35, y));
                seg(at(x, y), at(x, y * 0.25));
            }
        }
        // A playhead with an arrow running after it.
        None => {
            p.add(Shape::convex_polygon(vec![at(-0.95, -0.85), at(-0.25, -0.85), at(-0.6, -0.3)], color, Stroke::NONE));
            seg(at(-0.6, -0.3), at(-0.6, 0.85));
            seg(at(-0.1, 0.3), at(0.9, 0.3));
            seg(at(0.5, -0.1), at(0.9, 0.3));
            seg(at(0.5, 0.7), at(0.9, 0.3));
        }
    }
}

/// A key in the tool strip with its glyph, lit while `active`. Returns whether it was clicked.
fn strip_button(app: &mut LoopcraftApp, ui: &Ui, p: &egui::Painter, id: &str, rect: Rect, active: bool, hint: &str, glyph: Option<Tool>) -> bool {
    let resp = widgets::hit(app, ui, id, rect, Sense::click(), hint);
    widgets::button_face(p, rect, &resp, t::BUTTON(), active);
    strip_glyph(p, glyph, Rect::from_center_size(rect.center(), egui::Vec2::splat(12.0)), if active { t::TEXT_DARK() } else { t::TEXT() });
    resp.clicked()
}

impl LoopcraftApp {
    /// Runs a command that leaves the clips in place or adds some, keeping the selection: on the
    /// clips the command reports having made, else where it was.
    fn clip_command(&mut self, command: &str, params: Value) -> Option<Value> {
        let result = self.exec(command, params)?;
        // New clips go to the end of the list, so the selected indexes still hold.
        self.playlist.clip_count = self.playlist.clip_count.max(self.session.project.clips.len());
        if let Some(made) = result["clips"].as_array() {
            self.playlist.selected = made.iter().filter_map(Value::as_u64).map(|i| i as usize).collect();
        }
        Some(result)
    }

    /// Places the picker's choice (the selected pattern, or an automation clip) on a track.
    fn place_clip(&mut self, track: usize, start: u32, drag: Option<&str>) -> Option<usize> {
        let mut params = json!({"track": track, "start": start});
        if let Some(automation) = self.playlist.source {
            params["automation"] = json!(automation);
        }
        if let Some(key) = drag {
            params["drag"] = json!(key);
        }
        self.clip_command("playlist.addClip", params)?["clip"].as_u64().map(|i| i as usize)
    }
}

fn clip_name(project: &Project, source: &ClipSource) -> (String, [u8; 3]) {
    match source {
        ClipSource::Pattern { index } => project.patterns.get(*index).map_or(("?".into(), [90, 90, 90]), |p| (p.name.clone(), p.color)),
        ClipSource::Audio { channel } => project.channels.iter().find(|c| c.id == *channel).map_or(("?".into(), [90, 90, 90]), |c| (c.name.clone(), c.color)),
        ClipSource::Automation { index } => project.automation.get(*index).map_or(("?".into(), [90, 90, 90]), |a| (a.name.clone(), a.color)),
    }
}

pub fn show(app: &mut LoopcraftApp, ui: &mut Ui) {
    let project = app.session.project.clone();
    let full = ui.available_rect_before_wrap();
    ui.allocate_rect(full, Sense::hover());
    let p = ui.painter().with_clip_rect(full);
    p.rect_filled(full, 0.0, t::WINDOW());
    // The selection names clips by index: it holds only while no clip left or changed place.
    let view = &mut app.playlist;
    if view.clip_count != project.clips.len() {
        view.selected.clear();
        view.menu = None;
        view.clip_count = project.clips.len();
    }
    // Patterns ▸ Select in playlist: the engine names the clips, the selection is kept here.
    if let Some(clips) = app.session.view.composer.select.take() {
        app.playlist.selected = clips;
    }

    // Tool strip: the tools, then the follow toggle.
    let strip = Rect::from_min_max(full.min, pos2(full.right(), full.top() + TOOLS_H));
    let rect = Rect::from_min_max(strip.left_bottom(), full.max);
    p.line_segment([strip.left_bottom(), strip.right_bottom()], line(t::BORDER()));
    let key_at = |slot: f32| Rect::from_min_size(pos2(strip.left() + 6.0 + 26.0 * slot, strip.top() + 3.0), vec2(24.0, TOOLS_H - 6.0));
    for (slot, (tool, name, hint)) in TOOLS.into_iter().enumerate() {
        let active = app.playlist.tool == tool;
        if strip_button(app, ui, &p, &format!("playlist.tool.{name}"), key_at(slot as f32), active, hint, Some(tool)) {
            app.playlist.tool = tool;
        }
    }
    let follow = app.session.record.auto_scroll;
    if strip_button(app, ui, &p, "playlist.follow", key_at(TOOLS.len() as f32 + 0.4), follow, "Follow the playhead: scroll along while the song plays", None) {
        app.exec("options.autoScroll", json!({}));
    }
    let tool = app.playlist.tool;
    let (ctrl, shift, alt) = ui.input(|i| (i.modifiers.command, i.modifiers.shift, i.modifiers.alt));

    // Pattern picker.
    let picker = Rect::from_min_size(rect.min, vec2(PICK_W, rect.height()));
    p.rect_filled(picker, 0.0, t::INSET());
    for (i, pat) in project.patterns.iter().enumerate() {
        let row = Rect::from_min_size(picker.min + vec2(4.0, 4.0 + 21.0 * i as f32), vec2(PICK_W - 8.0, 19.0));
        if row.bottom() > picker.bottom() {
            break;
        }
        let resp = widgets::hit(app, ui, &format!("playlist.pattern{i}"), row, Sense::click(), "Pattern: click to select it, then click the grid to place it");
        let selected = app.session.pattern == i && app.playlist.source.is_none();
        p.rect_filled(
            row,
            2.0,
            if selected {
                t::WINDOW_TITLE()
            } else if resp.hovered() {
                t::WINDOW()
            } else {
                t::INSET()
            },
        );
        p.rect_filled(Rect::from_min_size(row.min, vec2(4.0, row.height())), 1.0, t::rgb_of(pat.color));
        widgets::label(&p, row.shrink2(vec2(9.0, 0.0)), &pat.name, 11.0, if selected { t::TEXT() } else { t::TEXT_DIM() });
        if resp.clicked() {
            app.playlist.source = None;
            app.exec("pattern.select", json!({"pattern": i}));
        }
    }
    // Automation clips follow the patterns in the picker.
    app.playlist.source = app.playlist.source.filter(|i| *i < project.automation.len());
    for (i, auto) in project.automation.iter().enumerate() {
        let row = Rect::from_min_size(picker.min + vec2(4.0, 12.0 + 21.0 * (project.patterns.len() + i) as f32), vec2(PICK_W - 8.0, 19.0));
        if row.bottom() > picker.bottom() {
            break;
        }
        let resp = widgets::hit(
            app,
            ui,
            &format!("playlist.automation{i}"),
            row,
            Sense::click(),
            "Automation clip: click to select it, then click the grid to place it; right-click to delete",
        );
        let selected = app.playlist.source == Some(i);
        p.rect_filled(
            row,
            2.0,
            if selected {
                t::WINDOW_TITLE()
            } else if resp.hovered() {
                t::WINDOW()
            } else {
                t::INSET()
            },
        );
        let mark = Rect::from_min_size(row.min, vec2(4.0, row.height()));
        p.rect_filled(mark, 1.0, t::rgb_of(auto.color));
        p.line_segment([mark.right_bottom() + vec2(4.0, -5.0), mark.right_top() + vec2(12.0, 5.0)], Stroke::new(1.3, t::rgb_of(auto.color)));
        widgets::label(&p, Rect::from_min_max(row.min + vec2(22.0, 0.0), row.max), &auto.name, 11.0, if selected { t::TEXT() } else { t::TEXT_DIM() });
        if resp.clicked() {
            app.playlist.source = Some(i);
        }
        if resp.secondary_clicked() {
            app.exec("automation.remove", json!({"automation": i}));
        }
    }

    let ruler = Rect::from_min_max(pos2(picker.right() + HEAD_W, rect.top()), pos2(rect.right(), rect.top() + RULER_H));
    let grid = Rect::from_min_max(ruler.left_bottom(), rect.max);
    let heads = Rect::from_min_max(pos2(picker.right(), grid.top()), grid.left_bottom());
    let bar = project.bar_ticks();
    if app.session.record.auto_scroll && app.session.song_mode && app.transport.playing {
        crate::follow(&mut app.playlist.scroll, app.transport.tick as f32, grid.width() / app.playlist.px_per_tick, bar);
    }
    let (ppt, scroll, scroll_y) = (app.playlist.px_per_tick, app.playlist.scroll, app.playlist.scroll_y);
    let x_of = |tick: f32| grid.left() + (tick - scroll) * ppt;
    let tick_of = |x: f32| scroll + (x - grid.left()) / ppt;
    let y_of = |track: usize| grid.top() + track as f32 * TRACK_H - scroll_y;
    let track_of = |y: f32| (((y - grid.top() + scroll_y) / TRACK_H).max(0.0) as usize).min(project.tracks.len().saturating_sub(1));
    let snap_to = app.snap_grid(project.beat_ticks(), bar);
    // The grid line nearest a pointer position.
    let nearest = |x: f32| snap(tick_of(x) + snap_to as f32 / 2.0, snap_to);

    // Grid.
    let g = p.with_clip_rect(grid);
    g.rect_filled(grid, 0.0, t::GRID());
    let first_bar = (scroll / bar as f32).floor().max(0.0) as u32;
    let bars_visible = (grid.width() / (bar as f32 * ppt)).ceil() as u32 + 1;
    let r = p.with_clip_rect(ruler);
    r.rect_filled(ruler, 0.0, t::RULER());
    // Thin the bar numbers out when zoomed far out.
    let label_every = ((36.0 / (bar as f32 * ppt)).ceil() as u32).max(1);
    for b in first_bar..first_bar + bars_visible {
        let x = x_of((b * bar) as f32);
        if b / 4 % 2 == 1 {
            g.rect_filled(Rect::from_min_max(pos2(x, grid.top()), pos2(x_of(((b + 1) * bar) as f32), grid.bottom())), 0.0, t::GRID_ALT());
        }
        if bar as f32 * ppt > 28.0 {
            for beat in 1..project.beats_per_bar {
                let bx = x_of((b * bar + beat * project.beat_ticks()) as f32);
                g.line_segment([pos2(bx, grid.top()), pos2(bx, grid.bottom())], line(t::GRID_LINE()));
            }
        }
        g.line_segment([pos2(x, grid.top()), pos2(x, grid.bottom())], line(t::GRID_BAR()));
        if b % label_every == 0 {
            r.text(pos2(x + 3.0, ruler.center().y), Align2::LEFT_CENTER, (b + 1).to_string(), font(10.0), if b % 4 == 0 { t::TEXT() } else { t::TEXT_DIM() });
        }
    }
    // The loop region: a band over the ruler and, fainter, down the grid.
    if let Some((from, to)) = app.session.loop_range {
        let (x0, x1) = (x_of(from as f32), x_of(to as f32));
        r.rect_filled(Rect::from_min_max(pos2(x0, ruler.top()), pos2(x1, ruler.bottom())), 0.0, t::ACCENT().gamma_multiply(0.35));
        g.rect_filled(Rect::from_min_max(pos2(x0, grid.top()), pos2(x1, grid.bottom())), 0.0, t::ACCENT().gamma_multiply(0.07));
        for x in [x0, x1] {
            p.with_clip_rect(ruler.union(grid)).line_segment([pos2(x, ruler.top()), pos2(x, grid.bottom())], line(t::ACCENT().gamma_multiply(0.7)));
        }
    }

    // Track headers and row separators.
    let h = p.with_clip_rect(heads);
    for (i, track) in project.tracks.iter().enumerate() {
        let y = y_of(i);
        if y > grid.bottom() {
            break;
        }
        if y + TRACK_H < grid.top() {
            continue;
        }
        let head = Rect::from_min_size(pos2(heads.left(), y), vec2(HEAD_W, TRACK_H));
        widgets::shade(&h, head.shrink2(vec2(0.0, 0.5)), widgets::tint(t::TRACK_HEADER(), 0.1), widgets::tint(t::TRACK_HEADER(), -0.1));
        h.line_segment([head.left_top() + vec2(0.0, 1.0), head.right_top() + vec2(0.0, 1.0)], line(egui::Color32::from_white_alpha(34)));
        h.line_segment([head.left_bottom(), head.right_bottom()], line(t::BORDER()));
        h.rect_filled(Rect::from_min_size(head.min, vec2(4.0, TRACK_H)), 0.0, t::rgb_of(track.color));
        let name = if track.name.is_empty() { format!("Track {}", i + 1) } else { track.name.clone() };
        widgets::label(
            &h,
            Rect::from_min_max(head.min + vec2(9.0, 2.0), pos2(head.right() - if track.locked { 20.0 } else { 6.0 }, head.top() + 18.0)),
            &name,
            11.0,
            if track.muted { t::TEXT_DIM() } else { t::TEXT() },
        );
        let name_rect = Rect::from_min_max(head.min, pos2(head.right() - 22.0, head.bottom())).intersect(heads);
        if name_rect.is_positive() {
            let resp = widgets::hit(
                app,
                ui,
                &format!("playlist.track{i}.name"),
                name_rect,
                Sense::click(),
                "Track: double-click to rename, right-click to solo (again brings the others back)",
            );
            if resp.double_clicked() {
                app.ask("Rename track", &name, "playlist.track", json!({"track": i}));
            }
            if resp.secondary_clicked() {
                app.exec("playlist.soloTrack", json!({"track": i}));
            }
        }
        // A track locked to its content wears a padlock; a click takes it off.
        let lock = Rect::from_center_size(pos2(head.right() - 10.0, head.top() + 10.0), vec2(11.0, 11.0));
        if track.locked && heads.contains(lock.center()) {
            let hint = "Locked to its content: it takes only clips of what it already holds. Click to unlock";
            let resp = widgets::hit(app, ui, &format!("playlist.track{i}.lock"), lock, Sense::click(), hint);
            widgets::padlock(&h, lock, widgets::mix(t::ACCENT(), t::TEXT(), widgets::hover(&h, &resp)));
            if resp.clicked() {
                app.exec("playlist.track", json!({"track": i, "locked": false}));
            }
        }
        let led = Rect::from_center_size(pos2(head.right() - 10.0, head.bottom() - 10.0), vec2(11.0, 11.0));
        if heads.contains(led.center()) && widgets::led(app, ui, &format!("playlist.track{i}.mute"), led, !track.muted, "Mute / unmute this track").clicked() {
            app.exec("playlist.track", json!({"track": i, "muted": !track.muted}));
        }
        g.line_segment([pos2(grid.left(), y + TRACK_H), pos2(grid.right(), y + TRACK_H)], line(t::GRID_LINE()));
    }

    // Clips.
    let clip_rect = |c: &loopcraft_project::Clip| {
        Rect::from_min_max(pos2(x_of(c.start as f32), y_of(c.track) + 1.0), pos2(x_of(c.end() as f32) - 1.0, y_of(c.track) + TRACK_H - 1.0))
    };
    // Where an automation point sits inside its clip, and the value a height stands for.
    let point_pos = |c: &loopcraft_project::Clip, cr: Rect, pt: &loopcraft_project::AutoPoint| {
        pos2(x_of(c.start as f32 + pt.tick as f32 - c.offset as f32), cr.bottom() - 3.0 - (cr.height() - 16.0) * pt.value)
    };
    let value_at = |cr: Rect, y: f32| ((cr.bottom() - 3.0 - y) / (cr.height() - 16.0)).clamp(0.0, 1.0);
    // The menu buttons on the clips' title bars; they take the pointer after the grid, so on top of it.
    let mut menu_buttons: Vec<(usize, Rect)> = Vec::new();
    // The fade handles of the audio clips, likewise: clip, whether it is the fade out, and where.
    let mut fade_handles: Vec<(usize, bool, Rect)> = Vec::new();
    for (i, clip) in project.clips.iter().enumerate() {
        let cr = clip_rect(clip);
        if !cr.intersects(grid) {
            continue;
        }
        app.register(&format!("playlist.clip{i}"), cr.intersect(grid));
        let (mut name, rgb) = clip_name(&project, &clip.source);
        if clip.audio.gain != 0.0 {
            name = format!("{name}  {:+} dB", clip.audio.gain);
        }
        let color = t::rgb_of(rgb);
        let muted = clip.muted || project.tracks.get(clip.track).is_some_and(|tr| tr.muted);
        let body = if muted { color.gamma_multiply(0.3) } else { color.gamma_multiply(0.55) };
        g.rect_filled(cr, 3.0, body);
        g.rect_filled(cr.translate(vec2(0.0, 1.5)), 3.0, egui::Color32::from_black_alpha(70));
        g.rect_filled(cr, 3.0, body);
        widgets::shade(&g, cr.shrink(1.0), widgets::tint(body, 0.1), widgets::tint(body, -0.18));
        g.rect_filled(
            Rect::from_min_size(cr.min, vec2(cr.width(), 10.0)),
            egui::CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 },
            if muted { color.gamma_multiply(0.5) } else { color },
        );
        g.line_segment([cr.left_top() + vec2(2.0, 1.5), cr.right_top() + vec2(-2.0, 1.5)], line(egui::Color32::from_white_alpha(if muted { 24 } else { 80 })));
        g.rect_stroke(cr, 3.0, line(t::BORDER()), StrokeKind::Inside);
        if app.playlist.selected.contains(&i) {
            g.rect_stroke(cr, 3.0, Stroke::new(2.0, t::TEXT()), StrokeKind::Inside);
        }
        if clip.group != 0 {
            // A bracket along the foot: this clip moves with its group.
            let (left, right) = (cr.left_bottom() + vec2(3.5, -3.5), cr.right_bottom() + vec2(-3.5, -3.5));
            let bracket = vec![left - vec2(0.0, 5.0), left, right, right - vec2(0.0, 5.0)];
            g.with_clip_rect(cr.intersect(grid)).add(Shape::line(bracket, Stroke::new(1.5, t::ACCENT())));
        }
        g.with_clip_rect(cr.intersect(grid)).text(cr.min + vec2(4.0, 5.0), Align2::LEFT_CENTER, name, font(9.0), t::TEXT_DARK());
        let button = Rect::from_min_size(pos2(cr.right() - EDGE - MENU, cr.top()), egui::Vec2::splat(MENU));
        if cr.width() > 44.0 && grid.contains_rect(button) {
            let tip = button.center() + vec2(0.0, 2.5);
            g.add(Shape::convex_polygon(vec![tip - vec2(3.0, 4.0), tip + vec2(3.0, -4.0), tip], t::TEXT_DARK(), Stroke::NONE));
            menu_buttons.push((i, button));
        }
        if let ClipSource::Pattern { index } = clip.source
            && let Some(pat) = project.patterns.get(index)
        {
            let len = project.pattern_len(index);
            let notes: Vec<_> = pat.notes.values().flatten().cloned().collect();
            let inner = Rect::from_min_size(pos2(cr.left() - clip.offset as f32 * ppt, cr.top() + 12.0), vec2(len as f32 * ppt, cr.height() - 14.0));
            rack::mini_notes(&g.with_clip_rect(cr.intersect(grid)), inner, &notes, len, t::TEXT().gamma_multiply(0.85));
        }
        if let ClipSource::Audio { channel } = clip.source
            && let Some(buf) = project.channels.iter().find(|c| c.id == channel).and_then(|c| app.session.sample(&c.plugin.sample))
        {
            // The sample at its real length in song time, shifted by the clip's trim.
            let ticks = buf.frames() as f32 / buf.sample_rate.max(1) as f32 * project.tempo * loopcraft_project::PPQ as f32 / 60.0;
            let inner = Rect::from_min_size(pos2(cr.left() - clip.offset as f32 * ppt, cr.top() + 11.0), vec2((ticks * ppt).max(1.0), cr.height() - 13.0));
            let c = g.with_clip_rect(cr.intersect(grid));
            crate::plugin::waveform_from(&c, inner, buf.channels.first().map_or(&[][..], Vec::as_slice), clip.audio.reversed);
            // The fades: what each takes away is shaded, under the ramp the level follows, with a
            // handle where the ramp reaches full level.
            let top = cr.top() + 11.0;
            for (out, corner, reach) in [(false, cr.left(), clip.audio.fade_in as f32 * ppt), (true, cr.right(), -(clip.audio.fade_out as f32) * ppt)] {
                let full = pos2(corner + reach, top);
                if reach != 0.0 {
                    c.add(Shape::convex_polygon(vec![pos2(corner, top), full, pos2(corner, cr.bottom())], Color32::from_black_alpha(96), Stroke::NONE));
                    c.line_segment([pos2(corner, cr.bottom()), full], Stroke::new(1.2, t::TEXT()));
                }
                let handle = Rect::from_center_size(full + vec2(0.0, HANDLE / 2.0), egui::Vec2::splat(HANDLE))
                    .translate(vec2(if out { -HANDLE } else { HANDLE } / 2.0, 0.0));
                if cr.width() > 44.0 && grid.contains_rect(handle) {
                    c.rect_filled(handle, 1.0, t::BORDER());
                    c.rect_filled(handle.shrink(1.0), 1.0, t::TEXT());
                    fade_handles.push((i, out, handle));
                }
            }
        }
        if let ClipSource::Automation { index } = clip.source
            && let Some(auto) = project.automation.get(index)
        {
            // The curve, held flat beyond its first and last points, with a handle on each point.
            let c = g.with_clip_rect(cr.intersect(grid));
            let handles: Vec<Pos2> = auto.points.iter().map(|pt| point_pos(clip, cr, pt)).collect();
            let mut curve = handles.clone();
            if let (Some(first), Some(last)) = (handles.first(), handles.last()) {
                curve.insert(0, pos2(cr.left(), first.y));
                curve.push(pos2(cr.right(), last.y));
            }
            c.add(Shape::line(curve, Stroke::new(1.5, t::TEXT())));
            for h in handles {
                c.circle_filled(h, 3.5, t::BORDER());
                c.circle_filled(h, 2.5, t::TEXT());
            }
        }
    }

    // Playhead (the playlist follows song mode only).
    if app.session.song_mode {
        let x = x_of(app.transport.tick as f32);
        if x >= grid.left() && x <= grid.right() {
            p.line_segment([pos2(x, ruler.top()), pos2(x, grid.bottom())], Stroke::new(1.0, t::PLAYHEAD()));
            p.add(Shape::convex_polygon(vec![pos2(x - 5.0, ruler.top()), pos2(x + 5.0, ruler.top()), pos2(x, ruler.top() + 7.0)], t::PLAYHEAD(), Stroke::NONE));
        }
    }

    // Ruler: click or drag to move the song position.
    let resp = widgets::hit(
        app,
        ui,
        "playlist.ruler",
        ruler,
        Sense::click_and_drag(),
        "Song position: click or drag. Ctrl+drag sets the loop region, Ctrl+click clears it. Right-click adds a time marker",
    );
    if ctrl && resp.drag_started_by(PointerButton::Primary) {
        app.playlist.loop_from = ui.input(|i| i.pointer.press_origin()).map(|origin| nearest(origin.x));
    }
    if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.dragged()) {
        match app.playlist.loop_from {
            Some(from) => {
                let to = nearest(pos.x);
                if to != from {
                    app.exec("transport.loop", json!({"start": from.min(to), "end": from.max(to)}));
                }
            }
            None if ctrl => {
                if resp.clicked() {
                    app.exec("transport.clearLoop", json!({}));
                }
            }
            None => {
                app.exec("transport.seek", json!({"tick": snap(tick_of(pos.x), snap_to)}));
            }
        }
    }
    if resp.drag_stopped() {
        app.playlist.loop_from = None;
    }
    if resp.secondary_clicked()
        && let Some(pos) = resp.interact_pointer_pos()
    {
        app.exec("marker.add", json!({"tick": snap(tick_of(pos.x), snap_to)}));
    }
    // Time markers: flags on the ruler. Click to jump there, double-click to rename, right-click to delete.
    for (i, marker) in project.markers.iter().enumerate() {
        let x = x_of(marker.tick as f32);
        if x < ruler.left() - 2.0 || x > ruler.right() {
            continue;
        }
        let width = p.layout_no_wrap(marker.name.clone(), font(9.5), t::TEXT_DARK()).size().x + 10.0;
        let flag = Rect::from_min_size(pos2(x, ruler.top() + 1.0), vec2(width, ruler.height() - 3.0)).intersect(ruler);
        let resp = widgets::hit(
            app,
            ui,
            &format!("playlist.marker{i}"),
            flag,
            Sense::click(),
            "Time marker: click to jump, double-click to rename, right-click to delete",
        );
        let lit = widgets::hover(&p, &resp);
        p.rect_filled(flag, 2.0, widgets::tint(t::ACCENT(), 0.25 * lit));
        p.line_segment([pos2(x, ruler.top()), pos2(x, grid.bottom())], Stroke::new(1.0, t::ACCENT().gamma_multiply(0.45)));
        p.with_clip_rect(flag).text(flag.left_center() + vec2(5.0, 0.0), Align2::LEFT_CENTER, &marker.name, font(9.5), t::TEXT_DARK());
        if resp.double_clicked() {
            app.ask("Rename marker", &marker.name, "marker.set", json!({"marker": i}));
        } else if resp.clicked() {
            app.exec("transport.seek", json!({"tick": marker.tick}));
        }
        if resp.secondary_clicked() {
            app.exec("marker.remove", json!({"marker": i}));
        }
    }

    // Grid: what the pointer does depends on the tool; Ctrl+drag on empty space always selects.
    let hint = TOOLS.iter().find(|(t, ..)| *t == tool).map_or("", |(.., hint)| hint);
    let resp = widgets::hit(
        app,
        ui,
        "playlist.grid",
        grid,
        Sense::click_and_drag(),
        &format!(
            "{hint}. Right-click deletes a clip, Alt+right-click opens its menu. Shift+click adds to the selection, Shift+drag copies, Ctrl+click slices, Ctrl+drag on empty space selects"
        ),
    );
    let clip_at = |pos: Pos2| project.clips.iter().enumerate().rev().find(|(_, c)| clip_rect(c).contains(pos)).map(|(i, c)| (i, clip_rect(c), c));
    // Picking a clip picks the group it is in.
    let with_group = |clips: Vec<usize>| loopcraft_engine::workspace::grouped(&project, clips);
    // The automation point under a position: (clip, automation clip, point).
    let point_at = |pos: Pos2| {
        let (i, cr, c) = clip_at(pos)?;
        let ClipSource::Automation { index } = c.source else { return None };
        let near = project.automation.get(index)?.points.iter().position(|pt| point_pos(c, cr, pt).distance(pos) < 7.0)?;
        Some((i, index, near))
    };
    // A click that closes the menu does nothing else.
    let menu_open = resp.context_menu_opened();
    let key = app.drag_key("clip");
    let pressed_at = ui.input(|i| i.pointer.press_origin()).filter(|_| !menu_open && resp.drag_started_by(PointerButton::Primary));
    if let Some(origin) = pressed_at {
        let point = point_at(origin).filter(|_| tool == Tool::Draw && !ctrl);
        app.playlist.drag = match (tool, clip_at(origin)) {
            _ if point.is_some() => point.map(|(clip, automation, index)| Drag::Point { clip, automation, index }),
            (Tool::Paint, _) if !ctrl => {
                // The whole run is one undo step.
                app.playlist.selected.clear();
                let (track, start) = (track_of(origin.y), snap(tick_of(origin.x), snap_to));
                let laid = app.place_clip(track, start, Some(&key));
                let step = laid.and_then(|clip| app.session.project.clips.get(clip)).map(|c| c.len.max(1));
                step.map(|step| Drag::Paint { origin: start, step, last: (track, 0) })
            }
            // The pencil on empty space places a clip and keeps hold of it.
            (Tool::Draw, None) if !ctrl => {
                app.playlist.selected.clear();
                let clip = app.place_clip(track_of(origin.y), snap(tick_of(origin.x), snap_to), Some(&key));
                clip.map(|clip| Drag::Move { clip, grab: tick_of(origin.x) - snap(tick_of(origin.x), snap_to) as f32 })
            }
            (Tool::Draw | Tool::Select, Some((i, cr, c))) => {
                let grab = tick_of(origin.x) - c.start as f32;
                if !shift && !app.playlist.selected.contains(&i) {
                    app.playlist.selected = with_group(vec![i]);
                }
                Some(if origin.x > cr.right() - EDGE {
                    Drag::Resize { clip: i }
                } else if shift {
                    // Shift-drag leaves the clip where it is and carries off a copy.
                    let copy = app.clip_command("playlist.duplicateClip", json!({"clip": i})).and_then(|v| v["clip"].as_u64()).map_or(i, |n| n as usize);
                    app.exec("playlist.setClip", json!({"clip": copy, "start": c.start}));
                    app.playlist.selected = vec![copy];
                    Drag::Move { clip: copy, grab }
                } else {
                    Drag::Move { clip: i, grab }
                })
            }
            (Tool::Select, None) => Some(Drag::Band { origin }),
            (_, None) if ctrl => Some(Drag::Band { origin }),
            _ => None,
        };
    }
    if let (Some(drag), Some(pos)) = (app.playlist.drag, resp.interact_pointer_pos().filter(|_| resp.dragged())) {
        match drag {
            Drag::Point { clip, automation, index } => {
                if let Some(c) = project.clips.get(clip) {
                    let tick = (tick_of(pos.x) - c.start as f32 + c.offset as f32).max(0.0);
                    app.exec(
                        "automation.point",
                        json!({"automation": automation, "index": index, "tick": tick, "value": value_at(clip_rect(c), pos.y), "drag": key}),
                    );
                }
            }
            Drag::Move { clip, grab } => {
                let (start, track) = (nearest(pos.x - grab * ppt), track_of(pos.y));
                let group = &app.playlist.selected;
                match project.clips.get(clip) {
                    // A selected clip drags the whole selection by the same amount.
                    Some(c) if group.len() > 1 && group.contains(&clip) => {
                        let (dstart, dtrack) = (i64::from(start) - i64::from(c.start), track as i64 - c.track as i64);
                        if dstart != 0 || dtrack != 0 {
                            let params = json!({"clips": group, "dstart": dstart, "dtrack": dtrack, "drag": key});
                            app.exec("playlist.moveClips", params);
                        }
                    }
                    _ => {
                        app.exec("playlist.setClip", json!({"clip": clip, "start": start, "track": track, "drag": key}));
                    }
                }
            }
            Drag::Resize { clip } => {
                let start = project.clips.get(clip).map_or(0, |c| c.start);
                app.exec("playlist.setClip", json!({"clip": clip, "len": nearest(pos.x).saturating_sub(start).max(snap_to), "drag": key}));
            }
            Drag::Band { origin } => {
                let band = Rect::from_two_pos(origin, pos);
                g.rect_filled(band, 2.0, t::ACCENT().gamma_multiply(0.15));
                g.rect_stroke(band, 2.0, line(t::ACCENT()), StrokeKind::Inside);
                app.playlist.selected = with_group(project.clips.iter().enumerate().filter(|(_, c)| clip_rect(c).intersects(band)).map(|(i, _)| i).collect());
            }
            Drag::Paint { origin, step, last } => {
                // One clip per clip length on the pointer's track, for every step it crossed.
                let (track, reached) = (track_of(pos.y), ((tick_of(pos.x) - origin as f32) / step as f32).floor() as i64);
                let (mut at, mut moved) = (last.1, track != last.0);
                for _ in 0..PAINT_BURST {
                    if at != reached {
                        at += (reached - at).signum();
                    } else if !moved {
                        break;
                    }
                    moved = false;
                    // Back over what is already laid adds nothing.
                    if let Ok(start) = u32::try_from(i64::from(origin).saturating_add(at.saturating_mul(i64::from(step))))
                        && !app.session.project.clips.iter().any(|c| c.track == track && c.start == start)
                    {
                        app.place_clip(track, start, Some(&key));
                    }
                }
                app.playlist.drag = Some(Drag::Paint { origin, step, last: (track, at) });
            }
        }
    }
    if resp.drag_stopped() {
        app.playlist.drag = None;
    }
    // The delete tool takes every clip the pointer crosses.
    let swept =
        resp.interact_pointer_pos().filter(|_| tool == Tool::Delete && !ctrl && !menu_open && (resp.clicked() || resp.dragged_by(PointerButton::Primary)));
    if let Some((i, ..)) = swept.and_then(clip_at) {
        let mut params = json!({"clips": [i]});
        if !resp.clicked() {
            params["drag"] = json!(key);
        }
        app.exec("playlist.removeClips", params);
    }
    if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.clicked() && !menu_open) {
        match (tool, clip_at(pos)) {
            // Ctrl-click (or the slice tool) cuts the clip at the grid line nearest the pointer.
            (_, Some((i, ..))) if ctrl || tool == Tool::Slice => {
                app.clip_command("playlist.sliceClip", json!({"clip": i, "tick": nearest(pos.x)}));
            }
            (_, Some((i, ..))) if shift => {
                let selected = &mut app.playlist.selected;
                match selected.iter().position(|s| *s == i) {
                    Some(at) => drop(selected.remove(at)),
                    None => selected.push(i),
                }
            }
            (Tool::Mute, Some((i, ..))) => {
                app.clip_command("playlist.muteClips", json!({"clips": [i]}));
            }
            (Tool::Select, hit) => app.playlist.selected = with_group(hit.map(|(i, ..)| i).into_iter().collect()),
            (Tool::Draw | Tool::Paint, Some((i, cr, c))) => {
                if !app.playlist.selected.contains(&i) {
                    app.playlist.selected = with_group(vec![i]);
                }
                match c.source {
                    ClipSource::Pattern { index } => {
                        app.playlist.source = None;
                        app.exec("pattern.select", json!({"pattern": index}));
                    }
                    // A click on an automation clip adds a point there.
                    ClipSource::Automation { index } if point_at(pos).is_none() => {
                        let tick = (tick_of(pos.x) - c.start as f32 + c.offset as f32).max(0.0);
                        app.exec("automation.point", json!({"automation": index, "tick": tick, "value": value_at(cr, pos.y)}));
                    }
                    _ => {}
                }
            }
            (Tool::Draw | Tool::Paint, None) if !ctrl => {
                app.playlist.selected.clear();
                app.place_clip(track_of(pos.y), snap(tick_of(pos.x), snap_to), None);
            }
            _ => {}
        }
    }
    // The clip menu opens from a clip's menu button or with Alt+right-click.
    let mut opened = None;
    if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.secondary_clicked()) {
        if alt {
            opened = clip_at(pos).map(|(i, ..)| (i, nearest(pos.x)));
        } else if let Some((_, automation, index)) = point_at(pos) {
            // Right-click deletes the point under the pointer, else the clip.
            app.exec("automation.removePoint", json!({"automation": automation, "index": index}));
        } else if let Some((i, ..)) = clip_at(pos) {
            // Right-clicking one of several selected clips deletes them all.
            let group = std::mem::take(&mut app.playlist.selected);
            app.exec("playlist.removeClips", json!({"clips": if group.contains(&i) { group } else { vec![i] }}));
        }
    }
    for (i, button) in menu_buttons {
        let id = format!("playlist.clip{i}.menu");
        if widgets::hit(app, ui, &id, button, Sense::click(), "Clip menu: mute, duplicate, slice, make unique, group, select alike").clicked() {
            opened = Some((i, app.transport.tick as u32));
        }
    }
    for (i, out, handle) in fade_handles {
        let (name, param) = if out { ("fadeOut", "fade_out") } else { ("fadeIn", "fade_in") };
        let resp = widgets::hit(app, ui, &format!("playlist.clip{i}.{name}"), handle, Sense::drag(), "Fade: drag along the clip to set how long it takes");
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if let (Some(pos), Some(c)) = (resp.interact_pointer_pos().filter(|_| resp.dragged()), project.clips.get(i)) {
            let at = tick_of(pos.x - if out { -HANDLE } else { HANDLE } / 2.0).clamp(c.start as f32, c.end() as f32);
            let mut params = json!({"clip": i, "drag": app.drag_key(name)});
            params[param] = json!(if out { c.end() as f32 - at } else { at - c.start as f32 });
            app.exec("playlist.clipProps", params);
        }
    }
    let open = if opened.is_some() {
        app.playlist.menu = opened;
        Some(egui::SetOpenCommand::Bool(true))
    } else if resp.clicked() || resp.secondary_clicked() {
        Some(egui::SetOpenCommand::Bool(false))
    } else {
        None
    };
    let menu = app.playlist.menu.and_then(|(i, tick)| Some((i, tick, project.clips.get(i)?)));
    // Mute and duplicate take the whole selection when the clip is part of it.
    let group = menu.map_or(Vec::new(), |(i, ..)| if app.playlist.selected.contains(&i) { app.playlist.selected.clone() } else { vec![i] });
    let playhead = app.transport.tick as u32;
    let mut action: Option<(&str, Value)> = None;
    let mut alike = None;
    egui::Popup::context_menu(&resp).open_memory(open).show(|ui| {
        let Some((i, tick, clip)) = menu else { return ui.close() };
        let mut item = |ui: &mut Ui, id: &str, label: &str, enabled: bool| {
            let button = ui.add_enabled(enabled, egui::Button::new(label));
            app.register(&format!("playlist.menu.{id}"), button.rect);
            if button.clicked() {
                ui.close();
            }
            button.clicked()
        };
        if item(ui, "mute", if clip.muted { "Unmute" } else { "Mute" }, true) {
            action = Some(("playlist.muteClips", json!({"clips": group, "muted": !clip.muted})));
        }
        if item(ui, "duplicate", "Duplicate", true) {
            action = Some(("playlist.duplicateClips", json!({"clips": group})));
        }
        // Where the menu was opened when that is inside the clip, else under the playhead.
        let cut = [tick, playhead].into_iter().find(|at| *at > clip.start && *at < clip.end());
        if item(ui, "slice", if cut == Some(tick) { "Slice here" } else { "Slice at the playhead" }, cut.is_some()) {
            action = Some(("playlist.sliceClip", json!({"clip": i, "tick": cut})));
        }
        if matches!(clip.source, ClipSource::Pattern { .. }) && item(ui, "unique", "Make unique", true) {
            action = Some(("playlist.makeUnique", json!({"clip": i})));
        }
        // The selection becomes one group; a grouped clip can leave with the rest of its group.
        if item(ui, "group", "Group", group.len() > 1) {
            action = Some(("playlist.group", json!({"clips": group})));
        }
        if item(ui, "ungroup", "Ungroup", clip.group != 0) {
            action = Some(("playlist.ungroup", json!({"clips": [i]})));
        }
        if let ClipSource::Audio { channel } = clip.source {
            ui.separator();
            let audio = clip.audio;
            if item(ui, "edit", "Edit sample…", true) {
                action = Some(("audio.edit", json!({"channel": project.channels.iter().position(|c| c.id == channel)})));
            }
            if item(ui, "reverse", if audio.reversed { "Play forwards" } else { "Reverse" }, true) {
                action = Some(("playlist.clipProps", json!({"clip": i, "reversed": !audio.reversed})));
            }
            ui.menu_button("Gain", |ui| {
                for db in CLIP_GAINS {
                    if item(ui, &format!("gain{db}"), &format!("{db:+} dB"), audio.gain != db) {
                        action = Some(("playlist.clipProps", json!({"clip": i, "gain": db})));
                    }
                }
            });
            if item(ui, "removeFades", "Remove fades", audio.fade_in > 0 || audio.fade_out > 0) {
                action = Some(("playlist.clipProps", json!({"clip": i, "fade_in": 0, "fade_out": 0})));
            }
        }
        ui.separator();
        if item(ui, "selectSource", "Select all of this source", true) {
            alike = Some(&clip.source);
        }
    });
    if let Some((command, params)) = action {
        app.clip_command(command, params);
    }
    if let Some(source) = alike {
        app.playlist.selected = project.clips.iter().enumerate().filter(|(_, c)| c.source == *source).map(|(i, _)| i).collect();
    }

    app.playlist.hovered = ui.rect_contains_pointer(full);
    if app.playlist.hovered && !ui.ctx().egui_wants_keyboard_input() {
        let pressed = |modifiers: Modifiers, key: Key| ui.input_mut(|i| i.consume_key(modifiers, key));
        if pressed(Modifiers::COMMAND, Key::A) {
            app.playlist.selected = (0..project.clips.len()).collect();
        }
        if pressed(Modifiers::NONE, Key::Delete) || pressed(Modifiers::NONE, Key::Backspace) {
            let group = std::mem::take(&mut app.playlist.selected);
            if !group.is_empty() {
                app.exec("playlist.removeClips", json!({"clips": group}));
            }
        }
        // The copies follow the span the selection covers, and take the selection.
        if pressed(Modifiers::COMMAND, Key::D) && !app.playlist.selected.is_empty() {
            let params = json!({"clips": app.playlist.selected});
            app.clip_command("playlist.duplicateClips", params);
        }
    }
    if resp.hovered() {
        let (delta, zoom) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
        let view = &mut app.playlist;
        if zoom != 1.0 {
            view.px_per_tick = (view.px_per_tick * zoom).clamp(0.01, 3.0);
        }
        view.scroll = (view.scroll - delta.x / ppt).max(0.0);
        view.scroll_y = (view.scroll_y - delta.y).clamp(0.0, (project.tracks.len() as f32 * TRACK_H - grid.height()).max(0.0));
    }
    // The pointer shows what a press would do: take hold of a clip, or use the tool in hand.
    if let Some(pos) = resp.hover_pos() {
        match clip_at(pos).filter(|_| matches!(tool, Tool::Draw | Tool::Select)) {
            Some((_, cr, _)) => ui.ctx().set_cursor_icon(if pos.x > cr.right() - EDGE { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::Grab }),
            None if tool == Tool::Select => ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair),
            None => {
                let tip = match tool {
                    Tool::Draw => vec2(-0.85, 0.85),
                    Tool::Paint => widgets::BRUSH_TIP,
                    _ => egui::Vec2::ZERO,
                };
                widgets::tool_cursor(ui, pos, tip, |p, rect, color| strip_glyph(p, Some(tool), rect, color));
            }
        }
    }
}
