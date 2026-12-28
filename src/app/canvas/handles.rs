//! Pegangan ubah ukuran, putar, dan titik sambung cepat.
use super::Canvas;
use crate::domain::*;
use crate::editor::{Editor, SIDES, Tool};
use egui::{Pos2, Rect, Vec2, emath::Rot2, vec2};

pub const HANDLES: [Vec2; 8] = [
    vec2(-1., -1.),
    vec2(0., -1.),
    vec2(1., -1.),
    vec2(1., 0.),
    vec2(1., 1.),
    vec2(0., 1.),
    vec2(-1., 1.),
    vec2(-1., 0.),
];

/// Jarak klik ke titik sambung dan pegangan putar, dalam piksel layar.
pub const GRAB: f32 = 10.0;

/// Lambang tautan di luar sudut kanan bawah, dalam piksel layar.
pub fn link_badge(ed: &Editor, e: &Element) -> Option<Rect> {
    e.link.as_ref().filter(|l| l.usable(ed.doc.pages.len()))?;
    let corner = ed.view().rect(ed.box_of(e)).right_bottom();
    Some(Rect::from_min_size(corner + vec2(7.0, 5.0), Vec2::splat(20.0)))
}

/// Tujuan lambang tautan yang ada di bawah kursor.
pub fn linked_at(ed: &Editor, screen: Pos2) -> Option<Goto> {
    let hit = |e: &&Element| link_badge(ed, e).is_some_and(|r| r.contains(screen));
    ed.elems().iter().rev().find(hit)?.link.clone()
}

impl Canvas {
    pub fn resizable(&self, ed: &Editor) -> bool {
        ed.editing.is_none() && ed.selected().any(|e| e.connector().is_none())
    }

    /// Tinggi Gantt chart mengikuti jumlah pekerjaannya, jadi cuma lebarnya yang bisa ditarik.
    pub fn handles(&self, ed: &Editor) -> impl Iterator<Item = Vec2> + use<> {
        let flat = ed.single().is_some_and(Element::is_gantt);
        HANDLES.into_iter().filter(move |h| !flat || h.y == 0.0)
    }

    pub fn handle_pos(&self, ed: &Editor, h: Vec2) -> Option<Pos2> {
        let (r, angle) = ed.frame()?;
        let r = ed.view().rect(r).expand(5.0);
        Some(r.center() + Rot2::from_angle(angle) * (h * r.size() / 2.0))
    }

    /// Pegangan putar, di luar sudut kanan atas supaya nggak rebutan sama titik sambung.
    pub fn rotate_handle(&self, ed: &Editor) -> Option<Pos2> {
        if !self.resizable(ed) || ed.tool != Tool::Select {
            return None;
        }
        // Kotak auto layout dan swimlane selalu tegak.
        if ed.single().is_some_and(Element::upright) {
            return None;
        }
        let (_, angle) = ed.frame()?;
        Some(self.handle_pos(ed, vec2(1.0, -1.0))? + Rot2::from_angle(angle) * vec2(15.0, -15.0))
    }

    pub fn handle_at(&self, ed: &Editor, screen: Pos2) -> Option<Vec2> {
        if !self.resizable(ed) || ed.tool != Tool::Select {
            return None;
        }
        self.handles(ed).find(|h| self.handle_pos(ed, *h).is_some_and(|q| q.distance(screen) < 8.0))
    }

    /// Titik "+" di luar tiap sisi untuk bikin sambungan cepat.
    pub fn quick_dots(&self, ed: &Editor, id: Id) -> Option<[(Side, Pos2); 4]> {
        let g = ed
            .get(id)?
            .geo()
            .filter(|g| !matches!(g.kind, ShapeKind::Text | ShapeKind::Lifeline | ShapeKind::Pool))?;
        let v = ed.view();
        Some(SIDES.map(|s| (s, v.to_screen(g.anchor(s)) + g.dir(s) * 22.0)))
    }

    /// Shape yang titik cepatnya sedang tampil.
    pub fn quick_target(&self, ed: &Editor, screen: Option<Pos2>) -> Option<Id> {
        if ed.tool != Tool::Select || !self.is_idle() || ed.editing.is_some() {
            return None;
        }
        if let Some(e) = ed.single() {
            return (e.shape().is_some() && !e.is_text()).then_some(e.id);
        }
        let p = screen.filter(|_| ed.selection.is_empty())?;
        let v = ed.view();
        ed.elems()
            .iter()
            .filter_map(|e| {
                Some((e.id, e.geo().filter(|g| !matches!(g.kind, ShapeKind::Text | ShapeKind::Pool))?.aabb()))
            })
            .filter(|(_, r)| v.rect(*r).expand(30.0).contains(p))
            .min_by(|a, b| a.1.area().total_cmp(&b.1.area()))
            .map(|x| x.0)
    }
}
