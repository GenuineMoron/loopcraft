//! Design tokens: every colour and metric the panels use, in four themes. Charcoal, the default,
//! is flat: neutral greys, rounded faces and one teal accent for what is lit, on, chosen or
//! playing. Slate is an indigo-slate desk in the pattern-workstation tradition: recessed toolbar groups, dark tactile
//! keys, a gold accent and mint lights (our own hues, not another product's). Dark is near-black in the ArtCraft house style;
//! Light is for bright rooms. Slate, Dark and Light were chosen by eye; Charcoal's values are the
//! palette the owner picked for it. Nothing is sampled from the incumbent's screens (AGENTS.md §2).

use std::cell::Cell;

use egui::{Color32, Stroke};
use loopcraft_engine::Theme;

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

/// Each token is a function returning its colour in the active theme: `NAME: slate, dark, light, charcoal;`.
/// A token that high contrast changes says what to after `=>`, again for each theme: lettering
/// goes to the far end, dim lettering and the outlines of controls come up to it, and the
/// mid-toned panels of Slate go down, so that lettering reads at 4.5:1 or better and the edge of
/// a control at 3:1 on every panel (the tests below hold the pairs).
macro_rules! tokens {
    ($($name:ident: $slate:expr, $dark:expr, $light:expr, $charcoal:expr $(=> $sharp_slate:expr, $sharp_dark:expr, $sharp_light:expr, $sharp_charcoal:expr)?;)*) => {
        $(
            #[allow(non_snake_case)]
            pub fn $name() -> Color32 {
                let [plain, sharp]: [[(u8, u8, u8); 4]; 2] =
                    tokens!(@both [$slate, $dark, $light, $charcoal] $([$sharp_slate, $sharp_dark, $sharp_light, $sharp_charcoal])?);
                let [slate, dark, light, charcoal] = if high_contrast() { sharp } else { plain };
                let (r, g, b) = match current() {
                    Theme::Slate => slate,
                    Theme::Dark => dark,
                    Theme::Light => light,
                    Theme::Charcoal => charcoal,
                };
                Color32::from_rgb(r, g, b)
            }
        )*
        /// Every token by name, with its colour in each theme (Slate, Dark, Light, Charcoal), plain and in high contrast.
        #[cfg(test)]
        const TOKENS: &[(&str, [[(u8, u8, u8); 4]; 2])] =
            &[$((stringify!($name), tokens!(@both [$slate, $dark, $light, $charcoal] $([$sharp_slate, $sharp_dark, $sharp_light, $sharp_charcoal])?))),*];
    };
    (@both $plain:tt) => { [$plain, $plain] };
    (@both $plain:tt $sharp:tt) => { [$plain, $sharp] };
}

tokens! {
    APP_BAR: (72, 80, 97), (11, 13, 18), (46, 52, 64), (33, 38, 47) => (38, 44, 57), (11, 13, 18), (46, 52, 64), (20, 23, 29);
    APP_BAR_TEXT: (226, 231, 235), (226, 230, 238), (240, 243, 247), (232, 236, 242) => (255, 255, 255), (255, 255, 255), (255, 255, 255), (255, 255, 255);
    BROWSER: (33, 38, 50), (14, 14, 17), (240, 242, 245), (25, 29, 36);
    TOOLBAR: (82, 90, 108), (24, 24, 28), (246, 247, 249), (33, 38, 47) => (50, 57, 72), (24, 24, 28), (246, 247, 249), (26, 30, 37);
    INSET: (50, 57, 72), (20, 20, 23), (236, 238, 242), (33, 38, 47);
    INSET_DARK: (38, 44, 57), (13, 13, 16), (228, 231, 237), (26, 30, 38);
    WORKSPACE: (76, 84, 101), (16, 16, 20), (222, 226, 233), (30, 34, 42) => (33, 38, 50), (16, 16, 20), (232, 235, 240), (20, 23, 29);
    WINDOW: (58, 65, 81), (22, 22, 25), (250, 251, 252), (39, 44, 54);
    WINDOW_TITLE: (70, 78, 96), (34, 34, 38), (232, 236, 242), (46, 52, 63) => (38, 44, 57), (34, 34, 38), (232, 236, 242), (26, 30, 37);
    BORDER: (30, 35, 46), (44, 44, 49), (204, 209, 218), (18, 20, 26) => (150, 158, 178), (134, 134, 144), (92, 100, 116), (148, 156, 170);
    TEXT: (226, 230, 238), (250, 250, 250), (38, 42, 50), (232, 236, 242) => (255, 255, 255), (255, 255, 255), (0, 0, 0), (255, 255, 255);
    TEXT_DIM: (154, 162, 178), (150, 150, 156), (110, 116, 128), (153, 162, 178) => (206, 212, 224), (196, 196, 204), (62, 70, 84), (206, 212, 222);
    TEXT_DARK: (26, 32, 36), (10, 10, 12), (26, 30, 38), (4, 46, 42) => (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0);
    ACCENT: (250, 176, 64), (0, 149, 224), (38, 120, 218), (56, 214, 190) => (255, 190, 80), (64, 176, 255), (36, 124, 228), (96, 226, 206);
    FOCUS: (255, 255, 255), (255, 214, 102), (16, 32, 96), (56, 214, 190);
    LED: (110, 226, 170), (64, 214, 150), (40, 168, 108), (56, 214, 190) => (110, 226, 170), (64, 214, 150), (16, 128, 76), (56, 214, 190);
    LED_OFF: (52, 66, 62), (62, 62, 70), (200, 206, 216), (26, 64, 62);
    RECORD: (236, 88, 96), (255, 92, 80), (200, 40, 58), (240, 82, 96);
    RACK: (90, 98, 117), (24, 24, 28), (246, 247, 249), (46, 52, 63) => (50, 57, 72), (24, 24, 28), (246, 247, 249), (26, 30, 37);
    RACK_BUTTON: (122, 130, 150), (40, 40, 46), (228, 232, 239), (57, 64, 77) => (34, 40, 52), (40, 40, 46), (228, 232, 239), (26, 30, 37);
    BUTTON: (66, 74, 92), (36, 36, 41), (234, 237, 242), (57, 64, 77) => (38, 44, 57), (36, 36, 41), (234, 237, 242), (26, 30, 37);
    KNOB: (48, 54, 68), (52, 52, 59), (206, 212, 222), (60, 67, 81);
    KNOB_MARK: (255, 255, 255), (255, 255, 255), (48, 54, 66), (228, 232, 238);
    STEP_A: (66, 73, 90), (36, 36, 41), (222, 226, 233), (64, 72, 87);
    STEP_B: (96, 74, 98), (52, 52, 59), (204, 210, 220), (41, 66, 80);
    STEP_A_ON: (220, 226, 238), (0, 149, 224), (38, 120, 218), (56, 214, 190);
    STEP_B_ON: (232, 204, 236), (96, 190, 255), (110, 170, 238), (40, 186, 166);
    GRID: (40, 48, 66), (18, 18, 21), (252, 252, 253), (33, 38, 47);
    GRID_ALT: (45, 54, 73), (22, 22, 25), (245, 246, 249), (37, 42, 51);
    KEY_WHITE: (214, 220, 224), (214, 220, 224), (214, 220, 224), (232, 236, 241);
    KEY_BLACK: (40, 48, 54), (40, 48, 54), (40, 48, 54), (33, 38, 47);
    GRID_BLACK_KEY: (35, 42, 58), (14, 14, 17), (238, 240, 244), (26, 30, 37);
    GRID_LINE: (34, 41, 56), (30, 30, 34), (228, 231, 236), (24, 27, 34);
    GRID_BAR: (23, 28, 39), (50, 50, 56), (186, 192, 203), (15, 18, 23);
    TRACK_HEADER: (90, 98, 118), (30, 30, 34), (236, 238, 242), (40, 45, 55) => (50, 57, 72), (30, 30, 34), (236, 238, 242), (26, 30, 37);
    RULER: (38, 45, 61), (22, 22, 25), (240, 242, 245), (26, 30, 38);
    PLAYHEAD: (110, 226, 170), (255, 133, 41), (226, 112, 36), (56, 214, 190);
    MIXER: (52, 59, 75), (22, 22, 25), (250, 251, 252), (30, 34, 42);
    MIXER_SELECTED: (70, 79, 99), (36, 36, 41), (222, 232, 246), (46, 52, 63) => (30, 35, 46), (36, 36, 41), (222, 232, 246), (20, 23, 29);
    FADER_SLOT: (23, 27, 36), (10, 10, 12), (206, 212, 222), (20, 23, 29);
    FADER_CAP: (214, 220, 224), (228, 230, 236), (84, 92, 108), (98, 108, 126);
    METER_LOW: (110, 226, 170), (64, 214, 150), (40, 168, 108), (40, 170, 150);
    METER_HIGH: (250, 176, 64), (255, 176, 64), (226, 150, 40), (176, 246, 233);
    // Charcoal's own: the "dark highlight" of hover faces, hairlines and knob tracks, and the line
    // between the toolbar's two rows. The other themes take a step from their own panels.
    HAIRLINE: (96, 105, 124), (52, 52, 59), (196, 201, 210), (90, 100, 118);
    TOOLBAR_LINE: (60, 67, 82), (12, 12, 15), (214, 218, 225), (28, 32, 40);
    // The browser's sections: each kind of content keeps its tint down the tree.
    TREE_PROJECT: (232, 156, 132), (232, 156, 132), (232, 156, 132), (56, 214, 190);
    TREE_PATTERNS: (150, 212, 160), (150, 212, 160), (150, 212, 160), (246, 192, 122);
    TREE_CHANNELS: (236, 196, 120), (236, 196, 120), (236, 196, 120), (148, 188, 255);
    TREE_PLUGINS: (196, 166, 232), (196, 166, 232), (196, 166, 232), (240, 156, 196);
    TREE_EFFECTS: (132, 190, 236), (132, 190, 236), (132, 190, 236), (194, 172, 255);
    TREE_HISTORY: (214, 170, 200), (214, 170, 200), (214, 170, 200), (255, 174, 146);
    TREE_FILES: (170, 200, 214), (170, 200, 214), (170, 200, 214), (206, 213, 224);
}

/// Charcoal draws flat: rounded faces without bevels, gradients only on what is lit. The other
/// themes keep their tactile keys and recessed wells.
pub fn flat() -> bool {
    current() == Theme::Charcoal
}

/// Corner radii: of keys, boxes and drop-downs; of small parts (steps, slots, lights, notes); and
/// of panels and floating windows.
pub fn radius() -> f32 {
    if flat() { 6.0 } else { 3.0 }
}

pub fn radius_small() -> f32 {
    if flat() { 4.0 } else { 2.0 }
}

pub fn radius_panel() -> f32 {
    if flat() { 10.0 } else { 4.0 }
}

pub const TOOLBAR_H: f32 = 81.0;
pub const BROWSER_W: f32 = 236.0;

pub fn line(color: Color32) -> Stroke {
    Stroke::new(1.0, color)
}

pub fn rgb_of(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn font(size: f32) -> egui::FontId {
    egui::FontId::proportional(size)
}

/// Compact lettering for menus, headers and displays.
pub fn display(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("display".into()))
}

/// Roboto Condensed (SIL OFL 1.1, see ATTRIBUTION.md), a variable font: one file gives both faces.
const UI_FONT: &[u8] = include_bytes!("../../../assets/fonts/RobotoCondensed-Variable.ttf");

/// Two weights of the same narrow family: regular for labels and lists, medium for menus,
/// headers and displays. Dense panels need narrow letters.
pub fn install_fonts(ctx: &egui::Context) {
    use egui::epaint::text::{FontTweak, VariationCoords};
    let cut = |weight: f32| {
        let tweak = FontTweak { coords: VariationCoords::new([(b"wght", weight)]), ..FontTweak::default() };
        std::sync::Arc::new(egui::FontData::from_static(UI_FONT).tweak(tweak))
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("label".into(), cut(400.0));
    fonts.font_data.insert("display".into(), cut(500.0));
    // egui's own fonts stay behind ours for the symbols it lacks.
    let fallback = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "label".into());
    fonts.families.insert(egui::FontFamily::Name("display".into()), std::iter::once("display".to_string()).chain(fallback).collect());
    ctx.set_fonts(fonts);
}

/// Applies the active theme to egui's own widgets (menus, windows, scroll bars).
pub fn install(ctx: &egui::Context) {
    let mut v = if current() == Theme::Light { egui::Visuals::light() } else { egui::Visuals::dark() };
    // The keyboard's place in a text field is ringed in the focus colour; on egui's other widgets
    // (menu entries) `focus` draws the ring, as around ours. A widget pressed with the mouse is
    // outlined as one under the pointer is: the focus colour is the keyboard's alone.
    v.selection.stroke = Stroke::new(2.0, FOCUS());
    v.widgets.active.bg_stroke = v.widgets.hovered.bg_stroke;
    v.panel_fill = WORKSPACE();
    v.window_fill = WINDOW();
    v.window_stroke = line(BORDER());
    v.window_corner_radius = egui::CornerRadius::same(radius_panel() as u8);
    v.menu_corner_radius = egui::CornerRadius::same(radius() as u8);
    v.override_text_color = Some(TEXT());
    v.extreme_bg_color = INSET_DARK();
    v.selection.bg_fill = ACCENT().gamma_multiply(0.6);
    v.window_shadow =
        egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(if current() == Theme::Light { 36 } else { 70 }) };
    v.popup_shadow = v.window_shadow;
    v.widgets.noninteractive.bg_fill = WINDOW();
    v.widgets.noninteractive.bg_stroke = line(BORDER());
    v.widgets.inactive.bg_fill = INSET();
    v.widgets.inactive.weak_bg_fill = INSET();
    v.widgets.hovered.bg_fill = WINDOW_TITLE();
    v.widgets.hovered.weak_bg_fill = WINDOW_TITLE();
    v.widgets.active.bg_fill = ACCENT().gamma_multiply(0.5);
    v.widgets.open.bg_fill = WINDOW_TITLE();
    v.widgets.open.weak_bg_fill = WINDOW_TITLE();
    if flat() {
        // Popups and menus on the title grey; the row under the pointer in the accent's ink.
        v.window_fill = WINDOW_TITLE();
        v.window_stroke = line(BROWSER());
        v.widgets.hovered.weak_bg_fill = TEXT_DARK();
        v.widgets.hovered.bg_fill = TEXT_DARK();
        v.widgets.hovered.bg_stroke = Stroke::NONE;
        v.widgets.open.weak_bg_fill = HAIRLINE().gamma_multiply(0.7);
        v.widgets.active.bg_stroke = Stroke::NONE;
    }
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        // Reduce motion: nothing fades or eases, and a list jumps to where it is scrolled.
        s.animation_time = motion(0.1);
        s.scroll_animation = if eases() { egui::style::ScrollAnimation::default() } else { egui::style::ScrollAnimation::none() };
        s.spacing.item_spacing = egui::vec2(6.0, 3.0);
        s.spacing.button_padding = egui::vec2(6.0, 2.0);
        s.spacing.window_margin = egui::Margin::same(0);
        for (style, id) in [
            (egui::TextStyle::Body, font(13.0)),
            (egui::TextStyle::Button, display(13.0)),
            (egui::TextStyle::Small, font(11.0)),
            (egui::TextStyle::Heading, display(14.0)),
        ] {
            s.text_styles.insert(style, id);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_symbol_the_interface_letters_with_has_a_glyph() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        // Fonts set in a pass are there from the next one.
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        }
        // Every character outside ASCII in the interface's lettering. A symbol that is not here
        // (a caret, a check mark) is drawn: see `widgets::caret` and `widgets::icon`.
        let symbols = "\u{b0}\u{b1}\u{b7}\u{d7}\u{e9}\u{2013}\u{2014}\u{2022}\u{2026}\u{2212}\u{2605}";
        for face in [font(12.0), display(12.0)] {
            let missing: String = symbols.chars().filter(|c| !ctx.fonts_mut(|fonts| fonts.has_glyph(&face, *c))).collect();
            assert!(missing.is_empty(), "no glyph for {:?} in {face:?}", missing.escape_unicode().to_string());
        }
        assert!(!ctx.fonts_mut(|fonts| fonts.has_glyph(&font(12.0), '\u{25be}')), "the caret is drawn because no font has it");
    }

    /// How far apart two colours are in brightness, as WCAG 2 counts it: 1 (not at all) to 21.
    fn contrast(a: (u8, u8, u8), b: (u8, u8, u8)) -> f32 {
        let linear = |c: u8| {
            let c = f32::from(c) / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        let light = |(r, g, b): (u8, u8, u8)| 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    const THEMES: [&str; 4] = ["Slate", "Dark", "Light", "Charcoal"];
    /// What panels and controls are filled with: what lettering, outlines and the focus ring are seen against.
    const GROUNDS: [&str; 15] = [
        "WINDOW",
        "WINDOW_TITLE",
        "BUTTON",
        "INSET",
        "INSET_DARK",
        "TOOLBAR",
        "RACK",
        "RACK_BUTTON",
        "MIXER",
        "MIXER_SELECTED",
        "BROWSER",
        "TRACK_HEADER",
        "WORKSPACE",
        "RULER",
        "GRID",
    ];

    /// The token `name` in each theme, plain or in high contrast.
    fn token(name: &str, sharp: bool) -> [(u8, u8, u8); 4] {
        TOKENS.iter().find(|token| token.0 == name).unwrap_or_else(|| panic!("no token {name}")).1[usize::from(sharp)]
    }

    #[test]
    fn high_contrast_meets_wcag_aa_and_the_focus_ring_shows_on_every_panel() {
        // WCAG 2.1 AA: 4.5:1 for lettering (1.4.3), 3:1 for the edge of a control and for what
        // marks its state (1.4.11). Lettering on the accent is the caption of a lit key.
        let pairs = GROUNDS.iter().flat_map(|on| [("TEXT", *on, 4.5), ("TEXT_DIM", *on, 4.5), ("BORDER", *on, 3.0), ("ACCENT", *on, 3.0), ("LED", *on, 3.0)]);
        for (mark, on, least) in
            pairs.chain([("TEXT_DARK", "ACCENT", 4.5), ("TEXT_DARK", "STEP_A_ON", 4.5), ("APP_BAR_TEXT", "APP_BAR", 4.5), ("KNOB_MARK", "KNOB", 3.0)])
        {
            for (theme, name) in THEMES.into_iter().enumerate() {
                let got = contrast(token(mark, true)[theme], token(on, true)[theme]);
                assert!(got >= least, "high contrast, {name}: {mark} on {on} has a contrast of {got:.1}, under {least}");
            }
        }
        // The ring around the control that has the keyboard, with or without high contrast.
        for (sharp, on) in [false, true].into_iter().flat_map(|sharp| GROUNDS.map(|on| (sharp, on))) {
            for (theme, name) in THEMES.into_iter().enumerate() {
                let got = contrast(token("FOCUS", sharp)[theme], token(on, sharp)[theme]);
                assert!(got >= 3.0, "{name}: the focus ring on {on} has a contrast of {got:.1}");
            }
        }

        // The switch moves the tokens, and reduce motion takes the time out of what eases.
        set_sight(true, true);
        assert_eq!((TEXT(), motion(0.1)), (Color32::WHITE, 0.0));
        set_sight(false, false);
        assert_eq!((TEXT(), motion(0.1)), (Color32::from_rgb(232, 236, 242), 0.1));
    }

    #[test]
    fn lettering_and_marks_stand_out_from_what_they_are_on_in_every_theme() {
        let of = |name: &str| token(name, false);
        for (mark, on, least) in [
            ("KNOB_MARK", "KNOB", 4.5),
            ("TEXT", "WINDOW", 7.0),
            ("TEXT", "BUTTON", 7.0),
            ("TEXT", "INSET_DARK", 7.0),
            ("TEXT_DIM", "WINDOW", 3.0),
            ("TEXT_DARK", "ACCENT", 3.0),
            ("APP_BAR_TEXT", "TEXT_DARK", 7.0),
        ] {
            for (theme, name) in THEMES.into_iter().enumerate() {
                let got = contrast(of(mark)[theme], of(on)[theme]);
                assert!(got >= least, "{name}: {mark} on {on} has a contrast of {got:.1}, under {least}");
            }
        }
    }
}
