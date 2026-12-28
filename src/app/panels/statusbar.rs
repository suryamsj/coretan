//! Baris bawah: halaman dan zoom.
use crate::app::App;
use crate::command::Command;
use crate::lang::tr;
use crate::ui::theme::Theme;
use crate::ui::widgets::{menu_item, name};
use egui::{Align, Button, Layout, RichText, TextEdit, Ui, vec2};

impl App {
    pub fn statusbar(&mut self, ui: &mut Ui, t: &Theme) {
        ui.horizontal(|ui| {
            // Halaman bisa berkurang di tengah jalan karena dihapus, jadi aksinya ditunda.
            let mut open = None;
            let mut remove = None;
            for i in 0..self.editor.doc.pages.len() {
                if self.panels.renaming.as_ref().is_some_and(|r| r.0 == i) {
                    self.page_name_field(ui);
                } else {
                    self.page_tab(ui, i, &mut open, &mut remove);
                }
            }
            if let Some(i) = open.filter(|i| *i != self.editor.page) {
                self.editor.go_to_page(i);
            }
            if let Some(i) = remove {
                self.editor.remove_page(i);
            }
            if ui.button(tr("Add page")).clicked() {
                self.editor.add_page();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.zoom_controls(ui, t));
        });
    }

    fn page_tab(&mut self, ui: &mut Ui, i: usize, open: &mut Option<usize>, remove: &mut Option<usize>) {
        let pages = &self.editor.doc.pages;
        let title = &pages[i].name;
        let r = ui
            .selectable_label(i == self.editor.page, title)
            .on_hover_text(tr("Double-click to rename, right-click for more"));
        if r.clicked() {
            *open = Some(i);
        }
        let mut rename = r.double_clicked();
        r.context_menu(|ui| {
            rename |= menu_item(ui, true, "Rename", "");
            if menu_item(ui, pages.len() > 1, "Delete page", "") {
                *remove = Some(i);
            }
        });
        if rename {
            self.panels.renaming = Some((i, title.clone()));
        }
    }

    fn page_name_field(&mut self, ui: &mut Ui) {
        let Some((i, text)) = &mut self.panels.renaming else { return };
        let r = ui.add(TextEdit::singleline(text).desired_width(110.0));
        name(ui, r.id, "Page name");
        if r.lost_focus() {
            if !text.trim().is_empty() {
                self.editor.doc.pages[*i].name = text.trim().to_owned();
            }
            self.panels.renaming = None;
        } else if !r.has_focus() {
            r.request_focus();
        }
    }

    /// Disusun dari kanan ke kiri.
    fn zoom_controls(&mut self, ui: &mut Ui, t: &Theme) {
        let ctx = ui.ctx().clone();
        let percent = format!("{:.0}%", self.editor.view().zoom * 100.0);
        let buttons = [
            (Button::new(tr("Fit")), Command::FitPage),
            (Button::new("+"), Command::ZoomIn),
            (Button::new(percent).min_size(vec2(52.0, 0.0)), Command::ZoomReset),
            (Button::new("−"), Command::ZoomOut),
        ];
        for (button, c) in buttons {
            let key = c.shortcut().map(|s| ctx.format_shortcut(&s)).unwrap_or_default();
            if ui.add(button).on_hover_text(format!("{}  ({key})", tr(c.label()))).clicked() {
                self.run(&ctx, c);
            }
        }
        if self.editor.is_dirty() {
            ui.label(RichText::new(tr("Unsaved changes")).size(12.0).color(t.muted));
        }
    }
}
