//! Menempelkan dan membengkokkan konektor.
use super::Editor;
use crate::domain::geometry;
use crate::domain::*;
use egui::{Pos2, Rect, vec2};

pub const SIDES: [Side; 4] = [Side::Top, Side::Right, Side::Bottom, Side::Left];

impl Editor {
    /// Shape (dan titik jangkar) yang bakal ditempel konektor di posisi `p`.
    pub fn bind_at(&self, p: Pos2, exclude: Option<Id>) -> Option<Bind> {
        let z = self.view().zoom;
        self.elems()
            .iter()
            .filter(|e| Some(e.id) != exclude)
            .filter_map(|e| {
                let g = e.geo()?;
                let side = SIDES
                    .into_iter()
                    .map(|s| (g.anchor(s).distance(p), s))
                    .filter(|s| s.0 < 13.0 / z)
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|s| s.1);
                let poly = g.outline();
                (side.is_some()
                    || geometry::inside(p, &poly)
                    || geometry::dist_polyline(p, &poly, true) < 8.0 / z)
                    .then_some((g.rect.area(), Bind { id: e.id, side }))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    }

    pub fn set_end(&mut self, id: Id, first: bool, p: Pos2, free: bool) {
        let Some(c) = self.get(id).and_then(|e| e.connector()) else { return };
        let other = if first { c.b } else { c.a };
        let bind = if free { None } else { self.bind_at(p, other.bind.map(|b| b.id)) };
        let pos = if bind.is_some() { p } else { self.snapped(p) };
        if let Some(c) = self.get_mut(id).and_then(|e| e.connector_mut()) {
            let end = if first { &mut c.a } else { &mut c.b };
            (end.pos, end.bind) = (pos, bind);
        }
    }

    /// Pegangan konektor terpilih: (index via, posisi, sudah ada?).
    pub fn via_handles(&self, e: &Element) -> Vec<(usize, Pos2, bool)> {
        let (Some(c), Some(cached)) = (e.connector(), self.scene.get(e.id)) else { return vec![] };
        let path = &cached.path;
        // Pegangan tengah digeser kalau di situ ada label.
        let mid = if e.text.is_empty() { 0.5 } else { 0.22 };
        let mut out: Vec<_> = c.via.iter().enumerate().map(|(i, p)| (i, *p, true)).collect();
        let mut from = 0;
        for i in 0..=c.via.len() {
            let to = match c.via.get(i) {
                Some(v) => (from..path.len())
                    .min_by(|&a, &b| path[a].distance(*v).total_cmp(&path[b].distance(*v)))
                    .unwrap_or(from),
                None => path.len() - 1,
            };
            if to > from {
                out.push((i, geometry::along(&path[from..=to], mid), false));
            }
            from = to;
        }
        out
    }

    /// Klik titik cepat: gandakan shape ke arah itu dan langsung sambungkan.
    pub fn quick_clone(&mut self, from: Id, side: Side) {
        let Some(src) = self.get(from).cloned() else { return };
        let Some(g) = src.geo() else { return };
        let (shape, r) = (g.kind, g.rect);
        let gap = 80.0;
        let base = r.translate(g.turn(side.dir() * (r.size() + vec2(gap, gap))));
        let across = g.turn(side.dir().rot90() * (r.size() + vec2(30.0, 30.0)));
        let busy = |c: Rect| {
            let c = geometry::Geo { rect: c, ..g }.aabb();
            self.elems().iter().filter_map(Element::geo).any(|s| s.aabb().intersects(c))
        };
        let rect = [0.0, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0]
            .into_iter()
            .map(|k| base.translate(across * k))
            .find(|c| !busy(*c))
            .unwrap_or(base);
        let id = self.add_shape(shape, rect);
        let new = self.get_mut(id).unwrap();
        (new.style, new.angle, new.image) = (src.style.clone(), src.angle, src.image.clone());
        let end = |id, side, head| End { pos: Pos2::ZERO, bind: Some(Bind { id, side: Some(side) }), head };
        let con = self.add_connector(end(from, side, self.heads.0), end(id, side.opposite(), self.heads.1));
        let st = &mut self.get_mut(con).unwrap().style;
        (st.stroke, st.width, st.sketch) = (src.style.stroke, src.style.width, src.style.sketch);
        st.font = src.style.font;
        self.selection = vec![id];
    }
}
