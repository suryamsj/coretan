//! Menu di dalam jendela, untuk sistem yang nggak punya menu native.
use crate::app::App;
use crate::command::{Command, Item, MENUS};
use crate::lang::tr;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::Theme;
use crate::ui::widgets::{menu_item, name};
use egui::{Button, Rect, Ui, Vec2, containers::menu::MenuButton};

impl App {
    pub fn menu_button(&mut self, ui: &mut Ui, t: &Theme, size: Vec2) {
        let button = Button::new("").frame(false).min_size(size);
        let (r, _) = MenuButton::from_button(button).ui(ui, |ui| {
            for (title, items) in MENUS {
                ui.menu_button(tr(title), |ui| {
                    for item in *items {
                        self.menu_entry(ui, *item);
                    }
                    if *title == "File" {
                        ui.separator();
                        self.menu_entry(ui, Item::Do(Command::Settings));
                        ui.separator();
                        self.menu_entry(ui, Item::Do(Command::Quit));
                    }
                });
            }
        });
        let color = if r.hovered() { t.text } else { t.muted };
        icons::paint(
            ui.painter(),
            Icon::Menu,
            Rect::from_center_size(r.rect.center(), Vec2::splat(16.0)),
            color,
        );
        name(ui, r.id, "Menu");
    }

    fn menu_entry(&mut self, ui: &mut Ui, item: Item) {
        let ctx = ui.ctx().clone();
        let clicked = match item {
            Item::Line => {
                ui.separator();
                return;
            }
            Item::Recent => {
                let names = self.recent_names();
                ui.add_enabled_ui(!names.is_empty(), |ui| {
                    ui.menu_button(tr("Open recent"), |ui| {
                        for (i, file) in names.iter().enumerate() {
                            if ui.push_id(i, |ui| ui.button(file)).inner.clicked() {
                                self.run(&ctx, Command::Recent(i as u8));
                            }
                        }
                        ui.separator();
                        self.menu_entry(ui, Item::Do(Command::ClearRecent));
                    });
                });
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
