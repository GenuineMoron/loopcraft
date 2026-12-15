//! The app's glue over the framework's components: the automation ids of menu entries, the colours
//! a channel or a track can be given and the menu that offers them, and the one way a tool window
//! is configured.

use craft::color_ui::ui::SwatchPalette;
use craft::theme::{Rgba, Srgba};
use craft::ui::contract::{Bind, Props as _};
use craft::ui::dialog::Dialog;
use craft::ui::menu::Menu;
use craft::ui::runtime::env::Label;
use egui::Ui;
use loopcraft_project::Rgb;

<<<<<<< HEAD
=======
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

/// A group of controls as assistive technology is told of one (a channel rack row, a mixer strip, a
/// window's page): the controls registered through the `Ui` this returns are its children in the
/// tree, so their names say only what they are within it ("Volume" in the group "Kick, channel 1").
/// `salt` tells it from its siblings; `name` runs only while a screen reader is listening. The
/// group lays nothing out: `ui` goes on where it was, and automation ids are the controls' own.
pub fn group(app: &LoopcraftApp, ui: &mut Ui, salt: egui::Id, rect: Rect, name: impl FnOnce() -> String) -> Ui {
    let group = ui.new_child(egui::UiBuilder::new().id_salt(salt).max_rect(rect));
    // The tree knows a `Ui` by its unique id.
    access(app, &group, group.unique_id(), |node| {
        node.set_role(Role::Group);
        node.set_label(name());
        node.set_bounds(focus::bounds(rect));
    });
    group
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
    menu_entry(app, ui, menu, item, label, MenuRow::new(label), enabled)
}

/// [`menu_item`] for an entry that is more than its label (a shortcut, a tick, lettering of its
/// own): `row` is drawn as it comes, and `label` is what the keyboard finds it by.
pub fn menu_entry(app: &mut LoopcraftApp, ui: &mut Ui, menu: &str, item: &str, label: &str, row: MenuRow<'_>, enabled: bool) -> bool {
    let button = ui.add_enabled_ui(enabled, |ui| menu_row(ui, row, Sense::click())).inner;
    app.register_in(ui, &format!("{menu}.{item}"), button.rect);
    access(app, ui, button.id, |node| node.set_role(Role::MenuItem));
    // In a scroll area it is read where the area starts, wherever it has been scrolled to.
    let scrolled = ui.stack().iter().any(|above| above.kind() == Some(egui::UiKind::ScrollArea));
    app.focus.entry_at(&button, label, focus::Menu::Item, if scrolled { ui.clip_rect().min } else { button.rect.min });
    // The keyboard can move to an entry a scroll area has out of sight: it is brought into sight.
    if button.gained_focus() {
        button.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
    }
    if button.clicked() {
        ui.close();
    }
    button.clicked()
}

/// A row `item` of a long list in an open menu that makes only the rows in sight
/// (`ScrollArea::show_rows`): a [`menu_item`] whose keyboard the list moves itself
/// ([`focus::Menu::Row`]). Lay it out under an id of the row's own (`Ui::push_id`), so that it
/// keeps the keyboard as the list scrolls. Returns its response.
pub fn list_item(app: &mut LoopcraftApp, ui: &mut Ui, menu: &str, item: &str, label: &str) -> Response {
    let row = menu_row(ui, MenuRow::new(label), Sense::click());
    app.register_in(ui, &format!("{menu}.{item}"), row.rect);
    access(app, ui, row.id, |node| node.set_role(Role::MenuItem));
    app.focus.entry(&row, label, focus::Menu::Row);
    if row.clicked() {
        ui.close();
    }
    row
}

/// The entry `entry` of an open menu opens a submenu (it is what [`sub_menu`] gave back there):
/// registers it as `id`, and tells the keyboard of it.
pub fn submenu(app: &mut LoopcraftApp, ui: &Ui, id: &str, label: &str, entry: &Response) {
    app.register_in(ui, id, entry.rect);
    app.focus.entry(entry, label, focus::Menu::Sub);
}

/// An entry of an open menu that opens the submenu `content` while the pointer is on it (or it is
/// clicked); register it with [`submenu`].
pub fn sub_menu(ui: &mut Ui, label: &str, content: impl FnOnce(&mut Ui)) -> Response {
    let entry = menu_row(ui, MenuRow::new(label).sub(), Sense::click());
    egui::containers::menu::SubMenu::new().show(ui, &entry, content);
    entry
}

/// What a menu row shows before its label: nothing, a tick (when on) or a radio dot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    None,
    Tick(bool),
    Radio(bool),
}

/// One row of a menu, a context menu or a drop-down list ([`menu_row`]).
pub struct MenuRow<'a> {
    pub label: egui::WidgetText,
    pub shortcut: &'a str,
    pub mark: Mark,
    /// It opens a submenu: an arrow at its right end.
    pub sub: bool,
}

impl<'a> MenuRow<'a> {
    pub fn new(label: impl Into<egui::WidgetText>) -> Self {
        MenuRow { label: label.into(), shortcut: "", mark: Mark::None, sub: false }
    }

    pub fn shortcut(self, shortcut: &'a str) -> Self {
        MenuRow { shortcut, ..self }
    }

    pub fn mark(self, mark: Mark) -> Self {
        MenuRow { mark, ..self }
    }

    pub fn sub(self) -> Self {
        MenuRow { sub: true, ..self }
    }
}

/// The measures of a menu row: its height; where its label starts and how far from the right
/// end it is cut off; the right margin of its shortcut (on a row with a submenu, and on any
/// other); the middle of its tick or radio from the left, and of its submenu arrow from the right.
pub const MENU_ROW_H: f32 = 22.0;
pub const MENU_LABEL_X: f32 = 20.0;
pub const MENU_LABEL_CLIP: f32 = 24.0;
pub const MENU_SHORTCUT_PAD: (f32, f32) = (16.0, 8.0);
pub const MENU_MARK_X: f32 = 10.0;
pub const MENU_ARROW_X: f32 = 11.0;

/// A row of any menu: the label in the body size from 20 px in, cut off 24 px from the right end; its
/// shortcut in italics at the right; a tick or a radio dot before it, or a submenu's arrow after
/// it; and under the pointer (or the keyboard, or with its submenu open) a rounded bar inset from
/// the sides. Dimmed in a disabled `ui`. As wide as it needs, or as the menu when that is wider.
pub fn menu_row(ui: &mut Ui, row: MenuRow<'_>, sense: Sense) -> Response {
    let label = row.label.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, font(t::BODY));
    let shortcut = (!row.shortcut.is_empty()).then(|| {
        let mut job = egui::text::LayoutJob::default();
        job.append(row.shortcut, 0.0, egui::TextFormat { font_id: font(t::BODY), color: t::TEXT_DIM(), italics: true, ..Default::default() });
        ui.painter().layout_job(job)
    });
    let pad = if row.sub { MENU_SHORTCUT_PAD.0 } else { MENU_SHORTCUT_PAD.1 };
    let wide = MENU_LABEL_X + label.size().x + MENU_LABEL_CLIP + shortcut.as_ref().map_or(0.0, |s| s.size().x + pad);
    let (rect, resp) = ui.allocate_at_least(vec2(wide, MENU_ROW_H), sense);
    let enabled = ui.is_enabled();
    let text = label.text().to_string();
    resp.widget_info(|| match row.mark {
        Mark::Tick(on) | Mark::Radio(on) => egui::WidgetInfo::selected(egui::WidgetType::Button, enabled, on, &text),
        Mark::None => egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, &text),
    });
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let open = row.sub
        && egui::containers::menu::MenuState::from_ui(ui, |state, _| state.open_item == Some(egui::containers::menu::SubMenu::id_from_widget_id(resp.id)));
    let p = ui.painter();
    if enabled && (resp.hovered() || resp.has_focus() || open) {
        p.rect_filled(rect.shrink2(vec2(3.0, 0.0)), 4.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let ink = if enabled { t::TEXT() } else { t::TEXT_DIM().gamma_multiply(0.6) };
    let y = rect.center().y;
    p.with_clip_rect(rect.with_max_x(rect.right() - MENU_LABEL_CLIP)).galley(pos2(rect.left() + MENU_LABEL_X, y - label.size().y / 2.0), label, ink);
    if let Some(shortcut) = shortcut {
        p.galley(pos2(rect.right() - pad - shortcut.size().x, y - shortcut.size().y / 2.0), shortcut, ink);
    }
    let mark = pos2(rect.left() + MENU_MARK_X, y);
    match row.mark {
        Mark::Tick(true) => {
            p.add(Shape::line(vec![mark + vec2(-3.0, 0.0), mark + vec2(-1.0, 2.5), mark + vec2(3.0, -2.5)], Stroke::new(1.5, ink)));
        }
        Mark::Radio(true) => {
            p.circle_filled(mark, 3.0, ink);
        }
        Mark::Radio(false) => {
            p.circle_stroke(mark, 3.5, Stroke::new(1.0, ink));
        }
        Mark::Tick(false) | Mark::None => {}
    }
    if row.sub {
        let tip = pos2(rect.right() - MENU_ARROW_X + 1.75, y);
        p.add(Shape::line(vec![tip + vec2(-3.5, -3.5), tip, tip + vec2(-3.5, 3.5)], Stroke::new(1.2, ink)));
    }
    resp
}

/// A section's header in a menu: 12 px lettering, dim, lined up with the labels.
pub fn menu_header(ui: &mut Ui, text: &str) {
    let (rect, _) = ui.allocate_at_least(vec2(MENU_LABEL_X + 60.0, 18.0), Sense::hover());
    ui.painter().text(rect.left_center() + vec2(MENU_LABEL_X, 1.0), Align2::LEFT_CENTER, text, font(12.0), t::TEXT_DIM());
}

/// The installed instruments on offer (favourites first, hidden ones left out), under a header,
/// as entries `<menu>.installed.<n>` of a menu, `n` the plugin's place in the full list. Lay it out
/// in [`menu_scroll`] with the entries above it, so that a long list can be reached. Returns the `plugin` that
/// `plugin.addInstalled` takes for the one clicked: its format, path and id, which still name it
/// if a scan replaces the list in between.
pub fn installed_instruments(app: &mut LoopcraftApp, ui: &mut Ui, menu: &str) -> Option<serde_json::Value> {
    let offered: Vec<_> = loopcraft_engine::hosting::offered().into_iter().filter(|(_, f)| f.instrument).collect();
    if offered.is_empty() {
        return None;
    }
    ui.separator();
    menu_header(ui, "Installed");
    let mut picked = None;
    for (n, f) in offered {
        if menu_item(app, ui, menu, &format!("installed.{n}"), &f.name, true) {
            picked = Some(serde_json::json!({"format": f.format, "path": f.path, "id": f.id}));
        }
    }
    picked
}

/// The rest of an open menu, `body`, in a scroll area no taller than the room the window leaves
/// it, so that every entry of a long menu can be reached at any window size and interface scale.
/// (A menu is kept inside the window; what is taller than the window is cut off.)
pub fn menu_scroll<R>(ui: &mut Ui, id: &str, body: impl FnOnce(&mut Ui) -> R) -> R {
    // The window's height, less what the menu shows above this and its frame and margins.
    let above = ui.cursor().top() - ui.min_rect().top();
    let room = (ui.ctx().content_rect().height() - above - 24.0).max(MENU_ROW_H * 3.0);
    egui::ScrollArea::vertical().id_salt((id, "scroll")).max_height(room).show(ui, body).inner
}

>>>>>>> 0af1bfcd1e28567f1970bfdafb92eea58a83d032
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

/// What a screen reader and a swatch's tooltip call each of the [`SWATCHES`], in their order.
const SWATCH_NAMES: [&str; 12] = ["Red", "Orange", "Ochre", "Olive", "Green", "Teal", "Blue", "Indigo", "Violet", "Plum", "Slate", "Brown"];

/// How many swatches stand in a row of the colour menu: the twelve make two rows of six.
const SWATCHES_PER_ROW: usize = 6;

/// A colour of the project as the framework's colour.
pub(crate) fn srgba_of(rgb: Rgb) -> Srgba {
    Srgba::from(Rgba::rgb(rgb[0], rgb[1], rgb[2]))
}

/// The "Color…" entry of the right-click menu `menu` (keyed `<menu>.color`): a submenu holding the
/// [`SWATCHES`] in rows of six, the `current` one selected. Returns the one picked, as the
/// `#rrggbb` the commands take; a pick of the colour already set returns it too, as a click on it
/// did, and the command finds nothing to change.
pub fn color_menu(ui: &mut Ui, menu: &str, current: Rgb) -> Option<String> {
    let swatches: Vec<(Label, Srgba)> = SWATCH_NAMES.iter().zip(SWATCHES).map(|(name, rgb)| (Label::from(*name), srgba_of(rgb))).collect();
    // The swatch is chosen by its place, so two swatches of one colour could never both show selected.
    let selected = SWATCHES.iter().position(|rgb| *rgb == current);
    let mut color = srgba_of(current);
    let mut picked = None;
    let key = format!("{menu}.color");
    let _row = Menu::submenu_row_keyed(ui, "Color…", key.clone(), true, None, |ui, _| {
        // Each cell is keyed `<menu>.color<n>`, its place in the palette.
        let palette = SwatchPalette::new("Color", Bind::bound(&mut color), &swatches).per_row(SWATCHES_PER_ROW).selected_swatch(selected);
        let shown = palette.cell_keys(key.as_str()).show(ui);
        if let Some(rgb) = shown.picked_swatch.and_then(|at| SWATCHES.get(at)) {
            picked = Some(srgba_of(*rgb).to_hex());
            Menu::close_after_pick(ui);
        }
    });
    picked
}

/// `build`'s value, built in a frame of its own. Each call of a builder chain returns a new copy of
/// the component, and a container's copy is some 1.6 KB; built in the statement that shows it, every
/// copy stays in the caller's frame until the statement ends, so while the container's body and
/// everything nested in it run. Built here, the caller holds the finished value alone. A container
/// whose body nests further containers is built this way.
#[inline(never)]
pub(crate) fn built_apart<T>(build: impl FnOnce() -> T) -> T {
    build()
}

/// Runs `show` in a frame of its own. A function called from one place only is folded into its
/// caller, so a dispatch (a match over panels, a run of dialogs) would hold the frames of every
/// part at once, for as long as any one of them runs and whatever it nests. Called through here,
/// each part's frame is on the stack only while that part runs.
#[inline(never)]
pub(crate) fn shown_apart(ui: &mut Ui, show: &mut dyn FnMut(&mut Ui)) {
    show(ui)
}

/// A tool window as all of them are: modeless (the workspace behind it stays live), titled `title`,
/// keyed `key` for agents, open while `open` is, with a close action in its title row, and not
/// resizable. Its body scrolls when it is taller than the room the window has, so on a large
/// interface scale or a small app window every control stays in reach. It sets no first place, so
/// it opens in the middle of the window; a caller whose window opens elsewhere passes
/// `Dialog::first_place`. The caller adds a footer or buttons and shows it.
pub fn tool_window<'a>(key: &str, title: &str, open: &'a mut bool) -> Dialog<'a> {
    Dialog::new(title.to_owned()).modeless().resizable(false).opened(Bind::bound(open)).automation_key(key.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hints_name_the_bound_shortcut_and_menu_labels_become_ids() {
        for (label, id) in [("Rename…", "rename"), ("Fill each 2 steps", "fillEach2Steps"), ("Route to this track only", "routeToThisTrackOnly"), ("", "")] {
            assert_eq!(menu_id(label), id);
        }
    }
}
