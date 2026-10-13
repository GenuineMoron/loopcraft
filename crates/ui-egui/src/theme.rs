//! Design tokens: every colour and metric the panels use, in three themes. LoopCraft's look is its
//! own and aims to be quiet: flat surfaces, hairline borders, round corners, a dark application
//! bar over a calmer toolbar, borderless line icons and one restrained blue. Slate (a blue-grey) is
//! the default; Dark is near-black in the ArtCraft house style; Light is for bright rooms. It is
//! deliberately not modelled on any other workstation's skin (AGENTS.md §2).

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
    APP_BAR: (36, 40, 50), (10, 10, 13), (52, 56, 64);
    APP_BAR_TEXT: (226, 230, 238), (226, 230, 238), (236, 239, 244);
    TOOLBAR: (59, 66, 82), (24, 24, 28), (246, 247, 249);
    INSET: (52, 59, 73), (20, 20, 23), (236, 238, 242);
    INSET_DARK: (40, 45, 56), (13, 13, 16), (228, 231, 237);
    WORKSPACE: (46, 52, 64), (16, 16, 20), (222, 226, 233);
    WINDOW: (59, 66, 82), (22, 22, 25), (250, 251, 252);
    WINDOW_TITLE: (72, 81, 100), (34, 34, 38), (232, 236, 242);
    BORDER: (36, 40, 50), (44, 44, 49), (204, 209, 218);
    TEXT: (236, 239, 244), (250, 250, 250), (38, 42, 50);
    TEXT_DIM: (164, 174, 192), (150, 150, 156), (110, 116, 128);
    TEXT_DARK: (26, 30, 38), (10, 10, 12), (26, 30, 38);
    ACCENT: (88, 156, 240), (0, 149, 224), (38, 120, 218);
    LED: (120, 208, 150), (64, 214, 150), (40, 168, 108);
    LED_OFF: (82, 92, 112), (44, 44, 49), (200, 206, 216);
    RECORD: (228, 96, 104), (255, 92, 80), (214, 54, 54);
    RACK: (59, 66, 82), (24, 24, 28), (246, 247, 249);
    RACK_BUTTON: (78, 88, 108), (40, 40, 46), (228, 232, 239);
    BUTTON: (70, 79, 97), (36, 36, 41), (234, 237, 242);
    KNOB: (90, 100, 122), (52, 52, 59), (206, 212, 222);
    STEP_A: (70, 79, 97), (36, 36, 41), (222, 226, 233);
    STEP_B: (88, 98, 120), (52, 52, 59), (204, 210, 220);
    STEP_A_ON: (88, 156, 240), (0, 149, 224), (38, 120, 218);
    STEP_B_ON: (150, 198, 250), (96, 190, 255), (110, 170, 238);
    GRID: (46, 52, 64), (18, 18, 21), (252, 252, 253);
    GRID_ALT: (50, 57, 70), (22, 22, 25), (245, 246, 249);
    GRID_BLACK_KEY: (41, 46, 57), (14, 14, 17), (238, 240, 244);
    GRID_LINE: (59, 66, 82), (30, 30, 34), (228, 231, 236);
    GRID_BAR: (32, 36, 45), (50, 50, 56), (186, 192, 203);
    TRACK_HEADER: (70, 79, 97), (30, 30, 34), (236, 238, 242);
    RULER: (52, 59, 73), (22, 22, 25), (240, 242, 245);
    PLAYHEAD: (236, 152, 84), (255, 133, 41), (226, 112, 36);
    MIXER: (59, 66, 82), (22, 22, 25), (250, 251, 252);
    MIXER_SELECTED: (78, 88, 108), (36, 36, 41), (222, 232, 246);
    FADER_SLOT: (32, 36, 45), (10, 10, 12), (206, 212, 222);
    FADER_CAP: (220, 226, 236), (228, 230, 236), (84, 92, 108);
    METER_LOW: (120, 208, 150), (64, 214, 150), (40, 168, 108);
    METER_HIGH: (236, 190, 110), (255, 176, 64), (226, 150, 40);
}

pub const TOOLBAR_H: f32 = 70.0;
pub const BROWSER_W: f32 = 220.0;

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
    v.window_corner_radius = egui::CornerRadius::same(10);
    v.menu_corner_radius = egui::CornerRadius::same(8);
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
