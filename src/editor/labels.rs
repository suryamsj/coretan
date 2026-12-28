//! Sunting teks di dalam elemen.
use super::Editor;
use super::Tool;
use crate::domain::geometry;
use crate::domain::*;
use crate::render::scene::{Cached, table_size};
use crate::render::text::layout;
use egui::{Context, Pos2, Rect, vec2};

/// Tulisan mana yang disunting. Konektor punya tiga.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Label,
    Start,
    End,
    /// Nama lajur swimlane.
    Lane(usize),
    /// Nama pekerjaan di Gantt chart.
    Task(usize),
}

impl Part {
    pub const ENDS: [Part; 2] = [Part::Start, Part::End];

    pub fn area(self, c: &Cached) -> Rect {
        match self {
            Part::Label => c.label,
            Part::Start => c.ends[0],
            Part::End => c.ends[1],
            Part::Lane(i) => c.elem.lane_head(i).unwrap_or(Rect::NOTHING),
            Part::Task(i) => c.elem.task_name(i).unwrap_or(Rect::NOTHING),
        }
    }

    fn text(self, e: &mut Element) -> Option<&mut String> {
        match self {
            Part::Label => Some(&mut e.text),
            Part::Start => Some(&mut e.connector_mut()?.ends[0]),
            Part::End => Some(&mut e.connector_mut()?.ends[1]),
            Part::Lane(i) => Some(&mut e.lanes.as_mut()?.list.get_mut(i)?.name),
            Part::Task(i) => Some(&mut e.gantt.as_mut()?.tasks.get_mut(i)?.name),
        }
    }
}

pub struct Editing {
    pub id: Id,
    pub part: Part,
    pub text: String,
    /// Minta fokus keyboard di frame berikutnya.
    pub focus: bool,
    /// Kotak isian di layar.
    pub rect: Rect,
}

impl Editor {
    pub fn start_edit(&mut self, id: Id) {
        self.start_edit_part(id, Part::Label);
    }

    pub fn start_edit_part(&mut self, id: Id, part: Part) {
        self.finish_edit();
        let Some(e) = self.get_mut(id).filter(|e| !matches!(e.kind, Kind::Draw { .. })) else { return };
        let Some(text) = part.text(e).cloned() else { return };
        self.editing = Some(Editing { id, part, text, focus: true, rect: Rect::NOTHING });
        self.selection = vec![id];
        self.tool = Tool::Select;
    }

    /// Tulisan yang dimaksud orang di titik `p`: nama lajur, atau yang di ujung konektor kalau dekat ujungnya.
    pub fn part_at(&self, id: Id, p: Pos2) -> Part {
        let (Some(c), Some(e)) = (self.scene.get(id), self.get(id)) else { return Part::Label };
        if let Some((i, true)) = e.lane_at(p) {
            return Part::Lane(i);
        }
        if let Some(i) = e
            .gantt
            .as_ref()
            .and_then(|g| (0..g.tasks.len()).find(|i| e.task_rect(*i).is_some_and(|r| r.contains(p))))
        {
            return Part::Task(i);
        }
        if e.connector().is_none() || c.label.contains(p) {
            return Part::Label;
        }
        if let Some(part) = Part::ENDS.into_iter().find(|x| x.area(c).contains(p)) {
            return part;
        }
        let length: f32 = c.path.windows(2).map(|w| w[0].distance(w[1])).sum();
        let near = (40.0 / self.view().zoom).min(length * 0.3);
        let to = |q: Option<&Pos2>| q.map_or(f32::INFINITY, |q| q.distance(p));
        match (to(c.path.first()), to(c.path.last())) {
            (a, b) if a <= b && a < near => Part::Start,
            (_, b) if b < near => Part::End,
            _ => Part::Label,
        }
    }

    pub fn finish_edit(&mut self) {
        let Some(ed) = self.editing.take() else { return };
        let Some(e) = self.get_mut(ed.id) else { return };
        let Some(text) = ed.part.text(e) else { return };
        let before = std::mem::replace(text, ed.text.trim_end().to_owned());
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
