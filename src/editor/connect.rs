//! Menempelkan dan membengkokkan konektor.
use super::Editor;
use crate::domain::geometry;
use crate::domain::*;
use egui::Pos2;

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
                let hit = side.is_some()
                    || !e.is_pool() && geometry::inside(p, &poly)
                    || geometry::dist_polyline(p, &poly, true) < 8.0 / z;
                // Di atas sebuah baris, barisnya yang ditempel, lewat sisi yang terdekat.
                let local = g.local(p);
                if let Some(row) = e.row_at(local).filter(|_| hit) {
                    let across = (local.x - g.rect.min.x) / g.rect.width().max(1.0);
                    let side = match across {
                        _ if e.is_lifeline() => None,
                        x if x < 0.25 => Some(Side::Left),
                        x if x > 0.75 => Some(Side::Right),
                        _ => None,
                    };
                    return Some((g.body().area(), Bind::new(e.id, side).row(Some(row))));
                }
                hit.then_some((g.body().area(), Bind::new(e.id, side)))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    }

    pub fn set_end(&mut self, id: Id, first: bool, p: Pos2, free: bool) {
        let Some(c) = self.get(id).and_then(|e| e.connector()) else { return };
        let other = if first { c.b } else { c.a };
        let mut bind = if free { None } else { self.bind_at(p, other.bind.map(|b| b.id)) };
        // Pesan ke diri sendiri: kedua ujungnya di lifeline yang sama.
        if let (None, Some(o)) = (bind, other.bind.filter(|_| !free))
            && self.get(o.id).is_some_and(Element::is_lifeline)
        {
            bind = self.bind_at(p, None).filter(|b| b.id == o.id && b.row != o.row);
        }
        bind = bind.map(|b| self.level(b, other.bind));
        let pos = if bind.is_some() { p } else { self.snapped(p) };
        if let Some(c) = self.get_mut(id).and_then(|e| e.connector_mut()) {
            let end = if first { &mut c.a } else { &mut c.b };
            (end.pos, end.bind) = (pos, bind);
        }
    }

    /// Pesan antar lifeline dibikin rata kalau tingginya sudah hampir sama.
    fn level(&self, b: Bind, other: Option<Bind>) -> Bind {
        let y = |b: Bind| Some((self.get(b.id)?.geo()?, self.get(b.id)?.row_middle(b.row?)?));
        let both = other.filter(|o| {
            o.id != b.id && [o.id, b.id].iter().all(|i| self.get(*i).is_some_and(Element::is_lifeline))
        });
        let Some(((g, mine), (_, theirs))) = y(b).zip(both.and_then(y)) else { return b };
        if (mine - theirs).abs() > TICK * 1.5 {
            return b;
        }
        let at = Pos2::new(g.rect.center().x, theirs);
        b.row(self.get(b.id).and_then(|e| e.row_at(at)).or(b.row))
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
}
