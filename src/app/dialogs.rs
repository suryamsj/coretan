//! Dialog, pesan singkat, dan bayangan shape yang lagi diseret.
use super::App;
use crate::ui::theme::Theme;
use egui::{
    Align2, Area, Button, Context, Frame, Grid, Id, LayerId, Margin, Modal, Order, Rect, RichText, Shape,
    Stroke, Ui, vec2,
};

const TOAST_SECONDS: f32 = 3.5;

fn modal<R>(ctx: &Context, id: &str, add: impl FnOnce(&mut Ui) -> R) -> egui::ModalResponse<R> {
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
        if self.show_help {
            let r = modal(ctx, "help", shortcut_list);
            if r.inner || r.should_close() {
                self.show_help = false;
            }
        }
    }

    fn drag_ghost(&self, ctx: &Context, t: &Theme) {
        let Some(kind) = self.canvas.palette_drag else { return };
        let Some(p) = ctx.input(|i| i.pointer.interact_pos()) else { return };
        let zoom = self.editor.view().zoom;
        let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("ghost")));
        let s = Stroke::new(1.5, t.accent);
        for path in kind.strokes(Rect::from_center_size(p, kind.default_size() * zoom), 30.0 * zoom) {
            painter.add(if path.closed { Shape::closed_line(path.pts, s) } else { Shape::line(path.pts, s) });
        }
    }

    fn show_toast(&mut self, ctx: &Context, t: &Theme) {
        let Some((msg, at)) = &self.toast else { return };
        let left = TOAST_SECONDS - at.elapsed().as_secs_f32();
        if left <= 0.0 {
            self.toast = None;
            return;
        }
        Area::new(Id::unique("toast"))
            .order(Order::Foreground)
            .interactable(false)
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -52.0))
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
            ui.label(RichText::new(format!("Save changes to {}?", self.doc_name())).size(16.0).strong());
            ui.label("If you don't save, the changes since your last save are gone.");
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let save = Button::new(RichText::new("Save").color(t.paper)).fill(t.accent);
                proceed = ui.add(save).clicked() && self.save_file(false);
                proceed |= ui.button("Don't save").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if proceed {
            if let Some(p) = self.session.pending.take() {
                self.run_pending(ctx, p);
            }
        } else if cancel || r.should_close() {
            self.session.pending = None;
        }
    }
}

/// Yang nggak kelihatan di menu. Return true kalau tombol tutup diklik.
fn shortcut_list(ui: &mut Ui) -> bool {
    let cmd = if cfg!(target_os = "macos") { "Cmd+" } else { "Ctrl+" };
    let rows = [
        ("V  H  E".into(), "Select, pan, eraser"),
        ("R  O  D".into(), "Rounded box, ellipse, decision"),
        ("A  L  P  T".into(), "Arrow, line, freehand, text"),
        ("I, paste, or drop a file".into(), "Add an image"),
        ("Q".into(), "Keep the tool after drawing"),
        ("Double-click or Enter".into(), "Edit text"),
        ("Click a side arrow".into(), "Clone the shape and connect it"),
        ("Drag a side arrow".into(), "Pull out a connector"),
        ("Drag a dot on a connector".into(), "Add a bend; double-click removes it"),
        ("Scroll, Space+drag".into(), "Pan"),
        (format!("Pinch or {cmd}scroll"), "Zoom"),
        ("Shift while dragging".into(), "Keep proportions, lock the angle"),
        ("Alt+drag".into(), "Drag out a copy"),
        (format!("{cmd}drag"), "Ignore snapping and attaching"),
        ("Drag a sidebar edge".into(), "Resize it; double-click hides it"),
    ];
    ui.set_width(460.0);
    ui.label(RichText::new("Shortcuts").size(16.0).strong());
    ui.label("The menus list the rest.");
    ui.add_space(6.0);
    Grid::new("keys").num_columns(2).spacing(vec2(24.0, 7.0)).show(ui, |ui| {
        for (keys, what) in rows {
            ui.label(RichText::new(keys).strong());
            ui.label(what);
            ui.end_row();
        }
    });
    ui.add_space(10.0);
    ui.button("Close").clicked()
}
