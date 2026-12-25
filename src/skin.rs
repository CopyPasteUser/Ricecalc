//! Skin tokens: palettes (light and dark), fonts, egui visuals and menu
//! styles for the Windows 10, Luna, Mac and Phantom (noir-comic) looks. All colours are original
//! approximations; no assets of the imitated systems are used.
use crate::config::Theme;
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Shadow, Stroke, Style,
    TextStyle, style::StyleModifier,
};
use std::{fs, path::PathBuf, process::Command, sync::Arc};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub chrome: Color32,
    pub menu_bar: Color32,
    pub display_bg: Color32,
    pub panel_bg: Color32,
    pub text: Color32,
    pub subtle: Color32,
    pub border: Color32,
    pub sel_bg: Color32,
    pub sel_fg: Color32,
    pub hover: Color32,
    pub menu_bg: Color32,
    pub menu_hl: Color32,
    pub menu_hl_text: Color32,
    pub error: Color32,
    pub radius: u8,
    /// Hover fill for the accent colour (Phantom only; otherwise equals `sel_bg`).
    pub accent_hover: Color32,
    /// Noir-comic skin: hard contours and a red active fill.
    pub phantom: bool,
}

pub fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// XP had no dark mode, so the Luna skin stays light.
pub fn supports_dark(skin: Theme) -> bool {
    skin != Theme::Luna
}

pub fn palette(skin: Theme, dark: bool) -> Palette {
    let dark = dark && supports_dark(skin);
    match (skin, dark) {
        (Theme::Luna, _) => Palette {
            dark: false,
            chrome: rgb(0xECE9D8),
            menu_bar: rgb(0xECE9D8),
            display_bg: Color32::WHITE,
            panel_bg: rgb(0xF4F3EE),
            text: Color32::BLACK,
            subtle: rgb(0x444444),
            border: rgb(0x7F9DB9),
            sel_bg: rgb(0x316AC5),
            sel_fg: Color32::WHITE,
            hover: rgb(0xFFF1C9),
            menu_bg: Color32::WHITE,
            menu_hl: rgb(0x316AC5),
            menu_hl_text: Color32::WHITE,
            error: rgb(0xA00000),
            radius: 3,
            accent_hover: rgb(0x316AC5),
            phantom: false,
        },
        (Theme::Macos, false) => Palette {
            dark: false,
            chrome: rgb(0xECECEC),
            menu_bar: rgb(0xE4E4E6),
            display_bg: rgb(0xECECEC),
            panel_bg: rgb(0xE2E2E6),
            text: rgb(0x1D1D1F),
            subtle: rgb(0x6E6E73),
            border: rgb(0xC8C8CE),
            sel_bg: rgb(0xFF9F0A),
            sel_fg: Color32::WHITE,
            hover: rgb(0xD8D8DC),
            menu_bg: rgb(0xF2F2F3),
            menu_hl: rgb(0x2D6FE4),
            menu_hl_text: Color32::WHITE,
            error: rgb(0xD70015),
            radius: 8,
            accent_hover: rgb(0xFF9F0A),
            phantom: false,
        },
        (Theme::Macos, true) => Palette {
            dark: true,
            chrome: rgb(0x1C1C1E),
            menu_bar: rgb(0x242426),
            display_bg: rgb(0x1C1C1E),
            panel_bg: rgb(0x242426),
            text: Color32::WHITE,
            subtle: rgb(0x98989D),
            border: rgb(0x3A3A3C),
            sel_bg: rgb(0xFF9F0A),
            sel_fg: Color32::WHITE,
            hover: rgb(0x3A3A3C),
            menu_bg: rgb(0x2C2C2E),
            menu_hl: rgb(0x2D6FE4),
            menu_hl_text: Color32::WHITE,
            error: rgb(0xFF6961),
            radius: 8,
            accent_hover: rgb(0xFF9F0A),
            phantom: false,
        },
        (Theme::Phantom, true) => Palette {
            dark: true,
            chrome: rgb(0x0A0A0C),
            menu_bar: rgb(0x141418),
            display_bg: rgb(0x0A0A0C),
            panel_bg: rgb(0x141418),
            text: Color32::WHITE,
            subtle: rgb(0xB8B8C0),
            border: Color32::WHITE,
            sel_bg: rgb(0xD90416),
            sel_fg: Color32::WHITE,
            hover: rgb(0xFF1F33),
            menu_bg: rgb(0x141418),
            menu_hl: rgb(0xD90416),
            menu_hl_text: Color32::WHITE,
            error: rgb(0xFF4D5A),
            radius: 0,
            accent_hover: rgb(0xFF1F33),
            phantom: true,
        },
        (Theme::Phantom, false) => Palette {
            dark: false,
            chrome: rgb(0xF5F5F5),
            menu_bar: Color32::WHITE,
            display_bg: rgb(0xF5F5F5),
            panel_bg: Color32::WHITE,
            text: rgb(0x0A0A0C),
            subtle: rgb(0x4A4A52),
            border: rgb(0x0A0A0C),
            sel_bg: rgb(0xD90416),
            sel_fg: Color32::WHITE,
            hover: rgb(0xFF1F33),
            menu_bg: Color32::WHITE,
            menu_hl: rgb(0xD90416),
            menu_hl_text: Color32::WHITE,
            error: rgb(0xD90416),
            radius: 0,
            accent_hover: rgb(0xFF1F33),
            phantom: true,
        },
        (_, true) => Palette {
            dark: true,
            chrome: rgb(0x202020),
            menu_bar: rgb(0x1F1F1F),
            display_bg: rgb(0x202020),
            panel_bg: rgb(0x282828),
            text: Color32::WHITE,
            subtle: rgb(0xA8A8A8),
            border: rgb(0x3A3A3A),
            sel_bg: rgb(0x0078D7),
            sel_fg: Color32::WHITE,
            hover: rgb(0x3B3B3B),
            menu_bg: rgb(0x2B2B2B),
            menu_hl: rgb(0x414141),
            menu_hl_text: Color32::WHITE,
            error: rgb(0xFF99A4),
            radius: 2,
            accent_hover: rgb(0x0078D7),
            phantom: false,
        },
        (_, false) => Palette {
            dark: false,
            chrome: rgb(0xF3F3F3),
            menu_bar: rgb(0xE8E8E8),
            display_bg: rgb(0xF3F3F3),
            panel_bg: rgb(0xF9F9F9),
            text: rgb(0x1A1A1A),
            subtle: rgb(0x5A5A5A),
            border: rgb(0xD2D2D2),
            sel_bg: rgb(0x0078D7),
            sel_fg: Color32::WHITE,
            hover: rgb(0xDFDFDF),
            menu_bg: rgb(0xF2F2F2),
            menu_hl: rgb(0x91C9F7),
            menu_hl_text: Color32::BLACK,
            error: rgb(0xB00020),
            radius: 2,
            accent_hover: rgb(0x0078D7),
            phantom: false,
        },
    }
}

pub fn ui_text_size(skin: Theme) -> f32 {
    match skin {
        Theme::Luna => 12.0,
        _ => 13.0,
    }
}

/// Resolve system fonts off the UI thread so the first frame paints immediately.
pub fn load_fonts_async(ctx: egui::Context, skin: Theme) {
    std::thread::spawn(move || {
        load_fonts(&ctx, skin);
        ctx.request_repaint();
    });
}

pub fn load_fonts(ctx: &egui::Context, skin: Theme) {
    let mut fonts = FontDefinitions::default();
    let pattern = match skin {
        Theme::Luna => "Tahoma,Verdana,DejaVu Sans",
        Theme::Macos => "SF Pro Text,Inter,Cantarell,Noto Sans",
        _ => "Segoe UI,Selawik,Noto Sans",
    };
    if let Some(bytes) = system_font(pattern) {
        fonts
            .font_data
            .insert("skin-ui".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
            family.insert(0, "skin-ui".into());
        }
    }
    let mono = match skin {
        Theme::Luna => "Lucida Console,DejaVu Sans Mono,monospace",
        Theme::Macos => "Menlo,DejaVu Sans Mono,monospace",
        _ => "Consolas,Cascadia Mono,DejaVu Sans Mono,monospace",
    };
    if let Some(bytes) = system_font(mono) {
        fonts
            .font_data
            .insert("skin-mono".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
            family.insert(0, "skin-mono".into());
        }
    }
    if skin == Theme::Phantom {
        crate::phantom::add_font(&mut fonts);
    }
    ctx.set_fonts(fonts);
}

fn system_font(pattern: &str) -> Option<Vec<u8>> {
    let out = Command::new("fc-match")
        .args(["-f", "%{file}", pattern])
        .output()
        .ok()?;
    let path = PathBuf::from(String::from_utf8(out.stdout).ok()?);
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if ext != "ttf" && ext != "otf" {
        return None;
    }
    if fs::metadata(&path).ok()?.len() > 20 * 1024 * 1024 {
        return None;
    }
    fs::read(path).ok()
}

pub fn palette_with_override(
    skin: Theme,
    dark: bool,
    custom: Option<&crate::active_theme::ActiveTheme>,
) -> Palette {
    let mut p = palette(skin, dark);
    let Some(active) = custom.filter(|t| t.use_custom_palette) else {
        return p;
    };
    let c = |s: &str, fallback: Color32| {
        crate::active_theme::parse_hex_color(s)
            .map(|[r, g, b]| Color32::from_rgb(r, g, b))
            .unwrap_or(fallback)
    };
    p.dark = active.color_mode == "dark";
    p.chrome = c(&active.palette.surface, p.chrome);
    p.menu_bar = c(&active.palette.surface_alt, p.menu_bar);
    p.panel_bg = p.menu_bar;
    p.menu_bg = p.menu_bar;
    p.display_bg = c(&active.palette.canvas, p.display_bg);
    p.text = c(&active.palette.text, p.text);
    p.subtle = c(&active.palette.subtle, p.subtle);
    p.border = c(&active.palette.border, p.border);
    p.sel_bg = c(&active.palette.accent, p.sel_bg);
    p.hover = p.sel_bg;
    p.menu_hl = p.sel_bg;
    p.accent_hover = p.sel_bg;
    p.sel_fg = c(&active.palette.accent_text, p.sel_fg);
    p.menu_hl_text = p.sel_fg;
    p.error = c(&active.palette.error, p.error);
    p.radius = active.palette.corner_radius;
    p
}

pub fn apply_visuals(ctx: &egui::Context, skin: Theme, dark: bool) {
    apply_visuals_with_palette(ctx, skin, palette(skin, dark));
}

pub fn apply_visuals_with_palette(ctx: &egui::Context, skin: Theme, p: Palette) {
    let mut visuals = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let radius = CornerRadius::same(p.radius);
    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.fg_stroke.color = p.text;
        w.corner_radius = radius;
        w.expansion = 0.0;
    }
    visuals.panel_fill = p.chrome;
    visuals.window_fill = p.panel_bg;
    visuals.extreme_bg_color = p.display_bg;
    visuals.faint_bg_color = p.panel_bg;
    visuals.selection.bg_fill = p.sel_bg;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.sel_fg);
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    visuals.window_corner_radius =
        CornerRadius::same(if skin == Theme::Macos { 10 } else { p.radius });
    visuals.menu_corner_radius = radius;
    visuals.popup_shadow = Shadow {
        offset: [2, 3],
        blur: 6,
        spread: 0,
        color: Color32::from_black_alpha(if p.dark { 110 } else { 45 }),
    };
    if skin == Theme::Phantom {
        phantom_visuals(&mut visuals, &p);
    }
    ctx.set_visuals(visuals);
    let size = ui_text_size(skin);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(8.0, 3.0);
        style.interaction.selectable_labels = false;
        for (text_style, font) in style.text_styles.iter_mut() {
            match text_style {
                TextStyle::Body | TextStyle::Button => font.size = size,
                TextStyle::Small => font.size = size - 2.0,
                TextStyle::Heading => font.size = size + 3.0,
                _ => {}
            }
        }
    });
}

/// Noir-comic widget look: square corners, hard contours, red active fill.
fn phantom_visuals(visuals: &mut egui::Visuals, p: &Palette) {
    let w = &mut visuals.widgets;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    w.noninteractive.bg_fill = p.panel_bg;
    w.inactive.bg_fill = p.panel_bg;
    w.inactive.weak_bg_fill = p.panel_bg;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    w.hovered.bg_fill = p.accent_hover;
    w.hovered.weak_bg_fill = p.accent_hover;
    w.hovered.bg_stroke = Stroke::new(2.0_f32, p.border);
    w.hovered.fg_stroke.color = p.sel_fg;
    for v in [&mut w.active, &mut w.open] {
        v.bg_fill = p.sel_bg;
        v.weak_bg_fill = p.sel_bg;
        v.bg_stroke = Stroke::new(2.0_f32, p.border);
        v.fg_stroke.color = p.sel_fg;
    }
    visuals.window_stroke = Stroke::new(2.0_f32, p.border);
    visuals.window_corner_radius = CornerRadius::ZERO;
    visuals.menu_corner_radius = CornerRadius::ZERO;
    visuals.window_shadow = Shadow {
        offset: [6, 6],
        blur: 0,
        spread: 0,
        color: p.sel_bg,
    };
    visuals.popup_shadow = Shadow {
        offset: [3, 3],
        blur: 0,
        spread: 0,
        color: p.sel_bg,
    };
    visuals.selection.bg_fill = p.sel_bg;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.sel_fg);
}

/// Headings in the Phantom skin are bold-style uppercase; other skins keep the text.
pub fn heading_text(skin: Theme, text: &str) -> String {
    if skin == Theme::Phantom {
        text.to_uppercase()
    } else {
        text.to_owned()
    }
}

pub fn menu_bar_style(skin: Theme, dark: bool) -> StyleModifier {
    let p = palette(skin, dark);
    StyleModifier::from(move |style: &mut Style| {
        egui::containers::menu::menu_style(style);
        style.spacing.button_padding = egui::vec2(6.0, 2.0);
        style.spacing.item_spacing.x = 0.0;
        let w = &mut style.visuals.widgets;
        for v in [&mut w.hovered, &mut w.open, &mut w.active] {
            v.weak_bg_fill = p.menu_hl;
            v.bg_fill = p.menu_hl;
            v.bg_stroke = Stroke::NONE;
            v.fg_stroke.color = p.menu_hl_text;
            v.corner_radius = CornerRadius::same(0);
        }
        w.inactive.fg_stroke.color = p.text;
    })
}

pub fn menu_popup_style(skin: Theme, dark: bool) -> StyleModifier {
    let p = palette(skin, dark);
    StyleModifier::from(move |style: &mut Style| {
        egui::containers::menu::menu_style(style);
        style.visuals.window_fill = p.menu_bg;
        style.visuals.window_stroke = Stroke::new(1.0_f32, p.border);
        style.visuals.menu_corner_radius =
            CornerRadius::same(if skin == Theme::Macos { 7 } else { 0 });
        style.spacing.menu_width = 210.0;
        let w = &mut style.visuals.widgets;
        for v in [&mut w.hovered, &mut w.open, &mut w.active] {
            v.weak_bg_fill = p.menu_hl;
            v.bg_fill = p.menu_hl;
            v.bg_stroke = Stroke::NONE;
            v.fg_stroke.color = p.menu_hl_text;
            v.corner_radius = CornerRadius::same(if skin == Theme::Macos { 4 } else { 0 });
        }
        w.inactive.fg_stroke.color = p.text;
        w.noninteractive.fg_stroke.color = p.text;
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_palettes_only_where_supported() {
        assert!(palette(Theme::Windows10, true).dark);
        assert!(palette(Theme::Macos, true).dark);
        assert!(!palette(Theme::Luna, true).dark, "XP had no dark mode");
        assert!(palette(Theme::Phantom, true).dark);
        assert!(!palette(Theme::Phantom, false).dark);
    }

    #[test]
    fn phantom_palette_matches_spec() {
        let d = palette(Theme::Phantom, true);
        assert_eq!(d.chrome, rgb(0x0A0A0C));
        assert_eq!(d.panel_bg, rgb(0x141418));
        assert_eq!(d.border, Color32::WHITE);
        assert_eq!(d.sel_bg, rgb(0xD90416));
        assert_eq!(d.accent_hover, rgb(0xFF1F33));
        assert_eq!(d.subtle, rgb(0xB8B8C0));
        let l = palette(Theme::Phantom, false);
        assert_eq!(l.chrome, rgb(0xF5F5F5));
        assert_eq!(l.panel_bg, Color32::WHITE);
        assert_eq!(l.border, rgb(0x0A0A0C));
        assert_eq!(l.sel_bg, rgb(0xD90416));
        assert_eq!(l.text, rgb(0x0A0A0C));
        assert_eq!(l.subtle, rgb(0x4A4A52));
        assert_eq!(d.radius, 0);
        assert_eq!(l.radius, 0);
    }

    #[test]
    fn phantom_visuals_are_square_with_red_selection() {
        for dark in [true, false] {
            let ctx = egui::Context::default();
            apply_visuals(&ctx, Theme::Phantom, dark);
            let v = ctx.style().visuals.clone();
            assert_eq!(v.window_corner_radius, CornerRadius::ZERO);
            assert_eq!(v.menu_corner_radius, CornerRadius::ZERO);
            assert_eq!(v.widgets.inactive.corner_radius, CornerRadius::ZERO);
            assert_eq!(v.widgets.active.corner_radius, CornerRadius::ZERO);
            assert_eq!(v.selection.bg_fill, rgb(0xD90416));
            assert_eq!(v.widgets.active.bg_fill, rgb(0xD90416));
            assert_eq!(v.widgets.active.fg_stroke.color, Color32::WHITE);
            assert_eq!(
                v.panel_fill,
                if dark { rgb(0x0A0A0C) } else { rgb(0xF5F5F5) }
            );
        }
    }

    #[test]
    fn phantom_headings_are_uppercase_only_there() {
        assert_eq!(heading_text(Theme::Phantom, "History"), "HISTORY");
        assert_eq!(heading_text(Theme::Macos, "History"), "History");
    }

    #[test]
    fn skins_are_distinct() {
        assert_ne!(
            palette(Theme::Windows10, true).sel_bg,
            palette(Theme::Macos, true).sel_bg
        );
        assert_ne!(
            palette(Theme::Luna, false).chrome,
            palette(Theme::Windows10, false).chrome
        );
    }
}
