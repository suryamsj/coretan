//! Isi tabel di sidebar kanan: satu baris isian per kolom.
use crate::app::App;
use crate::domain::{Column, Id, is_divider};
use crate::lang::tr;
use crate::ui::theme::Theme;
use crate::ui::widgets::{heading, menu_item, name};
use egui::{Button, FontId, RichText, TextEdit, Ui, vec2};

/// Perubahan yang diminta; dijalankan setelah semua barisnya tampil.
enum Change {
    Text(usize, String),
    Move(usize, usize),
    Remove(usize),
    Add(&'static str),
}

const KIND: f32 = 76.0;
const MENU: f32 = 40.0;

/// Selagi fokus, yang tampil adalah ketikan aslinya. Kalau langsung dibaca balik dari tabel,
/// spasi di ujung hilang sebelum kata berikutnya sempat diketik.
pub fn field(ui: &mut Ui, value: &mut String, width: f32, hint: &str, label: &str) -> bool {
    let id = ui.scope_id().with(label);
    let focused = ui.memory(|m| m.has_focus(id));
    let draft = ui.data_mut(|d| d.get_temp::<String>(id)).filter(|_| focused);
    let mut text = draft.unwrap_or_else(|| value.clone());
    let edit = TextEdit::singleline(&mut text).id(id).font(FontId::proportional(13.0)).hint_text(tr(hint));
    let r = ui.add_sized(vec2(width, 24.0), edit);
    name(ui, id, label);
    ui.data_mut(|d| d.insert_temp(id, text.clone()));
    let changed = r.changed();
    if changed {
        *value = text;
    }
    changed
}

impl App {
    pub fn columns(&mut self, ui: &mut Ui, id: Id, t: &Theme) {
        heading(ui, "Columns", t);
        let rows = self.editor.table_rows(id);
        let mut change = None;
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for (i, row) in rows.iter().enumerate() {
            let shown = ui.push_id(i, |ui| ui.horizontal(|ui| row_fields(ui, i, row, rows.len())).inner);
            change = shown.inner.or(change);
        }
        ui.horizontal(|ui| {
            if ui.button(tr("Add column")).clicked() {
                change = Some(Change::Add("column: text"));
            }
            if ui.button(tr("Add divider")).clicked() {
                change = Some(Change::Add("--"));
            }
        });
        if !rows.is_empty() {
            let tip = tr("Drag an arrow from a column to connect just that column.");
            ui.label(RichText::new(tip).size(12.0).color(t.muted));
        }
        let ed = &mut self.editor;
        match change {
            Some(Change::Text(i, s)) => ed.set_row(id, i, s),
            Some(Change::Move(i, to)) => ed.move_row(id, i, to),
            Some(Change::Remove(i)) => ed.remove_row(id, i),
            Some(Change::Add(s)) => ed.add_row(id, s),
            None => {}
        }
    }
}

fn row_fields(ui: &mut Ui, i: usize, row: &str, count: usize) -> Option<Change> {
    let mut change = None;
    let column = Column::parse(row);
    let room = ui.available_width() - MENU - 4.0;
    match column.clone() {
        Some(mut c) => {
            let named = field(ui, &mut c.name, room - KIND - 4.0, "name", "Column name");
            let typed = field(ui, &mut c.kind, KIND, "type", "Column type");
            if named || typed {
                // Titik dua memisahkan nama dan tipenya, jadi nggak boleh ada di dalamnya.
                (c.name, c.kind) = (c.name.replace(':', ""), c.kind.replace(':', ""));
                change = Some(Change::Text(i, c.to_string()));
            }
        }
        None if is_divider(row) => {
            ui.add_sized(vec2(room, 12.0), egui::Separator::default().horizontal());
        }
        None => {
            let mut s = row.to_owned();
            if field(ui, &mut s, room, "name", "Column name") {
                change = Some(Change::Text(i, s));
            }
        }
    }
    let marks = column.as_ref().map_or("", Column::marks);
    let title = RichText::new(if marks.is_empty() { "..." } else { marks }).size(11.0);
    let menu = Button::new(title).min_size(vec2(MENU, 24.0)).truncate();
    let r = egui::containers::menu::MenuButton::from_button(menu).ui(ui, |ui| {
        if let Some(c) = &column {
            let mut c = c.clone();
            let primary = ui.checkbox(&mut c.primary, tr("Primary key")).clicked();
            if ui.checkbox(&mut c.foreign, tr("Foreign key")).clicked() || primary {
                change = Some(Change::Text(i, c.to_string()));
                ui.close();
            }
            ui.separator();
        }
        if menu_item(ui, i > 0, "Move up", "") {
            change = Some(Change::Move(i, i - 1));
        }
        if menu_item(ui, i + 1 < count, "Move down", "") {
            change = Some(Change::Move(i, i + 1));
        }
        if menu_item(ui, true, "Delete column", "") {
            change = Some(Change::Remove(i));
        }
    });
    name(ui, r.0.id, "Column options");
    change
}
