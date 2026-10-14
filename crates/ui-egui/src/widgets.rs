//! Custom-painted controls. Every one goes through [`hit`], which registers the control's
//! automation id (so agents can find and click it) and its hint-bar text. The painting helpers
//! ([`raised`], [`sunken`], [`shade`]) give controls their depth: a top-lit gradient, a highlight
//! along the upper edge and a dark outline for things that stand out; an inner shadow for things
//! set into the panel.

use egui::accesskit::{Node, Role};
use egui::{Align2, Color32, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use loopcraft_project::Rgb;

use crate::theme::{self as t, font, line};
use crate::{LoopcraftApp, focus};

/// The least a control's hit area measures either way, where its neighbours leave it the room.
pub const MIN_HIT: f32 = 20.0;

/// Interaction for a painted control: registers `id` for automation and shows `hint` on hover.
/// The control can take the keyboard ([`focus`]), and assistive technology is told of it as a
/// button named by the hint's leading words; [`access`] says more.
pub fn hit(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, sense: Sense, hint: &str) -> Response {
    app.register_in(ui, id, rect);
    let resp = ui.interact(rect, egui::Id::new(id), sense);
    app.focus.control(ui, &resp);
    access(app, ui, resp.id, |node| focus::describe(node, id, hint, sense));
    if hint.is_empty() {
        app.unhinted.push(app.widgets.len().saturating_sub(1));
    } else if resp.hovered() {
        app.hint = hint.to_string();
    }
    if resp.drag_started() {
        app.gesture += 1;
    }
    resp
}

/// Tells assistive technology more about the control `id` (a [`Response::id`]) than [`hit`] works
/// out: its role, a name that says which of many it is (`Kick, step 5`), its state, its value in
/// its own units. `tell` runs only while a screen reader is listening, so what it formats costs
/// nothing otherwise. What it sets replaces what `hit` and the helper that drew the control set.
/// In the frame that answers `ui.widgets` it runs too, and the value it tells is noted for agents.
pub fn access(app: &LoopcraftApp, ui: &Ui, id: egui::Id, tell: impl FnOnce(&mut Node)) {
    let reading = app.focus.reading;
    let value = if app.focus.heard {
        ui.ctx().accesskit_node_builder(id, |node| {
            tell(node);
            node.value().filter(|_| reading).map(str::to_owned)
        })
    } else if reading {
        let mut node = Node::new(Role::Unknown);
        tell(&mut node);
        Some(node.value().map(str::to_owned))
    } else {
        return;
    };
    if let Some(value) = value.flatten() {
        app.focus.note(id, value);
    }
}

/// Something costly to make that the frames after this one need again (a waveform's envelope, a
/// pattern's miniature): kept in egui's memory under `name` and `key`, and let go once a whole
/// frame has passed without it being asked for. A key that names its source by address keeps the
/// source in the value, so the address cannot pass to another while the entry lives.
pub fn cached<K, V>(ctx: &egui::Context, name: &'static str, key: K, make: impl FnOnce() -> V) -> V
where
    K: std::hash::Hash + Eq + Clone + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    type Kept<K, V> = std::collections::HashMap<K, (V, u64)>;
    let (id, frame) = (egui::Id::new(name), ctx.cumulative_frame_nr());
    let kept = ctx.data_mut(|d| {
        let all = d.get_temp_mut_or_default::<Kept<K, V>>(id);
        all.retain(|_, (_, asked)| *asked + 1 >= frame);
        all.get_mut(&key).map(|(value, asked)| {
            *asked = frame;
            value.clone()
        })
    });
    // Made outside egui's lock: making it may need the context.
    kept.unwrap_or_else(|| {
        let made = make();
        ctx.data_mut(|d| d.get_temp_mut_or_default::<Kept<K, V>>(id).insert(key, (made.clone(), frame)));
        made
    })
}

/// A tool window as all of them are: a fixed size, a title bar with a close button, kept on the
/// workspace, starting `at`. Returns whether it stays open: its close button closes it, and so
/// does Escape while it is the window in front ([`LoopcraftApp::escaped`]). On a workspace too
/// small for it (a large interface scale, a small app window) its body scrolls.
pub fn window(
    app: &mut LoopcraftApp,
    ctx: &egui::Context,
    id: egui::Id,
    title: &str,
    at: Pos2,
    workspace: Rect,
    frame: egui::Frame,
    body: impl FnOnce(&mut LoopcraftApp, &mut Ui),
) -> bool {
    let mut open = true;
    app.focus.window(id);
    // What the window measures with its body whole, and what of that is not body: known from the
    // frame before, so a window scrolls from its second frame on.
    let sized = id.with("sized");
    let (whole, around) = ctx.data(|d| d.get_temp::<(egui::Vec2, egui::Vec2)>(sized)).unwrap_or_default();
    let room = (workspace.size() - around).max(egui::Vec2::splat(MIN_HIT));
    let scrolls = whole.x > workspace.width() || whole.y > workspace.height();
    let mut window = egui::Window::new(title).id(id).open(&mut open).default_pos(at).constrain_to(workspace).collapsible(false).resizable(false).frame(frame);
    if scrolls {
        // (A window keeps the size its body once had: it is told to give it up.)
        window = window.max_size(workspace.size());
    }
    let shown = window.show(ctx, |ui| {
        if !scrolls {
            return ui.scope(|ui| body(app, ui)).response.rect.size();
        }
        // (Its bars are solid ones that stay in sight: they are all that says there is more.)
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        egui::ScrollArea::both().max_width(room.x).max_height(room.y).show(ui, |ui| body(app, ui)).content_size
    });
    if let Some((outer, Some(inner))) = shown.map(|shown| (shown.response.rect.size(), shown.inner)) {
        // (Scrolling, the window is smaller than its body: the measure of the rest is kept.)
        let around = if scrolls { around } else { outer - inner };
        ctx.data_mut(|d| d.insert_temp(sized, (inner + around, around)));
    }
    open && !app.escaped(ctx, id)
}

/// A read-out that is no control: registered as `id` so that agents find it, and told to
/// assistive technology as a line of text, `name` and the `value` it shows. `hint` says what it
/// measures.
pub fn readout(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, name: &str, value: &str, hint: &str) {
    let resp = hit(app, ui, id, rect, Sense::hover(), hint);
    access(app, ui, resp.id, |node| {
        // (Text that is no control's name is a label, and a label's text is its value.)
        node.set_role(Role::Label);
        node.set_bounds(focus::bounds(rect));
        node.clear_label();
        node.set_value(format!("{name}: {value}"));
    });
}

/// A hint that names the shortcut of the command `id` as the user has it bound: `Undo (Ctrl+Z)`,
/// or the label alone when the command has none.
pub fn shortcut_hint(label: &str, id: &str) -> String {
    match loopcraft_engine::prefs::shortcut_of(id).as_str() {
        "" => label.to_string(),
        shortcut => format!("{label} ({shortcut})"),
    }
}

/// An entry of an open menu that agents can click as `<menu>.<item>`; choosing it closes the
/// menu. Greyed out unless `enabled`.
pub fn menu_item(app: &mut LoopcraftApp, ui: &mut Ui, menu: &str, item: &str, label: &str, enabled: bool) -> bool {
    menu_entry(app, ui, menu, item, label, egui::Button::new(label), enabled)
}

/// [`menu_item`] for an entry that is more than its label: `button` is drawn as it comes, and
/// `label` is what the keyboard finds it by.
pub fn menu_entry(app: &mut LoopcraftApp, ui: &mut Ui, menu: &str, item: &str, label: &str, button: egui::Button<'_>, enabled: bool) -> bool {
    let button = ui.add_enabled(enabled, button);
    app.register_in(ui, &format!("{menu}.{item}"), button.rect);
    access(app, ui, button.id, |node| node.set_role(Role::MenuItem));
    app.focus.entry(&button, label, focus::Menu::Item);
    if button.clicked() {
        ui.close();
    }
    button.clicked()
}

/// The entry `entry` of an open menu opens a submenu (it is what `Ui::menu_button` gave back
/// there): registers it as `id`, and tells the keyboard of it.
pub fn submenu(app: &mut LoopcraftApp, ui: &Ui, id: &str, label: &str, entry: &Response) {
    app.register_in(ui, id, entry.rect);
    app.focus.entry(entry, label, focus::Menu::Sub);
}

/// A menu label as the item part of its automation id: `Rotate left` → `rotateLeft`.
pub fn menu_id(label: &str) -> String {
    let mut id = String::with_capacity(label.len());
    for word in label.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()) {
        let mut chars = word.chars();
        match chars.next() {
            Some(first) if id.is_empty() => id.extend(first.to_lowercase()),
            Some(first) => id.extend(first.to_uppercase()),
            None => {}
        }
        id.extend(chars.flat_map(char::to_lowercase));
    }
    id
}

/// Colours offered for a channel or a mixer track: one muted tone around the wheel, so every name
/// stays readable.
pub const SWATCHES: [Rgb; 12] = [
    [178, 84, 88],
    [190, 128, 78],
    [184, 164, 80],
    [130, 162, 84],
    [88, 150, 118],
    [78, 154, 160],
    [84, 132, 178],
    [100, 108, 184],
    [142, 108, 170],
    [176, 98, 150],
    [128, 136, 150],
    [150, 124, 104],
];

/// The "Color…" entry of the right-click menu `menu`: a grid of the [`SWATCHES`] (`<menu>.color<n>`)
/// with a dot on the `current` one. Returns the one picked, as the `#rrggbb` the commands take.
pub fn color_menu(app: &mut LoopcraftApp, ui: &mut Ui, menu: &str, current: Rgb, hint: &str) -> Option<String> {
    let mut picked = None;
    let entry = ui.menu_button("Color…", |ui| {
        let (grid, _) = ui.allocate_exact_size(vec2(6.0 * 24.0 - 4.0, 2.0 * 24.0 - 4.0), Sense::hover());
        for (k, rgb) in SWATCHES.iter().enumerate() {
            let r = Rect::from_min_size(grid.min + vec2((k % 6) as f32, (k / 6) as f32) * 24.0, vec2(20.0, 20.0));
            let resp = hit(app, ui, &format!("{menu}.color{k}"), r, Sense::click(), hint);
            // To the keyboard the swatches are the entries of this menu, one after the other.
            app.focus.entry(&resp, "", focus::Menu::Item);
            button_face(ui.painter(), r, &resp, t::rgb_of(*rgb), false);
            if *rgb == current {
                ui.painter().circle_filled(r.center(), 2.5, Color32::WHITE);
            }
            if resp.clicked() {
                picked = Some(format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]));
                ui.close();
            }
        }
    });
    submenu(app, ui, &format!("{menu}.color"), "Color", &entry.response);
    picked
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

/// Lettering that reads on `fill` in any theme: dark on a light fill, light on a dark one. For
/// what is written on a colour the user or the project chose, not on a token of the theme.
pub fn ink(fill: Color32) -> Color32 {
    let luma = 0.299 * f32::from(fill.r()) + 0.587 * f32::from(fill.g()) + 0.114 * f32::from(fill.b());
    if luma > 150.0 { t::TEXT_DARK() } else { t::APP_BAR_TEXT() }
}

/// `color` moved towards white (`amount` > 0) or black (`amount` < 0); -1..1.
pub fn tint(color: Color32, amount: f32) -> Color32 {
    mix(color, if amount >= 0.0 { Color32::WHITE } else { Color32::BLACK }, amount.abs())
}

/// A vertical gradient over `rect`, as a shape.
pub fn shade_shape(rect: Rect, top: Color32, bottom: Color32) -> Shape {
    let mut mesh = egui::Mesh::default();
    for (pos, color) in [(rect.left_top(), top), (rect.right_top(), top), (rect.right_bottom(), bottom), (rect.left_bottom(), bottom)] {
        mesh.colored_vertex(pos, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    Shape::mesh(mesh)
}

/// A vertical gradient over `rect`.
pub fn shade(p: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    p.add(shade_shape(rect, top, bottom));
}

/// A key standing out of the panel, the way hardware buttons do: a contact shadow underneath,
/// a dark seam around it, a face lit from above with a bright upper edge and a shaded lower one.
/// `pressed` pushes it in: the shadow goes and the light reverses.
pub fn raised(p: &egui::Painter, rect: Rect, radius: f32, color: Color32, pressed: bool) {
    if !pressed {
        p.rect_filled(rect.translate(vec2(0.0, 1.5)), radius, Color32::from_black_alpha(64));
    }
    p.rect_filled(rect, radius, t::BORDER());
    let face = rect.shrink(1.0);
    p.rect_filled(face, (radius - 1.0).max(0.0), color);
    let (top, bottom) = if pressed { (tint(color, -0.26), tint(color, -0.04)) } else { (tint(color, 0.2), tint(color, -0.2)) };
    let body = face.shrink2(vec2(radius * 0.45, 0.0));
    if body.height() > 2.0 && body.width() > 1.0 {
        shade(p, body, top, bottom);
    }
    if !pressed && face.height() > 7.0 {
        let inset = radius * 0.7;
        p.line_segment([face.left_top() + vec2(inset, 0.5), face.right_top() + vec2(-inset, 0.5)], line(tint(color, 0.42)));
        p.line_segment([face.left_bottom() + vec2(inset, -0.5), face.right_bottom() + vec2(-inset, -0.5)], line(tint(color, -0.34)));
    }
}

/// The shapes of a recess cut into the panel: a dark well, the shadow its upper lip casts into
/// it, a seam, and light catching the lower lip.
pub fn sunken_shapes(rect: Rect, radius: f32, color: Color32) -> Vec<Shape> {
    let inner = rect.shrink(1.0);
    let lip = Rect::from_min_size(inner.min, vec2(inner.width(), 6.0f32.min(inner.height())));
    vec![
        Shape::line_segment([rect.left_bottom() + vec2(radius, 1.0), rect.right_bottom() + vec2(-radius, 1.0)], line(Color32::from_white_alpha(34))),
        Shape::rect_filled(rect, radius, color),
        shade_shape(lip.shrink2(vec2(radius * 0.4, 0.0)), Color32::from_black_alpha(120), Color32::TRANSPARENT),
        Shape::rect_stroke(rect, radius, line(tint(t::BORDER(), -0.25)), StrokeKind::Inside),
    ]
}

/// A recess in the panel (see [`sunken_shapes`]).
pub fn sunken(p: &egui::Painter, rect: Rect, radius: f32, color: Color32) {
    p.extend(sunken_shapes(rect, radius, color));
}

/// A rotary knob over a normalised value, drawn as hardware: a shadow on the panel, a bezel lit
/// from above, a dished cap and a white pointer. Returns the new value while dragged;
/// double-click resets.
pub fn knob(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, value: f32, default: f32, hint: &str) -> Option<f32> {
    let resp = hit(app, ui, id, rect, Sense::click_and_drag(), hint);
    let p = ui.painter();
    let (c, r) = (rect.center(), rect.width().min(rect.height()) * 0.5 - 1.0);
    let near = hover(p, &resp);
    let body = tint(t::KNOB(), 0.16 * near);
    p.circle_filled(c + vec2(0.0, 2.0), r + 0.5, Color32::from_black_alpha(85));
    p.circle_filled(c, r, t::BORDER());
    // Bezel: bright where the light lands, dark underneath.
    p.circle_filled(c, r - 1.0, tint(body, -0.38));
    p.circle_filled(c - vec2(0.0, 0.9), r - 1.3, tint(body, 0.34));
    // Cap, dished: darker towards the lower rim, a soft sheen above centre.
    let cap = r - 2.4;
    p.circle_filled(c, cap, tint(body, -0.16));
    p.circle_filled(c - vec2(0.0, cap * 0.1), cap * 0.92, body);
    p.circle_filled(c - vec2(cap * 0.16, cap * 0.3), cap * 0.46, tint(body, 0.12));
    let angle = (-225.0 + value.clamp(0.0, 1.0) * 270.0).to_radians();
    let dir = vec2(angle.cos(), angle.sin());
    p.line_segment([c + dir * (cap * 0.3) + vec2(0.0, 0.8), c + dir * (cap - 0.5) + vec2(0.0, 0.8)], Stroke::new(2.0, Color32::from_black_alpha(90)));
    p.line_segment([c + dir * (cap * 0.3), c + dir * (cap - 0.5)], Stroke::new(1.8, t::KNOB_MARK()));
    // While the pointer is on it, the knob shows its travel as a lit arc around the bezel.
    if near > 0.02 {
        let sweep = |v: f32| (-225.0 + v * 270.0).to_radians();
        let arc: Vec<Pos2> = (0..=18).map(|i| sweep(value.clamp(0.0, 1.0) * i as f32 / 18.0)).map(|a| c + vec2(a.cos(), a.sin()) * (r + 1.5)).collect();
        p.add(Shape::line(arc, Stroke::new(1.5, t::ACCENT().gamma_multiply(near))));
    }
    access(app, ui, resp.id, |node| focus::slider(node, value, None));
    if resp.double_clicked() {
        return Some(default);
    }
    if let Some(nudge) = app.focus.nudge(ui, &resp) {
        return Some(nudge.of(value, default));
    }
    drag_amount(ui, &resp, 140.0).map(|d| (value + d).clamp(0.0, 1.0))
}

/// Paints an indicator lamp set into the panel: a socket whose lower lip catches the light, and
/// a lens that glows and shows a highlight when lit.
pub fn light(p: &egui::Painter, center: Pos2, radius: f32, color: Color32, on: bool) {
    lamp(p, center, radius, color, f32::from(on));
}

/// [`light`] at any brightness: `level` is 0 (off) to 1 (lit), for a lamp that fades.
pub fn lamp(p: &egui::Painter, center: Pos2, radius: f32, color: Color32, level: f32) {
    p.circle_filled(center + vec2(0.0, 0.9), radius + 2.0, Color32::from_white_alpha(36));
    p.circle_filled(center, radius + 1.8, tint(t::BORDER(), -0.3));
    if level > 0.0 {
        let lens = mix(t::LED_OFF(), color, level);
        p.circle_filled(center, radius + 4.5, color.gamma_multiply(0.1 * level));
        p.circle_filled(center, radius + 3.0, color.gamma_multiply(0.14 * level));
        p.circle_filled(center, radius, tint(lens, -0.18));
        p.circle_filled(center - vec2(0.0, radius * 0.1), radius * 0.86, lens);
        p.circle_filled(center - vec2(radius * 0.22, radius * 0.34), radius * 0.36, tint(lens, 0.65 * level));
    } else {
        p.circle_filled(center, radius, t::LED_OFF());
        p.circle_filled(center - vec2(radius * 0.22, radius * 0.34), radius * 0.3, tint(t::LED_OFF(), 0.16));
    }
}

/// A small round on/off light. Returns the click response.
pub fn led(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, on: bool, hint: &str) -> Response {
    // The lamp is small; what answers to the pointer around it is not.
    let resp = hit(app, ui, id, rect.expand2(((egui::Vec2::splat(MIN_HIT) - rect.size()) / 2.0).max(egui::Vec2::ZERO)), Sense::click(), hint);
    access(app, ui, resp.id, |node| {
        node.set_role(Role::Switch);
        node.set_toggled(on.into());
    });
    let p = ui.painter();
    let radius = rect.width().min(rect.height()) * 0.5 - 2.5;
    // A ring wakes around the lamp under the pointer; pressing dims it for an instant.
    let near = hover(p, &resp);
    if near > 0.02 {
        p.circle_stroke(rect.center(), radius + 3.0, Stroke::new(1.0, t::TEXT().gamma_multiply(0.5 * near)));
    }
    light(p, rect.center(), if resp.is_pointer_button_down_on() { radius - 0.7 } else { radius }, t::LED(), on);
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
    Metronome,
    Undo,
    Redo,
    Panic,
    Draw,
    Paint,
    Delete,
    Mute,
    Slice,
    Select,
    Follow,
}

pub use loopcraft_engine::views::Tool;

/// The glyph of an editor's tool.
pub fn tool_icon(tool: Tool) -> Icon {
    match tool {
        Tool::Draw => Icon::Draw,
        Tool::Paint => Icon::Paint,
        Tool::Delete => Icon::Delete,
        Tool::Mute => Icon::Mute,
        Tool::Slice => Icon::Slice,
        Tool::Select => Icon::Select,
    }
}

/// Where a tool touches the grid, in its glyph's -1..1 square.
fn tool_tip(tool: Tool) -> egui::Vec2 {
    match tool {
        Tool::Draw => vec2(-0.8, 0.8),
        Tool::Paint => BRUSH_TIP,
        _ => egui::Vec2::ZERO,
    }
}

/// Original line-art glyphs, drawn from primitives.
/// Where the bristles of [`brush`] end, in its -1..1 square.
pub const BRUSH_TIP: egui::Vec2 = vec2(-0.57, 0.57);

/// A flat paintbrush, bristles down and to the left: the paint tool.
pub fn brush(p: &egui::Painter, rect: Rect, color: Color32) {
    let (c, s) = (rect.center(), rect.width().min(rect.height()) * 0.5);
    // Drawn upright, then turned an eighth of a turn.
    let turn = s * std::f32::consts::FRAC_1_SQRT_2;
    let at = |x: f32, y: f32| pos2(c.x + (x - y) * turn, c.y + (x + y) * turn);
    let quad = |x: f32, top: f32, foot: f32, bottom: f32| vec![at(-x, top), at(x, top), at(foot, bottom), at(-foot, bottom)];
    p.add(Shape::convex_polygon(quad(0.13, -1.0, 0.13, -0.2), color, Stroke::NONE));
    p.add(Shape::closed_line(quad(0.5, -0.2, 0.5, 0.08), Stroke::new(1.5, color)));
    p.add(Shape::convex_polygon(quad(0.5, 0.16, 0.42, 0.8), color, Stroke::NONE));
}

/// The pointer as the tool in hand: hides the system cursor and paints the tool's glyph with its
/// tip on the pointer.
pub fn tool_cursor(ui: &Ui, pos: Pos2, tool: Tool) {
    const HALF: f32 = 12.0;
    ui.ctx().set_cursor_icon(egui::CursorIcon::None);
    let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("tool-cursor")));
    let rect = Rect::from_center_size(pos - tool_tip(tool) * HALF, egui::Vec2::splat(HALF * 2.0));
    // A shadow under it, so it reads on clips of any colour.
    icon(&p, tool_icon(tool), rect.translate(vec2(1.0, 1.0)), t::TEXT_DARK());
    icon(&p, tool_icon(tool), rect, t::TEXT());
}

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
    let seg = |a: Pos2, b: Pos2| {
        p.line_segment([a, b], stroke);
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
        Icon::Metronome => {
            p.add(Shape::closed_line(vec![at(-0.25, -0.7), at(0.25, -0.7), at(0.6, 0.7), at(-0.6, 0.7)], stroke));
            p.line_segment([at(0.0, 0.45), at(0.45, -0.5)], stroke);
        }
        Icon::Undo | Icon::Redo => {
            // An arc over the top with an arrowhead where it lands.
            let side = if icon == Icon::Undo { -1.0 } else { 1.0 };
            let arc: Vec<Pos2> =
                (0..=12).map(|i| std::f32::consts::PI * (1.0 + i as f32 / 12.0)).map(|a| at(-side * 0.55 * a.cos(), 0.2 + 0.6 * a.sin())).collect();
            p.add(Shape::line(arc, stroke));
            poly(&[at(side * 0.95, 0.05), at(side * 0.2, 0.05), at(side * 0.58, 0.7)]);
        }
        Icon::Panic => {
            p.circle_stroke(c, s * 0.75, stroke);
            p.line_segment([at(-0.5, -0.5), at(0.5, 0.5)], stroke);
        }
        Icon::Plus => {
            bar(-0.5, -0.09, 0.5, 0.09);
            bar(-0.09, -0.5, 0.09, 0.5);
        }
        // A pencil, point down.
        Icon::Draw => {
            p.add(Shape::closed_line(vec![at(0.4, -0.8), at(0.8, -0.4), at(-0.25, 0.65), at(-0.8, 0.8), at(-0.65, 0.25)], stroke));
            seg(at(-0.65, 0.25), at(-0.25, 0.65));
        }
        Icon::Paint => brush(p, rect, color),
        Icon::Delete => {
            seg(at(-0.6, -0.6), at(0.6, 0.6));
            seg(at(-0.6, 0.6), at(0.6, -0.6));
        }
        // A loudspeaker, crossed out.
        Icon::Mute => {
            p.add(Shape::closed_line(vec![at(-0.9, -0.25), at(-0.5, -0.25), at(-0.05, -0.7), at(-0.05, 0.7), at(-0.5, 0.25), at(-0.9, 0.25)], stroke));
            seg(at(0.3, -0.3), at(0.9, 0.3));
            seg(at(0.3, 0.3), at(0.9, -0.3));
        }
        // A clip or a note cut in two by a blade.
        Icon::Slice => {
            bar(-0.9, -0.3, -0.3, 0.3);
            bar(0.3, -0.3, 0.9, 0.3);
            seg(at(0.0, -0.85), at(0.0, 0.85));
        }
        // The corners of a selection box.
        Icon::Select => {
            for (x, y) in [(-0.8, -0.65), (0.8, -0.65), (0.8, 0.65), (-0.8, 0.65)] {
                seg(at(x, y), at(x * 0.35, y));
                seg(at(x, y), at(x, y * 0.25));
            }
        }
        // A playhead with an arrow running after it.
        Icon::Follow => {
            poly(&[at(-0.95, -0.85), at(-0.25, -0.85), at(-0.6, -0.3)]);
            seg(at(-0.6, -0.3), at(-0.6, 0.85));
            seg(at(-0.1, 0.3), at(0.9, 0.3));
            seg(at(0.5, -0.1), at(0.9, 0.3));
            seg(at(0.5, 0.7), at(0.9, 0.3));
        }
    }
}

/// How far the pointer's presence has eased in on a control, 0..1: hover lights up over a tenth
/// of a second instead of snapping.
pub fn hover(p: &egui::Painter, resp: &Response) -> f32 {
    p.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered() || resp.dragged(), t::motion(0.1))
}

/// A push-button face: raised, brighter under the pointer, pushed in while held; amber when
/// `active`.
pub fn button_face(p: &egui::Painter, rect: Rect, resp: &Response, color: Color32, active: bool) {
    // A lit key is a pressed one to a screen reader.
    if active {
        p.ctx().accesskit_node_builder(resp.id, |node| node.set_toggled(true.into()));
    }
    let color = if active { t::ACCENT() } else { color };
    raised(p, rect, 3.0, tint(color, 0.14 * hover(p, resp)), resp.is_pointer_button_down_on());
}

/// A toolbar button with an icon: a dark key that lights amber when `active`.
pub fn icon_button(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, glyph: Icon, active: bool, color: Color32, hint: &str) -> Response {
    let resp = hit(app, ui, id, rect, Sense::click(), hint);
    let p = ui.painter();
    button_face(p, rect, &resp, t::BUTTON(), active);
    let glyph_rect = Rect::from_center_size(rect.center(), egui::Vec2::splat(rect.width().min(rect.height()) * 0.56))
        .translate(vec2(0.0, if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 }));
    icon(p, glyph, glyph_rect, if active { t::TEXT_DARK() } else { color });
    resp
}

/// A key in an editor's tool strip with its glyph (when it has one; the caller paints a caption),
/// lit while `active`.
pub fn strip_button(app: &mut LoopcraftApp, ui: &Ui, p: &egui::Painter, id: &str, rect: Rect, glyph: Option<Icon>, active: bool, hint: &str) -> Response {
    let resp = hit(app, ui, id, rect, Sense::click(), hint);
    button_face(p, rect, &resp, t::BUTTON(), active);
    if let Some(glyph) = glyph {
        icon(p, glyph, Rect::from_center_size(rect.center(), egui::Vec2::splat(12.0)), if active { t::TEXT_DARK() } else { t::TEXT() });
    }
    resp
}

/// A push button with a caption, amber when `active`. Returns whether it was clicked.
pub fn text_button(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, caption: &str, active: bool, hint: &str) -> bool {
    let resp = hit(app, ui, id, rect, Sense::click(), hint);
    let p = ui.painter();
    button_face(p, rect, &resp, t::BUTTON(), active);
    access(app, ui, resp.id, |node| node.set_label(caption));
    let down = vec2(0.0, if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 });
    p.text(rect.center() + down, Align2::CENTER_CENTER, caption, t::display(12.0), if active { t::TEXT_DARK() } else { t::TEXT() });
    resp.clicked()
}

/// The mark of something that drops a list down: a small triangle, point down, around `centre`.
/// Drawn, as every symbol the bundled font may lack is.
pub fn caret(p: &egui::Painter, centre: Pos2, color: Color32) {
    p.add(Shape::convex_polygon(vec![centre + vec2(-4.0, -2.5), centre + vec2(4.0, -2.5), centre + vec2(0.0, 2.5)], color, Stroke::NONE));
}

/// A drop-down showing `shown`: a click lists `options` with the `current` one marked, and the
/// one picked is returned. Each entry registers as `<id>.<n>`.
pub fn dropdown(app: &mut LoopcraftApp, ui: &Ui, id: &str, rect: Rect, shown: &str, options: &[&str], current: Option<usize>, hint: &str) -> Option<usize> {
    let resp = hit(app, ui, id, rect, Sense::click(), hint);
    let p = ui.painter();
    button_face(p, rect, &resp, t::BUTTON(), false);
    access(app, ui, resp.id, |node| {
        node.set_role(Role::ComboBox);
        node.set_value(shown);
    });
    label(p, Rect::from_min_max(rect.min + vec2(8.0, 0.0), rect.max - vec2(20.0, 0.0)), shown, 12.0, t::TEXT());
    caret(p, rect.right_center() - vec2(12.0, 0.0), t::TEXT_DIM());
    let mut picked = None;
    egui::Popup::menu(&resp).show(|ui| {
        for (n, name) in options.iter().enumerate() {
            let item = ui.selectable_label(current == Some(n), *name);
            app.register_in(ui, &format!("{id}.{n}"), item.rect);
            app.focus.entry(&item, name, focus::Menu::Item);
            if item.clicked() {
                picked = Some(n);
                ui.close();
            }
        }
    });
    picked
}

/// A thin scroll bar in `rail` (lying down when it is wider than tall): the thumb is the `page` on
/// screen, `at` into the `total`. Returns where dragging the thumb or clicking the rail puts `at`.
pub fn scrollbar(app: &mut LoopcraftApp, ui: &Ui, p: &egui::Painter, id: &str, rail: Rect, at: f32, page: f32, total: f32, hint: &str) -> Option<f32> {
    let resp = hit(app, ui, id, rail, Sense::click_and_drag(), hint);
    let flat = rail.width() > rail.height();
    let (from, len) = if flat { (rail.left(), rail.width().max(1.0)) } else { (rail.top(), rail.height().max(1.0)) };
    let total = total.max(page).max(1.0);
    let travel = (total - page).max(1.0);
    access(app, ui, resp.id, |node| {
        focus::slider(node, at / travel, None);
        node.set_role(Role::ScrollBar);
    });
    // With the keyboard on it, an arrow turns a tenth of a page: Right goes on, and so does Down.
    if let Some(nudge) = app.focus.nudge(ui, &resp) {
        let on = if flat { 1.0 } else { -1.0 };
        let to = nudge.pixels().map_or_else(|| nudge.of(at / travel, 0.0) * travel, |pixels| at + on * pixels / 20.0 * page);
        return Some(to.clamp(0.0, total - page));
    }
    let along = |a: f32, b: f32| if flat { Rect::from_x_y_ranges(a..=b, rail.y_range()) } else { Rect::from_x_y_ranges(rail.x_range(), a..=b) };
    p.rect_filled(rail, 0.0, t::INSET());
    let thumb = along(from + len * at / total, from + len * (at + page) / total).shrink(1.5);
    p.rect_filled(thumb, 3.0, t::TEXT_DIM().gamma_multiply(0.45 + 0.35 * hover(p, &resp)));
    let moved = if resp.dragged() {
        let delta = resp.drag_delta();
        Some(at + if flat { delta.x } else { delta.y } / len * total)
    } else {
        // A click on the rail centres the page there.
        resp.interact_pointer_pos().filter(|_| resp.clicked()).map(|pos| (if flat { pos.x } else { pos.y } - from) / len * total - page / 2.0)
    };
    moved.map(|to| to.clamp(0.0, total - page))
}

/// A padlock: a body with a shackle over it.
pub fn padlock(p: &egui::Painter, rect: Rect, color: Color32) {
    let (c, s) = (rect.center(), rect.width().min(rect.height()) * 0.5);
    p.rect_filled(Rect::from_min_max(pos2(c.x - s * 0.75, c.y - s * 0.1), pos2(c.x + s * 0.75, c.y + s)), 1.5, color);
    let shackle: Vec<Pos2> =
        (0..=8).map(|i| std::f32::consts::PI * (1.0 + i as f32 / 8.0)).map(|a| c + vec2(a.cos() * s * 0.45, -s * 0.1 + a.sin() * s * 0.8)).collect();
    p.add(Shape::line(shackle, Stroke::new(1.5, color)));
}

/// Height of a line in the scrolling lists.
pub const LINE: f32 = 24.0;

/// A scrolling list of `count` lines in `area`; `line` paints the nth into its rect. Only the
/// lines on screen are laid out.
pub fn list(app: &mut LoopcraftApp, ui: &mut Ui, id: &str, area: Rect, count: usize, mut line: impl FnMut(&mut LoopcraftApp, &Ui, usize, Rect)) {
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt(id));
    ui.set_clip_rect(area);
    ui.spacing_mut().item_spacing.y = 0.0;
    egui::ScrollArea::vertical().auto_shrink(false).show_rows(&mut ui, LINE, count, |ui, range| {
        for n in range {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::hover());
            // The scroll bar keeps its own strip.
            line(app, ui, n, rect.with_max_x(rect.right() - 10.0));
        }
    });
}

/// A recessed display showing `text` (tempo, song position, pattern name), behind glass.
pub fn lcd(p: &egui::Painter, rect: Rect, text: &str, size: f32, color: Color32, align: Align2) {
    sunken(p, rect, 3.0, t::INSET_DARK());
    let inner = rect.shrink2(vec2(6.0, 0.0));
    let clipped = p.with_clip_rect(rect);
    clipped.text(align.pos_in_rect(&inner) + vec2(0.0, 1.0), align, text, t::display(size), Color32::from_black_alpha(110));
    clipped.text(align.pos_in_rect(&inner), align, text, t::display(size), color);
    let glass = Rect::from_min_max(rect.min + vec2(2.0, 1.5), pos2(rect.right() - 2.0, rect.center().y));
    shade(p, glass, Color32::from_white_alpha(16), Color32::from_white_alpha(3));
}

/// Text clipped to `rect`, left-aligned and vertically centred.
pub fn label(p: &egui::Painter, rect: Rect, text: &str, size: f32, color: Color32) {
    p.with_clip_rect(rect).text(rect.left_center(), Align2::LEFT_CENTER, text, font(size), color);
}

/// How far up a meter `db` reads: -48 dB..+6 dB over the height, so 0 dB sits at 0.89.
pub fn meter_frac(db: f32) -> f32 {
    ((db + 48.0) / 54.0).clamp(0.0, 1.0)
}

/// A stereo peak meter (levels are linear gain): green, turning amber then red near the top.
pub fn meter(p: &egui::Painter, rect: Rect, levels: [f32; 2]) {
    sunken(p, rect, 1.0, t::FADER_SLOT());
    let inner = rect.shrink(1.0);
    let w = inner.width() / 2.0;
    let y_of = |frac: f32| inner.bottom() - inner.height() * frac;
    let zones =
        [(0.0, 0.7, tint(t::METER_LOW(), -0.3), t::METER_LOW()), (0.7, 0.89, t::METER_LOW(), t::METER_HIGH()), (0.89, 1.0, t::METER_HIGH(), t::RECORD())];
    for (i, level) in levels.into_iter().enumerate() {
        let frac = meter_frac(20.0 * level.max(1e-6).log10());
        let (x0, x1) = (inner.left() + w * i as f32 + 0.5, inner.left() + w * (i as f32 + 1.0) - 0.5);
        for (from, to, low, high) in zones {
            if frac > from {
                let top = frac.min(to);
                shade(p, Rect::from_min_max(pos2(x0, y_of(top)), pos2(x1, y_of(from))), mix(low, high, (top - from) / (to - from)), low);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_cached_is_made_once_and_let_go_a_frame_after_it_was_last_asked_for() {
        let (ctx, mut made) = (egui::Context::default(), 0);
        let mut frame = |ask: bool| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                if ask {
                    let value = cached(ui.ctx(), "test.cached", 7u8, || {
                        made += 1;
                        "made"
                    });
                    assert_eq!(value, "made");
                }
            });
            out.textures_delta.clear();
        };
        for ask in [true, true, true, false, true, true] {
            frame(ask);
        }
        assert_eq!(made, 2, "made once for the frames that ask one after the other, and again after one that did not");
    }

    #[test]
    fn hints_name_the_bound_shortcut_and_menu_labels_become_ids() {
        // The preferences are process-wide and other tests rebind keys: whatever undo is on now.
        let hint = shortcut_hint("Undo", "edit.undo");
        assert!(hint == "Undo" || hint.starts_with("Undo (") && hint.ends_with(')') && hint.len() > "Undo ()".len(), "{hint}");
        assert_eq!(shortcut_hint("Stop", "no.such"), "Stop", "nothing bound: the label alone");
        for (label, id) in [("Rename…", "rename"), ("Fill each 2 steps", "fillEach2Steps"), ("Route to this track only", "routeToThisTrackOnly"), ("", "")] {
            assert_eq!(menu_id(label), id);
        }
        // On every colour a channel or a mixer track can be given, the lettering is the other way bright.
        let bright = |c: Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
        for fill in SWATCHES.map(t::rgb_of).into_iter().chain([Color32::BLACK, Color32::WHITE]) {
            assert!(bright(ink(fill)).abs_diff(bright(fill)) > 250, "{fill:?}");
        }
    }
}
