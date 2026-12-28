//! Menu di dalam jendela, untuk sistem yang nggak punya menu native.
use crate::app::App;
use crate::command::{Command, Item, MENUS};
use crate::lang::tr;
use crate::ui::widgets::menu_item;
use egui::{MenuBar, Ui, vec2};

impl App {
    pub fn menu_bar(&mut self, ui: &mut Ui) {
        // MenuBar maunya selebar layar, jadi dikurung.
        ui.allocate_ui(vec2(210.0, 30.0), |ui| {
            MenuBar::new().ui(ui, |ui| {
                for (title, items) in MENUS {
                    ui.menu_button(tr(title), |ui| {
                        for item in *items {
                            self.menu_entry(ui, *item);
                        }
                        if *title == "File" {
                            ui.separator();
                            self.menu_entry(ui, Item::Do(Command::Quit));
                        }
                    });
                }
            })
        });
        ui.separator();
    }

    fn menu_entry(&mut self, ui: &mut Ui, item: Item) {
        let ctx = ui.ctx().clone();
        let clicked = match item {
            Item::Line => {
                ui.separator();
                return;
            }
            Item::Do(c) => {
                let key = c.shortcut().map(|s| ctx.format_shortcut(&s)).unwrap_or_default();
                menu_item(ui, self.status(&ctx, c).enabled, c.label(), &key).then_some(c)
            }
            Item::Toggle(c) => {
                let s = self.status(&ctx, c);
                let mut on = s.checked;
                ui.add_enabled(s.enabled, egui::Checkbox::new(&mut on, tr(c.label()))).clicked().then_some(c)
            }
        };
        if let Some(c) = clicked {
            self.run(&ctx, c);
        }
    }
}
