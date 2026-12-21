//! Project gestures spanning more than one clip or row. Use the rows from the stack
//! itself so scrolled and folded tracks cannot receive a stroke meant for a neighbour.
use super::*;
use egui::{Key, PointerButton, pos2};
use loopcraft_project::Clip;

pub(super) enum Drag {
    Step { clip: usize, automation: usize, end: u32, tick: f32, level: f32 },
    Copy { clip: usize, grab: f32, origin: Pos2, unique: bool },
    Slip { clip: usize, offset: u32, grab: f32 },
}

pub(super) fn apply(app: &mut LoopcraftApp, ui: &Ui, project: &Project, rows: &[TimelineRow], response: &Response, on_curve: bool) -> bool {
    let Some(first) = rows.first() else { return false };
    let mut resp = response.clone();
    let grid = resp.rect.with_min_x(first.lane_left).intersect(ui.clip_rect());
    if !grid.is_positive() {
        return false;
    }
    resp.interact_rect = grid;
    let ppt = app.playlist.px_per_tick();
    let start = grid::app_tick(app.playlist.view.start);
    let tick_of = |x: f32| (start + (x - grid.left()) / ppt).max(0.);
    let x_of = |tick: u32| grid.left() + (tick as f32 - start) * ppt;
    let row_of = |track: usize| rows.iter().find(|r| r.track.0 as usize == track);
    let clip_rect = |clip: &Clip| {
        row_of(clip.track)
            .map_or(Rect::NOTHING, |r| Rect::from_min_max(pos2(x_of(clip.start), r.rect.top()), pos2(x_of(clip.end()), r.rect.bottom())).intersect(r.visible))
    };
    let tool = app.session.view.arrange.tool;
    let mode = app.session.view.arrange.snap.unwrap_or(app.session.view.snap);
    let bars = project.bars();
    let mods = ui.input(|i| i.modifiers);
    let lines = |at: u32| bars.grid_lines(at, |s| if mods.alt { 1 } else { mode.cell(s.beat, s.beat, s.len) });
    let nearest = |x: f32| {
        let tick = tick_of(x);
        let (lo, hi) = lines(tick as u32);
        if tick - (lo as f32) < hi as f32 - tick { lo } else { hi }
    };
    app.playlist.span = (start.round() as u32, tick_of(grid.right()).round() as u32);
    // The first click can shorten an automation placement out from under
    // the pointer. Only the second click of that gesture may undo the edit.
    if ui.input(|i| i.pointer.button_clicked(PointerButton::Primary))
        && let Some(added) = app.curves.added.take()
        && added.revision == app.session.revision
        && !mods.command
        && !mods.shift
        && matches!(tool, Tool::Draw | Tool::Paint)
        && ui.input(|i| i.pointer.button_double_clicked(PointerButton::Primary) || i.pointer.button_triple_clicked(PointerButton::Primary))
        && let Some(at) = ui.input(|i| i.pointer.interact_pos())
        && added.rect.contains(at)
        && grid.contains(at)
        && ui.ctx().layer_id_at(at) == Some(resp.layer_id)
        && let Some(ClipSource::Automation { index }) = project.clips.get(added.clip).map(|clip| &clip.source)
    {
        app.exec("automation.point", json!({"cancel":true,"drag":added.drag}));
        app.exec("automation.edit", json!({"automation":index}));
        return true;
    }
    let buttons: &[PointerButton] = if tool == Tool::Delete { &[PointerButton::Secondary, PointerButton::Primary] } else { &[PointerButton::Secondary] };
    for press in widgets::Sweep::presses_on(ui, &resp, buttons).into_iter().filter(|p| !p.modifiers.command && !p.modifiers.alt) {
        app.playlist.gesture = app.playlist.gesture.wrapping_add(1);
        let key = format!("erase:{}", app.playlist.gesture);
        app.playlist.sweep.press(ui, press, key);
    }
    let (sweeps, _, right) = app.playlist.sweep.take(ui, &resp, app.gesture_escape);
    let mut handled = !sweeps.is_empty();
    for sweep in sweeps {
        let rects = app.session.project.clips.iter().map(|c| clip_rect(c).intersect(grid)).collect::<Vec<_>>();
        let gone = widgets::swept_over(ui.ctx(), resp.layer_id, &sweep.path, &rects);
        if !gone.is_empty() {
            app.playlist.selected.clear();
            if app.exec("playlist.removeClips", json!({"clips":gone,"drag":sweep.key,"inSight":true,"alone":sweep.button==PointerButton::Secondary})).is_some()
            {
                app.refresh_clip_hits = true;
            }
        }
    }
    // A secondary click deletes the uppermost clip or its selection. A sweep
    // earlier in this frame can have changed every clip index. Alt opens the menu.
    if let Some(at) = right
        && !mods.alt
        && !mods.command
        && !on_curve
        && let Some(clip) = app.session.project.clips.iter().rposition(|clip| clip_rect(clip).contains(at))
    {
        let selected = std::mem::take(&mut app.playlist.selected);
        let clips = if selected.contains(&clip) { selected } else { vec![clip] };
        app.exec("playlist.removeClips", json!({"clips": clips, "inSight": true}));
        handled = true;
    }
    let level_at = |rect: Rect, y: f32| ((rect.bottom() - y) / (rect.height() - 14.).max(1.)).clamp(0., 1.);
    for press in widgets::Sweep::presses_on(ui, &resp, &[PointerButton::Primary]) {
        if tool == Tool::Slice && !press.modifiers.command {
            app.playlist.knife.press(ui, press, String::new());
            continue;
        }
        if !matches!(tool, Tool::Draw | Tool::Select) {
            continue;
        }
        let Some((clip, c)) = project.clips.iter().enumerate().rev().find(|(_, c)| clip_rect(c).contains(press.at)) else {
            continue;
        };
        let rect = clip_rect(c);
        let grab = tick_of(press.at.x);
        // Keep the edge targets for trimming and stretching. A Shift click that never
        // crosses the drag threshold still toggles a single clip in the lane.
        let edge = ui.ctx().options(|o| o.input_options.max_click_dist);
        let body = press.at.x > x_of(c.start) + edge && press.at.x < x_of(c.end()) - edge;
        if press.modifiers.shift && body && matches!(c.source, ClipSource::Pattern { .. }) {
            let unique = ui.input(|i| i.key_down(Key::V));
            app.playlist.held_drag = Some(Drag::Copy { clip, grab: grab - c.start as f32, origin: press.at, unique });
        } else if tool == Tool::Draw
            && let ClipSource::Automation { index } = c.source
        {
            if press.modifiers.command && press.modifiers.alt {
                app.playlist.held_drag = Some(Drag::Slip { clip, grab, offset: c.offset });
            } else if app.session.view.arrange.step_draw && !press.modifiers.command && press.at.y > rect.top() + 14. {
                app.playlist.stroke = StepStroke::default();
                app.playlist.held_drag = Some(Drag::Step { clip, automation: index, end: c.end(), tick: grab, level: level_at(rect, press.at.y) });
            }
        }
        app.playlist.gesture = app.playlist.gesture.wrapping_add(1);
    }
    for stroke in app.playlist.knife.take(ui, &resp, app.gesture_escape).0 {
        handled = true;
        if !stroke.finished() {
            continue;
        }
        let (from, to) = (stroke.origin, stroke.at);
        let (tick, top, bottom) = (nearest(to.x), from.y.min(to.y).max(grid.top()), from.y.max(to.y).min(grid.bottom()));
        let clips = app
            .session
            .project
            .clips
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                let cr = clip_rect(c);
                cr.top() < bottom && cr.bottom() > top && c.start < tick && tick < c.end()
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        if !clips.is_empty() {
            app.clip_command("playlist.split", json!({"clips":clips,"tick":tick,"inSight":true,"alone":true}));
        }
    }
    if let Some((from, to)) = app.playlist.knife.stroke() {
        let x = x_of(nearest(to.x));
        let env = Env::of(ui);
        ui.painter().with_clip_rect(grid).line_segment(
            [pos2(x, from.y), pos2(x, to.y)],
            egui::Stroke::new(env.tokens.stroke.medium, egui::Color32::from(craft::theme::Srgba::from(env.tokens.color.accent.indicator))),
        );
    }
    let Some(drag) = app.playlist.held_drag.take() else {
        return handled;
    };
    let Some(pos) = ui.input(|i| i.pointer.interact_pos().filter(|_| i.focused && !i.key_pressed(Key::Escape))) else { return true };
    let held = ui.input(|i| i.pointer.primary_down());
    let key = format!("playlist:{}", app.playlist.gesture);
    match drag {
        Drag::Copy { clip, grab, origin, unique } => {
            if pos.distance(origin) <= ui.ctx().options(|o| o.input_options.max_click_dist) {
                if held {
                    app.playlist.held_drag = Some(drag);
                }
                return handled;
            }
            let Some(c) = project.clips.get(clip) else {
                return true;
            };
            let track = rows.iter().find(|row| row.visible.contains(pos)).map_or(c.track, |row| row.track.0 as usize);
            // A normal copy can stay on its own track when a locked destination
            // refuses the move. A unique drop onto that track must fail atomically.
            let track = if !unique
                && project.tracks.get(track).is_some_and(|row| row.locked)
                && !project.clips.iter().any(|other| other.track == track && other.source == c.source)
            {
                c.track
            } else {
                track
            };
            let start = nearest(pos.x - grab * ppt);
            let command = if unique { "playlist.duplicateUnique" } else { "playlist.duplicateClip" };
            if held {
                app.playlist.held_drag = Some(drag);
                let preview = clip_rect(&Clip { start, track, ..c.clone() });
                if preview.is_positive() {
                    let env = Env::of(ui);
                    ui.painter().with_clip_rect(grid).rect_stroke(
                        preview,
                        env.tokens.shape.radius.sm,
                        egui::Stroke::new(env.tokens.stroke.thin, egui::Color32::from(craft::theme::Srgba::from(env.tokens.color.accent.indicator))),
                        egui::StrokeKind::Inside,
                    );
                }
            } else if (start, track) != (c.start, c.track)
                && let Some(copy) = app.clip_command(command, json!({"clip":clip,"start":start,"track":track})).and_then(|v| v["clip"].as_u64())
            {
                app.playlist.selected = vec![copy as usize];
            }
        }
        Drag::Slip { clip, offset, grab } => {
            if let Some(c) = project.clips.get(clip)
                && let ClipSource::Automation { index } = c.source
                && let Some(curve) = project.automation.get(index)
            {
                let room = curve.end().saturating_sub(c.len);
                let to = (offset as f32 - (tick_of(pos.x) - grab)).clamp(0., room as f32).round() as u32;
                if to != c.offset {
                    app.clip_command("playlist.setClip", json!({"clip":clip,"offset":to,"drag":key}));
                }
            }
            if held {
                app.playlist.held_drag = Some(drag);
            }
        }
        Drag::Step { clip, automation, end, tick, level } => {
            let Some(c) = project.clips.get(clip) else {
                return true;
            };
            let (to, now) = (tick_of(pos.x), level_at(clip_rect(c), pos.y));
            // Drawing may resize the placement. Keep the bounds from the press for the whole stroke.
            let over = |x: f32| {
                let x = x.clamp((c.start as f32 - 0.5).max(0.), end as f32 + 0.5);
                (x, if to == tick { now } else { level + (now - level) * (x - tick) / (to - tick) })
            };
            let crossed = autocurve::crossings(over(tick), over(to), lines);
            let curve = app.session.project.automation.get(automation).map_or(&[][..], |auto| &auto.points);
            let (mut wrote, mut short) = (false, false);
            for (line, at) in crossed.into_iter().filter(|(line, _)| (c.start..=end).contains(line)) {
                let fits = app.playlist.stroke.add(line.saturating_sub(c.start).saturating_add(c.offset), at, mods.shift, |a, b| autocurve::room(curve, a, b));
                (wrote, short) = (wrote || fits, short || !fits);
            }
            if wrote {
                app.exec("automation.draw", json!({"automation":automation,"points":app.playlist.stroke.points(),"drag":key}));
            }
            if short {
                autocurve::full(app);
            }
            if held {
                app.playlist.held_drag = Some(Drag::Step { clip, automation, end, tick: to, level: now });
            }
        }
    }
    true
}
