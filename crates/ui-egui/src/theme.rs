//! The app's look as framework data: the two library themes (`themes/*.json`) the preferences pick
//! between, the root env the preferences ask for, and the UI font stack. One style (flat faces with
//! tight corners, one accent for what is lit, on, chosen or playing) in three palettes that differ
//! only in colour: Charcoal, the default, cool slate greys with a violet accent (the app icon's
//! colour); Dark, the same deeper towards blue-black; Light, cool light greys with dark lettering
//! and a deeper violet. Nothing is sampled from any other application's screens (AGENTS.md §2).

use std::sync::{Arc, OnceLock};

use craft::audio::ui::meter::MeterLook;
use craft::behavior::MotionMode;
use craft::theme::{ContrastChoice, ModeChoice, ThemeDef, ThemeId};
use craft::timeline::ui::TransportLook;
use craft::ui::fonts::{EmbeddedFace, Emoji, FontRef, LanguageScripts, UiFonts, emoji_icon_font, noto_emoji};
use craft::ui::runtime::drag::DragBadgeLook;
use craft::ui::runtime::env::{RootEnv, Scale};
use loopcraft_engine::Theme;
<<<<<<< HEAD
use loopcraft_engine::prefs::Prefs;
=======

thread_local! {
    /// The UI is drawn on one thread; apps on threads side by side (tests) each have their own.
    static THEME: Cell<Theme> = const { Cell::new(Theme::Charcoal) };
    /// Settings ▸ General: high contrast, and reduce motion.
    static SIGHT: Cell<(bool, bool)> = const { Cell::new((false, false)) };
}

/// Switches high contrast (the tokens after `=>` in the table below) and reduced motion on or off.
pub fn set_sight(high_contrast: bool, reduce_motion: bool) {
    SIGHT.set((high_contrast, reduce_motion));
}

pub fn high_contrast() -> bool {
    SIGHT.get().0
}

/// Whether things fade and ease (hover lights, falling meters, smooth scrolling): not with reduce motion on.
pub fn eases() -> bool {
    !SIGHT.get().1
}

/// How long something that eases in takes: `secs`, or no time at all with reduce motion on.
pub fn motion(secs: f32) -> f32 {
    if eases() { secs } else { 0.0 }
}

/// Switches every token to `theme`.
pub fn set(theme: Theme) {
    THEME.set(theme);
}

pub fn current() -> Theme {
    THEME.get()
}

/// Each token is a function returning its colour in the active theme: `NAME: charcoal, dark, light;`.
/// A token that high contrast changes says what to after `=>`, again for each theme: lettering
/// goes to the far end, dim lettering and the outlines of controls come up to it, and the
/// mid-toned panels go down, so that lettering reads at 4.5:1 or better and the edge of
/// a control at 3:1 on every panel (the tests below hold the pairs).
macro_rules! tokens {
    ($($name:ident: $charcoal:expr, $dark:expr, $light:expr $(=> $sharp_charcoal:expr, $sharp_dark:expr, $sharp_light:expr)?;)*) => {
        $(
            #[allow(non_snake_case)]
            pub fn $name() -> Color32 {
                let [plain, sharp]: [[(u8, u8, u8); 3]; 2] =
                    tokens!(@both [$charcoal, $dark, $light] $([$sharp_charcoal, $sharp_dark, $sharp_light])?);
                let [charcoal, dark, light] = if high_contrast() { sharp } else { plain };
                let (r, g, b) = match current() {
                    Theme::Charcoal => charcoal,
                    Theme::Dark => dark,
                    Theme::Light => light,
                };
                Color32::from_rgb(r, g, b)
            }
        )*
        /// Every token by name, with its colour in each theme (Charcoal, Dark, Light), plain and in high contrast.
        #[cfg(test)]
        const TOKENS: &[(&str, [[(u8, u8, u8); 3]; 2])] =
            &[$((stringify!($name), tokens!(@both [$charcoal, $dark, $light] $([$sharp_charcoal, $sharp_dark, $sharp_light])?))),*];
    };
    (@both $plain:tt) => { [$plain, $plain] };
    (@both $plain:tt $sharp:tt) => { [$plain, $sharp] };
}

tokens! {
    APP_BAR: (33, 38, 47), (11, 13, 18), (46, 52, 64) => (20, 23, 29), (11, 13, 18), (46, 52, 64);
    APP_BAR_TEXT: (232, 236, 242), (232, 236, 242), (240, 243, 247) => (255, 255, 255), (255, 255, 255), (255, 255, 255);
    BROWSER: (25, 29, 36), (15, 17, 22), (243, 245, 248);
    TOOLBAR: (42, 48, 59), (26, 30, 37), (226, 230, 236) => (26, 30, 37), (16, 18, 23), (240, 242, 246);
    INSET: (33, 38, 47), (21, 24, 30), (234, 237, 242);
    INSET_DARK: (26, 30, 38), (15, 17, 22), (222, 226, 233);
    WORKSPACE: (30, 34, 42), (18, 20, 26), (211, 216, 224) => (22, 25, 31), (12, 14, 18), (232, 235, 240);
    WINDOW: (39, 44, 54), (24, 27, 34), (241, 243, 247);
    WINDOW_TITLE: (46, 52, 63), (31, 35, 43), (229, 233, 239) => (28, 32, 40), (20, 23, 29), (238, 241, 245);
    BORDER: (17, 20, 26), (6, 7, 10), (184, 190, 201) => (148, 156, 170), (138, 146, 160), (92, 100, 116);
    TEXT: (228, 233, 241), (228, 233, 241), (27, 31, 39) => (255, 255, 255), (255, 255, 255), (0, 0, 0);
    TEXT_DIM: (153, 162, 178), (150, 159, 175), (88, 96, 110) => (206, 212, 222), (198, 205, 216), (62, 70, 84);
    TEXT_DARK: (22, 10, 48), (22, 10, 48), (14, 4, 30) => (0, 0, 0), (0, 0, 0), (0, 0, 0);
    ACCENT: (164, 128, 255), (164, 128, 255), (140, 100, 236) => (184, 156, 255), (184, 156, 255), (134, 88, 240);
    FOCUS: (196, 174, 255), (196, 174, 255), (84, 40, 170);
    LED: (164, 128, 255), (164, 128, 255), (140, 100, 236) => (184, 156, 255), (184, 156, 255), (134, 88, 240);
    LED_OFF: (52, 42, 82), (40, 32, 64), (212, 204, 236);
    RECORD: (240, 82, 96), (240, 82, 96), (200, 40, 58);
    RACK: (42, 48, 59), (28, 32, 40), (234, 237, 242) => (28, 32, 40), (18, 20, 26), (240, 242, 246);
    RACK_BUTTON: (57, 64, 77), (40, 45, 55), (219, 224, 231) => (28, 32, 40), (22, 25, 31), (234, 237, 242);
    BUTTON: (57, 64, 77), (40, 45, 55), (219, 224, 231) => (28, 32, 40), (22, 25, 31), (234, 237, 242);
    KNOB: (60, 67, 81), (44, 50, 61), (203, 209, 218);
    KNOB_MARK: (228, 232, 238), (228, 232, 238), (33, 38, 47);
    STEP_A: (64, 72, 87), (48, 54, 66), (206, 212, 221);
    STEP_B: (58, 54, 84), (44, 41, 64), (214, 208, 232);
    STEP_A_ON: (164, 128, 255), (164, 128, 255), (140, 100, 236);
    STEP_B_ON: (138, 104, 232), (138, 104, 232), (118, 80, 214);
    GRID: (33, 37, 45), (20, 23, 29), (247, 248, 250);
    GRID_ALT: (37, 42, 51), (24, 27, 34), (238, 241, 245);
    KEY_WHITE: (232, 236, 241), (220, 225, 232), (252, 252, 253);
    KEY_BLACK: (44, 50, 61), (30, 34, 42), (58, 64, 76);
    GRID_BLACK_KEY: (28, 32, 40), (16, 18, 23), (232, 236, 241);
    GRID_LINE: (26, 30, 37), (13, 15, 20), (223, 227, 234);
    GRID_BAR: (15, 18, 23), (5, 6, 9), (186, 192, 203);
    TRACK_HEADER: (49, 55, 67), (34, 39, 48), (218, 223, 230) => (28, 32, 40), (19, 22, 27), (236, 239, 243);
    RULER: (27, 31, 39), (16, 18, 23), (228, 232, 238);
    PLAYHEAD: (255, 150, 84), (255, 150, 84), (188, 78, 18);
    MIXER: (30, 34, 42), (18, 20, 26), (236, 239, 243);
    MIXER_SELECTED: (44, 50, 61), (30, 34, 42), (222, 227, 234) => (24, 27, 34), (19, 22, 27), (232, 235, 240);
    FADER_SLOT: (20, 23, 29), (9, 10, 14), (200, 206, 215);
    FADER_CAP: (98, 108, 126), (84, 93, 110), (140, 148, 162);
    METER_LOW: (124, 92, 226), (124, 92, 226), (96, 60, 200);
    METER_HIGH: (214, 198, 255), (214, 198, 255), (150, 110, 240);
    // The grey a face goes to under the pointer, the hairline inside a key's edge and a knob's
    // track; and the line between the toolbar's two rows and between its groups.
    HAIRLINE: (90, 100, 118), (74, 83, 99), (172, 179, 191);
    TOOLBAR_LINE: (28, 32, 40), (16, 18, 23), (196, 202, 212);
    // The browser's sections: each kind of content keeps its tint down the tree.
    TREE_PROJECT: (180, 150, 255), (180, 150, 255), (100, 58, 196);
    TREE_PATTERNS: (246, 192, 122), (246, 192, 122), (160, 96, 10);
    TREE_CHANNELS: (148, 188, 255), (148, 188, 255), (36, 92, 180);
    TREE_PLUGINS: (240, 156, 196), (240, 156, 196), (170, 50, 110);
    TREE_EFFECTS: (110, 214, 190), (110, 214, 190), (0, 121, 107);
    TREE_HISTORY: (255, 174, 146), (255, 174, 146), (170, 74, 40);
    TREE_AUTOMATION: (196, 222, 128), (196, 222, 128), (92, 120, 16);
    TREE_FILES: (206, 213, 224), (206, 213, 224), (84, 92, 106);
}

/// Corner radii: of keys, boxes and drop-downs; of small parts (steps, slots, lights, notes); and
/// of panels and floating windows.
pub const RADIUS: f32 = 3.0;
pub const RADIUS_SMALL: f32 = 2.0;
pub const RADIUS_PANEL: f32 = 6.0;

/// Lettering sizes: the body (list and tree rows, menu entries, the main menu's titles, button
/// captions, a channel's name) and the title of a panel or a window.
pub const BODY: f32 = 13.5;
pub const TITLE: f32 = 15.0;

pub const TOOLBAR_H: f32 = 81.0;
pub const BROWSER_W: f32 = 248.0;

pub fn line(color: Color32) -> Stroke {
    Stroke::new(1.0, color)
}

pub fn rgb_of(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn font(size: f32) -> egui::FontId {
    egui::FontId::proportional(size)
}

/// The medium weight, for headers and displays (the tempo, the song position) only.
pub fn display(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("display".into()))
}
>>>>>>> c4fd5e6ee77b5313330cd9a9e65bea6f89b2d4f4

/// Roboto Condensed (SIL OFL 1.1, see ATTRIBUTION.md), a variable font: one file gives both faces.
const UI_FONT: &[u8] = include_bytes!("../../../assets/fonts/RobotoCondensed-Variable.ttf");

/// The shared craft-fonts faces for other scripts; empty unless built with `CRAFT_FONTS_DIR` (build.rs).
static CRAFT_FONTS: &[EmbeddedFace] = include!(concat!(env!("OUT_DIR"), "/craft_fonts.rs"));

/// Charcoal: dark only, with its high-contrast values.
const CHARCOAL_FILE: &[u8] = include_bytes!("../themes/loopcraft-charcoal.json");
/// Dark and Light: one theme in its two modes.
const DESK_FILE: &[u8] = include_bytes!("../themes/loopcraft-desk.json");

/// The font stack with the app face and the craft faces, for `embed::install`. Dense panels need
/// narrow letters, so Roboto Condensed leads the interface family; the medium weight of headers
/// and displays comes from the framework's text roles on the same variable face.
// `Emoji` is `#[non_exhaustive]`: outside its crate it is built by assigning fields.
#[allow(clippy::field_reassign_with_default)]
pub fn fonts<'a>(scripts: &'a dyn LanguageScripts) -> UiFonts<'a> {
    // The star that marks a favourite, which the app's face lacks: egui's monochrome emoji faces.
    let mut emoji = Emoji::default();
    emoji.monochrome = noto_emoji();
    let mut fonts = UiFonts::new(scripts).app_face("Roboto Condensed", egui::FontData::from_static(UI_FONT), &[FontRef::proportional()]);
    if let Some(icons) = emoji_icon_font() {
        fonts = fonts.app_face("emoji-icon-font", icons, &[FontRef::proportional()]);
    }
    fonts.emoji(emoji).craft_faces(CRAFT_FONTS)
}

/// The root env the preferences ask for: the library theme and its mode, contrast, motion, scale,
/// no tooltips, and the app-wide looks (the drag badge's landing edge, the desk meter, the
/// sequencer transport).
pub fn root_env(prefs: &Prefs, base: RootEnv) -> RootEnv {
    let (theme, dark) = library(prefs.theme);
    let mut env = base
        .mode(if dark { ModeChoice::Dark } else { ModeChoice::Light })
        .contrast(if prefs.high_contrast { ContrastChoice::High } else { ContrastChoice::Standard })
        .motion(if prefs.reduce_motion { MotionMode::Reduced } else { MotionMode::Full })
        .scale(Scale::new(prefs.ui_scale as f32))
        .tooltips(false);
    if let Some(theme) = theme {
        env = env.library_theme(Arc::clone(theme));
    }
    env.values.set(DragBadgeLook::Status).set(MeterLook::Desk).set(TransportLook::Sequencer);
    env
}

/// The parsed def and dark flag of a theme, for the theme chips.
// PLAN: `Option` because a theme file that fails to parse has no def; settings-performance-w5 shows the framework's default look for `None`.
pub(crate) fn def(theme: Theme) -> Option<(&'static ThemeDef, bool)> {
    let (def, dark) = library(theme);
    def.map(|def| (def.as_ref(), dark))
}

/// The one map from the preference to a library theme and whether it shows in dark mode. A theme
/// whose file fails to parse has none: the root env then keeps the framework's own default theme.
fn library(theme: Theme) -> (Option<&'static Arc<ThemeDef>>, bool) {
    static CHARCOAL: OnceLock<Option<Arc<ThemeDef>>> = OnceLock::new();
    static DESK: OnceLock<Option<Arc<ThemeDef>>> = OnceLock::new();
    match theme {
        Theme::Charcoal => (CHARCOAL.get_or_init(|| parsed(CHARCOAL_FILE)).as_ref(), true),
        Theme::Dark => (DESK.get_or_init(|| parsed(DESK_FILE)).as_ref(), true),
        Theme::Light => (DESK.get_or_init(|| parsed(DESK_FILE)).as_ref(), false),
    }
}

/// The theme in `bytes`; a file that fails to parse (which the tests below rule out) gives the
/// suite's default theme, so the app still opens in a complete look.
fn parsed(bytes: &[u8]) -> Option<Arc<ThemeDef>> {
    let own = craft::theme::format::parse(bytes).map(|file| file.theme).ok();
    let theme = own.or_else(|| craft::theme::builtins().iter().find(|t| t.id == ThemeId::suite_default()).cloned());
    theme.map(Arc::new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft::ui::fonts::{I18nScripts, SystemFonts};

    #[test]
    fn every_symbol_the_interface_letters_with_has_a_glyph() {
        let ctx = egui::Context::default();
        // The app's own faces only: what the installed fonts of the machine running the test have says nothing.
        fonts(&I18nScripts).system_fonts(SystemFonts::Off).install(&ctx);
        // Fonts set in a pass are there from the next one.
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        }
        // Every character outside ASCII in the interface's lettering.
        let symbols = "\u{b0}\u{b1}\u{b7}\u{d7}\u{e9}\u{2013}\u{2014}\u{2022}\u{2026}\u{2212}\u{2605}";
        let face = egui::FontId::new(12.0, FontRef::proportional().family());
        let missing: String = symbols.chars().filter(|c| !ctx.fonts_mut(|fonts| fonts.has_glyph(&face, *c))).collect();
        assert!(missing.is_empty(), "no glyph for {:?} in {face:?}", missing.escape_unicode().to_string());
    }

    #[test]
    fn lettering_and_marks_stand_out_from_what_they_are_on_in_every_theme() {
        for (name, bytes) in [("loopcraft-charcoal.json", CHARCOAL_FILE), ("loopcraft-desk.json", DESK_FILE)] {
            let file = match craft::theme::format::parse(bytes) {
                Ok(file) => file,
                Err(errors) => panic!("{name} does not parse:\n{errors}"),
            };
            // Every mode the theme has, in standard and high contrast, compact and comfortable.
            let report = craft::theme::report::contrast_report(&file.theme);
            assert!(!report.appearances.is_empty(), "{name}: the sweep resolved no appearance");
            for appearance in &report {
                assert!(appearance.warnings.is_empty(), "{name}, {}: {:?}", appearance.label(), appearance.warnings);
            }
        }
    }
}
