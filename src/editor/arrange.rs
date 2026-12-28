//! Urutan, grup, perataan, dan gaya sehalaman.
use super::Editor;
use crate::domain::*;
use egui::{Rect, Vec2, vec2};

/// Perubahan yang diterapkan ke tiap elemen terpilih.
pub type Edit<T> = Box<dyn Fn(&mut T)>;

impl Editor {
    pub fn group(&mut self, on: bool) {
        let g = on.then(|| self.new_id());
        let ids = self.selection.clone();
        for e in self.elems_mut().iter_mut().filter(|e| ids.contains(&e.id)) {
            e.group = g;
        }
    }

    pub fn set_locked(&mut self, on: bool) {
        let ids = self.page_ref().with_contents(&self.selection);
        self.elems_mut().iter_mut().filter(|e| ids.contains(&e.id)).for_each(|e| e.locked = on);
    }

    pub fn unlock_all(&mut self) {
        self.elems_mut().iter_mut().for_each(|e| e.locked = false);
    }

    pub fn set_link(&mut self, link: Option<Goto>) {
        let sel = self.selection.clone();
        self.elems_mut().iter_mut().filter(|e| sel.contains(&e.id)).for_each(|e| e.link = link.clone());
    }

    /// Urutan muncul di presentasi bertahap untuk yang terpilih.
    pub fn set_step(&mut self, step: Option<u32>) {
        let sel = self.selection.clone();
        self.elems_mut().iter_mut().filter(|e| sel.contains(&e.id)).for_each(|e| e.step = step);
    }

    /// `to`: -2 paling belakang, -1 mundur, 1 maju, 2 paling depan.
    pub fn reorder(&mut self, to: i32) {
        // Swimlane pindah bareng isinya.
        let pools: Vec<Id> = self.selected().filter(|e| e.is_pool()).map(|e| e.id).collect();
        let mut sel = self.selection.clone();
        sel.extend(self.page_ref().with_contents(&pools));
        let is = |e: &Element| sel.contains(&e.id);
        self.page_mut().keeping_pools(|v| match to {
            2 => v.sort_by_key(|e| is(e)),
            -2 => v.sort_by_key(|e| !is(e)),
            1 => (0..v.len().saturating_sub(1)).rev().for_each(|i| {
                if is(&v[i]) && !is(&v[i + 1]) {
                    v.swap(i, i + 1)
                }
            }),
            _ => (1..v.len()).for_each(|i| {
                if is(&v[i]) && !is(&v[i - 1]) {
                    v.swap(i, i - 1)
                }
            }),
        });
    }

    /// Unit yang diatur bareng: satu grup, atau satu elemen lepas (konektor nempel dilewati).
    pub fn units(&self) -> Vec<(Vec<Id>, Rect)> {
        self.units_of(&self.selection)
    }

    /// Isi kotak auto layout dan swimlane ikut kotaknya.
    pub fn units_of(&self, ids: &[Id]) -> Vec<(Vec<Id>, Rect)> {
        let page = self.page_ref();
        let held: Vec<Id> = ids.iter().flat_map(|i| page.pool_contents(*i)).map(|c| c.0).collect();
        let mut out: Vec<(Option<Id>, Vec<Id>, Rect)> = vec![];
        for e in self.elems().iter().filter(|e| ids.contains(&e.id) && !e.locked) {
            if held.contains(&e.id) || page.stack_of(e.id).is_some_and(|s| ids.contains(&s)) {
                continue;
            }
            if e.connector().is_some_and(|c| c.a.bind.is_some() || c.b.bind.is_some()) {
                continue;
            }
            let b = self.box_of(e);
            match out.iter_mut().find(|u| u.0.is_some() && u.0 == e.group) {
                Some(u) => {
                    u.1.push(e.id);
                    u.2 = u.2.union(b);
                }
                None => out.push((e.group, vec![e.id], b)),
            }
        }
        out.into_iter().map(|u| (page.with_contents(&u.1), u.2)).collect()
    }

    pub fn shift(&mut self, ids: &[Id], d: Vec2) {
        for e in self.elems_mut().iter_mut().filter(|e| ids.contains(&e.id)) {
            e.map_points(|p| p + d);
        }
    }

    /// `at` -1/0/1 = kiri/tengah/kanan (atau atas/tengah/bawah kalau vertikal).
    pub fn align(&mut self, vertical: bool, at: i32) {
        let units = self.units();
        let Some(all) = units.iter().map(|u| u.1).reduce(|a, b| a.union(b)) else { return };
        let edge = |r: Rect| {
            let (lo, hi) = if vertical { (r.min.y, r.max.y) } else { (r.min.x, r.max.x) };
            lo + (hi - lo) * (at + 1) as f32 / 2.0
        };
        for (ids, r) in units {
            let d = edge(all) - edge(r);
            self.shift(&ids, if vertical { vec2(0.0, d) } else { vec2(d, 0.0) });
        }
    }

    pub fn distribute(&mut self, vertical: bool) {
        let span = |r: &Rect| if vertical { (r.min.y, r.max.y) } else { (r.min.x, r.max.x) };
        let mut units = self.units();
        if units.len() < 3 {
            return;
        }
        units.sort_by(|a, b| span(&a.1).0.total_cmp(&span(&b.1).0));
        let start = span(&units[0].1).0;
        let end = units.iter().map(|u| span(&u.1).1).fold(f32::MIN, f32::max);
        let used: f32 = units.iter().map(|u| span(&u.1).1 - span(&u.1).0).sum();
        let gap = (end - start - used) / (units.len() - 1) as f32;
        let mut at = start;
        for (ids, r) in units {
            let (lo, hi) = span(&r);
            let d = at - lo;
            self.shift(&ids, if vertical { vec2(0.0, d) } else { vec2(d, 0.0) });
            at += hi - lo + gap;
        }
    }

    /// Apakah semua elemen di halaman ini rapi (0) atau coretan (selain 0).
    pub fn page_looks(&self, level: u8) -> bool {
        match self.elems() {
            [] => self.style.sketch == level,
            all => all.iter().all(|e| (e.style.sketch == 0) == (level == 0)),
        }
    }

    /// Terapkan perubahan ke pilihan, dan jadikan gayanya bawaan untuk gambar berikutnya.
    pub fn edit_selection(&mut self, styles: &[Edit<Style>], connectors: &[Edit<Connector>]) {
        styles.iter().for_each(|f| f(&mut self.style));
        let ids = self.selection.clone();
        for e in self.elems_mut().iter_mut().filter(|e| ids.contains(&e.id)) {
            styles.iter().for_each(|f| f(&mut e.style));
            if let Some(c) = e.connector_mut() {
                connectors.iter().for_each(|f| f(c));
            }
        }
    }

    /// Pasang relasi baku ke semua konektor terpilih.
    pub fn set_relation(&mut self, r: &Relation) {
        let ids = self.selection.clone();
        for e in self.elems_mut().iter_mut().filter(|e| ids.contains(&e.id)) {
            let mut dash = e.style.dash;
            if let Some(c) = e.connector_mut() {
                r.apply(c, &mut dash);
                e.style.dash = dash;
            }
        }
    }

    pub fn set_sketch_all(&mut self, level: u8) {
        self.style.sketch = level;
        let font = if level == 0 { Font::Sans } else { Font::Hand };
        self.style.font = font;
        for e in self.elems_mut() {
            e.style.sketch = level;
            if e.style.font != Font::Mono {
                e.style.font = font;
            }
        }
    }
}
