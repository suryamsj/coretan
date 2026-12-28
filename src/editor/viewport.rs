//! Zoom, geser, dan pencarian elemen di bawah kursor.
use super::Editor;
use crate::domain::*;
use crate::render::View;
use egui::{Context, Pos2, Rect, pos2, vec2};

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

    /// Geser secukupnya supaya `r` kelihatan.
    pub fn reveal(&mut self, r: Rect) {
        let area = self.viewport.shrink(40.0);
        let v = self.view().rect(r);
        let by = |lo: f32, hi: f32, min: f32, max: f32| {
            if lo < min || hi - lo > max - min { min - lo } else { (max - hi).min(0.0) }
        };
        let pan =
            vec2(by(v.min.x, v.max.x, area.min.x, area.max.x), by(v.min.y, v.max.y, area.min.y, area.max.y));
        self.view_mut().pan += pan;
    }

    /// Taruh `id` di tengah layar, dengan zoom yang tulisannya masih kebaca.
    pub fn look_at(&mut self, id: Id) {
        let Some(b) = self.scene.bounds(&[id]) else { return };
        let middle = self.viewport.center();
        let v = self.view_mut();
        v.zoom = v.zoom.clamp(0.7, 2.0);
        v.pan = middle - b.center() * v.zoom;
    }

    /// Elemen yang tulisannya memuat `text`, dari halaman pertama, urut dari atas.
    /// Huruf besar dan kecil dianggap sama.
    pub fn find_text(&self, text: &str) -> Vec<(usize, Id)> {
        let text = text.trim().to_lowercase();
        if text.is_empty() {
            return vec![];
        }
        let mut hits = vec![];
        for (page, p) in self.doc.pages.iter().enumerate() {
            // Konektor nggak punya posisi sendiri; yang dipakai posisi asalnya.
            let top = |e: &Element| {
                let from = e.connector().and_then(|c| p.get(c.a.bind?.id));
                from.unwrap_or(e).geo().map_or((0, 0), |g| (g.rect.min.y as i32, g.rect.min.x as i32))
            };
            let mut found: Vec<&Element> =
                p.elements.iter().filter(|e| e.texts().any(|t| t.to_lowercase().contains(&text))).collect();
            found.sort_by_key(|e| top(e));
            hits.extend(found.iter().map(|e| (page, e.id)));
        }
        hits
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

    /// Swimlane terdalam di titik `p`.
    pub fn pool_at(&self, p: Pos2) -> Option<Id> {
        let pools = self.elems().iter().filter(|e| e.is_pool()).filter_map(|e| Some((e.id, e.shape()?.1)));
        let here = pools.filter(|x| x.1.contains(p));
        here.min_by(|a, b| a.1.area().total_cmp(&b.1.area())).map(|x| x.0)
    }

    /// Yang terkunci tembus, supaya latar nggak ikut keambil.
    pub fn hit(&self, p: Pos2) -> Option<Id> {
        self.hit_among(p, false)
    }

    /// Yang terkunci di titik `p`.
    pub fn locked_at(&self, p: Pos2) -> Option<Id> {
        self.hit_among(p, true)
    }

    fn hit_among(&self, p: Pos2, locked: bool) -> Option<Id> {
        let tol = 7.0 / self.view().zoom;
        let mut fallback: Option<(f32, Id)> = None;
        for e in self.elems().iter().rev().filter(|e| e.locked == locked) {
            let Some(c) = self.scene.get(e.id) else { continue };
            if !c.bounds.expand(tol + e.style.width).contains(p) {
                continue;
            }
            if e.is_pool() {
                if e.pool_grip(p, tol) {
                    return Some(e.id);
                }
                continue;
            }
            let geo = e.geo();
            if c.label.is_positive() && c.label.contains(geo.map_or(p, |g| g.local(p))) {
                return Some(e.id);
            }
            if c.ends.iter().any(|r| r.contains(p)) {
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
