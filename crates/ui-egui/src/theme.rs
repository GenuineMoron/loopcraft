//! Design tokens: every colour and metric the panels use. The palette is our own slate-and-amber
//! scheme, chosen by eye for a dense, dark music workstation.

use egui::{Color32, Stroke};

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const TOOLBAR: Color32 = rgb(84, 94, 103);
pub const INSET: Color32 = rgb(52, 60, 67);
pub const INSET_DARK: Color32 = rgb(38, 45, 51);
pub const WORKSPACE: Color32 = rgb(72, 82, 91);
pub const WINDOW: Color32 = rgb(46, 55, 62);
pub const WINDOW_TITLE: Color32 = rgb(58, 68, 76);
pub const BORDER: Color32 = rgb(28, 34, 39);
pub const TEXT: Color32 = rgb(214, 221, 226);
pub const TEXT_DIM: Color32 = rgb(146, 158, 167);
pub const TEXT_DARK: Color32 = rgb(30, 36, 41);
pub const ACCENT: Color32 = rgb(246, 160, 62);
pub const LED: Color32 = rgb(150, 226, 66);
pub const LED_OFF: Color32 = rgb(58, 70, 62);
pub const RECORD: Color32 = rgb(226, 78, 70);

pub const RACK: Color32 = rgb(92, 103, 113);
pub const RACK_BUTTON: Color32 = rgb(122, 134, 144);
pub const STEP_A: Color32 = rgb(78, 88, 96);
pub const STEP_B: Color32 = rgb(108, 76, 78);
pub const STEP_A_ON: Color32 = rgb(222, 229, 233);
pub const STEP_B_ON: Color32 = rgb(240, 204, 204);

pub const GRID: Color32 = rgb(44, 58, 66);
pub const GRID_ALT: Color32 = rgb(49, 64, 72);
pub const GRID_BLACK_KEY: Color32 = rgb(38, 50, 57);
pub const GRID_LINE: Color32 = rgb(36, 47, 54);
pub const GRID_BAR: Color32 = rgb(24, 32, 37);
pub const TRACK_HEADER: Color32 = rgb(98, 110, 121);
pub const RULER: Color32 = rgb(40, 50, 57);
pub const PLAYHEAD: Color32 = rgb(140, 232, 96);

pub const MIXER: Color32 = rgb(46, 55, 62);
pub const MIXER_SELECTED: Color32 = rgb(62, 74, 83);
pub const FADER_SLOT: Color32 = rgb(24, 30, 34);
pub const FADER_CAP: Color32 = rgb(206, 213, 218);
pub const METER_LOW: Color32 = rgb(120, 214, 72);
pub const METER_HIGH: Color32 = rgb(240, 150, 60);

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

pub fn install(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = WORKSPACE;
    v.window_fill = WINDOW;
    v.window_stroke = line(BORDER);
    v.window_corner_radius = egui::CornerRadius::same(4);
    v.menu_corner_radius = egui::CornerRadius::same(3);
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
