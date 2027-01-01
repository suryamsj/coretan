//! Dialog, pesan singkat, dan bayangan shape yang lagi diseret.
use super::compare::Compare;
use super::gallery::Gallery;
use super::text_box::TextBox;
use super::tour::Tour;
use super::versions::History;
use super::{App, Tab};
use crate::command::Command;
use crate::editor::Tool;
use crate::lang::{tr, trf};
use crate::platform::versions::DRAFT_DAYS;
use crate::ui::theme::Theme;
use egui::{
    Align2, Area, Button, Context, Frame, Grid, Id, LayerId, Margin, Modal, Order, Rect, RichText, Shape,
    Stroke, Ui, vec2,
};

const TOAST_SECONDS: f32 = 3.5;

pub enum Dialog {
    Tour(Tour),
    Help,
    Settings(Tab),
    Templates(Gallery),
    FromText(TextBox),
    /// Penjelasan simulasi.
    Simulation,
    Compare(Compare),
    Versions(History),
    /// Nama yang lagi diketik.
    SaveTemplate(String),
}

pub fn modal<R>(ctx: &Context, id: &str, add: impl FnOnce(&mut Ui) -> R) -> egui::ModalResponse<R> {
    let frame = Frame::popup(&ctx.global_style()).inner_margin(20);
    Modal::new(Id::unique(id)).frame(frame).show(ctx, add)
}

impl App {
    pub fn show_dialogs(&mut self, ctx: &Context, t: &Theme) {
        self.drag_ghost(ctx, t);
        self.show_toast(ctx, t);
        if self.session.pending.is_some() {
            self.unsaved_dialog(ctx, t);
        }
        // Tiap dialog memasang dirinya lagi kalau belum ditutup.
        match self.dialog.take() {
            Some(Dialog::Help) => {
                let r = modal(ctx, "help", shortcut_list);
                if !(r.inner || r.should_close()) {
                    self.dialog = Some(Dialog::Help);
                }
            }
            Some(Dialog::Tour(tour)) => self.tour(ctx, t, tour),
            Some(Dialog::Settings(tab)) => self.settings(ctx, t, tab),
            Some(Dialog::Templates(g)) => self.gallery(ctx, t, g),
            Some(Dialog::SaveTemplate(s)) => self.save_template_dialog(ctx, t, s),
            Some(Dialog::Compare(c)) => self.compare_dialog(ctx, t, c),
            Some(Dialog::Versions(h)) => self.versions_dialog(ctx, t, h),
            Some(Dialog::Simulation) => self.simulation_help(ctx, t),
            Some(Dialog::FromText(b)) => self.text_box(ctx, t, b),
            None => {}
        }
    }

    /// Jalan pintas di kanvas yang masih kosong.
    pub fn show_starters(&mut self, ctx: &Context, t: &Theme) {
        let ed = &self.editor;
        if !ed.elems().is_empty() || ed.tool != Tool::Select || !self.canvas.is_idle() || self.has_dialog() {
            return;
        }
        let at = ed.canvas.center() + vec2(0.0, 40.0);
        let area = Area::new(Id::unique("starters")).order(Order::Middle).pivot(Align2::CENTER_TOP);
        let picked = area.fixed_pos(at).show(ctx, |ui| {
            let button = |ui: &mut Ui, s: &str| ui.add_sized(vec2(156.0, 30.0), Button::new(s)).clicked();
            let start = ui.horizontal(|ui| {
                let templates = button(ui, tr("Browse templates")).then_some(Command::Templates);
                templates.or(button(ui, tr("Diagram from text")).then_some(Command::FromText))
            });
            start.inner.or(self.recent_list(ui, t).map(|i| Command::Recent(i as u8)))
        });
        if let Some(c) = picked.inner {
            self.run(ctx, c);
        }
    }

    fn drag_ghost(&self, ctx: &Context, t: &Theme) {
        let Some((kind, size)) = self.canvas.palette_drag.and_then(Tool::stamp) else { return };
        let Some(p) = ctx.input(|i| i.pointer.interact_pos()) else { return };
        let zoom = self.editor.view().zoom;
        let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("ghost")));
        let s = Stroke::new(1.5, t.accent);
        for path in kind.strokes(Rect::from_center_size(p, size * zoom), 30.0 * zoom) {
            painter.add(if path.closed { Shape::closed_line(path.pts, s) } else { Shape::line(path.pts, s) });
        }
    }

    fn show_toast(&mut self, ctx: &Context, t: &Theme) {
        // Jangan menutupi panel simulasi.
        let room = self.panel_room();
        let Some((msg, at)) = &self.toast else { return };
        let left = TOAST_SECONDS - at.elapsed().as_secs_f32();
        if left <= 0.0 {
            self.toast = None;
            return;
        }
        Area::new(Id::unique("toast"))
            .order(Order::Foreground)
            .interactable(false)
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -52.0 - room))
            .show(ctx, |ui| {
                let frame = Frame::new().fill(t.text).corner_radius(8).inner_margin(Margin::symmetric(14, 8));
                frame.show(ui, |ui| ui.label(RichText::new(msg).color(t.paper)))
            });
        ctx.request_repaint_after_secs(left);
    }

    fn unsaved_dialog(&mut self, ctx: &Context, t: &Theme) {
        let (mut proceed, mut cancel) = (false, false);
        let r = modal(ctx, "unsaved", |ui| {
            ui.set_width(340.0);
            ui.label(RichText::new(trf("Save changes to {}?", &[&self.doc_name()])).size(16.0).strong());
            // Yang berjanji masih bisa diambil lagi cuma kalau riwayatnya memang ada.
            ui.label(match (&self.versions, &self.session.path) {
                (None, _) => tr("If you don't save, the changes since your last save are gone.").to_owned(),
                (_, Some(_)) => {
                    tr("If you don't save, you can still find this in the file's version history.").to_owned()
                }
                (_, None) => trf(
                    "If you don't save, you can get it back for {} days with File, Recover unsaved.",
                    &[&DRAFT_DAYS],
                ),
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let save = Button::new(RichText::new(tr("Save")).color(t.paper)).fill(t.accent);
                proceed = ui.add(save).clicked() && self.save_file(false);
                proceed |= ui.button(tr("Don't save")).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        if proceed {
            if let Some(p) = self.session.pending.take() {
                self.run_pending(ctx, p);
            }
        } else if cancel || r.should_close() {
            self.session.pending = None;
            self.relaunch = false;
        }
    }
}

/// Yang nggak kelihatan di menu. Return true kalau tombol tutup diklik.
fn shortcut_list(ui: &mut Ui) -> bool {
    let cmd = if cfg!(target_os = "macos") { "Cmd+" } else { "Ctrl+" };
    let rows = [
        (tr("V  H  E").into(), "Select, pan, eraser"),
        (tr("R  O  D").into(), "Rounded box, ellipse, decision"),
        (tr("A  L  P  T").into(), "Arrow, line, freehand, text"),
        (tr("I, paste, or drop a file").into(), "Add an image"),
        (tr("Q").into(), "Keep the tool after drawing"),
        (tr("Double-click or Enter").into(), "Edit text"),
        (tr("Tab").into(), "Add a connected shape and type"),
        (tr("Shift+Tab").into(), "Add a shape next to this one"),
        (trf("{}arrow keys", &[&cmd]), "Add a connected shape on that side"),
        (tr("Click a side arrow").into(), "Clone the shape and connect it"),
        (tr("Drag a side arrow").into(), "Pull out a connector"),
        (tr("Drag a dot on a connector").into(), "Add a bend; double-click removes it"),
        (tr("Scroll, Space+drag").into(), "Pan"),
        (trf("Pinch or {}scroll", &[&cmd]), "Zoom"),
        (tr("Shift while dragging").into(), "Keep proportions, lock the angle"),
        (tr("Drag into an auto layout box").into(), "Add to it, or change the order"),
        (tr("Alt+drag").into(), "Drag out a copy"),
        (trf("{}drag", &[&cmd]), "Ignore snapping, attaching, and auto layout"),
        (tr("Drag a sidebar edge").into(), "Resize it; double-click hides it"),
    ];
    ui.set_width(460.0);
    ui.label(RichText::new(tr("Shortcuts")).size(16.0).strong());
    ui.label(tr("The menus list the rest."));
    ui.add_space(6.0);
    Grid::new("keys").num_columns(2).spacing(vec2(24.0, 7.0)).show(ui, |ui| {
        for (keys, what) in rows {
            ui.label(RichText::new(keys).strong());
            ui.label(tr(what));
            ui.end_row();
        }
    });
    ui.add_space(10.0);
    ui.button(tr("Close")).clicked()
}
