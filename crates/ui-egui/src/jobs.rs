//! The render strip: a small panel in the corner of the workspace, there while an export or a
//! bounce runs in the background and until what it came to has been read. A running job has a
//! bar, what it is at, how long it has been at it and Cancel (`jobs.<id>.cancel`); one that has
//! ended says so, with its folder (`jobs.done.<id>.reveal` shows the file there) or why it failed,
//! until it is dismissed (`jobs.done.<id>.dismiss`). What it warns of (the installed plugins an
//! export left out) is above that, each warning whole and wrapped (`jobs.done.<id>.warning.<n>`),
//! in a list that scrolls and is one stop for the keyboard (`jobs.done.<id>.warnings`).
//! The jobs themselves are the session's (`jobs` in `inspect`, `job.list`): this carries them on
//! once a frame and draws them.

use std::sync::Arc;

use egui::{Galley, Key, KeyboardShortcut, Modifiers, Rect, Response, Sense, Ui, pos2, vec2};
use loopcraft_engine::jobs::Finished;
use serde_json::Value;

use crate::theme as t;
use crate::widgets;
use crate::{LoopcraftApp, browser};

const WIDTH: f32 = 400.0;
const ROW: f32 = 50.0;
const PAD: f32 = 8.0;
/// Space between the strip and the edges of the workspace.
const MARGIN: f32 = 12.0;
/// Seconds a job that ended well stays up by itself; one that failed stays until dismissed.
const SHOWN_SECS: f64 = 20.0;

#[derive(Default)]
pub(crate) struct State {
    /// How many ended jobs have been taken up as notices.
    told: u64,
    /// Jobs that have ended and not been dismissed, each with when it ended.
    notices: Vec<(Finished, f64)>,
    /// When each running job was first seen.
    started: Vec<(u64, f64)>,
    /// What was asked for while jobs ran and waits for them (opening another project, leaving).
    pub after: Option<(String, Value)>,
}

/// The file a finished job is shown by: the one it wrote, or the first of several.
fn file_of(result: &Value) -> Option<&str> {
    result["path"].as_str().or_else(|| result["files"][0].as_str())
}

/// What a job that ended well warns of, each warning on its own: a bounce that left a file as it
/// was, the installed plugins an export could not play.
fn warned(result: &Value) -> Vec<&str> {
    let warnings = result["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str);
    result["warning"].as_str().into_iter().chain(warnings).collect()
}

/// The folder of what a job that ended well wrote.
fn folder(result: &Value) -> String {
    let folder = file_of(result).and_then(|file| std::path::Path::new(file).parent());
    folder.map(|folder| folder.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Space under each warning of a notice.
const WARNING_GAP: f32 = 4.0;

/// The heights of lists that want `wants` each and share `room` between them: a list that wants
/// no more than an even share has what it wants, and the rest share what is left evenly.
fn shares(wants: &[f32], room: f32) -> Vec<f32> {
    let mut order: Vec<(usize, f32)> = wants.iter().copied().enumerate().collect();
    order.sort_by(|a, b| a.1.total_cmp(&b.1));
    let (mut heights, mut left) = (vec![0.0; wants.len()], room.max(0.0));
    for (k, (list, want)) in order.into_iter().enumerate() {
        let share = want.min(left / (wants.len() - k) as f32);
        if let Some(height) = heights.get_mut(list) {
            *height = share;
        }
        left -= share;
    }
    heights
}

/// How far the keys pressed on the warning list `resp`, `height` tall, scroll it while it has the
/// keyboard, as the MIDI monitor is scrolled: a line for an arrow, a page for Page Up and Page
/// Down, to its ends for Home and End. Positive scrolls back, towards the first warning.
fn scrolled(app: &mut LoopcraftApp, ui: &Ui, resp: &Response, height: f32) -> f32 {
    let pages = [Key::PageUp, Key::PageDown, Key::Home, Key::End];
    let keys = app.focus.canvas_with(ui, resp, pages.map(|key| KeyboardShortcut::new(Modifiers::NONE, key)).into());
    let page = (height - widgets::LINE).max(widgets::LINE);
    keys.iter()
        .map(|(_, key)| match key {
            Key::ArrowUp => widgets::LINE,
            Key::ArrowDown => -widgets::LINE,
            Key::PageUp => page,
            Key::PageDown => -page,
            Key::Home => 1e6,
            Key::End => -1e6,
            _ => 0.0,
        })
        .sum()
}

pub(crate) fn show(app: &mut LoopcraftApp, ctx: &egui::Context, workspace: Rect) {
    app.session.poll_jobs();
    let now = app.now;
    let running = if app.session.jobs.busy() { app.session.jobs() } else { Vec::new() };
    let jobs = &app.session.jobs;
    let fresh = (jobs.ended - app.jobs.told).min(jobs.finished.len() as u64) as usize;
    app.jobs.told = jobs.ended;
    app.jobs.notices.extend(jobs.finished.iter().skip(jobs.finished.len() - fresh).map(|ended| (ended.clone(), now)));
    app.jobs.notices.retain(|(ended, at)| ended.result.is_err() || now - at < SHOWN_SECS);
    app.jobs.started.retain(|(id, _)| running.iter().any(|job| job.id == *id));
    if running.is_empty()
        && let Some((id, params)) = app.jobs.after.take()
    {
        app.invoke_with(&id, params);
    }
    let rows = running.len() + app.jobs.notices.len();
    if rows == 0 {
        return;
    }
    // A worker's progress shows as it goes, and where there are no threads a frame is what moves a job.
    if running.is_empty() {
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    } else {
        ctx.request_repaint();
    }
    // Each warning of a notice is laid out whole, wrapped to the strip (clear of a scroll bar),
    // and the notice is as much taller as they are. The lists of all the notices together take at
    // most half the workspace, and no more than leaves the whole strip in it; more scroll.
    let wrap = WIDTH - PAD * 2.0 - 10.0;
    let warnings: Vec<Vec<Arc<Galley>>> = app
        .jobs
        .notices
        .iter()
        .map(|(ended, _)| {
            let said = ended.result.as_ref().map(warned).unwrap_or_default();
            ctx.fonts_mut(|fonts| said.into_iter().map(|w| fonts.layout(w.to_owned(), t::font(11.0), t::TEXT(), wrap)).collect())
        })
        .collect();
    let wants: Vec<f32> = warnings.iter().map(|galleys| galleys.iter().map(|g| g.size().y + WARNING_GAP).sum()).collect();
    let fixed = rows as f32 * ROW + PAD;
    let heights = shares(&wants, (workspace.height() / 2.0).min(workspace.height() - MARGIN * 2.0 - fixed));
    let size = vec2(WIDTH, fixed + heights.iter().sum::<f32>());
    let panel = Rect::from_min_size(workspace.max - size - vec2(MARGIN, MARGIN), size);
    egui::Area::new(egui::Id::unique("jobs")).order(egui::Order::Foreground).fixed_pos(panel.min).show(ctx, |ui| {
        ui.allocate_exact_size(size, Sense::hover());
        // The panel takes the clicks that land on it.
        ui.interact(panel, egui::Id::unique("jobs.panel"), Sense::CLICK);
        let p = ui.painter().clone();
        p.rect_filled(panel.translate(vec2(0.0, 3.0)).expand(2.0), 6.0, egui::Color32::from_black_alpha(46));
        p.rect_filled(panel, 4.0, t::WINDOW());
        p.rect_stroke(panel, 4.0, t::line(t::BORDER()), egui::StrokeKind::Inside);
        // Each row in turn, `extra` taller than the rest.
        let mut y = panel.top() + PAD;
        let mut next = |extra: f32| {
            let row = Rect::from_min_size(pos2(panel.left() + PAD, y), vec2(WIDTH - PAD * 2.0, ROW - PAD + extra));
            y += ROW + extra;
            row
        };
        // A row's two lines, `apart` between them (a notice's warnings), the lower one with room for
        // buttons `keys` wide at its right.
        let lines = |row: Rect, keys: f32, apart: f32| {
            let (top, bottom) = row.split_top_bottom_at_y(row.top() + 18.0);
            let bottom = bottom.with_min_y(bottom.top() + apart).shrink2(vec2(0.0, 1.0));
            (top, Rect::from_min_max(bottom.min, pos2(bottom.right() - keys - 6.0, bottom.bottom())), bottom)
        };
        let key = |bottom: Rect, from_right: f32, width: f32| {
            Rect::from_min_max(pos2(bottom.right() - from_right - width, bottom.top()), pos2(bottom.right() - from_right, bottom.bottom()))
        };

        for job in &running {
            let row = next(0.0);
            let began = match app.jobs.started.iter().find(|(id, _)| *id == job.id) {
                Some((_, began)) => *began,
                None => {
                    app.jobs.started.push((job.id, now));
                    now
                }
            };
            let (top, bar, bottom) = lines(row, 64.0, 0.0);
            widgets::hit(app, ui, &format!("jobs.{}", job.id), top, Sense::hover(), &job.label);
            let elapsed = (now - began).max(0.0) as u32;
            let percent = if job.stage == "Rendering" { format!(" {:.0}%", job.progress * 100.0) } else { String::new() };
            let state = format!("{}{percent}  {}:{:02}", job.stage, elapsed / 60, elapsed % 60);
            p.text(top.right_center(), egui::Align2::RIGHT_CENTER, &state, t::font(11.0), t::TEXT_DIM());
            widgets::label(&p, Rect::from_min_max(top.min, top.max - vec2(130.0, 0.0)), &job.label, 12.0, t::TEXT());
            let bar = bar.shrink2(vec2(0.0, 6.0));
            widgets::sunken(&p, bar, 3.0, t::INSET_DARK());
            let done = Rect::from_min_size(bar.min, vec2(bar.width() * job.progress.clamp(0.0, 1.0), bar.height())).shrink(1.0);
            if done.width() > 0.0 {
                p.rect_filled(done, 2.0, t::ACCENT());
            }
            if widgets::text_button(
                app,
                ui,
                &format!("jobs.{}.cancel", job.id),
                key(bottom, 0.0, 64.0),
                "Cancel",
                false,
                "Stop this render: nothing is written and the project is left as it is",
            ) {
                let _ = app.session.cancel_jobs(Some(job.id));
            }
        }

        let mut dismissed = None;
        for (((ended, _), galleys), &apart) in app.jobs.notices.clone().iter().zip(&warnings).zip(&heights) {
            let id = format!("jobs.done.{}", ended.id);
            // (the heading and its colour, what is told beside the buttons, the file to show)
            let (title, color, detail, file) = match &ended.result {
                Ok(result) => (format!("{}: done", ended.label), t::TEXT(), folder(result), file_of(result)),
                Err(why) => (format!("{} failed", ended.label), t::RECORD(), why.clone(), None),
            };
            // The web build has no file manager to show anything in.
            let file = file.filter(|_| !cfg!(target_arch = "wasm32"));
            let (top, text, bottom) = lines(next(apart), if file.is_some() { 204.0 } else { 64.0 }, apart);
            widgets::hit(app, ui, &id, top, Sense::hover(), if detail.is_empty() { &title } else { &detail });
            widgets::label(&p, top, &title, 12.0, color);
            if !galleys.is_empty() {
                // Every warning whole, one under another, as the scripts console shows a long answer.
                // The keyboard scrolls the list, and a screen reader is told all of it.
                let area = Rect::from_min_size(top.left_bottom(), vec2(top.width(), apart));
                let hint = "What this job warns of: the arrow keys, Page Up, Page Down, Home and End scroll it";
                let resp = widgets::hit(app, ui, &format!("{id}.warnings"), area, Sense::focusable_noninteractive(), hint);
                widgets::access(app, ui, resp.id, |node| {
                    node.set_role(egui::accesskit::Role::ScrollView);
                    node.set_value(galleys.iter().map(|g| g.text()).collect::<Vec<_>>().join("\n"));
                });
                let scroll = scrolled(app, ui, &resp, apart);
                let mut list = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt(format!("{id}.warnings")));
                list.set_clip_rect(area);
                list.spacing_mut().item_spacing.y = 0.0;
                egui::ScrollArea::vertical().auto_shrink(false).show(&mut list, |ui| {
                    if scroll != 0.0 {
                        ui.scroll_with_delta(vec2(0.0, scroll));
                    }
                    for (n, galley) in galleys.iter().enumerate() {
                        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y + WARNING_GAP), Sense::hover());
                        ui.painter().galley(rect.min, galley.clone(), t::TEXT());
                        let hint = "What this job warns of";
                        widgets::readout(app, ui, &format!("{id}.warning.{n}"), rect, "Warning", galley.text(), hint);
                    }
                });
            }
            widgets::hit(app, ui, &format!("{id}.detail"), text, Sense::hover(), &detail);
            widgets::label(&p, text, &detail, 11.0, t::TEXT_DIM());
            if let Some(file) = file
                && widgets::text_button(
                    app,
                    ui,
                    &format!("{id}.reveal"),
                    key(bottom, 70.0, 134.0),
                    browser::REVEAL,
                    false,
                    "Open the folder with the file selected",
                )
                && let Err(e) = browser::reveal(file)
            {
                app.status = format!("{}: {e}", browser::REVEAL);
            }
            if widgets::text_button(app, ui, &format!("{id}.dismiss"), key(bottom, 0.0, 64.0), "Dismiss", false, "Take this notice away") {
                dismissed = Some(ended.id);
            }
        }
        app.jobs.notices.retain(|(ended, _)| Some(ended.id) != dismissed);
    });
}

#[cfg(test)]
mod tests {
    use egui::Rect;
    use loopcraft_engine::Session;
    use loopcraft_engine::jobs::Finished;
    use serde_json::{Value, json};

    use super::WIDTH;
    use crate::rig::Rig;
    use crate::tests_journeys::on;
    use crate::theme as t;

    /// The app once exports have ended together with `results`, numbered from 1, their notices
    /// in the render strip.
    fn ended(results: Vec<Value>) -> Rig {
        let mut rig = Rig::with(Session::default(), 1.0 / 60.0);
        let jobs = &mut rig.h.state_mut().session.jobs;
        for (id, result) in (1..).zip(results) {
            jobs.finished.push(Finished { id, label: format!("Export song {id}.wav"), result: Ok(result) });
            jobs.ended += 1;
        }
        rig.frames(3);
        rig
    }

    /// Sixty warnings, more than a notice has room for.
    fn many() -> Vec<String> {
        (0..60).map(|n| format!("channel \"Lead {n}\": Surge XT (VST3) is not loaded, so the channel is silent in this render")).collect()
    }

    /// Each text the last frame drew: what it says, where it lies and what it was clipped to.
    fn drawn(rig: &Rig) -> Vec<(String, Rect, Rect)> {
        let shapes = rig.h.output().shapes.iter();
        let texts = shapes.filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) => Some((text.galley.text().to_owned(), text.galley.rect.translate(text.pos.to_vec2()), shape.clip_rect)),
            _ => None,
        });
        texts.collect()
    }

    #[test]
    fn every_warning_of_an_export_is_drawn_whole_in_its_notice() {
        let why = "this build does not host installed plugins: render from the desktop app to hear them";
        let missed: Vec<String> = ["Lead", "Pad", "Bass", "Strings"]
            .iter()
            .map(|name| format!("channel \"{name}\": Surge XT (VST3) is not loaded, so the channel is silent in this render ({why})"))
            .collect();
        let rig = ended(vec![json!({"path": "/songs/song.wav", "warnings": missed})]);
        let drawn = drawn(&rig);
        // Each warning is drawn on its own, wrapped to the strip and nowhere cut off, so the first
        // reason and the last plugin are read as much as the rest.
        for (n, warning) in missed.iter().enumerate() {
            let (_, at, clip) = drawn.iter().find(|(text, ..)| text == warning).unwrap_or_else(|| panic!("warning {n} is not drawn whole: {drawn:?}"));
            assert!(clip.contains_rect(*at) && at.width() < WIDTH && at.top() > t::TOOLBAR_H, "warning {n} is cut off: {at:?} in {clip:?}");
            assert!(rig.has(&format!("jobs.done.1.warning.{n}")));
        }
        // The folder keeps its place beside the buttons.
        assert!(drawn.iter().any(|(text, ..)| text == "/songs") && rig.has("jobs.done.1.dismiss"));

        // However many there are, the notice stays on screen: the warnings past its room scroll.
        let rig = ended(vec![json!({"path": "/songs/song.wav", "warnings": many()})]);
        assert!(rig.rect("jobs.done.1").top() > t::TOOLBAR_H && rig.has("jobs.done.1.warning.0") && rig.has("jobs.done.1.dismiss"));
    }

    #[test]
    fn the_keyboard_reaches_the_last_warning_of_a_long_list() {
        let mut rig = ended(vec![json!({"path": "/songs/song.wav", "warnings": many()})]);
        let (list, first, last) = ("jobs.done.1.warnings", "jobs.done.1.warning.0", "jobs.done.1.warning.59");
        let seen = |rig: &Rig, id: &str| rig.rect(list).contains(rig.rect(id).center());
        // From Dismiss, Shift+Tab goes back through the notice to its warnings.
        rig.h.ctx.memory_mut(|m| m.request_focus(egui::Id::unique("jobs.done.1.dismiss")));
        rig.frames(2);
        let mut went = Vec::new();
        while on(&rig) != list {
            went.push(on(&rig));
            rig.send("ui.key", json!({"key": "Tab", "shift": true}));
            assert!(went.len() < 6, "Shift+Tab never reaches the warnings: {went:?}");
        }
        assert!(seen(&rig, first) && !seen(&rig, last));
        // End scrolls to the last warning, Home back to the first, the arrows and Page keys between.
        rig.key("End");
        assert!(seen(&rig, last) && !seen(&rig, first), "End does not bring the last warning into sight");
        rig.key("Home");
        assert!(seen(&rig, first) && !seen(&rig, last));
        rig.key("PageDown");
        rig.key("ArrowDown");
        assert!(!seen(&rig, first));
        rig.key("ArrowUp");
        rig.key("PageUp");
        assert!(seen(&rig, first));
        // Tab goes on to the notice's buttons.
        rig.key("Tab");
        assert_eq!(on(&rig), "jobs.done.1.reveal");
    }

    #[test]
    fn long_notices_that_end_together_share_the_workspace() {
        let notice = || json!({"path": "/songs/song.wav", "warnings": many()});
        let rig = ended(vec![notice(), notice()]);
        let bottom = rig.h.ctx.content_rect().bottom();
        // Every notice's heading and Dismiss are in the workspace, and each shows its warnings.
        for id in [1, 2] {
            let (heading, dismiss) = (rig.rect(&format!("jobs.done.{id}")), rig.rect(&format!("jobs.done.{id}.dismiss")));
            assert!(heading.top() >= t::TOOLBAR_H && dismiss.bottom() <= bottom, "notice {id}: heading {heading:?}, Dismiss {dismiss:?}");
            assert!(rig.rect(&format!("jobs.done.{id}.warning.0")).height() > 0.0);
        }
    }
}
