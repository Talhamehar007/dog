use crate::config::ThemeId;
use egui::{Color32, CornerRadius, Stroke, Style, Visuals};
use two_face::theme::EmbeddedThemeName;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg_canvas: Color32,
    pub bg_chrome: Color32,
    pub bg_sidebar: Color32,
    pub bg_elevated: Color32,
    pub bg_tab_active: Color32,
    pub bg_tab_hover: Color32,
    pub bg_active_line: Color32,
    pub bg_selection: Color32,
    pub bg_match: Color32,
    pub bg_match_active: Color32,
    pub border: Color32,
    pub border_subtle: Color32,
    pub fg_primary: Color32,
    pub fg_muted: Color32,
    pub fg_gutter: Color32,
    pub fg_gutter_active: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub dirty_dot: Color32,
    pub warn: Color32,
    pub error: Color32,
    pub syntect_theme: EmbeddedThemeName,
}

impl Palette {
    pub fn for_theme(id: ThemeId) -> Self {
        match id {
            ThemeId::ObsidianInk => Self {
                dark: true,
                bg_canvas: Color32::from_rgb(0x13, 0x15, 0x1a),
                bg_chrome: Color32::from_rgb(0x0e, 0x10, 0x14),
                bg_sidebar: Color32::from_rgb(0x10, 0x12, 0x17),
                bg_elevated: Color32::from_rgb(0x1a, 0x1d, 0x24),
                bg_tab_active: Color32::from_rgb(0x18, 0x1b, 0x22),
                bg_tab_hover: Color32::from_rgb(0x15, 0x18, 0x1e),
                bg_active_line: Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 10),
                bg_selection: Color32::from_rgba_unmultiplied(0x63, 0x9c, 0xff, 58),
                bg_match: Color32::from_rgba_unmultiplied(0xe5, 0xb5, 0x67, 52),
                bg_match_active: Color32::from_rgba_unmultiplied(0xf0, 0x9b, 0x45, 115),
                border: Color32::from_rgb(0x26, 0x2a, 0x34),
                border_subtle: Color32::from_rgb(0x1e, 0x22, 0x2a),
                fg_primary: Color32::from_rgb(0xe4, 0xe8, 0xf0),
                fg_muted: Color32::from_rgb(0x88, 0x90, 0xa0),
                fg_gutter: Color32::from_rgb(0x52, 0x59, 0x68),
                fg_gutter_active: Color32::from_rgb(0xd8, 0xa6, 0x68),
                accent: Color32::from_rgb(0xdc, 0xa2, 0x5c),
                accent_soft: Color32::from_rgba_unmultiplied(0xdc, 0xa2, 0x5c, 36),
                dirty_dot: Color32::from_rgb(0xeb, 0xa0, 0x52),
                warn: Color32::from_rgb(0xe5, 0xb5, 0x67),
                error: Color32::from_rgb(0xe0, 0x6c, 0x75),
                syntect_theme: EmbeddedThemeName::OneHalfDark,
            },
            ThemeId::WarmPaper => Self {
                dark: false,
                bg_canvas: Color32::from_rgb(0xfa, 0xf8, 0xf4),
                bg_chrome: Color32::from_rgb(0xf0, 0xec, 0xe4),
                bg_sidebar: Color32::from_rgb(0xf4, 0xf0, 0xe8),
                bg_elevated: Color32::from_rgb(0xff, 0xfd, 0xfa),
                bg_tab_active: Color32::from_rgb(0xfa, 0xf8, 0xf4),
                bg_tab_hover: Color32::from_rgb(0xe8, 0xe3, 0xd9),
                bg_active_line: Color32::from_rgba_unmultiplied(0x28, 0x22, 0x18, 12),
                bg_selection: Color32::from_rgba_unmultiplied(0x3a, 0x7c, 0xd4, 48),
                bg_match: Color32::from_rgba_unmultiplied(0xe6, 0xa8, 0x28, 65),
                bg_match_active: Color32::from_rgba_unmultiplied(0xd9, 0x6b, 0x27, 115),
                border: Color32::from_rgb(0xdc, 0xd6, 0xca),
                border_subtle: Color32::from_rgb(0xe6, 0xe0, 0xd5),
                fg_primary: Color32::from_rgb(0x23, 0x20, 0x1c),
                fg_muted: Color32::from_rgb(0x70, 0x69, 0x5f),
                fg_gutter: Color32::from_rgb(0xa3, 0x9b, 0x8e),
                fg_gutter_active: Color32::from_rgb(0xb8, 0x5d, 0x25),
                accent: Color32::from_rgb(0xb8, 0x5d, 0x25),
                accent_soft: Color32::from_rgba_unmultiplied(0xb8, 0x5d, 0x25, 28),
                dirty_dot: Color32::from_rgb(0xc9, 0x62, 0x26),
                warn: Color32::from_rgb(0xb5, 0x76, 0x14),
                error: Color32::from_rgb(0xc9, 0x3b, 0x3b),
                syntect_theme: EmbeddedThemeName::OneHalfLight,
            },
            ThemeId::NordicSlate => Self {
                dark: true,
                bg_canvas: Color32::from_rgb(0x24, 0x29, 0x33),
                bg_chrome: Color32::from_rgb(0x1d, 0x21, 0x2a),
                bg_sidebar: Color32::from_rgb(0x20, 0x25, 0x2f),
                bg_elevated: Color32::from_rgb(0x2c, 0x32, 0x3f),
                bg_tab_active: Color32::from_rgb(0x28, 0x2e, 0x3a),
                bg_tab_hover: Color32::from_rgb(0x25, 0x2a, 0x35),
                bg_active_line: Color32::from_rgba_unmultiplied(0xec, 0xef, 0xf4, 12),
                bg_selection: Color32::from_rgba_unmultiplied(0x88, 0xc0, 0xd0, 58),
                bg_match: Color32::from_rgba_unmultiplied(0xeb, 0xcb, 0x8b, 56),
                bg_match_active: Color32::from_rgba_unmultiplied(0xd0, 0x87, 0x70, 120),
                border: Color32::from_rgb(0x36, 0x3e, 0x4e),
                border_subtle: Color32::from_rgb(0x2e, 0x34, 0x42),
                fg_primary: Color32::from_rgb(0xe5, 0xe9, 0xf0),
                fg_muted: Color32::from_rgb(0x91, 0x9c, 0xb0),
                fg_gutter: Color32::from_rgb(0x5c, 0x67, 0x7d),
                fg_gutter_active: Color32::from_rgb(0x88, 0xc0, 0xd0),
                accent: Color32::from_rgb(0x88, 0xc0, 0xd0),
                accent_soft: Color32::from_rgba_unmultiplied(0x88, 0xc0, 0xd0, 34),
                dirty_dot: Color32::from_rgb(0xeb, 0xcb, 0x8b),
                warn: Color32::from_rgb(0xeb, 0xcb, 0x8b),
                error: Color32::from_rgb(0xbf, 0x61, 0x6a),
                syntect_theme: EmbeddedThemeName::Nord,
            },
            ThemeId::GruvboxWarm => Self {
                dark: true,
                bg_canvas: Color32::from_rgb(0x1d, 0x20, 0x21),
                bg_chrome: Color32::from_rgb(0x16, 0x18, 0x19),
                bg_sidebar: Color32::from_rgb(0x19, 0x1b, 0x1c),
                bg_elevated: Color32::from_rgb(0x28, 0x28, 0x28),
                bg_tab_active: Color32::from_rgb(0x24, 0x24, 0x24),
                bg_tab_hover: Color32::from_rgb(0x21, 0x21, 0x21),
                bg_active_line: Color32::from_rgba_unmultiplied(0xeb, 0xdb, 0xb2, 12),
                bg_selection: Color32::from_rgba_unmultiplied(0xd7, 0x99, 0x21, 62),
                bg_match: Color32::from_rgba_unmultiplied(0xfa, 0xbd, 0x2f, 56),
                bg_match_active: Color32::from_rgba_unmultiplied(0xfe, 0x80, 0x19, 125),
                border: Color32::from_rgb(0x3c, 0x38, 0x36),
                border_subtle: Color32::from_rgb(0x2e, 0x2b, 0x29),
                fg_primary: Color32::from_rgb(0xeb, 0xdb, 0xb2),
                fg_muted: Color32::from_rgb(0xa8, 0x99, 0x84),
                fg_gutter: Color32::from_rgb(0x66, 0x5c, 0x54),
                fg_gutter_active: Color32::from_rgb(0xfe, 0x80, 0x19),
                accent: Color32::from_rgb(0xfe, 0x80, 0x19),
                accent_soft: Color32::from_rgba_unmultiplied(0xfe, 0x80, 0x19, 36),
                dirty_dot: Color32::from_rgb(0xfa, 0xbd, 0x2f),
                warn: Color32::from_rgb(0xfa, 0xbd, 0x2f),
                error: Color32::from_rgb(0xfb, 0x49, 0x34),
                syntect_theme: EmbeddedThemeName::GruvboxDark,
            },
        }
    }

    pub fn apply_to_egui(&self, ctx: &egui::Context) {
        let mut visuals = if self.dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };

        visuals.panel_fill = self.bg_canvas;
        visuals.window_fill = self.bg_elevated;
        visuals.extreme_bg_color = self.bg_canvas;
        visuals.faint_bg_color = self.bg_chrome;
        visuals.code_bg_color = self.bg_elevated;
        visuals.override_text_color = Some(self.fg_primary);

        visuals.selection.bg_fill = self.bg_selection;
        visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);

        visuals.window_stroke = Stroke::new(1.0_f32, self.border);
        visuals.window_corner_radius = CornerRadius::same(8);

        visuals.widgets.noninteractive.bg_fill = self.bg_chrome;
        visuals.widgets.noninteractive.weak_bg_fill = self.bg_chrome;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.border_subtle);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.fg_primary);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(5);

        visuals.widgets.inactive.bg_fill = self.bg_elevated;
        visuals.widgets.inactive.weak_bg_fill = self.bg_elevated;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.border_subtle);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.fg_primary);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(5);

        visuals.widgets.hovered.bg_fill = self.bg_tab_hover;
        visuals.widgets.hovered.weak_bg_fill = self.bg_tab_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, self.fg_primary);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(5);

        visuals.widgets.active.bg_fill = self.accent_soft;
        visuals.widgets.active.weak_bg_fill = self.accent_soft;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, self.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, self.fg_primary);
        visuals.widgets.active.corner_radius = CornerRadius::same(5);

        let mut style = Style::default();
        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.scroll.bar_width = 7.0;
        style.spacing.scroll.floating = true;
        ctx.set_style(style);
    }
}

pub fn language_dot_color(syntax_name: &str) -> Color32 {
    let lower = syntax_name.to_ascii_lowercase();
    if lower.contains("rust") {
        Color32::from_rgb(0xde, 0x7c, 0x4c)
    } else if lower.contains("python") {
        Color32::from_rgb(0x4b, 0x8b, 0xbe)
    } else if lower.contains("typescript") || lower.contains("tsx") {
        Color32::from_rgb(0x31, 0x78, 0xc6)
    } else if lower.contains("javascript") || lower.contains("jsx") {
        Color32::from_rgb(0xf0, 0xdb, 0x4f)
    } else if lower.contains("go") {
        Color32::from_rgb(0x00, 0xad, 0xd8)
    } else if lower.contains("swift") {
        Color32::from_rgb(0xf0, 0x51, 0x38)
    } else if lower.contains("c++") || lower == "c" || lower.contains("objective") {
        Color32::from_rgb(0x65, 0x9a, 0xd2)
    } else if lower.contains("json") || lower.contains("yaml") || lower.contains("toml") {
        Color32::from_rgb(0x98, 0xc3, 0x79)
    } else if lower.contains("markdown") {
        Color32::from_rgb(0x7c, 0x98, 0xb3)
    } else if lower.contains("html") || lower.contains("xml") || lower.contains("svelte") {
        Color32::from_rgb(0xe3, 0x4c, 0x26)
    } else if lower.contains("css") || lower.contains("scss") {
        Color32::from_rgb(0x9b, 0x6b, 0xd8)
    } else if lower.contains("shell") || lower.contains("bash") || lower.contains("zsh") {
        Color32::from_rgb(0x89, 0xe0, 0x51)
    } else if lower.contains("sql") {
        Color32::from_rgb(0xe3, 0x8c, 0x00)
    } else if lower.contains("java") || lower.contains("kotlin") {
        Color32::from_rgb(0xb0, 0x72, 0x19)
    } else if lower.contains("ruby") {
        Color32::from_rgb(0xcc, 0x34, 0x2d)
    } else if lower.contains("zig") {
        Color32::from_rgb(0xf7, 0xa4, 0x1d)
    } else if lower.contains("docker") {
        Color32::from_rgb(0x38, 0x9b, 0xe9)
    } else if lower == "hex" {
        Color32::from_rgb(0xc6, 0x78, 0xdd)
    } else {
        Color32::from_rgb(0x88, 0x92, 0xa4)
    }
}
