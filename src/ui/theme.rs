//! Warna antarmuka, terang dan gelap.
use egui::{Color32, Context, CornerRadius, Stroke, vec2};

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
}

pub fn theme(dark: bool) -> Theme {
    let c = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let [paper, panel, raised, line, text, muted, accent, guide, dots] = if dark {
        [0x16181D, 0x1E2127, 0x2A2E36, 0x333842, 0xE4E6EB, 0x979EAC, 0x8DA2FF, 0xFF7AA8, 0x2C3038]
    } else {
        [0xFFFFFF, 0xF4F5F7, 0xE6E9EF, 0xDDE1E8, 0x23262D, 0x666D7A, 0x2F4BD8, 0xE0357A, 0xDADEE6]
    }
    .map(c);
    Theme { paper, panel, raised, line, text, muted, accent, guide, dots }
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
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(8);
        v.extreme_bg_color = t.paper;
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
            x.corner_radius = CornerRadius::same(6);
            x.expansion = 0.0;
        }
        w.noninteractive.bg_stroke = Stroke::new(1.0, t.line);
        s.spacing.item_spacing = vec2(6.0, 6.0);
        s.spacing.button_padding = vec2(8.0, 4.0);
        s.spacing.interact_size.y = 26.0;
    });
}
