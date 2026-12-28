//! Pil kecil di kanan atas: tampilan halaman, tema, presentasi.
use super::{EDGE, pill};
use crate::app::App;
use crate::command::Command;
use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::widgets::IconButton;
use egui::{Align2, Context, Ui, vec2};

impl App {
    pub fn topbar(&mut self, ctx: &Context, t: &Theme) {
        let at = self.editor.canvas.right_top() + vec2(-EDGE, EDGE);
        pill(ctx, "topbar", at, Align2::RIGHT_TOP, t, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let looks = [(0, "Clean look for the whole page"), (1, "Sketch look for the whole page")];
                for (level, name) in looks {
                    let on = self.editor.page_looks(level);
                    if IconButton::new(Icon::Look(level), name).tinted(on).show(ui, t).clicked() {
                        self.editor.set_sketch_all(level);
                    }
                }
                ui.add_space(6.0);
                let theme_icon = if self.prefs.dark { Icon::Sun } else { Icon::Moon };
                self.command_icon(ui, t, Command::DarkMode, theme_icon);
                self.command_icon(ui, t, Command::Present, Icon::Play);
                self.command_icon(ui, t, Command::RightSidebar, Icon::RightSidebar);
                self.command_icon(ui, t, Command::Settings, Icon::Settings);
            });
        });
    }

    pub fn command_icon(&mut self, ui: &mut Ui, t: &Theme, c: Command, icon: Icon) {
        let ctx = ui.ctx().clone();
        let key = c.shortcut().map(|s| ctx.format_shortcut(&s)).unwrap_or_default();
        // Tema sudah kelihatan dari matahari/bulannya, jadi nggak perlu disorot.
        let on = c != Command::DarkMode && self.status(&ctx, c).checked;
        if IconButton::new(icon, c.label()).key(&key).tinted(on).show(ui, t).clicked() {
            self.run(&ctx, c);
        }
    }
}
