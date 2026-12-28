//! Warna dokumen jadi warna layar.
use crate::domain::Rgb;
use egui::Color32;

/// Balik terang-gelap tapi hue tetap, supaya diagram yang sama enak dilihat di mode gelap.
pub fn themed(c: Rgb, dark: bool) -> Color32 {
    let [r, g, b] = c;
    if !dark {
        return Color32::from_rgb(r, g, b);
    }
    let f = [r, g, b].map(|v| v as f32 / 255.0);
    let (max, min) = (f[0].max(f[1]).max(f[2]), f[0].min(f[1]).min(f[2]));
    let shift = (0.98 - (max + min) * 0.43) - (max + min) / 2.0;
    let l = (max + min) / 2.0 + shift;
    // Jaga saturasi HSL saat lightness digeser.
    let room = |l: f32| 1.0 - (2.0 * l - 1.0).abs();
    let k = (room(l) / room((max + min) / 2.0).max(0.02)).min(1.0);
    let mid = (max + min) / 2.0;
    let o = f.map(|v| ((l + (v - mid) * k).clamp(0.0, 1.0) * 255.0) as u8);
    Color32::from_rgb(o[0], o[1], o[2])
}

/// Warna logo. Yang gelap dicerahkan di mode gelap; yang sudah terang dibiarkan seaslinya.
pub fn logo_color(c: Rgb, dark: bool) -> Color32 {
    let plain = themed(c, false);
    if !dark {
        return plain;
    }
    let light = |c: Color32| egui::Rgba::from(c).intensity();
    let mut c = if light(plain) < 0.05 { themed(c, true) } else { plain };
    while light(c) < 0.32 {
        c = c.lerp_to_gamma(Color32::WHITE, 0.08);
    }
    c
}
