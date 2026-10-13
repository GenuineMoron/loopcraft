//! Design tokens: every colour and metric the panels use, in two themes. LoopCraft's look is its
//! own: cool slate surfaces (or near-black in the dark theme), a cyan accent with a violet second
//! voice, ring knobs, soft depth. It is deliberately not modelled on any other workstation's skin
//! (AGENTS.md §2).

use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Color32, Stroke};

static DARK: AtomicBool = AtomicBool::new(false);

/// Switches every token between the slate (default) and dark themes.
pub fn set_dark(dark: bool) {
    DARK.store(dark, Ordering::Relaxed);
}

pub fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}

/// Each token is a function returning its colour in the active theme: `NAME: slate, dark;`.
macro_rules! tokens {
    ($($name:ident: $slate:expr, $dark:expr;)*) => {
        $(
            #[allow(non_snake_case)]
            pub fn $name() -> Color32 {
                let (r, g, b) = if is_dark() { $dark } else { $slate };
                Color32::from_rgb(r, g, b)
            }
        )*
    };
}

tokens! {
    TOOLBAR: (74, 82, 94), (31, 34, 42);
    INSET: (50, 56, 66), (22, 24, 30);
    INSET_DARK: (36, 41, 49), (14, 16, 20);
    WORKSPACE: (62, 69, 80), (17, 19, 24);
    WINDOW: (48, 54, 64), (27, 30, 37);
    WINDOW_TITLE: (64, 71, 84), (39, 43, 53);
    BORDER: (24, 27, 33), (9, 10, 13);
    TEXT: (234, 238, 244), (228, 232, 240);
    TEXT_DIM: (164, 173, 186), (128, 137, 152);
    TEXT_DARK: (14, 17, 22), (10, 13, 17);
    ACCENT: (64, 206, 228), (46, 200, 224);
    LED: (96, 232, 200), (84, 230, 196);
    LED_OFF: (48, 58, 64), (34, 42, 48);
    RECORD: (255, 98, 100), (255, 92, 96);
    RACK: (84, 92, 105), (33, 36, 45);
    RACK_BUTTON: (114, 123, 138), (56, 62, 76);
    BUTTON: (88, 96, 110), (46, 51, 62);
    KNOB: (108, 117, 132), (60, 66, 80);
    STEP_A: (60, 67, 78), (46, 51, 62);
    STEP_B: (74, 82, 96), (62, 68, 83);
    STEP_A_ON: (64, 206, 228), (46, 200, 224);
    STEP_B_ON: (160, 144, 255), (150, 132, 255);
    GRID: (42, 48, 57), (21, 23, 29);
    GRID_ALT: (47, 53, 63), (25, 28, 35);
    GRID_BLACK_KEY: (36, 41, 49), (16, 18, 23);
    GRID_LINE: (54, 60, 71), (32, 35, 44);
    GRID_BAR: (26, 30, 36), (52, 57, 70);
    TRACK_HEADER: (90, 98, 112), (39, 43, 53);
    RULER: (44, 50, 59), (27, 30, 37);
    PLAYHEAD: (64, 206, 228), (46, 200, 224);
    MIXER: (48, 54, 64), (27, 30, 37);
    MIXER_SELECTED: (68, 76, 90), (41, 46, 58);
    FADER_SLOT: (20, 23, 28), (11, 12, 15);
    FADER_CAP: (216, 222, 230), (204, 210, 220);
    METER_LOW: (96, 232, 200), (84, 230, 196);
    METER_HIGH: (255, 196, 84), (255, 196, 84);
}

pub const TOOLBAR_H: f32 = 62.0;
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
    let mut v = egui::Visuals::dark();
    v.panel_fill = WORKSPACE();
    v.window_fill = WINDOW();
    v.window_stroke = line(BORDER());
    v.window_corner_radius = egui::CornerRadius::same(8);
    v.menu_corner_radius = egui::CornerRadius::same(6);
    v.override_text_color = Some(TEXT());
    v.extreme_bg_color = INSET_DARK();
    v.selection.bg_fill = ACCENT().gamma_multiply(0.6);
    v.window_shadow = egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(110) };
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
