//! Design tokens: every colour and metric the panels use, in three themes. Slate, the default, is
//! the grey-blue desk a pattern-based workstation is expected to be: recessed toolbar groups, dark
//! tactile keys, an amber accent and green lights. Dark is near-black in the ArtCraft house style;
//! Light is for bright rooms. Every value here was chosen by eye; nothing is sampled from another
//! product (AGENTS.md §2).

use std::sync::atomic::{AtomicU8, Ordering};

use egui::{Color32, Stroke};
use loopcraft_engine::Theme;

static THEME: AtomicU8 = AtomicU8::new(0);

/// Switches every token to `theme`.
pub fn set(theme: Theme) {
    THEME.store(theme as u8, Ordering::Relaxed);
}

pub fn current() -> Theme {
    match THEME.load(Ordering::Relaxed) {
        1 => Theme::Dark,
        2 => Theme::Light,
        _ => Theme::Slate,
    }
}

/// Each token is a function returning its colour in the active theme: `NAME: slate, dark, light;`.
macro_rules! tokens {
    ($($name:ident: $slate:expr, $dark:expr, $light:expr;)*) => {
        $(
            #[allow(non_snake_case)]
            pub fn $name() -> Color32 {
                let (r, g, b) = match current() {
                    Theme::Slate => $slate,
                    Theme::Dark => $dark,
                    Theme::Light => $light,
                };
                Color32::from_rgb(r, g, b)
            }
        )*
    };
}

tokens! {
    APP_BAR: (78, 88, 96), (10, 10, 13), (52, 56, 64);
    APP_BAR_TEXT: (226, 231, 235), (226, 230, 238), (236, 239, 244);
    BROWSER: (36, 44, 50), (14, 14, 17), (240, 242, 245);
    TOOLBAR: (88, 98, 106), (24, 24, 28), (246, 247, 249);
    INSET: (54, 63, 70), (20, 20, 23), (236, 238, 242);
    INSET_DARK: (41, 49, 55), (13, 13, 16), (228, 231, 237);
    WORKSPACE: (84, 93, 104), (16, 16, 20), (222, 226, 233);
    WINDOW: (62, 71, 78), (22, 22, 25), (250, 251, 252);
    WINDOW_TITLE: (72, 82, 90), (34, 34, 38), (232, 236, 242);
    BORDER: (34, 41, 46), (44, 44, 49), (204, 209, 218);
    TEXT: (224, 230, 234), (250, 250, 250), (38, 42, 50);
    TEXT_DIM: (152, 163, 171), (150, 150, 156), (110, 116, 128);
    TEXT_DARK: (26, 32, 36), (10, 10, 12), (26, 30, 38);
    ACCENT: (246, 152, 56), (0, 149, 224), (38, 120, 218);
    LED: (160, 234, 76), (64, 214, 150), (40, 168, 108);
    LED_OFF: (56, 68, 60), (44, 44, 49), (200, 206, 216);
    RECORD: (228, 84, 76), (255, 92, 80), (214, 54, 54);
    RACK: (95, 104, 113), (24, 24, 28), (246, 247, 249);
    RACK_BUTTON: (126, 136, 145), (40, 40, 46), (228, 232, 239);
    BUTTON: (70, 80, 88), (36, 36, 41), (234, 237, 242);
    KNOB: (50, 58, 64), (52, 52, 59), (206, 212, 222);
    STEP_A: (70, 78, 85), (36, 36, 41), (222, 226, 233);
    STEP_B: (104, 75, 77), (52, 52, 59), (204, 210, 220);
    STEP_A_ON: (216, 224, 230), (0, 149, 224), (38, 120, 218);
    STEP_B_ON: (238, 198, 198), (96, 190, 255), (110, 170, 238);
    GRID: (44, 60, 68), (18, 18, 21), (252, 252, 253);
    GRID_ALT: (48, 65, 74), (22, 22, 25), (245, 246, 249);
    GRID_BLACK_KEY: (38, 52, 60), (14, 14, 17), (238, 240, 244);
    GRID_LINE: (37, 50, 57), (30, 30, 34), (228, 231, 236);
    GRID_BAR: (25, 34, 39), (50, 50, 56), (186, 192, 203);
    TRACK_HEADER: (93, 103, 112), (30, 30, 34), (236, 238, 242);
    RULER: (40, 52, 60), (22, 22, 25), (240, 242, 245);
    PLAYHEAD: (150, 232, 90), (255, 133, 41), (226, 112, 36);
    MIXER: (56, 65, 72), (22, 22, 25), (250, 251, 252);
    MIXER_SELECTED: (74, 85, 94), (36, 36, 41), (222, 232, 246);
    FADER_SLOT: (26, 32, 36), (10, 10, 12), (206, 212, 222);
    FADER_CAP: (214, 220, 224), (228, 230, 236), (84, 92, 108);
    METER_LOW: (130, 220, 70), (64, 214, 150), (40, 168, 108);
    METER_HIGH: (246, 152, 56), (255, 176, 64), (226, 150, 40);
}

pub const TOOLBAR_H: f32 = 74.0;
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

/// Inter (SIL OFL 1.1, see ATTRIBUTION.md): the same UI face on every platform.
const UI_FONT: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("inter".into(), std::sync::Arc::new(egui::FontData::from_static(UI_FONT)));
    fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "inter".into());
    ctx.set_fonts(fonts);
}

/// Applies the active theme to egui's own widgets (menus, windows, scroll bars).
pub fn install(ctx: &egui::Context) {
    let mut v = if current() == Theme::Light { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.panel_fill = WORKSPACE();
    v.window_fill = WINDOW();
    v.window_stroke = line(BORDER());
    v.window_corner_radius = egui::CornerRadius::same(4);
    v.menu_corner_radius = egui::CornerRadius::same(3);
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
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 3.0);
        s.spacing.button_padding = egui::vec2(6.0, 2.0);
        s.spacing.window_margin = egui::Margin::same(0);
        for (style, size) in [(egui::TextStyle::Body, 12.0), (egui::TextStyle::Button, 12.0), (egui::TextStyle::Small, 10.0), (egui::TextStyle::Heading, 13.0)]
        {
            s.text_styles.insert(style, font(size));
        }
    });
}
