//! Tombol dan isian yang dipakai berulang di panel.
use super::icons::{self, Icon};
use super::theme::Theme;
use crate::lang::tr;
use egui::{
    Align2, Button, Color32, FontId, Rect, Response, RichText, Role, Sense, Stroke, StrokeKind, TextureId,
    Ui, Vec2, WidgetInfo, vec2,
};

/// Nama untuk screen reader.
pub fn name(ui: &Ui, id: egui::Id, label: &str) {
    ui.ctx().accesskit_node_builder(id, |n| n.set_label(tr(label)));
}

pub fn heading(ui: &mut Ui, s: &str, t: &Theme) {
    ui.add_space(8.0);
    ui.label(RichText::new(tr(s)).size(12.0).color(t.muted));
}

/// Tombol berisi ikon. `name` dibaca screen reader dan muncul sebagai tooltip bareng `key`.
pub struct IconButton<'a> {
    pub icon: Icon,
    pub name: &'a str,
    pub key: &'a str,
    pub on: bool,
    pub size: Vec2,
    /// Dengan alas, supaya kelihatan sebagai satu baris pilihan.
    pub filled: bool,
    /// Bagian dari satu jalur pilihan, yang alasnya sudah dilukis.
    segment: bool,
    /// Nyala, tapi bukan alat yang lagi dipegang: cukup diberi warna tipis.
    tint: bool,
    /// Menggantikan `icon`.
    logo: Option<(TextureId, Color32)>,
    /// `name` bukan kalimat, misalnya nama merek, jadi nggak diterjemahkan.
    verbatim: bool,
    /// Nggak bisa diklik, dan ini alasannya.
    off: Option<&'a str>,
}

impl<'a> IconButton<'a> {
    pub fn new(icon: Icon, name: &'a str) -> Self {
        Self {
            icon,
            name,
            key: "",
            on: false,
            size: vec2(34.0, 30.0),
            filled: false,
            segment: false,
            tint: false,
            logo: None,
            verbatim: false,
            off: None,
        }
    }
    pub fn key(mut self, key: &'a str) -> Self {
        self.key = key;
        self
    }
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    pub fn size(mut self, size: Vec2) -> Self {
        self.size = size;
        self
    }
    pub fn filled(mut self) -> Self {
        self.filled = true;
        self
    }

    pub fn tinted(mut self, on: bool) -> Self {
        self.tint = on;
        self
    }

    pub fn disabled(mut self, why: &'a str) -> Self {
        self.off = Some(why);
        self
    }

    pub fn verbatim(mut self) -> Self {
        self.verbatim = true;
        self
    }
    pub fn logo(mut self, texture: TextureId, color: Color32) -> Self {
        self.logo = Some((texture, color));
        self
    }

    pub fn show(self, ui: &mut Ui, t: &Theme) -> Response {
        let label = if self.verbatim { self.name } else { tr(self.name) };
        let sense = if self.off.is_some() { Sense::hover() } else { Sense::click_and_drag() };
        let (r, resp) = ui.allocate_exact_size(self.size, sense);
        let hot = resp.hovered();
        let (bg, ink) = match (self.on, self.tint) {
            _ if self.off.is_some() => (Color32::TRANSPARENT, t.muted.gamma_multiply(0.45)),
            (true, _) if self.segment => (t.panel, t.text),
            (true, _) => (t.accent, t.panel),
            (_, true) => (t.tint, t.accent),
            _ if self.segment => (Color32::TRANSPARENT, if hot { t.text } else { t.muted }),
            _ if hot => (t.line, t.text),
            _ if self.filled => (t.raised, t.text),
            _ => (Color32::TRANSPARENT, t.text),
        };
        cell(ui, r, bg, self.segment && self.on, resp.has_focus(), t);
        let side = (self.size.min_elem() * 0.46).max(14.0);
        let area = Rect::from_center_size(r.center(), Vec2::splat(side));
        match self.logo {
            Some((texture, color)) => {
                let whole = Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                let color = if self.on { t.panel } else { color };
                ui.painter().image(texture, area.expand(2.0), whole, color);
            }
            None => icons::paint(ui.painter(), self.icon, area, ink),
        }
        resp.widget_info(|| {
            WidgetInfo::selected(Role::Button, self.off.is_none(), self.on || self.tint, label)
        });
        let tip = match self.off {
            Some(why) => tr(why).to_owned(),
            None if self.key.is_empty() => label.to_owned(),
            None => format!("{label}  ({})", self.key),
        };
        resp.on_hover_text(tip)
    }
}

fn cell(ui: &Ui, r: Rect, bg: Color32, outlined: bool, focus: bool, t: &Theme) {
    let line = match (focus, outlined) {
        (true, _) => Stroke::new(1.5, t.accent),
        (_, true) => Stroke::new(1.0, t.line),
        _ => Stroke::NONE,
    };
    ui.painter().rect(r, 8.0, bg, line, StrokeKind::Inside);
}

/// Satu jalur berisi `n` pilihan sama lebar.
fn track(ui: &mut Ui, n: usize, t: &Theme, mut add: impl FnMut(&mut Ui, usize, Vec2)) {
    const PAD: f32 = 2.0;
    let full = vec2(ui.available_width(), 30.0);
    let (r, _) = ui.allocate_exact_size(full, Sense::hover());
    ui.painter().rect_filled(r, 9.0, t.raised);
    let size = vec2((r.width() - PAD * 2.0) / n as f32, r.height() - PAD * 2.0);
    let inner = egui::UiBuilder::new().max_rect(r.shrink(PAD));
    ui.scope_builder(inner, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            (0..n).for_each(|i| add(ui, i, size));
        });
    });
}

/// Pilihan berupa ikon, dibagi rata selebar panel. Return pilihan baru kalau diklik.
pub fn icon_choices<T: Copy + PartialEq>(
    ui: &mut Ui,
    opts: &[(T, Icon, &str)],
    cur: Option<T>,
    t: &Theme,
) -> Option<T> {
    let mut picked = None;
    track(ui, opts.len(), t, |ui, i, size| {
        let (v, icon, name) = opts[i];
        let mut b = IconButton::new(icon, name).on(cur == Some(v)).size(size);
        b.segment = true;
        if b.show(ui, t).clicked() {
            picked = Some(v);
        }
    });
    picked
}

/// Sama seperti `icon_choices`, untuk pilihan yang lebih jelas sebagai tulisan.
pub fn text_choices<T: Copy + PartialEq>(
    ui: &mut Ui,
    opts: &[(T, &str)],
    cur: Option<T>,
    t: &Theme,
) -> Option<T> {
    let mut picked = None;
    track(ui, opts.len(), t, |ui, i, size| {
        let (v, name) = opts[i];
        let on = cur == Some(v);
        let (r, resp) = ui.allocate_exact_size(size, Sense::click());
        cell(ui, r, if on { t.panel } else { Color32::TRANSPARENT }, on, resp.has_focus(), t);
        let ink = if on || resp.hovered() { t.text } else { t.muted };
        ui.painter().text(r.center(), Align2::CENTER_CENTER, name, FontId::proportional(12.5), ink);
        resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, name));
        if resp.clicked() {
            picked = Some(v);
        }
    });
    picked
}

/// Baris pengaturan: nama di kiri, isinya di kanan.
pub fn row<R>(ui: &mut Ui, label: &str, t: &Theme, add: impl FnOnce(&mut Ui) -> R) -> R {
    const LABEL: f32 = 58.0;
    ui.add_space(3.0);
    let top = ui.cursor().min;
    let width = ui.available_width();
    let text = RichText::new(tr(label)).size(12.0).color(t.muted);
    let left = Rect::from_min_size(top + vec2(0.0, 5.0), vec2(LABEL, 20.0));
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let mut side = ui.new_child(egui::UiBuilder::new().max_rect(left).layout(layout).id_salt(label));
    side.add(egui::Label::new(text).truncate());
    let right = Rect::from_min_size(top + vec2(LABEL + 6.0, 0.0), vec2(width - LABEL - 6.0, 0.0));
    let out = ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
        ui.set_width(right.width());
        ui.vertical(add).inner
    });
    out.inner
}

pub const SWATCH: f32 = 18.0;

/// Kotak warna; `None` = tanpa warna.
pub fn swatch(ui: &mut Ui, color: Option<Color32>, on: bool, name: &str, t: &Theme) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(SWATCH), Sense::click());
    let (c, radius) = (r.center(), SWATCH / 2.0 - 3.0);
    ui.painter().circle(c, radius, color.unwrap_or(t.panel), Stroke::new(1.0, t.line));
    if color.is_none() {
        let d = Vec2::splat(radius * 0.7) * vec2(1.0, -1.0);
        ui.painter().line_segment([c - d, c + d], Stroke::new(1.5, t.guide));
    }
    if on || resp.hovered() || resp.has_focus() {
        let ring = if on { t.text } else { t.muted };
        ui.painter().circle_stroke(c, SWATCH / 2.0 - 0.75, Stroke::new(1.5, ring));
    }
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, name));
    resp.on_hover_text(name).clicked()
}

pub fn menu_item(ui: &mut Ui, enabled: bool, name: &str, key: &str) -> bool {
    let name = tr(name);
    let b = if key.is_empty() { Button::new(name) } else { Button::new(name).shortcut_text(key) };
    let hit = ui.add_enabled(enabled, b).clicked();
    if hit {
        ui.close();
    }
    hit
}
