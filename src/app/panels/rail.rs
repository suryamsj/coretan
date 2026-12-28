//! Deretan alat di sisi kiri.
use super::{EDGE, pill};
use crate::app::App;
use crate::command::Command;
use crate::domain::ShapeKind;
use crate::editor::Tool;
use crate::lang::tr;
use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::widgets::IconButton;
use egui::{Align2, Context, Ui, Vec2, pos2, vec2};

type Entry = (Tool, Icon, &'static str, &'static str);

const POINTERS: [Entry; 2] =
    [(Tool::Select, Icon::Select, "Select", "V"), (Tool::Hand, Icon::Hand, "Pan", "H or Space")];
const SHAPES: [ShapeKind; 3] = [ShapeKind::Rounded, ShapeKind::Ellipse, ShapeKind::Diamond];
const PENS: [Entry; 4] = [
    (Tool::Arrow, Icon::Arrow, "Arrow", "A"),
    (Tool::Line, Icon::Line, "Line", "L"),
    (Tool::Draw, Icon::Draw, "Draw", "P"),
    (Tool::Shape(ShapeKind::Text), Icon::Shape(ShapeKind::Text), "Text", "T"),
];
const ERASER: Entry = (Tool::Eraser, Icon::Eraser, "Eraser", "E");

fn divider(ui: &mut Ui, t: &Theme, width: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(width, 7.0), egui::Sense::hover());
    ui.painter().hline(r.shrink2(vec2(8.0, 0.0)).x_range(), r.center().y, egui::Stroke::new(1.0, t.line));
}

impl App {
    pub fn rail(&mut self, ctx: &Context, t: &Theme) {
        let full = self.editor.canvas;
        let menu = self.menu.is_none();
        // Jendela pendek: tombolnya yang mengecil, bukan alatnya yang hilang.
        let count = if menu { 14.0 } else { 13.0 };
        let room = full.height() - EDGE * 2.0 - 10.0 - 4.0 * 7.0 - 18.0 * 2.0;
        let size = vec2(36.0, (room / count).clamp(22.0, 36.0));
        let at = pos2(full.min.x + EDGE, full.center().y);
        pill(ctx, "rail", at, Align2::LEFT_CENTER, t, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if menu {
                self.menu_button(ui, t, size);
                divider(ui, t, size.x);
            }
            POINTERS.iter().for_each(|e| self.tool_button(ui, t, e, size));
            divider(ui, t, size.x);
            SHAPES.iter().for_each(|k| self.stamp_button(ui, Tool::Shape(*k), t, size));
            let c = Command::LeftSidebar;
            let key = c.shortcut().map(|s| ctx.format_shortcut(&s)).unwrap_or_default();
            let more = IconButton::new(Icon::Shapes, c.label()).key(&key).size(size).tinted(self.prefs.left);
            if more.show(ui, t).clicked() {
                self.run(ctx, c);
            }
            divider(ui, t, size.x);
            PENS.iter().for_each(|e| self.tool_button(ui, t, e, size));
            let image = Icon::Shape(ShapeKind::Image);
            if IconButton::new(image, "Add image").key("I").size(size).show(ui, t).clicked() {
                self.pick_images();
            }
            self.tool_button(ui, t, &ERASER, size);
            divider(ui, t, size.x);
            let lock = IconButton::new(Icon::Lock, "Keep tool after drawing").key("Q").size(size);
            if lock.tinted(self.editor.lock).show(ui, t).clicked() {
                self.editor.lock = !self.editor.lock;
            }
        });
    }

    fn tool_button(&mut self, ui: &mut Ui, t: &Theme, (tool, icon, name, key): &Entry, size: Vec2) {
        let key = if key.contains(' ') { tr(key) } else { key };
        let on = self.editor.tool == *tool;
        if IconButton::new(*icon, name).key(key).on(on).size(size).show(ui, t).clicked() {
            self.editor.tool = *tool;
        }
    }
}
