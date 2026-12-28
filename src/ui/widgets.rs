//! Tombol dan isian yang dipakai berulang di panel.
use super::icons::{self, Icon};
use super::theme::Theme;
use crate::lang::tr;
use egui::{
    Button, Color32, Rect, Response, RichText, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, vec2,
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
}

impl<'a> IconButton<'a> {
    pub fn new(icon: Icon, name: &'a str) -> Self {
        Self { icon, name, key: "", on: false, size: vec2(34.0, 30.0), filled: false }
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

    pub fn show(self, ui: &mut Ui, t: &Theme) -> Response {
        let label = tr(self.name);
        let (r, resp) = ui.allocate_exact_size(self.size, Sense::click_and_drag());
        let bg = match (self.on, resp.hovered(), self.filled) {
            (true, ..) => t.accent,
            (_, true, _) => t.line,
            (_, _, true) => t.raised,
            _ => Color32::TRANSPARENT,
        };
        ui.painter().rect_filled(r, 7.0, bg);
        if resp.has_focus() {
            ui.painter().rect_stroke(r, 7.0, Stroke::new(1.5, t.accent), StrokeKind::Inside);
        }
        let side = (self.size.min_elem() * 0.5).max(15.0);
        let area = Rect::from_center_size(r.center(), Vec2::splat(side));
        icons::paint(ui.painter(), self.icon, area, if self.on { t.paper } else { t.text });
        resp.widget_info(|| WidgetInfo::selected(Role::Button, true, self.on, label));
        let tip = if self.key.is_empty() { label.to_owned() } else { format!("{label}  ({})", self.key) };
        resp.on_hover_text(tip)
    }
}

const GAP: f32 = 4.0;

fn share_width(ui: &Ui, n: usize) -> f32 {
    ((ui.available_width() - GAP * (n - 1) as f32) / n as f32).floor()
}

/// Pilihan berupa ikon, dibagi rata selebar panel. Return pilihan baru kalau diklik.
pub fn icon_choices<T: Copy + PartialEq>(
    ui: &mut Ui,
    opts: &[(T, Icon, &str)],
    cur: Option<T>,
    t: &Theme,
) -> Option<T> {
    let size = vec2(share_width(ui, opts.len()), 28.0);
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for (v, icon, name) in opts {
            let b = IconButton::new(*icon, name).on(cur == Some(*v)).size(size).filled();
            if b.show(ui, t).clicked() {
                picked = Some(*v);
            }
        }
    });
    picked
}

/// Sama seperti `icon_choices`, untuk pilihan yang lebih jelas sebagai tulisan.
pub fn text_choices<T: Copy + PartialEq>(ui: &mut Ui, opts: &[(T, &str)], cur: Option<T>) -> Option<T> {
    let size = vec2(share_width(ui, opts.len()), 28.0);
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.spacing_mut().button_padding.x = 2.0;
        for (v, name) in opts {
            let text = RichText::new(*name).size(12.5);
            let b = Button::selectable(cur == Some(*v), text).frame_when_inactive(true).min_size(size);
            if ui.add(b).clicked() {
                picked = Some(*v);
            }
        }
    });
    picked
}

pub const SWATCH: f32 = 21.0;

/// Kotak warna; `None` = tanpa warna.
pub fn swatch(ui: &mut Ui, color: Option<Color32>, on: bool, name: &str, t: &Theme) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(SWATCH), Sense::click());
    let inner = r.shrink(3.0);
    ui.painter().rect(inner, 4.0, color.unwrap_or(t.paper), Stroke::new(1.0, t.line), StrokeKind::Inside);
    if color.is_none() {
        ui.painter().line_segment([inner.left_bottom(), inner.right_top()], Stroke::new(1.5, t.guide));
    }
    if on || resp.hovered() || resp.has_focus() {
        let c = if on { t.accent } else { t.muted };
        ui.painter().rect_stroke(r, 6.0, Stroke::new(1.5, c), StrokeKind::Inside);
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
