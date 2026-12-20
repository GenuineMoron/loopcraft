//! The app's glue over the framework's components: the automation ids of menu entries, the colours
//! a channel or a track can be given and the menu that offers them, the installed instruments the
//! Add menus offer, an editor's own snap picker, and the one way a tool window is configured.

use craft::color_ui::ui::SwatchPalette;
use craft::theme::{Contrast, Rgba, Srgba};
use craft::ui::contract::{Bind, Entry, Props as _, Show as _};
use craft::ui::dialog::Dialog;
use craft::ui::display::Divider;
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::pickers::{Select, SelectLook};
use craft::ui::runtime::env::{Env, Label};
use craft::ui::runtime::focus::Initial;
use craft::ui::style::{StyleCx, SurfaceKind};
use egui::Ui;
use loopcraft_engine::views::Snap;
use loopcraft_project::Rgb;
use serde_json::{Value, json};

/// Speak tenths of a percent without a trailing zero at whole values.
pub(crate) fn percent(part: f32) -> String {
    format!("{}%", (part * 1000.0).round() / 10.0)
}

/// Separate a form from its wells by fill. Keep the enclosing edge when high contrast is on.
pub(crate) fn form_surface(ui: &Ui) -> SurfaceKind {
    if StyleCx::of_env(ui.ctx(), &Env::of(ui)).contrast() == Contrast::High { SurfaceKind::Sunken } else { SurfaceKind::Canvas }
}

/// The choice face in a form. High contrast also covers the system preference.
pub(crate) fn form_choice(ui: &Ui) -> SelectLook {
    if StyleCx::of_env(ui.ctx(), &Env::of(ui)).contrast() == Contrast::High { SelectLook::Field } else { SelectLook::Filled }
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

/// The installed instruments on offer (favourites first, hidden ones left out), under an
/// "Installed" heading, as rows `<menu>.installed.<n>` of the open menu keyed `menu`, `n` the
/// plugin's place in the full list; nothing when there are none. Returns the `plugin` that
/// `plugin.addInstalled` takes for the row run: its format, path and id, which still name it if a
/// scan replaces the list in between.
pub fn installed_instruments(ui: &mut Ui, menu: &str) -> Option<Value> {
    let offered: Vec<_> = loopcraft_engine::hosting::offered().into_iter().filter(|(_, f)| f.instrument).collect();
    if offered.is_empty() {
        return None;
    }
    let _ = Divider::horizontal().show(ui);
    let _ = MenuItem::heading("Installed").show(ui);
    let mut picked = None;
    for (n, f) in offered {
        if MenuItem::new(f.name.clone()).automation_key(format!("{menu}.installed.{n}")).show(ui).ran {
            picked = Some(json!({"format": f.format, "path": f.path, "id": f.id}));
        }
    }
    picked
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

/// The settings an editor's own snap picker offers after Main.
const SNAPS: [Snap; 5] = [Snap::Auto, Snap::Step, Snap::Beat, Snap::Bar, Snap::None];

/// An editor's own snap picker keyed `key`, its entries `<key>.0` (Main, shown as "Main: <main>"
/// while `local` is `None` and the editor follows the toolbar's `main`) to `<key>.5`. Returns the
/// pick (`Some(None)` for Main) for the caller to run as `<key> {snap}`: the picker and its command
/// share an id.
pub(crate) fn snap_picker(ui: &mut Ui, key: &str, main: Snap, local: Option<Snap>) -> Option<Option<Snap>> {
    let entries: Vec<Entry<usize>> = std::iter::once(Entry::new(0, "Main").closed_label(format!("Main: {}", main.label())).key("0"))
        .chain(SNAPS.iter().enumerate().map(|(n, snap)| Entry::new(n + 1, snap.label()).key((n + 1).to_string())))
        .collect();
    let current = local.and_then(|snap| SNAPS.iter().position(|s| *s == snap)).map_or(0, |at| at + 1);
    let picked = Select::new("Snap", Bind::given(current), &entries)
        .automation_key(key.to_owned())
        .tooltip("Snap in this window: a grid of its own, or Main to follow the toolbar's")
        .show(ui);
    picked.value().map(|n| n.checked_sub(1).and_then(|at| SNAPS.get(at)).copied())
}

/// A tool window as all of them are: modeless (the workspace behind it stays live), titled `title`,
/// keyed `key` for agents, open while `open` is, with a close action in its title row, and not
/// resizable. Its body scrolls when it is taller than the room the window has, so on a large
/// interface scale or a small app window every control stays in reach. It sets no first place, so
/// it opens in the middle of the window; a caller whose window opens elsewhere passes
/// `Dialog::first_place`. The caller adds a footer or buttons and shows it.
pub fn tool_window<'a>(key: &str, title: &str, open: &'a mut bool) -> Dialog<'a> {
    // Modeless: no field takes the focus as the window opens (Escape would only leave it); the window's first
    // control does, so Escape closes the window. A window that opens to be typed in asks for its field.
    Dialog::new(title.to_owned()).modeless().resizable(false).opened(Bind::bound(open)).automation_key(key.to_owned()).initial_focus(Initial::Control)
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
