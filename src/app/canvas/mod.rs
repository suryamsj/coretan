//! Kanvas: menerjemahkan mouse jadi perubahan dokumen, lalu melukis hasilnya.
mod cursor;
mod gestures;
mod guides;
mod handles;
mod label_editor;
mod paint;
mod press;

use crate::domain::ShapeKind;
use crate::editor::{Editor, Tool};
use crate::render::Textures;
use egui::{Key, Modifiers, Pos2, Rect, Sense, Ui, Vec2, vec2};
use gestures::Drag;

/// Lebar daerah di pinggir kanvas yang jadi milik tepi sidebar.
const SIDEBAR_GRAB: f32 = 4.0;

#[derive(Default)]
pub struct Canvas {
    drag: Drag,
    guides: Vec<[Pos2; 2]>,
    /// Shape yang lagi diseret dari palet.
    pub palette_drag: Option<ShapeKind>,
}

/// Yang dibutuhkan untuk melukis di luar isi dokumen.
pub struct Look<'a> {
    pub dark: bool,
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
        // Pinggirnya disisakan supaya tepi sidebar gampang dipegang.
        let area = ed.viewport.shrink2(vec2(SIDEBAR_GRAB, 0.0));
        let resp = ui.interact(area, ui.scope_id().with("canvas"), Sense::click_and_drag());
        ui.advance_cursor_after_rect(ed.viewport);
        let ctx = ui.ctx().clone();
        let input = Pointer::read(ui);
        let over = resp.contains_pointer();
        let hover = input.pos.filter(|_| over);
        let panning = input.space && ed.editing.is_none() && !ctx.egui_wants_keyboard_input();

        if over {
            self.navigate(ui, ed, &input);
        }
        if !input.down {
            self.drop_from_palette(ed, input.pos);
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
        ed.refresh_scene(&ctx);
        if std::mem::take(&mut ed.fit_next) {
            ed.fit(false);
        }
        for key in ed.elems().iter().filter_map(|e| e.image.as_ref()) {
            look.textures.ensure(&ctx, key, &ed.doc.images);
        }
        self.paint(ed, ui, hover, &look);
        label_editor::show(ed, ui, look.dark);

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
        let Some(k) = self.palette_drag.take() else { return };
        let Some(p) = pos.filter(|p| ed.viewport.contains(*p)) else { return };
        let size = k.default_size();
        let min = ed.snapped(ed.view().to_world(p) - size / 2.0);
        let id = ed.add_shape(k, Rect::from_min_size(min, size));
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
