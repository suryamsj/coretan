//! Auto layout: membungkus, menyisipkan, dan mengurutkan isi kotak.
use super::Editor;
use crate::domain::*;
use egui::{Pos2, Rect, vec2};

/// Cukup lebar untuk garis yang memutar di antara isi dan tepi kotak.
const PAD: f32 = 32.0;

impl Editor {
    /// Jaga semua kotak tetap rapi. `held` = yang lagi diseret.
    pub fn settle(&mut self, held: &[Id]) {
        self.doc.pages.iter_mut().for_each(|p| {
            p.settle_pools();
            p.settle_charts();
            p.settle(held);
        });
    }

    pub fn page_ref(&self) -> &Page {
        &self.doc.pages[self.page]
    }

    pub fn page_mut(&mut self) -> &mut Page {
        &mut self.doc.pages[self.page]
    }

    /// Bungkus pilihan jadi satu kotak auto layout. Kalau pilihannya sudah punya kotak yang
    /// memuat semuanya, kotak itu yang dipakai. Return false kalau nggak ada yang bisa dibungkus.
    pub fn wrap_in_stack(&mut self) -> bool {
        self.finish_edit();
        let mut units = self.units();
        let host = self.host(&units);
        if let Some(h) = host {
            units.retain(|u| u.0[0] != h);
            if units.is_empty() {
                units = self.loose_inside(h);
            }
        }
        let Some(all) = units.iter().map(|u| u.1).reduce(|a, b| a.union(b)) else { return false };
        let rects: Vec<Rect> = units.iter().map(|u| u.1).collect();
        let (down, gap, order) = guess_stack(&rects);
        // Isi kotak yang ikut terbungkus tetap punya kotaknya sendiri.
        let page = self.page_ref();
        let members = |ids: &[Id]| -> Vec<Id> {
            let own = |i: &&Id| {
                page.stack_of(**i).is_none_or(|s| !ids.contains(&s)) && page.get(**i).is_some_and(stackable)
            };
            ids.iter().filter(own).copied().collect()
        };
        let items: Vec<Id> = order.iter().flat_map(|i| members(&units[*i].0)).collect();
        let Some(first) = items.first().and_then(|i| self.get(*i)).cloned() else { return false };

        // Saudara-saudaranya di kotak luar digantikan oleh kotak baru ini.
        let outer = page.stack_of(first.id).filter(|o| Some(*o) != host);
        let place = outer.and_then(|o| {
            let s = page.get(o)?.stack.as_ref()?;
            items
                .iter()
                .all(|i| s.items.contains(i))
                .then(|| s.items.iter().position(|i| items.contains(i)))?
        });
        self.page_mut().take_out(&items);
        let id = host.unwrap_or_else(|| {
            let id = self.add_shape(ShapeKind::Rounded, all.expand(PAD));
            let style = Style { fill: None, stroke: first.style.stroke, ..first.style.clone() };
            let e = self.get_mut(id).unwrap();
            e.style = Style { text: None, dash: Dash::Solid, opacity: 1.0, ..style };
            id
        });
        let e = self.get_mut(id).unwrap();
        let min = stack_corner(e, PAD, all);
        if let Kind::Shape { rect, .. } = &mut e.kind {
            *rect = Rect::from_min_size(min, rect.size());
        }
        e.stack =
            Some(Stack { down, gap, pad: PAD, align: StackAlign::Center, fixed: (false, false), items });
        if host.is_none()
            && let (Some(o), Some(at)) = (outer, place)
            && let Some(s) = self.get_mut(o).and_then(|e| e.stack.as_mut())
        {
            s.items.insert(at.min(s.items.len()), id);
        }
        self.selection = vec![id];
        true
    }

    /// Kotak biasa di pilihan yang memuat semua pilihan lainnya.
    fn host(&self, units: &[(Vec<Id>, Rect)]) -> Option<Id> {
        let plain = |id: Id| {
            self.get(id).is_some_and(|e| {
                let kind = e.shape().is_some_and(|s| matches!(s.0, ShapeKind::Rect | ShapeKind::Rounded));
                kind && e.angle == 0.0 && e.group.is_none() && e.stack.is_none()
            })
        };
        let holds = |u: &&(Vec<Id>, Rect)| {
            u.0.len() == 1 && plain(u.0[0]) && units.iter().all(|o| o.0 == u.0 || u.1.contains_rect(o.1))
        };
        let host = units.iter().find(holds)?;
        (units.len() > 1 || !self.loose_inside(host.0[0]).is_empty()).then_some(host.0[0])
    }

    /// Benda di atas kotak `host` yang belum punya kotak auto layout sendiri.
    fn loose_inside(&self, host: Id) -> Vec<(Vec<Id>, Rect)> {
        let Some((_, area)) = self.get(host).and_then(Element::shape) else { return vec![] };
        let page = self.page_ref();
        let inside = |e: &&Element| {
            e.id != host && page.stack_of(e.id).is_none() && area.contains_rect(self.box_of(e))
        };
        let ids: Vec<Id> = self.elems().iter().filter(inside).map(|e| e.id).collect();
        self.units_of(&ids)
    }

    /// Pasang pengaturan baru di kotak `id`. Kalau arahnya berubah, garis di antara isinya ikut diputar.
    pub fn set_stack(&mut self, id: Id, new: Stack) {
        let Some(old) = self.get_mut(id).and_then(|e| e.stack.as_mut()) else { return };
        let turned = old.down != new.down;
        let items = new.items.clone();
        *old = new;
        if !turned {
            return;
        }
        let inside = |end: &End| end.bind.is_some_and(|b| items.contains(&b.id));
        for c in self.elems_mut().iter_mut().filter_map(Element::connector_mut) {
            if !inside(&c.a) || !inside(&c.b) {
                continue;
            }
            c.via.clear();
            for b in [&mut c.a.bind, &mut c.b.bind].into_iter().flatten() {
                b.side = b.side.map(Side::turned);
            }
        }
    }

    /// Lepas auto layout-nya; kotak dan isinya tetap di tempat.
    pub fn unstack(&mut self) {
        let ids = self.selection.clone();
        self.elems_mut().iter_mut().filter(|e| ids.contains(&e.id)).for_each(|e| e.stack = None);
    }

    /// Masukkan elemen baru ke kotak auto layout yang ada di bawah tengahnya.
    pub fn drop_into_stack(&mut self, id: Id) {
        let Some(r) = self.get(id).map(|e| self.box_of(e)) else { return };
        let Some(host) = self.page_ref().stack_at(r.center(), &[id]) else { return };
        let bigger = self.get(host).and_then(Element::shape).is_some_and(|h| h.1.area() > r.area());
        if bigger {
            self.page_mut().put_in(host, &[id], r);
        }
    }

    /// Taruh `id` tepat di sebelah `next_to`, kalau dia ada di dalam kotak auto layout.
    pub fn join_stack(&mut self, id: Id, next_to: Id, before: bool) {
        let Some(host) = self.page_ref().stack_of(next_to) else { return };
        let Some(s) = self.get_mut(host).and_then(|e| e.stack.as_mut()) else { return };
        let at = s.items.iter().position(|i| *i == next_to).unwrap_or(0);
        s.items.insert(if before { at } else { at + 1 }, id);
    }

    /// Tombol panah di dalam kotak menukar urutan. Return false kalau pilihannya nggak di dalam kotak.
    pub fn step_in_stack(&mut self, x: f32, y: f32) -> bool {
        let page = self.page_ref();
        let Some(host) = self.selection.first().and_then(|i| page.stack_of(*i)) else { return false };
        let sel = self.selection.clone();
        let Some(s) = page.get(host).and_then(|e| e.stack.clone()) else { return false };
        if !sel.iter().all(|i| s.items.contains(i)) {
            return false;
        }
        let by = if s.down { y } else { x };
        let key = |i: &Id| page.get(*i).and_then(|e| e.group).unwrap_or(*i);
        let mut units: Vec<Vec<Id>> = vec![];
        for i in &s.items {
            match units.iter_mut().find(|u| key(&u[0]) == key(i)) {
                Some(u) => u.push(*i),
                None => units.push(vec![*i]),
            }
        }
        let on = |u: &Vec<Id>| sel.contains(&u[0]);
        if by > 0.0 {
            for i in (1..units.len()).rev() {
                if on(&units[i - 1]) && !on(&units[i]) {
                    units.swap(i - 1, i);
                }
            }
        } else if by < 0.0 {
            for i in 1..units.len() {
                if on(&units[i]) && !on(&units[i - 1]) {
                    units.swap(i - 1, i);
                }
            }
        }
        if let Some(s) = self.get_mut(host).and_then(|e| e.stack.as_mut()) {
            s.items = units.concat();
        }
        true
    }

    /// Pilihan tanpa yang kotak atau swimlane-nya juga terpilih, urut baca.
    pub fn outermost(&self, ids: &[Id]) -> Vec<Id> {
        let page = self.page_ref();
        let pools: Vec<Id> = ids.iter().flat_map(|i| page.pool_contents(*i)).map(|c| c.0).collect();
        let mut out: Vec<(Pos2, Id)> = ids
            .iter()
            .filter_map(|i| page.get(*i))
            .filter(|e| stackable(e) && !pools.contains(&e.id))
            .filter(|e| page.stack_of(e.id).is_none_or(|s| !ids.contains(&s)))
            .map(|e| (self.box_of(e).min, e.id))
            .collect();
        let far = |p: Pos2| vec2(p.x, p.y).dot(vec2(1.0, 1.0));
        out.sort_by(|a, b| far(a.0).total_cmp(&far(b.0)));
        out.into_iter().map(|x| x.1).collect()
    }
}
