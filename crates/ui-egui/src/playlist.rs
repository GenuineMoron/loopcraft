//! The playlist: the pattern picker, track headers, the bar ruler and the arrangement grid.
//! Click an empty cell to place the selected pattern, drag a clip to move it, drag its right edge
//! to resize it, right-click to delete it.

use egui::{Align2, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use loopcraft_project::{ClipSource, Project};
use serde_json::json;

use crate::theme::{self as t, font, line};
use crate::{BEAT, LoopcraftApp, rack, snap, widgets};

const PICK_W: f32 = 124.0;
const HEAD_W: f32 = 112.0;
const RULER_H: f32 = 18.0;
const TRACK_H: f32 = 36.0;
const EDGE: f32 = 6.0;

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
}

pub(crate) struct View {
    pub px_per_tick: f32,
    /// Left edge of the grid in ticks, top edge in pixels.
    pub scroll: f32,
    pub scroll_y: f32,
    drag: Option<Drag>,
    /// The automation clip a click on the grid places, instead of the selected pattern.
    pub source: Option<usize>,
}

impl Default for View {
    fn default() -> Self {
        View { px_per_tick: 0.165, scroll: 0.0, scroll_y: 0.0, drag: None, source: None }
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
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, Sense::hover());
    let p = ui.painter().with_clip_rect(rect);
    p.rect_filled(rect, 0.0, t::WINDOW());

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
    let (ppt, scroll, scroll_y) = (app.playlist.px_per_tick, app.playlist.scroll, app.playlist.scroll_y);
    let x_of = |tick: f32| grid.left() + (tick - scroll) * ppt;
    let tick_of = |x: f32| scroll + (x - grid.left()) / ppt;
    let y_of = |track: usize| grid.top() + track as f32 * TRACK_H - scroll_y;
    let track_of = |y: f32| (((y - grid.top() + scroll_y) / TRACK_H).max(0.0) as usize).min(project.tracks.len().saturating_sub(1));
    let bar = project.bar_ticks();
    let snap_to = app.snap_grid(BEAT, bar);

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
                let bx = x_of((b * bar + beat * BEAT) as f32);
                g.line_segment([pos2(bx, grid.top()), pos2(bx, grid.bottom())], line(t::GRID_LINE()));
            }
        }
        g.line_segment([pos2(x, grid.top()), pos2(x, grid.bottom())], line(t::GRID_BAR()));
        if b % label_every == 0 {
            r.text(pos2(x + 3.0, ruler.center().y), Align2::LEFT_CENTER, (b + 1).to_string(), font(10.0), if b % 4 == 0 { t::TEXT() } else { t::TEXT_DIM() });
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
            Rect::from_min_max(head.min + vec2(9.0, 2.0), pos2(head.right() - 6.0, head.top() + 18.0)),
            &name,
            11.0,
            if track.muted { t::TEXT_DIM() } else { t::TEXT() },
        );
        let name_rect = Rect::from_min_max(head.min, pos2(head.right() - 22.0, head.bottom())).intersect(heads);
        if name_rect.is_positive()
            && widgets::hit(app, ui, &format!("playlist.track{i}.name"), name_rect, Sense::click(), "Track: double-click to rename").double_clicked()
        {
            app.ask("Rename track", &name, "playlist.track", json!({"track": i}));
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
    for (i, clip) in project.clips.iter().enumerate() {
        let cr = clip_rect(clip);
        if !cr.intersects(grid) {
            continue;
        }
        app.register(&format!("playlist.clip{i}"), cr.intersect(grid));
        let (name, rgb) = clip_name(&project, &clip.source);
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
        g.with_clip_rect(cr.intersect(grid)).text(cr.min + vec2(4.0, 5.0), Align2::LEFT_CENTER, name, font(9.0), t::TEXT_DARK());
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
            crate::plugin::waveform(&g.with_clip_rect(cr.intersect(grid)), inner, buf.channels.first().map_or(&[][..], Vec::as_slice));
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
    let resp = widgets::hit(app, ui, "playlist.ruler", ruler, Sense::click_and_drag(), "Song position: click or drag. Right-click adds a time marker");
    if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.dragged()) {
        app.exec("transport.seek", json!({"tick": snap(tick_of(pos.x), snap_to)}));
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

    // Grid interaction.
    let resp = widgets::hit(
        app,
        ui,
        "playlist.grid",
        grid,
        Sense::click_and_drag(),
        "Playlist: click to place the selected pattern, drag clips to move or resize, right-click to delete. Shift+drag copies, Ctrl+click slices",
    );
    let clip_at = |pos: Pos2| project.clips.iter().enumerate().rev().find(|(_, c)| clip_rect(c).contains(pos)).map(|(i, c)| (i, clip_rect(c), c));
    // The automation point under a position: (clip, automation clip, point).
    let point_at = |pos: Pos2| {
        let (i, cr, c) = clip_at(pos)?;
        let ClipSource::Automation { index } = c.source else { return None };
        let near = project.automation.get(index)?.points.iter().position(|pt| point_pos(c, cr, pt).distance(pos) < 7.0)?;
        Some((i, index, near))
    };
    if resp.drag_started_by(egui::PointerButton::Primary)
        && let Some((clip, automation, index)) = ui.input(|i| i.pointer.press_origin()).and_then(point_at)
    {
        app.playlist.drag = Some(Drag::Point { clip, automation, index });
    } else if resp.drag_started_by(egui::PointerButton::Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        && let Some((i, cr, c)) = clip_at(origin)
    {
        let grab = tick_of(origin.x) - c.start as f32;
        app.playlist.drag = Some(if origin.x > cr.right() - EDGE {
            Drag::Resize { clip: i }
        } else if ui.input(|i| i.modifiers.shift) {
            // Shift-drag leaves the clip where it is and carries off a copy.
            let copy = app.exec("playlist.duplicateClip", json!({"clip": i})).and_then(|v| v["clip"].as_u64()).map_or(i, |n| n as usize);
            app.exec("playlist.setClip", json!({"clip": copy, "start": c.start}));
            Drag::Move { clip: copy, grab }
        } else {
            Drag::Move { clip: i, grab }
        });
    }
    if let (Some(drag), Some(pos)) = (app.playlist.drag, resp.interact_pointer_pos().filter(|_| resp.dragged())) {
        let key = app.drag_key("clip");
        match drag {
            Drag::Point { clip, automation, index } => match project.clips.get(clip) {
                Some(c) => {
                    let tick = (tick_of(pos.x) - c.start as f32 + c.offset as f32).max(0.0);
                    app.exec(
                        "automation.point",
                        json!({"automation": automation, "index": index, "tick": tick, "value": value_at(clip_rect(c), pos.y), "drag": key}),
                    )
                }
                None => None,
            },
            Drag::Move { clip, grab } => app.exec(
                "playlist.setClip",
                json!({"clip": clip, "start": snap(tick_of(pos.x) - grab + snap_to as f32 / 2.0, snap_to), "track": track_of(pos.y), "drag": key}),
            ),
            Drag::Resize { clip } => {
                let start = project.clips.get(clip).map_or(0, |c| c.start);
                app.exec(
                    "playlist.setClip",
                    json!({"clip": clip, "len": snap(tick_of(pos.x) + snap_to as f32 / 2.0, snap_to).saturating_sub(start).max(snap_to), "drag": key}),
                )
            }
        };
    }
    if resp.drag_stopped() {
        app.playlist.drag = None;
    }
    if let Some(pos) = resp.interact_pointer_pos() {
        let cut = ui.input(|i| i.modifiers.command);
        if resp.clicked() && cut {
            // Ctrl-click slices the clip at the grid line nearest the pointer.
            if let Some((i, _, _)) = clip_at(pos) {
                app.exec("playlist.sliceClip", json!({"clip": i, "tick": snap(tick_of(pos.x) + snap_to as f32 / 2.0, snap_to)}));
            }
        } else if resp.clicked() {
            match clip_at(pos) {
                Some((_, cr, c)) => match c.source {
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
                },
                None => {
                    let mut params = json!({"track": track_of(pos.y), "start": snap(tick_of(pos.x), snap_to)});
                    if let Some(automation) = app.playlist.source {
                        params["automation"] = json!(automation);
                    }
                    app.exec("playlist.addClip", params);
                }
            }
        }
        if resp.secondary_clicked() {
            // Right-click deletes the point under the pointer, else the clip.
            if let Some((_, automation, index)) = point_at(pos) {
                app.exec("automation.removePoint", json!({"automation": automation, "index": index}));
            } else if let Some((i, _, _)) = clip_at(pos) {
                app.exec("playlist.removeClip", json!({"clip": i}));
            }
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
    if resp.hovered()
        && let Some((_, cr, _)) = resp.hover_pos().and_then(clip_at)
    {
        let edge = resp.hover_pos().is_some_and(|h| h.x > cr.right() - EDGE);
        ui.ctx().set_cursor_icon(if edge { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::Grab });
    }
}
