//! Warna antarmuka. Tiap tema punya versi terang dan gelap.
use egui::{Color32, Context, CornerRadius, Shadow, Stroke, vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Skin {
    #[default]
    Blue,
    Paper,
    Forest,
    Rose,
    Grape,
    Mono,
}

/// Berurutan: paper, panel, raised, line, text, muted, accent, guide, dots.
type Colors = [u32; 9];

impl Skin {
    pub const ALL: [Skin; 6] = [Skin::Blue, Skin::Paper, Skin::Forest, Skin::Rose, Skin::Grape, Skin::Mono];

    pub fn label(self) -> &'static str {
        match self {
            Skin::Blue => "Blue",
            Skin::Paper => "Paper",
            Skin::Forest => "Forest",
            Skin::Rose => "Rose",
            Skin::Grape => "Grape",
            Skin::Mono => "Mono",
        }
    }

    #[rustfmt::skip]
    fn colors(self, dark: bool) -> Colors {
        match (self, dark) {
            (Skin::Blue, false) => [0xFFFFFF, 0xFFFFFF, 0xF1F4F9, 0xE2E7EF, 0x151A23, 0x626B7A, 0x2563EB, 0xE0357A, 0xE1E6EE],
            (Skin::Blue, true) => [0x11141A, 0x1A1E26, 0x252A34, 0x303643, 0xEBEEF4, 0x97A0B0, 0x74A7FF, 0xFF7AA8, 0x242933],
            (Skin::Paper, false) => [0xFBF6EA, 0xFFFCF4, 0xF3ECDB, 0xE6DCC5, 0x2C2417, 0x75684F, 0xA8480F, 0x2563EB, 0xE6DCC5],
            (Skin::Paper, true) => [0x1B1712, 0x25201A, 0x322B23, 0x3F372D, 0xF3EADB, 0xAEA08A, 0xF0A35E, 0x7DB2FF, 0x2E2820],
            (Skin::Forest, false) => [0xFAFCF9, 0xFFFFFF, 0xEEF4EE, 0xDCE6DC, 0x16201A, 0x5C6B61, 0x0B7A4B, 0xE0357A, 0xDDE7DD],
            (Skin::Forest, true) => [0x101613, 0x18201C, 0x222C27, 0x2E3A34, 0xE8F0EB, 0x93A39A, 0x5CD39A, 0xFF7AA8, 0x212A25],
            (Skin::Rose, false) => [0xFFFBFC, 0xFFFFFF, 0xFBF0F3, 0xF2DFE5, 0x26161B, 0x7B616A, 0xC72658, 0x2563EB, 0xF0DEE4],
            (Skin::Rose, true) => [0x191214, 0x231A1D, 0x302428, 0x3E2F34, 0xF6E9ED, 0xB398A1, 0xFF8AAE, 0x7DB2FF, 0x2D2125],
            (Skin::Grape, false) => [0xFDFCFF, 0xFFFFFF, 0xF4F0FB, 0xE6DFF3, 0x1D1829, 0x6A6280, 0x6D3FD4, 0xD9367A, 0xE6E0F2],
            (Skin::Grape, true) => [0x14111C, 0x1D1927, 0x292436, 0x363045, 0xEEEAF7, 0xA099B4, 0xB49AFF, 0xFF7AA8, 0x272232],
            (Skin::Mono, false) => [0xFFFFFF, 0xFFFFFF, 0xF2F2F2, 0xE0E0E0, 0x141414, 0x666666, 0x1F1F1F, 0xD6336C, 0xE2E2E2],
            (Skin::Mono, true) => [0x0F0F0F, 0x191919, 0x262626, 0x333333, 0xF0F0F0, 0x9C9C9C, 0xE8E8E8, 0xFF7AA8, 0x242424],
        }
    }
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub paper: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub guide: Color32,
    pub dots: Color32,
    /// Alas pilihan yang lagi aktif di panel.
    pub tint: Color32,
    pub shadow: Shadow,
}

pub fn theme(skin: Skin, dark: bool) -> Theme {
    let c = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let [paper, panel, raised, line, text, muted, accent, guide, dots] = skin.colors(dark).map(c);
    let shadow = Shadow {
        offset: [0, 4],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 90 } else { 22 }),
    };
    let tint = accent.gamma_multiply(if dark { 0.2 } else { 0.12 });
    Theme { dark, paper, panel, raised, line, text, muted, accent, guide, dots, tint, shadow }
}

/// `follow` = jendelanya ikut terang-gelap sistem, jadi jangan dikunci.
pub fn apply_theme(ctx: &Context, t: &Theme, follow: bool) {
    let dark = t.dark;
    ctx.set_theme(match (follow, dark) {
        (true, _) => egui::ThemePreference::System,
        (_, true) => egui::ThemePreference::Dark,
        (_, false) => egui::ThemePreference::Light,
    });
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        *v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = t.panel;
        v.window_fill = t.panel;
        v.window_stroke = Stroke::new(1.0, t.line);
        v.window_corner_radius = CornerRadius::same(14);
        v.menu_corner_radius = CornerRadius::same(10);
        v.window_shadow = t.shadow;
        v.popup_shadow = t.shadow;
        v.extreme_bg_color = t.raised;
        v.selection.bg_fill = t.accent.gamma_multiply(if dark { 0.35 } else { 0.2 });
        v.selection.stroke = Stroke::new(1.0, t.accent);
        let w = &mut v.widgets;
        for (x, bg) in [
            (&mut w.noninteractive, t.panel),
            (&mut w.inactive, t.raised),
            (&mut w.hovered, t.line),
            (&mut w.active, t.line),
            (&mut w.open, t.line),
        ] {
            x.bg_fill = bg;
            x.weak_bg_fill = bg;
            x.fg_stroke = Stroke::new(1.0, t.text);
            x.bg_stroke = Stroke::NONE;
            x.corner_radius = CornerRadius::same(8);
            x.expansion = 0.0;
        }
        w.noninteractive.bg_stroke = Stroke::new(1.0, t.line);
        s.spacing.item_spacing = vec2(6.0, 6.0);
        s.spacing.button_padding = vec2(8.0, 4.0);
        s.spacing.interact_size.y = 26.0;
    });
}
