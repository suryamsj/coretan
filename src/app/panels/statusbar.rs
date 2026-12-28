//! Dua pil di bawah: halaman, dan zoom.
use super::{EDGE, pill};
use crate::app::App;
use crate::command::Command;
use crate::lang::tr;
use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::widgets::{IconButton, menu_item, name};
use egui::{Align2, Button, Context, RichText, ScrollArea, Sense, TextEdit, Ui, Vec2, pos2, vec2};

const SMALL: Vec2 = vec2(30.0, 28.0);

impl App {
    pub fn statusbar(&mut self, ctx: &Context, t: &Theme) {
        let (full, clear) = (self.editor.canvas, self.editor.viewport);
        let y = full.max.y - EDGE;
        pill(ctx, "pages", pos2(clear.min.x, y), Align2::LEFT_BOTTOM, t, |ui| {
            // Sisanya untuk pil zoom di sebelahnya.
            let room = (full.max.x - clear.min.x - 280.0).max(90.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ScrollArea::horizontal().max_width(room).show(ui, |ui| ui.horizontal(|ui| self.pages(ui)));
                if IconButton::new(Icon::Plus, "Add page").size(SMALL).show(ui, t).clicked() {
                    self.editor.add_page();
                }
            });
        });
        pill(ctx, "zoom", pos2(full.max.x - EDGE, y), Align2::RIGHT_BOTTOM, t, |ui| {
            ui.horizontal(|ui| self.zoom_controls(ui, t));
        });
    }

    fn pages(&mut self, ui: &mut Ui) {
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

    fn zoom_controls(&mut self, ui: &mut Ui, t: &Theme) {
        ui.spacing_mut().item_spacing.x = 2.0;
        let ctx = ui.ctx().clone();
        if self.editor.is_dirty() {
            let (r, dot) = ui.allocate_exact_size(SMALL, Sense::hover());
            ui.painter().circle_filled(r.center(), 3.5, t.accent);
            name(ui, dot.id, "Unsaved changes");
            dot.on_hover_text(tr("Unsaved changes"));
        }
        self.small_icon(ui, t, Command::ZoomOut, Icon::Minus);
        let percent = RichText::new(format!("{:.0}%", self.editor.view().zoom * 100.0)).size(12.5);
        let c = Command::ZoomReset;
        let key = c.shortcut().map(|s| ctx.format_shortcut(&s)).unwrap_or_default();
        let b = Button::new(percent).frame_when_inactive(false).min_size(vec2(48.0, SMALL.y));
        if ui.add(b).on_hover_text(format!("{}  ({key})", tr(c.label()))).clicked() {
            self.run(&ctx, c);
        }
        self.small_icon(ui, t, Command::ZoomIn, Icon::Plus);
        self.small_icon(ui, t, Command::FitPage, Icon::Fit);
    }

    fn small_icon(&mut self, ui: &mut Ui, t: &Theme, c: Command, icon: Icon) {
        let ctx = ui.ctx().clone();
        let key = c.shortcut().map(|s| ctx.format_shortcut(&s)).unwrap_or_default();
        if IconButton::new(icon, c.label()).key(&key).size(SMALL).show(ui, t).clicked() {
            self.run(&ctx, c);
        }
    }
}
