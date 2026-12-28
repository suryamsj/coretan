//! Kanvas: menerjemahkan mouse jadi perubahan dokumen, lalu melukis hasilnya.
mod cursor;
mod gestures;
mod guides;
mod handles;
mod label_editor;
mod paint;
mod press;

use crate::domain::{Goto, Page, web_address};
use crate::editor::{Editor, Tool};
use crate::lang::trf;
use crate::render::Textures;
use crate::ui::theme::Theme;
use egui::{Key, Modifiers, Pos2, Rect, Sense, Ui, Vec2};
use gestures::Drag;
use handles::linked_at;

/// Tujuannya selalu ditunjukkan dulu sebelum diklik.
pub fn link_name(link: &Goto, pages: &[Page]) -> String {
    match link {
        Goto::Web(url) => web_address(url).unwrap_or_default(),
        Goto::Page(n) => trf("Go to {}", &[&pages.get(*n).map_or("", |p| &p.name)]),
    }
}

#[derive(Default)]
pub struct Canvas {
    drag: Drag,
    guides: Vec<[Pos2; 2]>,
    /// Alat yang lagi diseret dari palet.
    pub palette_drag: Option<Tool>,
    /// Tautan yang barusan diklik.
    pub opened: Option<Goto>,
}

/// Yang dibutuhkan untuk melukis di luar isi dokumen.
pub struct Look<'a> {
    pub theme: Theme,
    /// Titik-titik di latar.
    pub grid: bool,
    pub textures: &'a mut Textures,
}

struct Pointer {
    pos: Option<Pos2>,
    delta: Vec2,
    pressed: bool,
    down: bool,
    released: bool,
    middle: bool,
    mods: Modifiers,
    space: bool,
}

impl Pointer {
    fn read(ui: &Ui) -> Self {
        ui.input(|i| Self {
            pos: i.pointer.interact_pos(),
            delta: i.pointer.delta(),
            pressed: i.pointer.primary_pressed(),
            down: i.pointer.primary_down(),
            released: i.pointer.primary_released(),
            middle: i.pointer.middle_down(),
            mods: i.modifiers,
            space: i.key_down(Key::Space),
        })
    }
}

impl Canvas {
    pub fn is_idle(&self) -> bool {
        matches!(self.drag, Drag::None)
    }

    pub fn show(&mut self, ui: &mut Ui, ed: &mut Editor, look: Look) {
        let resp = ui.interact(ed.canvas, ui.scope_id().with("canvas"), Sense::click_and_drag());
        ui.advance_cursor_after_rect(ed.canvas);
        let ctx = ui.ctx().clone();
        let input = Pointer::read(ui);
        // Di dekat tepi panel, egui masih menganggap kanvas di baliknya kena kursor.
        let on_top = |p: Pos2| ctx.layer_id_at(p).is_none_or(|l| l == ui.layer_id());
        let over = resp.contains_pointer() && input.pos.is_none_or(on_top);
        let hover = input.pos.filter(|_| over);
        let panning = input.space && ed.editing.is_none() && !ctx.egui_wants_keyboard_input();

        if over {
            self.navigate(ui, ed, &input);
        }
        if !input.down {
            self.drop_from_palette(ed, input.pos.filter(|p| on_top(*p)));
        }
        if let Some(p) = input.pos {
            if input.pressed && over {
                self.begin(ui, ed, p, input.mods, panning);
            }
            if input.down {
                self.drag_to(ed, p, input.delta, input.mods);
            }
            if input.released {
                ed.refresh_scene(&ctx);
                self.release(ed, p, input.mods);
            }
            if resp.double_clicked() && ed.tool == Tool::Select && ed.editing.is_none() {
                self.double_click(ed, p);
            }
        }
        if !input.down && !input.released && !self.is_idle() {
            // Pointer keburu hilang (window pindah fokus): akhiri drag-nya.
            self.release(ed, input.pos.unwrap_or_default(), input.mods);
        }

        ed.fit_texts(&ctx);
        ed.settle(&self.held());
        ed.refresh_scene(&ctx);
        if std::mem::take(&mut ed.fit_next) {
            ed.fit(false);
        }
        look.textures.prepare(&ctx, ed.elems(), &ed.doc.images);
        self.paint(ed, ui, hover, &look);
        let link = hover.filter(|_| self.is_idle()).and_then(|p| linked_at(ed, p));
        if let Some(link) = link {
            resp.on_hover_text_at_pointer(link_name(&link, &ed.doc.pages));
        }
        label_editor::show(ed, ui, look.theme.dark);

        if self.is_idle() && ed.editing.is_none() && !input.down && !ctx.egui_wants_keyboard_input() {
            ed.commit();
        }
        if over && self.palette_drag.is_none() {
            ctx.set_cursor_icon(self.cursor(ed, hover, panning));
        }
    }

    /// Scroll, pinch, dan tombol tengah mouse.
    fn navigate(&self, ui: &Ui, ed: &mut Editor, input: &Pointer) {
        let (zoom, scroll) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta()));
        match input.pos {
            Some(p) if zoom != 1.0 => ed.zoom_by(zoom, p),
            _ => ed.view_mut().pan += scroll,
        }
        if input.middle {
            ed.view_mut().pan += input.delta;
        }
    }

    fn drop_from_palette(&mut self, ed: &mut Editor, pos: Option<Pos2>) {
        let Some(tool) = self.palette_drag.take() else { return };
        let Some(p) = pos.filter(|p| ed.canvas.contains(*p)) else { return };
        let Some((_, size)) = tool.stamp() else { return };
        let min = ed.snapped(ed.view().to_world(p) - size / 2.0);
        let Some(id) = ed.add_stamp(tool, Rect::from_min_size(min, size)) else { return };
        ed.drop_into_stack(id);
        ed.selection = vec![id];
        ed.tool = Tool::Select;
    }

    fn begin(&mut self, ui: &Ui, ed: &mut Editor, p: Pos2, m: Modifiers, panning: bool) {
        if ed.editing.as_ref().is_some_and(|e| e.rect.expand(4.0).contains(p)) {
            return;
        }
        let was_editing = ed.editing.is_some();
        ed.finish_edit();
        ui.memory_mut(|m| {
            if let Some(f) = m.focused() {
                m.surrender_focus(f)
            }
        });
        if panning {
            self.drag = Drag::Pan;
        } else if !was_editing || ed.tool == Tool::Select {
            self.press(ed, p, m);
        }
    }
}
