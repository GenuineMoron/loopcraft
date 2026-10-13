//! Custom-painted controls. Every one goes through [`hit`], which registers the control's
//! automation id (so agents can find and click it) and its hint-bar text. The painting helpers
//! ([`raised`], [`sunken`], [`shade`]) give controls their depth: a top-lit gradient, a highlight
//! along the upper edge and a dark outline for things that stand out; an inner shadow for things
//! set into the panel.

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

/// `a` blended towards `b` by `amount` (0..1).
pub fn mix(a: Color32, b: Color32, amount: f32) -> Color32 {
    let ch = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount.clamp(0.0, 1.0)) as u8;
    Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

/// `color` moved towards white (`amount` > 0) or black (`amount` < 0); -1..1.
pub fn tint(color: Color32, amount: f32) -> Color32 {
    mix(color, if amount >= 0.0 { Color32::WHITE } else { Color32::BLACK }, amount.abs())
}

/// A vertical gradient over `rect`.
pub fn shade(p: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    for (pos, color) in [(rect.left_top(), top), (rect.right_top(), top), (rect.right_bottom(), bottom), (rect.left_bottom(), bottom)] {
        mesh.colored_vertex(pos, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(mesh));
}

/// A surface that stands out of the panel: lit from above, outlined, pushed in when `pressed`.
pub fn raised(p: &egui::Painter, rect: Rect, radius: f32, color: Color32, pressed: bool) {
    p.rect_filled(rect, radius, color);
    let inner = rect.shrink(1.0);
    let (top, bottom) = if pressed { (tint(color, -0.22), tint(color, 0.04)) } else { (tint(color, 0.07), tint(color, -0.09)) };
    shade(p, inner.shrink2(vec2(radius * 0.3, 0.0)), top, bottom);
    if !pressed {
        p.line_segment([inner.left_top() + vec2(radius * 0.6, 0.5), inner.right_top() + vec2(-radius * 0.6, 0.5)], line(tint(color, 0.16)));
    }
    p.rect_stroke(rect, radius, line(t::BORDER()), StrokeKind::Inside);
}

/// A recess in the panel: dark, with a shadow under its upper lip and a lit lower lip.
pub fn sunken(p: &egui::Painter, rect: Rect, radius: f32, color: Color32) {
    p.rect_filled(rect, radius, color);
    let inner = rect.shrink(1.0);
    shade(p, Rect::from_min_size(inner.min, vec2(inner.width(), 5.0f32.min(inner.height()))), Color32::from_black_alpha(90), Color32::TRANSPARENT);
    p.rect_stroke(rect, radius, line(t::BORDER()), StrokeKind::Inside);
    p.line_segment([rect.left_bottom() + vec2(radius, 0.5), rect.right_bottom() + vec2(-radius, 0.5)], line(Color32::from_white_alpha(22)));
}

/// A rotary knob over a normalised value. Returns the new value while dragged; double-click resets.
pub fn knob(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, value: f32, default: f32, hint: &str) -> Option<f32> {
    let resp = hit(app, ui, id, rect, Sense::click_and_drag(), hint);
    let p = ui.painter();
    let (c, r) = (rect.center(), rect.width().min(rect.height()) * 0.5 - 1.0);
    // A ring knob: a dark track all the way round, the value as a lit arc from the 7 o'clock stop,
    // and a soft-shaded cap with a pointer.
    let angle = |v: f32| (-225.0 + v.clamp(0.0, 1.0) * 270.0).to_radians();
    let ring = (r * 0.2).clamp(1.5, 3.0);
    let arc = |to: f32, color: Color32| {
        let points: Vec<Pos2> = (0..=20).map(|i| angle(to * i as f32 / 20.0)).map(|a| c + vec2(a.cos(), a.sin()) * (r - ring / 2.0)).collect();
        p.add(Shape::line(points, Stroke::new(ring, color)));
    };
    arc(1.0, t::INSET_DARK());
    arc(value, t::ACCENT());
    let cap = r - ring - 1.5;
    let body = if resp.hovered() || resp.dragged() { tint(t::KNOB(), 0.14) } else { t::KNOB() };
    p.circle_filled(c + vec2(0.0, 1.0), cap, Color32::from_black_alpha(90));
    p.circle_filled(c, cap, tint(body, -0.18));
    p.circle_filled(c - vec2(0.0, cap * 0.1), cap - 0.6, body);
    let dir = vec2(angle(value).cos(), angle(value).sin());
    p.line_segment([c + dir * (cap * 0.35), c + dir * (cap - 1.0)], Stroke::new(1.6, t::TEXT()));
    if resp.double_clicked() {
        return Some(default);
    }
    drag_amount(ui, &resp, 140.0).map(|d| (value + d).clamp(0.0, 1.0))
}

/// Paints a round light: a recessed socket, and when lit a glow and a specular highlight.
pub fn light(p: &egui::Painter, center: Pos2, radius: f32, color: Color32, on: bool) {
    p.circle_filled(center, radius + 1.5, t::BORDER());
    if on {
        p.circle_filled(center, radius + 3.5, color.gamma_multiply(0.16));
        p.circle_filled(center, radius, color);
        p.circle_filled(center - vec2(radius * 0.25, radius * 0.3), radius * 0.4, tint(color, 0.55));
    } else {
        p.circle_filled(center, radius, t::LED_OFF());
    }
}

/// A small round on/off light. Returns the click response.
pub fn led(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, on: bool, hint: &str) -> Response {
    let resp = hit(app, ui, id, rect, Sense::click(), hint);
    light(ui.painter(), rect.center(), rect.width().min(rect.height()) * 0.5 - 2.5, t::LED(), on);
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

/// A push-button face: raised, brighter under the pointer, pushed in while held; amber when
/// `active`.
pub fn button_face(p: &egui::Painter, rect: Rect, resp: &Response, color: Color32, active: bool) {
    let color = if active { t::ACCENT() } else { color };
    raised(p, rect, 5.0, if resp.hovered() { tint(color, 0.1) } else { color }, resp.is_pointer_button_down_on());
}

/// A toolbar button with an icon; lit when `active`.
pub fn icon_button(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, glyph: Icon, active: bool, color: Color32, hint: &str) -> Response {
    let resp = hit(app, ui, id, rect, Sense::click(), hint);
    let p = ui.painter();
    button_face(p, rect, &resp, t::BUTTON(), active);
    let glyph_rect = rect.shrink(rect.height() * 0.24).translate(vec2(0.0, if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 }));
    // A hairline of shadow under the glyph makes it read as engraved.
    icon(p, glyph, glyph_rect.translate(vec2(0.0, 1.0)), Color32::from_black_alpha(if active { 40 } else { 90 }));
    icon(p, glyph, glyph_rect, if active { t::TEXT_DARK() } else { color });
    resp
}

/// A recessed display showing `text` (tempo, song position, pattern name).
pub fn lcd(p: &egui::Painter, rect: Rect, text: &str, size: f32, color: Color32, align: Align2) {
    sunken(p, rect, 5.0, t::INSET_DARK());
    let inner = rect.shrink2(vec2(6.0, 0.0));
    p.with_clip_rect(rect).text(align.pos_in_rect(&inner), align, text, font(size), color);
}

/// Text clipped to `rect`, left-aligned and vertically centred.
pub fn label(p: &egui::Painter, rect: Rect, text: &str, size: f32, color: Color32) {
    p.with_clip_rect(rect).text(rect.left_center(), Align2::LEFT_CENTER, text, font(size), color);
}

/// A stereo peak meter (levels are linear gain): green, turning amber then red near the top.
pub fn meter(p: &egui::Painter, rect: Rect, levels: [f32; 2]) {
    sunken(p, rect, 1.0, t::FADER_SLOT());
    let inner = rect.shrink(1.0);
    let w = inner.width() / 2.0;
    let y_of = |frac: f32| inner.bottom() - inner.height() * frac;
    // -48 dB..+6 dB over the height, so 0 dB sits at 0.89.
    let zones =
        [(0.0, 0.7, tint(t::METER_LOW(), -0.3), t::METER_LOW()), (0.7, 0.89, t::METER_LOW(), t::METER_HIGH()), (0.89, 1.0, t::METER_HIGH(), t::RECORD())];
    for (i, level) in levels.into_iter().enumerate() {
        let frac = ((20.0 * level.max(1e-6).log10() + 48.0) / 54.0).clamp(0.0, 1.0);
        let (x0, x1) = (inner.left() + w * i as f32 + 0.5, inner.left() + w * (i as f32 + 1.0) - 0.5);
        for (from, to, low, high) in zones {
            if frac > from {
                let top = frac.min(to);
                shade(p, Rect::from_min_max(pos2(x0, y_of(top)), pos2(x1, y_of(from))), mix(low, high, (top - from) / (to - from)), low);
            }
        }
    }
}
