//! Zoom, geser, dan pencarian elemen di bawah kursor.
use super::Editor;
use crate::domain::*;
use crate::render::View;
use egui::{Context, Pos2, pos2};

use crate::domain::geometry;

pub const GRID: f32 = 10.0;

impl Editor {
    pub fn refresh_scene(&mut self, ctx: &Context) {
        self.scene.update(ctx, &self.doc.pages[self.page].elements);
    }

    pub fn view(&self) -> View {
        self.views[self.page]
    }

    pub fn view_mut(&mut self) -> &mut View {
        &mut self.views[self.page]
    }

    pub fn fit(&mut self, selection: bool) {
        let ids: Vec<Id> =
            if selection { self.selection.clone() } else { self.elems().iter().map(|e| e.id).collect() };
        let Some(b) = self.scene.bounds(&ids).map(|b| b.expand(40.0)) else {
            *self.view_mut() = View { pan: self.viewport.center().to_vec2(), zoom: 1.0 };
            return;
        };
        let zoom =
            (self.viewport.width() / b.width()).min(self.viewport.height() / b.height()).clamp(0.05, 1.5);
        *self.view_mut() = View { pan: self.viewport.center() - b.center() * zoom, zoom };
    }

    pub fn zoom_by(&mut self, k: f32, at: Pos2) {
        let v = self.view_mut();
        let w = v.to_world(at);
        v.zoom = (v.zoom * k).clamp(0.05, 12.0);
        v.pan = at - w.to_vec2() * v.zoom - Pos2::ZERO;
    }

    pub fn snapped(&self, p: Pos2) -> Pos2 {
        if self.snap { pos2((p.x / GRID).round() * GRID, (p.y / GRID).round() * GRID) } else { p }
    }

    pub fn hit(&self, p: Pos2) -> Option<Id> {
        let tol = 7.0 / self.view().zoom;
        let mut fallback: Option<(f32, Id)> = None;
        for e in self.elems().iter().rev() {
            let Some(c) = self.scene.get(e.id) else { continue };
            if !c.bounds.expand(tol + e.style.width).contains(p) {
                continue;
            }
            let geo = e.geo();
            if c.label.is_positive() && c.label.contains(geo.map_or(p, |g| g.local(p))) {
                return Some(e.id);
            }
            match geo {
                Some(g) => {
                    let (k, r, poly) = (g.kind, g.rect, g.outline());
                    let is_in = geometry::inside(p, &poly);
                    let near = geometry::dist_polyline(p, &poly, true) < tol;
                    if near
                        || is_in
                            && (e.style.fill.is_some() || matches!(k, ShapeKind::Text | ShapeKind::Image))
                    {
                        return Some(e.id);
                    }
                    // Shape kosong tetap bisa diklik dalamnya, tapi mengalah sama isinya.
                    if is_in && fallback.is_none_or(|f| r.area() < f.0) {
                        fallback = Some((r.area(), e.id));
                    }
                }
                None if geometry::dist_polyline(p, &c.path, false) < tol + e.style.width => {
                    return Some(e.id);
                }
                None => {}
            }
        }
        fallback.map(|f| f.1)
    }
}
