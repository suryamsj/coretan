//! Baris alat di atas kanvas.
use crate::app::App;
use crate::command::Command;
use crate::domain::ShapeKind;
use crate::editor::Tool;
use crate::lang::tr;
use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::widgets::IconButton;
use egui::{Align, Layout, Ui};

const TOOLS: [(Tool, Icon, &str, &str); 7] = [
    (Tool::Select, Icon::Select, "Select", "V"),
    (Tool::Hand, Icon::Hand, "Pan", "H or Space"),
    (Tool::Arrow, Icon::Arrow, "Arrow", "A"),
    (Tool::Line, Icon::Line, "Line", "L"),
    (Tool::Draw, Icon::Draw, "Draw", "P"),
    (Tool::Shape(ShapeKind::Text), Icon::Shape(ShapeKind::Text), "Text", "T"),
    (Tool::Eraser, Icon::Eraser, "Eraser", "E"),
];

impl App {
    pub fn toolbar(&mut self, ui: &mut Ui, t: &Theme) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if self.menu.is_none() {
                self.menu_bar(ui);
            }
            self.command_icon(ui, t, Command::LeftSidebar, Icon::LeftSidebar);
            ui.separator();
            for (tool, icon, name, key) in TOOLS {
                let key = if key.contains(' ') { tr(key) } else { key };
                let on = self.editor.tool == tool;
                if IconButton::new(icon, name).key(key).on(on).show(ui, t).clicked() {
                    self.editor.tool = tool;
                }
            }
            let image = Icon::Shape(ShapeKind::Image);
            if IconButton::new(image, "Add image").key("I").show(ui, t).clicked() {
                self.pick_images();
            }
            ui.separator();
            let lock = IconButton::new(Icon::Lock, "Keep tool after drawing").key("Q").on(self.editor.lock);
            if lock.show(ui, t).clicked() {
                self.editor.lock = !self.editor.lock;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.toolbar_right(ui, t));
        });
    }

    /// Disusun dari kanan ke kiri.
    fn toolbar_right(&mut self, ui: &mut Ui, t: &Theme) {
        self.command_icon(ui, t, Command::RightSidebar, Icon::RightSidebar);
        ui.separator();
        let theme_icon = if self.prefs.dark { Icon::Sun } else { Icon::Moon };
        self.command_icon(ui, t, Command::DarkMode, theme_icon);
        ui.separator();
        for (level, name) in [(1, "Sketch look for the whole page"), (0, "Clean look for the whole page")] {
            let on = self.editor.page_looks(level);
            if IconButton::new(Icon::Look(level), name).on(on).show(ui, t).clicked() {
                self.editor.set_sketch_all(level);
            }
        }
    }

    fn command_icon(&mut self, ui: &mut Ui, t: &Theme, c: Command, icon: Icon) {
        let ctx = ui.ctx().clone();
        let key = c.shortcut().map(|s| ctx.format_shortcut(&s)).unwrap_or_default();
        // Tema sudah kelihatan dari matahari/bulannya, jadi nggak perlu disorot.
        let on = c != Command::DarkMode && self.status(&ctx, c).checked;
        if IconButton::new(icon, c.label()).key(&key).on(on).show(ui, t).clicked() {
            self.run(&ctx, c);
        }
    }
}
