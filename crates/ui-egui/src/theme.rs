//! Design tokens: every colour and metric the panels use, in two themes. LoopCraft's look is its
//! own and follows the ArtCraft house style: flat neutral-grey surfaces (near-black in the dark
//! theme), hairline borders, generous corner radii, ArtCraft blue as the accent with a warm orange
//! second voice, ring knobs. It is deliberately not modelled on any other workstation's skin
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
    TOOLBAR: (60, 62, 69), (24, 24, 28);
    INSET: (38, 40, 45), (20, 20, 23);
    INSET_DARK: (28, 29, 33), (13, 13, 16);
    WORKSPACE: (52, 54, 60), (16, 16, 20);
    WINDOW: (44, 46, 52), (22, 22, 25);
    WINDOW_TITLE: (58, 60, 68), (34, 34, 38);
    BORDER: (31, 32, 36), (44, 44, 49);
    TEXT: (242, 243, 246), (250, 250, 250);
    TEXT_DIM: (166, 169, 178), (150, 150, 156);
    TEXT_DARK: (12, 13, 16), (10, 10, 12);
    ACCENT: (26, 160, 255), (0, 149, 224);
    LED: (64, 214, 150), (64, 214, 150);
    LED_OFF: (70, 73, 82), (44, 44, 49);
    RECORD: (255, 92, 80), (255, 92, 80);
    RACK: (58, 60, 68), (24, 24, 28);
    RACK_BUTTON: (78, 81, 92), (40, 40, 46);
    BUTTON: (72, 75, 85), (36, 36, 41);
    KNOB: (88, 91, 103), (52, 52, 59);
    STEP_A: (72, 75, 85), (36, 36, 41);
    STEP_B: (90, 93, 105), (52, 52, 59);
    STEP_A_ON: (26, 160, 255), (0, 149, 224);
    STEP_B_ON: (255, 140, 50), (255, 133, 41);
    GRID: (40, 42, 47), (18, 18, 21);
    GRID_ALT: (44, 46, 52), (22, 22, 25);
    GRID_BLACK_KEY: (35, 36, 41), (14, 14, 17);
    GRID_LINE: (52, 54, 61), (30, 30, 34);
    GRID_BAR: (28, 29, 33), (50, 50, 56);
    TRACK_HEADER: (66, 69, 78), (30, 30, 34);
    RULER: (48, 50, 56), (22, 22, 25);
    PLAYHEAD: (255, 140, 50), (255, 133, 41);
    MIXER: (44, 46, 52), (22, 22, 25);
    MIXER_SELECTED: (62, 65, 75), (36, 36, 41);
    FADER_SLOT: (24, 25, 28), (10, 10, 12);
    FADER_CAP: (228, 230, 236), (228, 230, 236);
    METER_LOW: (64, 214, 150), (64, 214, 150);
    METER_HIGH: (255, 176, 64), (255, 176, 64);
}

pub const TOOLBAR_H: f32 = 68.0;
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
    v.window_corner_radius = egui::CornerRadius::same(10);
    v.menu_corner_radius = egui::CornerRadius::same(8);
    v.override_text_color = Some(TEXT());
    v.extreme_bg_color = INSET_DARK();
    v.selection.bg_fill = ACCENT().gamma_multiply(0.6);
    v.window_shadow = egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(70) };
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
