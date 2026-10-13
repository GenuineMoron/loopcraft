//! Custom-painted controls. Every one goes through [`hit`], which registers the control's
//! automation id (so agents can find and click it) and its hint-bar text.

use egui::{Align2, Color32, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::LoopcraftApp;
use crate::theme::{self as t, font, line};

/// Interaction for a painted control: registers `id` for automation and shows `hint` on hover.
pub fn hit(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, sense: Sense, hint: &str) -> Response {
    app.register(id, rect);
    let resp = ui.interact(rect, egui::Id::new(id), sense);
    if resp.hovered() && !hint.is_empty() {
        app.hint = hint.to_string();
    }
    if resp.drag_started() {
        app.gesture += 1;
    }
    resp
}

/// Vertical-drag value change as a fraction of `range_px` (up is positive); Shift is fine control.
pub fn drag_amount(ui: &Ui, resp: &Response, range_px: f32) -> Option<f32> {
    let dy = resp.drag_delta().y;
    (resp.dragged() && dy != 0.0).then(|| -dy / range_px * if ui.input(|i| i.modifiers.shift) { 0.1 } else { 1.0 })
}

/// A rotary knob over a normalised value. Returns the new value while dragged; double-click resets.
pub fn knob(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, value: f32, default: f32, hint: &str) -> Option<f32> {
    let resp = hit(app, ui, id, rect, Sense::click_and_drag(), hint);
    let p = ui.painter();
    let (c, r) = (rect.center(), rect.width().min(rect.height()) * 0.5 - 1.0);
    p.circle_filled(c, r, t::INSET_DARK);
    p.circle_filled(c, r - 1.5, if resp.hovered() || resp.dragged() { t::RACK_BUTTON } else { t::TOOLBAR });
    let angle = (-225.0 + value.clamp(0.0, 1.0) * 270.0).to_radians();
    let dir = vec2(angle.cos(), angle.sin());
    p.line_segment([c + dir * (r * 0.25), c + dir * (r - 2.0)], Stroke::new(1.6, t::TEXT));
    if resp.double_clicked() {
        return Some(default);
    }
    drag_amount(ui, &resp, 140.0).map(|d| (value + d).clamp(0.0, 1.0))
}

/// A small round on/off light. Returns the click response.
pub fn led(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, on: bool, hint: &str) -> Response {
    let resp = hit(app, ui, id, rect, Sense::click(), hint);
    let p = ui.painter();
    let r = rect.width().min(rect.height()) * 0.5 - 1.0;
    p.circle_filled(rect.center(), r + 1.0, t::INSET_DARK);
    p.circle_filled(rect.center(), r, if on { t::LED } else { t::LED_OFF });
    resp
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Play,
    Stop,
    Record,
    Playlist,
    PianoRoll,
    Rack,
    Mixer,
    Browser,
    Plus,
    Left,
    Right,
}

/// Original line-art glyphs, drawn from primitives.
pub fn icon(p: &egui::Painter, icon: Icon, rect: Rect, color: Color32) {
    let (c, s) = (rect.center(), rect.width().min(rect.height()) * 0.5);
    let at = |x: f32, y: f32| pos2(c.x + x * s, c.y + y * s);
    let stroke = Stroke::new(1.5, color);
    let bar = |x0: f32, y0: f32, x1: f32, y1: f32| {
        p.rect_filled(Rect::from_min_max(at(x0, y0), at(x1, y1)), 1.0, color);
    };
    let poly = |pts: &[Pos2]| {
        p.add(Shape::convex_polygon(pts.to_vec(), color, Stroke::NONE));
    };
    match icon {
        Icon::Play => poly(&[at(-0.45, -0.6), at(0.6, 0.0), at(-0.45, 0.6)]),
        Icon::Left => poly(&[at(0.35, -0.5), at(-0.4, 0.0), at(0.35, 0.5)]),
        Icon::Right => poly(&[at(-0.35, -0.5), at(0.4, 0.0), at(-0.35, 0.5)]),
        Icon::Stop => bar(-0.5, -0.5, 0.5, 0.5),
        Icon::Record => {
            p.circle_filled(c, s * 0.55, color);
        }
        Icon::Playlist => {
            bar(-0.7, -0.6, 0.2, -0.3);
            bar(-0.2, -0.15, 0.7, 0.15);
            bar(-0.7, 0.3, -0.1, 0.6);
        }
        Icon::PianoRoll => {
            p.rect_stroke(Rect::from_min_max(at(-0.7, -0.6), at(0.7, 0.6)), 1.0, stroke, StrokeKind::Inside);
            for x in [-0.25, 0.2] {
                bar(x - 0.12, -0.6, x + 0.12, 0.1);
            }
        }
        Icon::Rack => {
            for y in [-0.5, 0.0, 0.5] {
                for x in [-0.55, 0.0, 0.55] {
                    bar(x - 0.17, y - 0.14, x + 0.17, y + 0.14);
                }
            }
        }
        Icon::Mixer => {
            for (x, y) in [(-0.5, 0.2), (0.0, -0.3), (0.5, 0.05)] {
                p.line_segment([at(x, -0.7), at(x, 0.7)], Stroke::new(1.0, color));
                bar(x - 0.2, y - 0.14, x + 0.2, y + 0.14);
            }
        }
        Icon::Browser => {
            for y in [-0.5, 0.0, 0.5] {
                bar(-0.7, y - 0.1, -0.45, y + 0.1);
                bar(-0.25, y - 0.1, 0.7, y + 0.1);
            }
        }
        Icon::Plus => {
            bar(-0.5, -0.09, 0.5, 0.09);
            bar(-0.09, -0.5, 0.09, 0.5);
        }
    }
}

/// A toolbar button with an icon; lit when `active`.
pub fn icon_button(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, glyph: Icon, active: bool, color: Color32, hint: &str) -> Response {
    let resp = hit(app, ui, id, rect, Sense::click(), hint);
    let p = ui.painter();
    p.rect_filled(
        rect,
        3.0,
        if active {
            t::ACCENT
        } else if resp.hovered() {
            t::WINDOW_TITLE
        } else {
            t::INSET
        },
    );
    p.rect_stroke(rect, 3.0, line(t::BORDER), StrokeKind::Inside);
    icon(p, glyph, rect.shrink(rect.height() * 0.24), if active { t::TEXT_DARK } else { color });
    resp
}

/// A recessed display showing `text` (tempo, song position, pattern name).
pub fn lcd(p: &egui::Painter, rect: Rect, text: &str, size: f32, color: Color32, align: Align2) {
    p.rect_filled(rect, 3.0, t::INSET_DARK);
    p.rect_stroke(rect, 3.0, line(t::BORDER), StrokeKind::Inside);
    let inner = rect.shrink2(vec2(6.0, 0.0));
    p.with_clip_rect(rect).text(align.pos_in_rect(&inner), align, text, font(size), color);
}

/// Text clipped to `rect`, left-aligned and vertically centred.
pub fn label(p: &egui::Painter, rect: Rect, text: &str, size: f32, color: Color32) {
    p.with_clip_rect(rect).text(rect.left_center(), Align2::LEFT_CENTER, text, font(size), color);
}

/// A stereo peak meter (levels are linear gain).
pub fn meter(p: &egui::Painter, rect: Rect, levels: [f32; 2]) {
    p.rect_filled(rect, 1.0, t::FADER_SLOT);
    let w = rect.width() / 2.0;
    for (i, level) in levels.into_iter().enumerate() {
        // -48 dB..+6 dB over the height.
        let db = 20.0 * level.max(1e-6).log10();
        let frac = ((db + 48.0) / 54.0).clamp(0.0, 1.0);
        if frac > 0.0 {
            let bar = Rect::from_min_max(
                pos2(rect.left() + w * i as f32 + 0.5, rect.bottom() - rect.height() * frac),
                pos2(rect.left() + w * (i as f32 + 1.0) - 0.5, rect.bottom()),
            );
            p.rect_filled(bar, 0.0, if db > -3.0 { t::METER_HIGH } else { t::METER_LOW });
        }
    }
}
