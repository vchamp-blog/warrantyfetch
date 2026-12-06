//! Clarity-inspired palettes (the design system behind VMware Aria / VCF consoles).

use egui::{epaint::Shadow, Color32, CornerRadius, Stroke, Visuals};

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub app_bg: Color32,
    pub header_bg: Color32,
    pub header_text: Color32,
    pub card_bg: Color32,
    pub card_border: Color32,
    pub row_alt: Color32,
    pub input_bg: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub primary: Color32,
    pub primary_hover: Color32,
    pub on_primary: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub neutral: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub const DARK: Palette = Palette {
    dark: true,
    app_bg: hex(0x1B2A32),
    header_bg: hex(0x0F171C),
    header_text: hex(0xFAFAFA),
    card_bg: hex(0x21333B),
    card_border: hex(0x485764),
    row_alt: hex(0x25393F),
    input_bg: hex(0x17242B),
    text: hex(0xE9ECEF),
    text_muted: hex(0xADBBC4),
    primary: hex(0x0079B8),
    primary_hover: hex(0x0095D3),
    on_primary: hex(0xFFFFFF),
    success: hex(0x5EB715),
    warning: hex(0xFFB92E),
    danger: hex(0xF54F47),
    neutral: hex(0x8C9BA5),
};

pub const LIGHT: Palette = Palette {
    dark: false,
    app_bg: hex(0xF4F4F4),
    header_bg: hex(0x313131),
    header_text: hex(0xFAFAFA),
    card_bg: hex(0xFFFFFF),
    card_border: hex(0xCCCCCC),
    row_alt: hex(0xF7F9FA),
    input_bg: hex(0xFFFFFF),
    text: hex(0x313131),
    text_muted: hex(0x666666),
    primary: hex(0x0072A3),
    primary_hover: hex(0x004D8A),
    on_primary: hex(0xFFFFFF),
    success: hex(0x318700),
    warning: hex(0xC25400),
    danger: hex(0xDB2100),
    neutral: hex(0x737373),
};

pub fn palette(dark: bool) -> Palette {
    if dark { DARK } else { LIGHT }
}

pub fn apply(ctx: &egui::Context, p: &Palette) {
    let mut v = if p.dark { Visuals::dark() } else { Visuals::light() };
    let r3 = CornerRadius::same(3);

    v.panel_fill = p.app_bg;
    v.window_fill = p.card_bg;
    v.window_stroke = Stroke::new(1.0, p.card_border);
    v.window_corner_radius = CornerRadius::same(4);
    v.menu_corner_radius = r3;
    v.window_shadow = Shadow { offset: [0, 4], blur: 18, spread: 0, color: Color32::from_black_alpha(90) };
    v.popup_shadow = Shadow { offset: [0, 2], blur: 10, spread: 0, color: Color32::from_black_alpha(70) };
    v.extreme_bg_color = p.input_bg;
    v.text_edit_bg_color = Some(p.input_bg);
    v.faint_bg_color = p.row_alt;
    v.hyperlink_color = if p.dark { hex(0x49AFD9) } else { p.primary };
    v.override_text_color = Some(p.text);
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.danger;
    v.selection.bg_fill = p.primary.gamma_multiply(0.55);
    v.selection.stroke = Stroke::new(1.0, p.on_primary);

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.card_bg;
    w.noninteractive.weak_bg_fill = p.card_bg;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.card_border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    w.noninteractive.corner_radius = r3;

    for (state, fill, stroke) in [
        (&mut w.inactive, p.input_bg, p.card_border),
        (&mut w.hovered, p.row_alt, p.primary_hover),
        (&mut w.active, p.row_alt, p.primary),
        (&mut w.open, p.row_alt, p.primary),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, stroke);
        state.fg_stroke = Stroke::new(1.0, p.text);
        state.corner_radius = r3;
    }
    w.hovered.expansion = 0.0;
    w.active.expansion = 0.0;

    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.button_padding = egui::vec2(12.0, 5.0);
        s.spacing.item_spacing = egui::vec2(8.0, 7.0);
        s.spacing.interact_size.y = 26.0;
        s.spacing.window_margin = egui::Margin::same(18);
        use egui::{FontFamily::Proportional, FontId, TextStyle};
        s.text_styles.insert(TextStyle::Heading, FontId::new(19.0, Proportional));
        s.text_styles.insert(TextStyle::Body, FontId::new(13.5, Proportional));
        s.text_styles.insert(TextStyle::Button, FontId::new(13.5, Proportional));
        s.text_styles.insert(TextStyle::Small, FontId::new(11.5, Proportional));
    });
}
