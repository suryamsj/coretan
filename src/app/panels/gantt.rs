//! Pengaturan Gantt chart di sidebar kanan: judul dan daftar pekerjaannya.
use super::columns::field;
use crate::app::App;
use crate::domain::{Date, Element, MAX_DAYS, MAX_TASKS, Task};
use crate::lang::tr;
use crate::ui::theme::Theme;
use crate::ui::widgets::{heading, menu_item, name, row};
use egui::{Button, DragValue, RichText, Ui, vec2};

/// Diterapkan setelah semua barisnya tampil.
enum Change {
    Set(usize, Task),
    Move(usize, usize),
    Remove(usize),
    Add(Task),
}

const MENU: f32 = 32.0;

impl App {
    pub fn gantt_form(&mut self, ui: &mut Ui, e: &Element, t: &Theme) {
        let Some(g) = &e.gantt else { return };
        let mut title = e.text.clone();
        let typed =
            row(ui, "Title", t, |ui| field(ui, &mut title, ui.available_width(), "Optional", "Chart title"));
        if let Some(e) = self.editor.get_mut(e.id).filter(|_| typed) {
            e.text = title;
        }
        let mut workdays = g.workdays;
        ui.add_space(4.0);
        ui.checkbox(&mut workdays, tr("Skip weekends"));

        heading(ui, "Tasks", t);
        let mut change = None;
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for i in 0..g.tasks.len() {
            let shown = ui.push_id(i, |ui| task_fields(ui, e, i)).inner;
            change = shown.or(change);
        }
        ui.horizontal(|ui| {
            let room = g.tasks.len() < MAX_TASKS;
            let last = g.tasks.iter().rposition(|t| !t.section);
            if ui.add_enabled(room, Button::new(tr("Add task"))).clicked() {
                let start = last.map_or_else(Date::today, |i| g.tasks[i].start);
                change = Some(Change::Add(Task { after: last, ..Task::new(tr("New task"), start, 5) }));
            }
            if ui.add_enabled(room, Button::new(tr("Add section"))).clicked() {
                change = Some(Change::Add(Task::section(tr("New section"))));
            }
        });
        let tip = tr("Drag a bar to move it, or its right edge to change how long it takes.");
        ui.label(RichText::new(tip).size(12.0).color(t.muted));
        ui.add_space(4.0);

        let Some(g) = self.editor.page_mut().gantt_mut(e.id) else { return };
        g.workdays = workdays;
        match change {
            Some(Change::Set(i, task)) => g.tasks[i] = task,
            Some(Change::Move(i, to)) => g.swap(i, to),
            Some(Change::Remove(i)) => g.remove(i),
            Some(Change::Add(task)) => g.tasks.push(task),
            None => {}
        }
    }
}

/// Nama di baris pertama; tanggal, lama, dan persen selesai di bawahnya.
fn task_fields(ui: &mut Ui, e: &Element, i: usize) -> Option<Change> {
    let g = e.gantt.as_ref()?;
    let old = &g.tasks[i];
    let mut task = old.clone();
    let mut change = None;
    ui.horizontal(|ui| {
        let room = ui.available_width() - MENU - 4.0;
        field(ui, &mut task.name, room, "name", "Task name");
        let menu = Button::new("...").min_size(vec2(MENU, 24.0));
        let r = egui::containers::menu::MenuButton::from_button(menu).ui(ui, |ui| {
            if !task.section {
                after_menu(ui, e, i, &mut task);
                ui.checkbox(&mut task.critical, tr("Critical"));
                ui.separator();
            }
            if menu_item(ui, i > 0, "Move up", "") {
                change = Some(Change::Move(i, i - 1));
            }
            if menu_item(ui, i + 1 < g.tasks.len(), "Move down", "") {
                change = Some(Change::Move(i, i + 1));
            }
            if menu_item(ui, true, "Delete task", "") {
                change = Some(Change::Remove(i));
            }
        });
        name(ui, r.0.id, "Task options");
    });
    if !task.section {
        ui.horizontal(|ui| {
            ui.add_enabled_ui(task.after.is_none(), |ui| {
                let mut date = task.start.to_string();
                if field(ui, &mut date, 90.0, "2026-01-31", "Start date")
                    && let Some(d) = Date::parse(&date)
                {
                    task.start = d;
                }
            });
            let days = DragValue::new(&mut task.days).range(0..=MAX_DAYS).speed(0.1).suffix(tr(" d"));
            let r = ui.add_sized(vec2(58.0, 24.0), days);
            name(ui, r.id, "How many days it takes");
            r.on_hover_text(tr("How many days it takes"));
            let done = DragValue::new(&mut task.done).range(0..=100).speed(0.5).suffix("%");
            let r = ui.add_sized(vec2(58.0, 24.0), done);
            name(ui, r.id, "How much is done");
            r.on_hover_text(tr("How much is done"));
        });
        ui.add_space(4.0);
    }
    change.or((task != *old).then_some(Change::Set(i, task)))
}

fn after_menu(ui: &mut Ui, e: &Element, i: usize, task: &mut Task) {
    let Some(g) = &e.gantt else { return };
    ui.menu_button(tr("Starts after"), |ui| {
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            if ui.selectable_label(task.after.is_none(), tr("Nothing")).clicked() {
                task.after = None;
            }
            for (k, other) in g.tasks.iter().enumerate() {
                // Yang menunggu pekerjaan ini nggak bisa sekaligus ditunggu.
                if other.section || g.waits_on(k, i) {
                    continue;
                }
                ui.push_id(k, |ui| {
                    if ui.selectable_label(task.after == Some(k), other.name.as_str()).clicked() {
                        task.after = Some(k);
                    }
                });
            }
        });
    });
}
