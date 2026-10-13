//! Design tokens: every colour and metric the panels use. LoopCraft's look is its own: neutral
//! near-black surfaces, a cyan accent with a violet second voice, soft depth. It is deliberately not
//! modelled on any other workstation's skin (AGENTS.md §2).

use egui::{Color32, Stroke};

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const TOOLBAR: Color32 = rgb(31, 34, 42);
pub const INSET: Color32 = rgb(22, 24, 30);
pub const INSET_DARK: Color32 = rgb(14, 16, 20);
pub const WORKSPACE: Color32 = rgb(17, 19, 24);
pub const WINDOW: Color32 = rgb(27, 30, 37);
pub const WINDOW_TITLE: Color32 = rgb(39, 43, 53);
pub const BORDER: Color32 = rgb(9, 10, 13);
pub const TEXT: Color32 = rgb(228, 232, 240);
pub const TEXT_DIM: Color32 = rgb(128, 137, 152);
pub const TEXT_DARK: Color32 = rgb(10, 13, 17);
pub const ACCENT: Color32 = rgb(46, 200, 224);
pub const LED: Color32 = rgb(84, 230, 196);
pub const LED_OFF: Color32 = rgb(34, 42, 48);
pub const RECORD: Color32 = rgb(255, 92, 96);

pub const RACK: Color32 = rgb(33, 36, 45);
pub const RACK_BUTTON: Color32 = rgb(56, 62, 76);
pub const BUTTON: Color32 = rgb(46, 51, 62);
pub const KNOB: Color32 = rgb(60, 66, 80);
pub const STEP_A: Color32 = rgb(46, 51, 62);
pub const STEP_B: Color32 = rgb(62, 68, 83);
pub const STEP_A_ON: Color32 = rgb(46, 200, 224);
pub const STEP_B_ON: Color32 = rgb(150, 132, 255);

pub const GRID: Color32 = rgb(21, 23, 29);
pub const GRID_ALT: Color32 = rgb(25, 28, 35);
pub const GRID_BLACK_KEY: Color32 = rgb(16, 18, 23);
pub const GRID_LINE: Color32 = rgb(32, 35, 44);
pub const GRID_BAR: Color32 = rgb(52, 57, 70);
pub const TRACK_HEADER: Color32 = rgb(39, 43, 53);
pub const RULER: Color32 = rgb(27, 30, 37);
pub const PLAYHEAD: Color32 = rgb(46, 200, 224);

pub const MIXER: Color32 = rgb(27, 30, 37);
pub const MIXER_SELECTED: Color32 = rgb(41, 46, 58);
pub const FADER_SLOT: Color32 = rgb(11, 12, 15);
pub const FADER_CAP: Color32 = rgb(204, 210, 220);
pub const METER_LOW: Color32 = rgb(84, 230, 196);
pub const METER_HIGH: Color32 = rgb(255, 196, 84);

pub const TOOLBAR_H: f32 = 62.0;
pub const BROWSER_W: f32 = 220.0;

pub fn line(color: Color32) -> Stroke {
    Stroke::new(1.0, color)
}

pub fn rgb_of(c: [u8; 3]) -> Color32 {
    rgb(c[0], c[1], c[2])
}

pub fn font(size: f32) -> egui::FontId {
    egui::FontId::proportional(size)
}

/// The operating system's own UI typeface, read from the system at run time. It is never bundled:
/// these fonts are proprietary (AGENTS.md §1), so platforms without one use egui's default.
fn system_ui_font() -> Option<Vec<u8>> {
    let windows = std::env::var("WINDIR").unwrap_or_else(|_| "C:/Windows".into());
    [format!("{windows}/Fonts/segoeui.ttf"), "/System/Library/Fonts/SFNS.ttf".into()].iter().find_map(|path| std::fs::read(path).ok())
}

pub fn install(ctx: &egui::Context) {
    if let Some(bytes) = system_ui_font() {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("system-ui".into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "system-ui".into());
        ctx.set_fonts(fonts);
    }
    let mut v = egui::Visuals::dark();
    v.panel_fill = WORKSPACE;
    v.window_fill = WINDOW;
    v.window_stroke = line(BORDER);
    v.window_corner_radius = egui::CornerRadius::same(8);
    v.menu_corner_radius = egui::CornerRadius::same(6);
    v.override_text_color = Some(TEXT);
    v.extreme_bg_color = INSET_DARK;
    v.selection.bg_fill = ACCENT.gamma_multiply(0.6);
    v.window_shadow = egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(110) };
    v.popup_shadow = v.window_shadow;
    v.widgets.noninteractive.bg_fill = WINDOW;
    v.widgets.noninteractive.bg_stroke = line(BORDER);
    v.widgets.inactive.bg_fill = INSET;
    v.widgets.inactive.weak_bg_fill = INSET;
    v.widgets.hovered.bg_fill = WINDOW_TITLE;
    v.widgets.hovered.weak_bg_fill = WINDOW_TITLE;
    v.widgets.active.bg_fill = ACCENT.gamma_multiply(0.5);
    v.widgets.open.bg_fill = WINDOW_TITLE;
    v.widgets.open.weak_bg_fill = WINDOW_TITLE;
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
