//! Panel yang mengambang di atas kanvas.
mod columns;
mod gantt;
mod inspector;
mod lanes;
mod menu_button;
pub mod palette;
mod rail;
mod statusbar;
mod topbar;

use super::App;
use crate::editor::Tool;
use crate::ui::theme::Theme;
use egui::{Align2, Area, Context, CursorIcon, Frame, Id, Margin, Pos2, Rect, Sense, Ui, pos2, vec2};

/// State yang cuma dipakai panel.
#[derive(Default)]
pub struct Panels {
    /// Isi kotak pencarian shape.
    pub search: String,
    pub drawer: palette::Drawer,
    /// Isi kotak pencarian di pemilih logo.
    logo_search: String,
    /// Selama simulasi, panel kanan lagi menampilkan gayanya, bukan angka simulasinya.
    pub style_tab: bool,
    /// Halaman yang lagi diganti namanya.
    renaming: Option<(usize, String)>,
}

/// Jarak panel ke tepi jendela dan ke panel lain.
const EDGE: f32 = 12.0;
const RAIL: f32 = 46.0;
const BAR: f32 = 42.0;
const WIDTHS: std::ops::RangeInclusive<f32> = 150.0..=420.0;
const STYLE_WIDTHS: std::ops::RangeInclusive<f32> = 252.0..=420.0;

fn card(t: &Theme) -> Frame {
    Frame::new().fill(t.panel).stroke(egui::Stroke::new(1.0, t.line)).corner_radius(12).shadow(t.shadow)
}

/// Panel sebesar isinya, ditambatkan di `at`.
pub fn pill(ctx: &Context, id: &str, at: Pos2, pivot: Align2, t: &Theme, add: impl FnOnce(&mut Ui)) {
    Area::new(Id::unique(id)).fixed_pos(at).pivot(pivot).constrain(false).show(ctx, |ui| {
        card(t).inner_margin(Margin::same(4)).show(ui, add);
    });
}

/// Sidebar mengambang yang tepinya bisa ditarik. Ditarik sampai mentok atau diklik dua kali = tutup.
struct Drawer<'a> {
    id: &'a str,
    area: Rect,
    /// Tepi yang bisa ditarik: kanan untuk panel kiri, kiri untuk panel kanan.
    grab_right: bool,
    /// Setinggi isinya, bukan setinggi tempatnya.
    hug: bool,
    widths: std::ops::RangeInclusive<f32>,
}

impl Drawer<'_> {
    fn show(self, ctx: &Context, t: &Theme, width: &mut f32, open: &mut bool, add: impl FnOnce(&mut Ui)) {
        const PAD: f32 = 12.0;
        let r = self.area;
        Area::new(Id::unique(self.id)).fixed_pos(r.min).constrain(false).show(ctx, |ui| {
            let shown = card(t).inner_margin(Margin::same(PAD as i8)).show(ui, |ui| {
                let size = r.size() - vec2(PAD, PAD) * 2.0 - vec2(2.0, 2.0);
                ui.set_width(size.x);
                ui.set_max_height(size.y);
                if !self.hug {
                    ui.set_min_height(size.y);
                }
                add(ui);
            });
            let body = shown.response.rect;
            let x = if self.grab_right { body.max.x } else { body.min.x };
            // Seluruhnya di dalam panel: di luarnya, tekanannya ikut kebaca oleh kanvas.
            let inside = if self.grab_right { x - 7.0..=x } else { x..=x + 7.0 };
            let edge = Rect::from_x_y_ranges(inside, body.y_range().shrink(12.0));
            let grab = ui.interact(edge, ui.scope_id().with("edge"), Sense::click_and_drag());
            if grab.hovered() || grab.dragged() {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                ui.painter().vline(x, edge.y_range(), egui::Stroke::new(2.0, t.accent));
            }
            if let Some(p) = grab.interact_pointer_pos().filter(|_| grab.dragged()) {
                let to = if self.grab_right { p.x - r.min.x } else { r.max.x - p.x };
                *open = to > self.widths.start() - 70.0;
                *width = to.clamp(*self.widths.start(), *self.widths.end());
            }
            if grab.double_clicked() {
                *open = false;
            }
        });
    }
}

impl App {
    /// Bagian kanvas yang nggak ketutup panel; di situlah halaman dipaskan.
    pub fn clear_area(&self, full: Rect) -> Rect {
        let p = &self.prefs;
        let left = EDGE * 2.0 + RAIL + if p.left { p.left_width + EDGE } else { 0.0 };
        let right = if p.right { p.right_width + EDGE * 2.0 } else { EDGE };
        let mut r = full;
        r.min += vec2(left, EDGE * 2.0 + BAR);
        r.max -= vec2(right, EDGE * 2.0 + BAR + self.panel_room());
        // Jendela kecil dengan semua panel terbuka: sisakan sesuatu untuk dipandang.
        r.max = r.max.max(r.min + vec2(80.0, 80.0));
        r
    }

    pub fn show_panels(&mut self, ctx: &Context, t: &Theme) {
        let full = self.editor.canvas;
        self.rail(ctx, t);
        self.topbar(ctx, t);
        self.statusbar(ctx, t);
        self.simulation_panel(ctx, t);

        if self.prefs.left {
            let min = full.min + vec2(EDGE * 2.0 + RAIL, EDGE);
            let area = Rect::from_min_max(min, pos2(min.x + self.prefs.left_width, full.max.y - EDGE));
            let (mut width, mut open) = (self.prefs.left_width, true);
            let drawer = Drawer { id: "palette", area, grab_right: true, hug: false, widths: WIDTHS };
            drawer.show(ctx, t, &mut width, &mut open, |ui| self.palette(ui, t));
            (self.prefs.left_width, self.prefs.left) = (width, open);
        }
        // Gaya cuma relevan kalau ada yang dipilih atau mau digambar.
        let ed = &self.editor;
        let drawing = !matches!(ed.tool, Tool::Select | Tool::Hand | Tool::Eraser);
        if self.prefs.right && (drawing || !ed.selection.is_empty()) {
            let max = full.max - vec2(EDGE, EDGE * 2.0 + BAR);
            let min = pos2(max.x - self.prefs.right_width, full.min.y + EDGE * 2.0 + BAR);
            let (mut width, mut open) = (self.prefs.right_width, true);
            let area = Rect::from_min_max(min, max);
            let drawer = Drawer { id: "inspector", area, grab_right: false, hug: true, widths: STYLE_WIDTHS };
            drawer.show(ctx, t, &mut width, &mut open, |ui| self.inspector(ui, t));
            (self.prefs.right_width, self.prefs.right) = (width, open);
        }
    }
}
