//! Sunting teks di dalam elemen.
use super::Editor;
use super::Tool;
use crate::domain::geometry;
use crate::domain::*;
use crate::render::scene::table_size;
use crate::render::text::layout;
use egui::{Context, Rect, vec2};

pub struct Editing {
    pub id: Id,
    pub text: String,
    /// Minta fokus keyboard di frame berikutnya.
    pub focus: bool,
    /// Kotak isian di layar.
    pub rect: Rect,
}

impl Editor {
    pub fn start_edit(&mut self, id: Id) {
        self.finish_edit();
        if let Some(e) = self.get(id).filter(|e| !matches!(e.kind, Kind::Draw { .. })) {
            self.editing = Some(Editing { id, text: e.text.clone(), focus: true, rect: Rect::NOTHING });
            self.selection = vec![id];
            self.tool = Tool::Select;
        }
    }

    pub fn finish_edit(&mut self) {
        let Some(ed) = self.editing.take() else { return };
        let Some(e) = self.get_mut(ed.id) else { return };
        let before = std::mem::replace(&mut e.text, ed.text.trim_end().to_owned());
        if e.is_table() {
            return self.retext_table(ed.id, &before);
        }
        if e.is_text() && e.text.trim().is_empty() {
            self.delete(&[ed.id]);
        }
    }

    pub fn fit_texts(&mut self, ctx: &Context) {
        for e in self.doc.pages.iter_mut().flat_map(|p| &mut p.elements) {
            if e.is_table() {
                // Tabel selalu cukup besar untuk semua barisnya.
                let need = table_size(ctx, e);
                if let Kind::Shape { rect, .. } = &mut e.kind
                    && (rect.width() + 0.01 < need.x || rect.height() + 0.01 < need.y)
                {
                    rect.max = rect.max.max(rect.min + need.ceil());
                }
                continue;
            }
            if let Kind::Shape { shape: ShapeKind::Text, rect, wrap } = &mut e.kind {
                let size =
                    layout(ctx, &e.style, &e.text, if *wrap { rect.width() + 0.5 } else { f32::INFINITY })
                        .size();
                let w = if *wrap { rect.width() } else { size.x.max(4.0) };
                let new = vec2(w, size.y);
                if (new - rect.size()).length() > 0.01 {
                    // Sudut kiri atas yang kelihatan harus diam, juga saat teksnya miring.
                    let g = geometry::Geo { kind: ShapeKind::Text, rect: *rect, angle: e.angle };
                    let c = g.place(rect.min) + g.turn(new / 2.0);
                    *rect = Rect::from_center_size(c, new);
                }
            }
        }
    }
}
