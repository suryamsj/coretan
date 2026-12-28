//! Cari tulisan di semua halaman.
use super::App;
use crate::lang::{tr, trf};
use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::widgets::{IconButton, name};
use egui::{Align2, Area, Context, Frame, Id, Key, Label, Order, RichText, TextEdit, vec2};

#[derive(Default)]
pub struct Find {
    pub text: String,
    /// Hasil yang lagi ditunjuk.
    at: usize,
    /// Pindahkan fokus ke kotaknya di frame berikutnya.
    focus: bool,
}

impl App {
    pub fn open_find(&mut self) {
        self.editor.finish_edit();
        self.find.get_or_insert_default().focus = true;
    }

    /// Bar kecil di pojok kanan atas kanvas.
    pub fn show_find(&mut self, ctx: &Context, t: &Theme) {
        if self.has_dialog() {
            return;
        }
        let Some(mut find) = self.find.take() else { return };
        let hits = self.editor.find_text(&find.text);
        find.at = find.at.min(hits.len().saturating_sub(1));
        let (mut step, mut close, mut changed) = (0, false, false);
        let place = self.editor.viewport.right_top() + vec2(-12.0, 12.0);
        let area = Area::new(Id::unique("find")).order(Order::Middle).pivot(Align2::RIGHT_TOP);
        area.fixed_pos(place).show(ctx, |ui| {
            Frame::popup(ui.style()).inner_margin(8).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let edit =
                        TextEdit::singleline(&mut find.text).hint_text(tr("Find text")).desired_width(170.0);
                    let r = ui.add(edit);
                    name(ui, r.id, "Find text");
                    if std::mem::take(&mut find.focus) {
                        r.request_focus();
                    }
                    changed = r.changed();
                    if r.lost_focus() {
                        let (enter, shift, esc) = ui.input(|i| {
                            (i.key_pressed(Key::Enter), i.modifiers.shift, i.key_pressed(Key::Escape))
                        });
                        close = esc;
                        if enter {
                            step = if shift { -1 } else { 1 };
                            r.request_focus();
                        }
                    }
                    let count = match (find.text.trim().is_empty(), hits.len()) {
                        (true, _) => String::new(),
                        (_, 0) => tr("No results").into(),
                        (_, n) => trf("{} of {}", &[&(find.at + 1), &n]),
                    };
                    let count = RichText::new(count).size(12.5).color(t.muted);
                    ui.add_sized(vec2(72.0, 24.0), Label::new(count));
                    let small = vec2(28.0, 26.0);
                    if IconButton::new(Icon::Order(1), "Previous result").size(small).show(ui, t).clicked() {
                        step = -1;
                    }
                    if IconButton::new(Icon::Order(-1), "Next result").size(small).show(ui, t).clicked() {
                        step = 1;
                    }
                    close |= ui.button(tr("Done")).clicked();
                });
            });
        });
        if changed {
            // Mulai dari halaman yang lagi dibuka.
            let hits = self.editor.find_text(&find.text);
            let page = self.editor.page;
            find.at = hits.iter().position(|h| h.0 >= page).unwrap_or(0);
            self.show_hit(ctx, hits.get(find.at));
        } else if step != 0 && !hits.is_empty() {
            find.at = (find.at as isize + step).rem_euclid(hits.len() as isize) as usize;
            self.show_hit(ctx, hits.get(find.at));
        }
        if !close {
            self.find = Some(find);
        }
    }

    fn show_hit(&mut self, ctx: &Context, hit: Option<&(usize, crate::domain::Id)>) {
        let ed = &mut self.editor;
        match hit {
            Some((page, id)) => {
                if *page != ed.page {
                    ed.go_to_page(*page);
                }
                ed.selection = vec![*id];
                ed.refresh_scene(ctx);
                ed.look_at(*id);
            }
            None => ed.selection.clear(),
        }
    }
}
