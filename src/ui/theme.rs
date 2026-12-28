//! Warna antarmuka, terang dan gelap.
use egui::{Color32, Context, CornerRadius, Shadow, Stroke, vec2};

#[derive(Clone, Copy)]
pub struct Theme {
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

pub fn theme(dark: bool) -> Theme {
    let c = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let [paper, panel, raised, line, text, muted, accent, guide, dots] = if dark {
        [0x131516, 0x1C1F20, 0x272B2C, 0x313637, 0xECEEEE, 0x98A0A1, 0x4FD0A8, 0xFF7AA8, 0x25292A]
    } else {
        [0xFFFFFF, 0xFFFFFF, 0xF2F4F4, 0xE4E7E7, 0x181B1B, 0x697172, 0x087F5F, 0xE0357A, 0xE3E7E7]
    }
    .map(c);
    let shadow = Shadow {
        offset: [0, 4],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 90 } else { 22 }),
    };
    let tint = accent.gamma_multiply(if dark { 0.2 } else { 0.12 });
    Theme { paper, panel, raised, line, text, muted, accent, guide, dots, tint, shadow }
}

pub fn apply_theme(ctx: &Context, dark: bool) {
    let t = theme(dark);
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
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
