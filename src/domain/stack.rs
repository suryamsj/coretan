//! Auto layout: kotak yang isinya selalu berjajar rapi, ala Figma.
use super::document::Page;
use super::element::{Element, Id, Kind};
use super::shape::ShapeKind;
use egui::{Pos2, Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Perataan isi di sumbu yang melintang dari arah susunannya.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum StackAlign {
    Start,
    Center,
    End,
    /// Semua isi dibikin sama lebar (atau sama tinggi).
    Stretch,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Stack {
    /// Ke bawah, atau ke kanan.
    pub down: bool,
    pub gap: f32,
    pub pad: f32,
    pub align: StackAlign,
    /// Lebar dan tinggi yang diatur sendiri; selain itu kotaknya ngepas isinya.
    #[serde(default)]
    pub fixed: (bool, bool),
    /// Isinya, berurutan. Anggota satu grup dihitung satu.
    pub items: Vec<Id>,
}

/// Ukuran terkecil isi yang ikut melar, supaya masih bisa diklik.
const LEAST: f32 = 20.0;

/// Perkiraan lebar tulisan; layar yang sebenarnya nggak dikenal di sini.
fn text_width(e: &Element) -> f32 {
    let longest = e.text.lines().map(|l| l.chars().count()).max().unwrap_or(0);
    longest as f32 * e.style.font_size * 0.6
}

/// Tinggi baris judul kotak `e` selebar `width`; nol kalau nggak ada judulnya.
fn title_height(e: &Element, pad: f32, width: f32) -> f32 {
    if e.text.trim().is_empty() {
        return 0.0;
    }
    let room = (width - pad * 2.0).max(1.0);
    let line = |l: &str| (l.chars().count() as f32 * e.style.font_size * 0.6 / room).ceil().max(1.0);
    let lines: f32 = e.text.lines().map(line).sum();
    lines * e.style.font_size * 1.3 + 8.0
}

/// Kotak yang ditempati elemen, termasuk tulisan di bawah ikon.
fn footprint(e: &Element) -> Option<Rect> {
    let r = match &e.kind {
        Kind::Shape { shape, .. } => {
            let mut r = e.geo()?.aabb();
            if shape.label_below() && !e.text.is_empty() {
                let w = text_width(e).min(180.0).max(r.width());
                r = r.expand2(vec2((w - r.width()) / 2.0, 0.0));
                r.max.y += 4.0 + e.style.font_size * 1.4;
            }
            r
        }
        Kind::Draw { pts } => Rect::from_points(pts),
        Kind::Connector(c) => Rect::from_points(&[&[c.a.pos, c.b.pos][..], &c.via[..]].concat()),
    };
    r.is_finite().then_some(r)
}

/// Bisa ditarik supaya sama lebar tanpa jadi aneh.
fn stretches(e: &Element) -> bool {
    e.angle == 0.0
        && e.shape().is_some_and(|(k, _)| {
            !k.label_below() && !matches!(k, ShapeKind::Text | ShapeKind::Image | ShapeKind::Lifeline)
        })
}

/// Bisa jadi isi. Konektor yang menempel mengikuti shape-nya sendiri, dan swimlane punya isinya sendiri.
pub fn stackable(e: &Element) -> bool {
    !e.is_pool() && e.connector().is_none_or(|c| c.a.bind.is_none() && c.b.bind.is_none())
}

fn axis(down: bool, v: Vec2) -> (f32, f32) {
    if down { (v.y, v.x) } else { (v.x, v.y) }
}

fn from_axis(down: bool, main: f32, cross: f32) -> Vec2 {
    if down { vec2(cross, main) } else { vec2(main, cross) }
}

impl Element {
    /// Tempat judul kotak auto layout: di atas, rata kiri.
    pub fn title_area(&self) -> Option<Rect> {
        let (stack, (_, r)) = (self.stack.as_ref()?, self.shape()?);
        let line = self.style.font_size * 1.3;
        let h = title_height(self, stack.pad, r.width()).max(line);
        let pad = stack.pad.max(8.0);
        // Lebar tulisan di sini cuma perkiraan. Font yang sedikit lebih lebar memakai ruang kosong di
        // kanannya dulu, jangan langsung memotong kata.
        let w = (r.width() - pad - pad.min(8.0)).max(20.0);
        Some(Rect::from_min_size(r.min + vec2(pad, stack.pad.max(4.0)), vec2(w, h)))
    }
}

/// Satu benda di dalam susunan: sebuah elemen, atau segrup.
struct Unit {
    ids: Vec<Id>,
    rect: Rect,
    stretch: bool,
}

struct Settler<'a> {
    elems: &'a mut Vec<Element>,
    at: HashMap<Id, usize>,
    sizes: HashMap<Id, Vec2>,
    /// Yang lagi diseret: tempatnya disediakan, tapi bendanya dibiarkan di kursor.
    held: &'a [Id],
}

impl Settler<'_> {
    fn get(&self, id: Id) -> &Element {
        &self.elems[self.at[&id]]
    }

    fn units(&self, stack: &Stack) -> Vec<Unit> {
        let mut out: Vec<(Id, Unit)> = vec![];
        for id in &stack.items {
            let e = self.get(*id);
            let Some(mut rect) = footprint(e) else { continue };
            if let Some(size) = self.sizes.get(id) {
                rect = Rect::from_min_size(rect.min, *size);
            }
            let key = e.group.unwrap_or(*id);
            match out.iter_mut().find(|u| u.0 == key) {
                Some((_, u)) => {
                    u.ids.push(*id);
                    u.rect = u.rect.union(rect);
                    u.stretch = false;
                }
                None => out.push((key, Unit { ids: vec![*id], rect, stretch: stretches(e) })),
            }
        }
        out.into_iter().map(|u| u.1).collect()
    }

    /// Ukuran kotak, dihitung dari isinya dulu.
    fn measure(&mut self, id: Id) -> Vec2 {
        let e = self.get(id);
        let (stack, now) = (e.stack.clone().unwrap(), e.shape().unwrap().1.size());
        for i in &stack.items {
            if self.get(*i).stack.is_some() {
                self.measure(*i);
            }
        }
        let units = self.units(&stack);
        let size = if units.is_empty() {
            now.max(vec2(60.0, 40.0))
        } else {
            let cross_fixed = if stack.down { stack.fixed.0 } else { stack.fixed.1 };
            let (mut main, mut cross) = (stack.gap * (units.len() - 1) as f32, 0f32);
            for u in &units {
                let (m, c) = axis(stack.down, u.rect.size());
                main += m;
                let melts = u.stretch && stack.align == StackAlign::Stretch && cross_fixed;
                cross = cross.max(if melts { LEAST } else { c });
            }
            let e = self.get(id);
            let mut need = from_axis(stack.down, main, cross) + Vec2::splat(stack.pad * 2.0);
            if !stack.fixed.0 && !e.text.trim().is_empty() {
                need.x = need.x.max(text_width(e) + stack.pad * 2.0);
            }
            let x = if stack.fixed.0 { now.x.max(need.x) } else { need.x };
            need.y += title_height(e, stack.pad, x);
            vec2(x, if stack.fixed.1 { now.y.max(need.y) } else { need.y })
        };
        self.sizes.insert(id, size);
        size
    }

    fn place(&mut self, id: Id, rect: Rect) {
        let i = self.at[&id];
        set_rect(&mut self.elems[i], rect);
        self.elems[i].angle = 0.0;
        let stack = self.elems[i].stack.clone().unwrap();
        let inner = inner_area(&self.elems[i]);
        let (_, room) = axis(stack.down, inner.size());
        let mut cursor = 0.0;
        for u in self.units(&stack) {
            let (main, cross) = axis(stack.down, u.rect.size());
            let (off, cross) = match stack.align {
                StackAlign::Stretch if u.stretch => (0.0, room),
                StackAlign::Start | StackAlign::Stretch => (0.0, cross),
                StackAlign::Center => ((room - cross) / 2.0, cross),
                StackAlign::End => (room - cross, cross),
            };
            let min = inner.min + from_axis(stack.down, cursor, off);
            cursor += main + stack.gap;
            let held = u.ids.iter().any(|i| self.held.contains(i));
            let by = if held { Vec2::ZERO } else { min - u.rect.min };
            for id in &u.ids {
                let size = self.sizes.get(id).copied();
                let i = self.at[id];
                let e = &mut self.elems[i];
                let mut r = e.shape().map_or(Rect::NOTHING, |s| s.1).translate(by);
                if let Some(size) = size {
                    r = Rect::from_min_size(r.min, size);
                }
                if u.stretch && !held {
                    r = Rect::from_min_size(min, from_axis(stack.down, main, cross));
                }
                if size.is_some() {
                    self.place(*id, r);
                } else if e.shape().is_some() {
                    set_rect(e, r);
                } else if by.length() > 0.01 {
                    e.map_points(|p| p + by);
                }
            }
        }
    }
}

fn set_rect(e: &mut Element, to: Rect) {
    if let Kind::Shape { rect, .. } = &mut e.kind {
        // Pembulatan kecil dibiarkan, supaya dokumen yang sudah rapi nggak dianggap berubah.
        if (rect.min - to.min).length() > 0.01 || (rect.max - to.max).length() > 0.01 {
            *rect = to;
        }
    }
}

/// Daerah isi, tanpa jarak tepi dan judulnya.
fn inner_area(e: &Element) -> Rect {
    let (Some(stack), Some((_, r))) = (&e.stack, e.shape()) else { return Rect::NOTHING };
    let mut inner = r.shrink(stack.pad);
    inner.min.y += title_height(e, stack.pad, r.width());
    inner
}

impl Page {
    /// Kotak auto layout yang berisi `id`.
    pub fn stack_of(&self, id: Id) -> Option<Id> {
        let holds = |e: &&Element| e.stack.as_ref().is_some_and(|s| s.items.contains(&id));
        self.elements.iter().find(holds).map(|e| e.id)
    }

    /// `ids` beserta semua yang ada di dalamnya, sampai yang paling dalam.
    pub fn with_contents(&self, ids: &[Id]) -> Vec<Id> {
        let mut out = ids.to_vec();
        let mut seen: HashSet<Id> = ids.iter().copied().collect();
        let mut i = 0;
        while i < out.len() {
            if let Some(s) = self.get(out[i]).and_then(|e| e.stack.as_ref()) {
                out.extend(s.items.iter().filter(|id| seen.insert(**id)));
            }
            out.extend(self.pool_contents(out[i]).into_iter().map(|c| c.0).filter(|id| seen.insert(*id)));
            i += 1;
        }
        out
    }

    /// Rapikan semua kotak auto layout. Kalau sudah rapi, nggak ada yang berubah.
    pub fn settle(&mut self, held: &[Id]) {
        if self.elements.iter().all(|e| e.stack.is_none()) {
            return;
        }
        let order = self.clean_stacks();
        let before: HashMap<Id, Pos2> =
            self.elements.iter().filter_map(|e| Some((e.id, e.shape()?.1.min))).collect();
        let owned: HashSet<Id> = self.stacks().flat_map(|(_, s)| s.items.clone()).collect();
        let at = self.elements.iter().enumerate().map(|(i, e)| (e.id, i)).collect();
        let mut s = Settler { elems: &mut self.elements, at, sizes: HashMap::new(), held };
        for id in order.iter().filter(|id| !owned.contains(id)) {
            let size = s.measure(*id);
            let min = s.get(*id).shape().unwrap().1.min;
            s.place(*id, Rect::from_min_size(min, size));
        }
        self.carry_bends(&before);
        self.lift_items(&order);
    }

    fn stacks(&self) -> impl Iterator<Item = (Id, &Stack)> {
        self.elements.iter().filter_map(|e| Some((e.id, e.stack.as_ref()?)))
    }

    /// Buang isi yang sudah hilang, dobel, atau melingkar. Hasilnya semua kotak, yang dalam duluan.
    fn clean_stacks(&mut self) -> Vec<Id> {
        let known: HashSet<Id> = self.elements.iter().filter(|e| stackable(e)).map(|e| e.id).collect();
        let mut taken = HashSet::new();
        for e in &mut self.elements {
            if e.shape().is_none() {
                e.stack = None;
            }
            let id = e.id;
            if let Some(s) = &mut e.stack {
                s.items.retain(|i| *i != id && known.contains(i) && taken.insert(*i));
            }
        }
        let mut order: Vec<Id> = vec![];
        let roots: Vec<Id> = self.stacks().map(|s| s.0).filter(|id| !taken.contains(id)).collect();
        for id in roots {
            let inside = self.with_contents(&[id]);
            order.extend(inside.into_iter().filter(|i| self.get(*i).is_some_and(|e| e.stack.is_some())));
        }
        // Yang nggak terjangkau dari luar berarti saling memuat; cuma mungkin dari file rusak.
        for e in self.elements.iter_mut().filter(|e| e.stack.is_some() && !order.contains(&e.id)) {
            e.stack = None;
        }
        order.reverse();
        order
    }

    /// Titik belok ikut kalau kedua ujung konektornya bergeser sama jauh.
    fn carry_bends(&mut self, before: &HashMap<Id, Pos2>) {
        let moved: HashMap<Id, Vec2> = self
            .elements
            .iter()
            .filter_map(|e| Some((e.id, e.shape()?.1.min - *before.get(&e.id)?)))
            .collect();
        for c in self.elements.iter_mut().filter_map(Element::connector_mut).filter(|c| !c.via.is_empty()) {
            let by = |end: &super::End| moved.get(&end.bind?.id).copied();
            if let (Some(a), Some(b)) = (by(&c.a), by(&c.b))
                && a.length() > 0.01
                && (a - b).length() < 0.01
            {
                c.via.iter_mut().for_each(|p| *p += a);
            }
        }
    }

    /// Kotaknya selalu di belakang isinya.
    fn lift_items(&mut self, order: &[Id]) {
        for id in order {
            let Some(i) = self.elements.iter().position(|e| e.id == *id) else { continue };
            let items = &self.elements[i].stack.as_ref().unwrap().items;
            let lowest = self.elements[..i].iter().position(|e| items.contains(&e.id));
            if let Some(lowest) = lowest {
                self.elements[lowest..=i].rotate_right(1);
            }
        }
    }

    /// Kotak terdalam di titik `p`, selain `skip`.
    pub fn stack_at(&self, p: Pos2, skip: &[Id]) -> Option<Id> {
        self.elements
            .iter()
            .filter(|e| e.stack.is_some() && !skip.contains(&e.id))
            .filter_map(|e| Some((e.id, e.shape()?.1)))
            .filter(|(_, r)| r.contains(p))
            .min_by(|a, b| a.1.area().total_cmp(&b.1.area()))
            .map(|x| x.0)
    }

    pub fn take_out(&mut self, ids: &[Id]) {
        for s in self.elements.iter_mut().filter_map(|e| e.stack.as_mut()) {
            s.items.retain(|i| !ids.contains(i));
        }
    }

    /// Masukkan `ids` ke kotak `id`, di urutan yang paling dekat dengan `rect`.
    pub fn put_in(&mut self, id: Id, ids: &[Id], rect: Rect) {
        self.take_out(ids);
        let Some(host) = self.get(id) else { return };
        let Some(stack) = &host.stack else { return };
        let start = axis(stack.down, inner_area(host).min.to_vec2()).0;
        let middle = axis(stack.down, rect.center().to_vec2()).0;
        let size = axis(stack.down, rect.size()).0;
        // Tiap urutan dicoba: di mana tengahnya bakal jatuh kalau disisipkan di situ.
        let (mut best, mut cursor) = ((f32::INFINITY, 0), start);
        let mut seen: Vec<Id> = vec![];
        for (i, item) in stack.items.iter().map(Some).chain([None]).enumerate() {
            let e = item.and_then(|i| self.get(*i));
            let group = e.and_then(|e| e.group);
            if group.is_some_and(|g| seen.contains(&g)) {
                continue;
            }
            seen.extend(group);
            let off = (cursor + size / 2.0 - middle).abs();
            if off < best.0 {
                best = (off, i);
            }
            let same = |o: &&Element| group.is_some() && o.group == group && stack.items.contains(&o.id);
            let unit = self.elements.iter().filter(same).chain(e).filter_map(footprint);
            if let Some(r) = unit.reduce(|a, b| a.union(b)) {
                cursor += axis(stack.down, r.size()).0 + stack.gap;
            }
        }
        if let Some(s) = self.get_mut(id).and_then(|e| e.stack.as_mut()) {
            s.items.splice(best.1..best.1, ids.iter().copied());
        }
    }
}

/// Arah, jarak, dan urutan yang paling mirip dengan susunan `rects` sekarang.
pub fn guess_stack(rects: &[Rect]) -> (bool, f32, Vec<usize>) {
    let spread = |f: fn(&Rect) -> f32| {
        let (lo, hi) = rects.iter().map(f).fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v)));
        hi - lo
    };
    let down = spread(|r| r.center().y) > spread(|r| r.center().x);
    let main = |p: Pos2| axis(down, p.to_vec2()).0;
    let mut order: Vec<usize> = (0..rects.len()).collect();
    order.sort_by(|a, b| main(rects[*a].center()).total_cmp(&main(rects[*b].center())));
    let mut gaps: Vec<f32> = order
        .windows(2)
        .map(|w| main(rects[w[1]].min) - main(rects[w[0]].max))
        .filter(|g| *g > 0.0)
        .collect();
    gaps.sort_by(f32::total_cmp);
    let gap = gaps.get(gaps.len() / 2).map_or(16.0, |g| g.round().clamp(8.0, 80.0));
    (down, gap, order)
}

/// Sudut kiri atas kotak supaya isinya yang di `content` nggak bergeser.
pub fn stack_corner(e: &Element, pad: f32, content: Rect) -> Pos2 {
    pos2(content.min.x - pad, content.min.y - pad - title_height(e, pad, content.width() + pad * 2.0))
}
