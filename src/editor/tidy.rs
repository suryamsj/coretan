//! Rapikan otomatis shape yang tersambung.
use super::Editor;
use crate::domain::layout::{Flow, arrange};
use crate::domain::*;
use egui::{Rect, Vec2, pos2};
use std::collections::HashMap;

/// Yang dipindah bareng: satu shape atau satu grup, plus benda lepas yang ada di dalamnya.
struct Unit {
    ids: Vec<Id>,
    rect: Rect,
}

impl Editor {
    /// Rapikan pilihan (kalau lebih dari satu), atau sehalaman. Return false kalau nggak ada
    /// yang tersambung.
    pub fn tidy(&mut self, flow: Flow) -> bool {
        let laned = self.tidy_lanes();
        let whole = self.selection.len() < 2;
        let ids: Vec<Id> =
            self.elems().iter().filter(|e| whole || self.selection.contains(&e.id)).map(|e| e.id).collect();
        // Isi swimlane sudah dirapikan di lajurnya masing-masing.
        let page = self.page_ref();
        let held: Vec<Id> =
            page.elements.iter().flat_map(|e| page.pool_contents(e.id)).map(|c| c.0).collect();
        let mut ids = page.with_contents(&self.with_groups(&ids));
        ids.retain(|i| !held.contains(i));
        let (units, links) = self.connected_units(&ids);
        if links.is_empty() {
            return laned;
        }
        let before = units.iter().fold(Rect::NOTHING, |a, u| a.union(u.rect));
        let sizes: Vec<Vec2> = units.iter().map(|u| u.rect.size()).collect();
        let pairs: Vec<(usize, usize)> = links.iter().map(|l| l.1).collect();
        // Konektor berlabel butuh sela yang muat tulisannya.
        let label = |id: Id| {
            self.scene.get(id).map_or(0.0, |c| if c.label.is_positive() { c.label.width() } else { 0.0 })
        };
        let widest = links.iter().map(|l| label(l.0)).fold(0.0, f32::max);
        let gap = if flow == Flow::Down { 80.0 } else { (widest + 60.0).max(80.0) };
        let done = arrange(&sizes, &pairs, flow, gap);

        let after = done.rects.iter().fold(Rect::NOTHING, |a, r| a.union(*r));
        let offset = self.snapped(before.center_top() - after.center_top().to_vec2()).to_vec2();
        for (u, r) in units.iter().zip(&done.rects) {
            let by = r.center() + offset - u.rect.center();
            for e in self.elems_mut().iter_mut().filter(|e| u.ids.contains(&e.id)) {
                e.map_points(|p| p + by);
            }
        }
        // Garis ke isi kotak nggak cocok dengan jalur yang dihitung dari tepi kotaknya.
        let boxed: Vec<Id> =
            self.elems().iter().filter_map(|e| e.stack.as_ref()).flat_map(|s| s.items.clone()).collect();
        for ((id, _), track) in links.iter().zip(done.tracks) {
            let Some(c) = self.get_mut(*id).and_then(|e| e.connector_mut()) else { continue };
            let inner = |b: Option<Bind>| b.is_some_and(|b| boxed.contains(&b.id));
            let inner = inner(c.a.bind) || inner(c.b.bind);
            // Ujung di baris tabel sudah punya tempat sendiri; sisinya dipilih lagi dari posisi barunya.
            let rows = c.a.bind.is_some_and(|b| b.row.is_some()) || c.b.bind.is_some_and(|b| b.row.is_some());
            c.via = if rows || inner { vec![] } else { track.via.iter().map(|p| *p + offset).collect() };
            for (end, side) in [(&mut c.a, track.sides.0), (&mut c.b, track.sides.1)] {
                end.bind = end.bind.map(|b| Bind { side: (b.row.is_none() && !inner).then_some(side), ..b });
            }
        }
        true
    }

    /// Rapikan isi swimlane searah lajurnya. Tiap benda tetap di lajurnya sendiri.
    fn tidy_lanes(&mut self) -> bool {
        let whole = self.selection.len() < 2;
        let chosen = self.page_ref().with_contents(&self.selection);
        let pools: Vec<Id> = self.elems().iter().filter(|e| e.is_pool()).map(|e| e.id).collect();
        let mut done = false;
        for id in pools {
            let contents = self.page_ref().pool_contents(id);
            if !whole && !contents.iter().any(|c| chosen.contains(&c.0)) {
                continue;
            }
            let lane_of: HashMap<Id, usize> = contents.iter().copied().collect();
            let ids: Vec<Id> = contents.iter().map(|c| c.0).collect();
            let (units, links) = self.connected_units(&ids);
            let Some(pool) = self.get(id).filter(|_| !links.is_empty()).cloned() else { continue };
            let Some(down) = pool.lanes.as_ref().map(|l| l.down) else { continue };
            let sizes: Vec<Vec2> = units.iter().map(|u| u.rect.size()).collect();
            let pairs: Vec<(usize, usize)> = links.iter().map(|l| l.1).collect();
            let flow = if down { Flow::Right } else { Flow::Down };
            let placed = arrange(&sizes, &pairs, flow, 80.0);
            let span = |r: Rect| if down { (r.min.x, r.max.x) } else { (r.min.y, r.max.y) };
            let mut order: Vec<usize> = (0..units.len()).collect();
            order.sort_by(|a, b| span(placed.rects[*a]).0.total_cmp(&span(placed.rects[*b]).0));
            // Yang selajur nggak boleh bertumpuk, jadi yang belakangan digeser menjauh.
            let mut free: HashMap<usize, f32> = HashMap::new();
            let mut by = HashMap::new();
            let mut reach = 0f32;
            for i in order {
                let lane = units[i].ids.iter().find_map(|id| lane_of.get(id)).copied().unwrap_or(0);
                let (Some(area), Some(head)) = (pool.lane_rect(lane), pool.lane_head(lane)) else { continue };
                let (lo, hi) = span(placed.rects[i]);
                let lo2 = (span(head).1 + 40.0 + lo).max(free.get(&lane).copied().unwrap_or(f32::MIN));
                let hi2 = lo2 + hi - lo;
                free.insert(lane, hi2 + 60.0);
                reach = reach.max(hi2 + 40.0);
                let mid = (lo2 + hi2) / 2.0;
                let to = if down { pos2(mid, area.center().y) } else { pos2(area.center().x, mid) };
                by.extend(units[i].ids.iter().map(|id| (*id, to - units[i].rect.center())));
            }
            if let Some(Kind::Shape { rect, .. }) = self.get_mut(id).map(|e| &mut e.kind) {
                if down { rect.max.x = rect.max.x.max(reach) } else { rect.max.y = rect.max.y.max(reach) }
            }
            self.page_mut().shift_each(&by);
            for (link, _) in links {
                let Some(c) = self.get_mut(link).and_then(|e| e.connector_mut()) else { continue };
                c.via.clear();
                for b in [&mut c.a.bind, &mut c.b.bind].into_iter().flatten() {
                    b.side = None;
                }
            }
            done = true;
        }
        done
    }

    /// Unit yang punya konektor di antara `ids`, dan konektornya sebagai pasangan nomor unit.
    #[allow(clippy::type_complexity)]
    fn connected_units(&self, ids: &[Id]) -> (Vec<Unit>, Vec<(Id, (usize, usize))>) {
        let elems: Vec<&Element> = self.elems().iter().filter(|e| ids.contains(&e.id)).collect();
        // Kotak auto layout bergerak utuh, jadi isinya diwakili kotak terluarnya.
        let mut outer: HashMap<Id, Id> = HashMap::new();
        for e in &elems {
            if let Some(s) = &e.stack {
                outer.extend(s.items.iter().map(|i| (*i, e.id)));
            }
        }
        let key = |e: &Element| {
            let mut id = e.id;
            while let Some(o) = outer.get(&id) {
                id = *o;
            }
            self.get(id).and_then(|e| e.group).unwrap_or(id)
        };
        let keys: HashMap<Id, Id> =
            elems.iter().filter(|e| e.geo().is_some() && !e.is_lifeline()).map(|e| (e.id, key(e))).collect();
        let ends = |e: &Element| {
            let c = e.connector()?;
            let (a, b) = (keys.get(&c.a.bind?.id)?, keys.get(&c.b.bind?.id)?);
            (a != b).then_some((*a, *b))
        };
        let links: Vec<(Id, (Id, Id))> = elems.iter().filter_map(|e| Some((e.id, ends(e)?))).collect();
        let linked = |k: Id| links.iter().any(|l| l.1.0 == k || l.1.1 == k);

        let mut units: Vec<(Id, Unit)> = vec![];
        for e in elems.iter().filter(|e| linked(key(e)) && ends(e).is_none()) {
            let rect = self.box_of(e);
            match units.iter_mut().find(|u| u.0 == key(e)) {
                Some((_, u)) => {
                    u.ids.push(e.id);
                    u.rect = u.rect.union(rect);
                }
                None => units.push((key(e), Unit { ids: vec![e.id], rect })),
            }
        }
        // Ikon atau teks lepas di atas sebuah shape ikut shape itu.
        for e in elems.iter().filter(|e| !linked(key(e)) && e.connector().is_none()) {
            let r = self.box_of(e);
            let inside = |u: &&mut (Id, Unit)| u.1.rect.contains(r.center()) && u.1.rect.area() > r.area();
            let host =
                units.iter_mut().filter(inside).min_by(|a, b| a.1.rect.area().total_cmp(&b.1.rect.area()));
            if let Some((_, u)) = host {
                u.ids.push(e.id);
            }
        }
        // Urutan baca dari posisi sekarang, jadi susunan yang sudah dibuat orang nggak diacak.
        units.sort_by(|a, b| {
            let c = |u: &Unit| u.rect.center();
            (c(&a.1).y + c(&a.1).x).total_cmp(&(c(&b.1).y + c(&b.1).x))
        });
        let index = |k: Id| units.iter().position(|u| u.0 == k);
        let links = links.iter().filter_map(|(id, (a, b))| Some((*id, (index(*a)?, index(*b)?)))).collect();
        (units.into_iter().map(|u| u.1).collect(), links)
    }
}
