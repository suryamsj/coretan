//! Pengaturan swimlane di sidebar kanan: judul, arah, dan daftar lajurnya.
use super::columns::field;
use crate::app::App;
use crate::domain::Element;
use crate::lang::{tr, trf};
use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::widgets::{heading, icon_choices, menu_item, name, row};
use egui::{Button, RichText, Ui, vec2};

enum Change {
    Name(usize, String),
    Move(usize, usize),
    Remove(usize),
    Add,
}

const MENU: f32 = 32.0;

impl App {
    pub fn lanes_form(&mut self, ui: &mut Ui, e: &Element, t: &Theme) {
        let Some(lanes) = &e.lanes else { return };
        let mut title = e.text.clone();
        let width = |ui: &Ui| ui.available_width();
        if row(ui, "Title", t, |ui| field(ui, &mut title, width(ui), "Optional", "Swimlane title"))
            && let Some(e) = self.editor.get_mut(e.id)
        {
            e.text = title;
        }
        let ways = [
            (true, Icon::Stack { down: true }, "Lanes across the page"),
            (false, Icon::Stack { down: false }, "Lanes down the page"),
        ];
        let turned = row(ui, "Direction", t, |ui| icon_choices(ui, &ways, Some(lanes.down), t));
        if turned.is_some_and(|down| down != lanes.down) {
            self.editor.page_mut().turn_lanes(e.id);
        }

        heading(ui, "Lanes", t);
        let count = lanes.list.len();
        let mut change = None;
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for (i, lane) in lanes.list.iter().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal(|ui| {
                    let mut text = lane.name.clone();
                    let room = ui.available_width() - MENU - 4.0;
                    if field(ui, &mut text, room, "name", "Lane name") {
                        change = Some(Change::Name(i, text));
                    }
                    let menu = Button::new("...").min_size(vec2(MENU, 24.0));
                    let r = egui::containers::menu::MenuButton::from_button(menu).ui(ui, |ui| {
                        if menu_item(ui, i > 0, "Move up", "") {
                            change = Some(Change::Move(i, i - 1));
                        }
                        if menu_item(ui, i + 1 < count, "Move down", "") {
                            change = Some(Change::Move(i, i + 1));
                        }
                        if menu_item(ui, count > 1, "Delete lane", "") {
                            change = Some(Change::Remove(i));
                        }
                    });
                    name(ui, r.0.id, "Lane options");
                });
            });
        }
        if ui.button(tr("Add lane")).clicked() {
            change = Some(Change::Add);
        }
        ui.label(RichText::new(tr("Whatever sits in a lane moves with it.")).size(12.0).color(t.muted));
        ui.add_space(4.0);

        let page = self.editor.page_mut();
        match change {
            Some(Change::Name(i, text)) => {
                if let Some(l) = page.get_mut(e.id).and_then(|e| e.lanes.as_mut()) {
                    l.list[i].name = text;
                }
            }
            Some(Change::Move(i, to)) => page.move_lane(e.id, i, to),
            Some(Change::Remove(i)) => page.remove_lane(e.id, i),
            Some(Change::Add) => page.add_lane(e.id, &trf("Lane {}", &[&(count + 1)])),
            None => {}
        }
    }
}
