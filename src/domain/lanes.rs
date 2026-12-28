//! Swimlane: kotak yang dibagi jadi lajur. Isinya ikut ke mana pun kotak dan lajurnya pindah.
//!
//! Isi lajur nggak dicatat, tapi dibaca dari letaknya: yang tengahnya ada di dalam lajur berarti
//! isi lajur itu. Jadi benda bebas keluar masuk tanpa ada catatan yang bisa basi.
use super::document::Page;
use super::element::{Element, Id, Kind};
use super::shape::ShapeKind;
use super::table::title_height;
use egui::{Pos2, Rect, Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Lane {
    pub name: String,
    /// Tebalnya: tinggi kalau lajurnya mendatar, lebar kalau tegak. Nol = dibagi rata.
    pub size: f32,
}

impl Lane {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), size: 0.0 }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Lanes {
    /// Lajur mendatar yang bertumpuk ke bawah, atau lajur tegak yang berjajar ke kanan.
    pub down: bool,
    pub list: Vec<Lane>,
}

pub const LANE_MIN: f32 = 40.0;
/// Tebal lajur baru kalau belum ada contohnya.
const LANE: f32 = 120.0;
/// Shape umumnya lebih lebar daripada tinggi, jadi jaraknya disesuaikan saat arahnya diputar.
const TURN: f32 = 1.4;

fn split(down: bool, v: Vec2) -> (f32, f32) {
    if down { (v.y, v.x) } else { (v.x, v.y) }
}

/// `across` = menyeberangi lajur, `along` = searah lajur.
fn join(down: bool, across: f32, along: f32) -> Vec2 {
    if down { vec2(along, across) } else { vec2(across, along) }
}

impl Element {
    pub fn is_pool(&self) -> bool {
        matches!(self.shape(), Some((ShapeKind::Pool, _)))
    }

    fn pool(&self) -> Option<(&Lanes, Rect, f32)> {
        let r = self.shape().filter(|_| self.is_pool())?.1;
        Some((self.lanes.as_ref()?, r, title_height(&self.style)))
    }

    /// Lajur judul kotaknya, kalau ada judulnya.
    pub fn pool_title(&self) -> Option<Rect> {
        let (lanes, r, strip) = self.pool().filter(|_| !self.text.trim().is_empty())?;
        let (across, _) = split(lanes.down, r.size());
        Some(Rect::from_min_size(r.min, join(lanes.down, across, strip)))
    }

    pub fn lane_rect(&self, i: usize) -> Option<Rect> {
        let (lanes, r, strip) = self.pool()?;
        let lane = lanes.list.get(i)?;
        let title = if self.pool_title().is_some() { strip } else { 0.0 };
        let before: f32 = lanes.list[..i].iter().map(|l| l.size).sum();
        let along = split(lanes.down, r.size()).1 - title;
        let min = r.min + join(lanes.down, before, title);
        Some(Rect::from_min_size(min, join(lanes.down, lane.size, along)))
    }

    /// Bagian nama sebuah lajur.
    pub fn lane_head(&self, i: usize) -> Option<Rect> {
        let (lanes, _, strip) = self.pool()?;
        let r = self.lane_rect(i)?;
        Some(Rect::from_min_size(r.min, join(lanes.down, lanes.list[i].size, strip)))
    }

    pub fn lane_count(&self) -> usize {
        self.pool().map_or(0, |p| p.0.list.len())
    }

    /// Semua garis di dalam kotaknya: pemisah judul, pemisah nama, dan batas antar lajur.
    pub fn lane_lines(&self) -> Vec<[Pos2; 2]> {
        let Some((lanes, ..)) = self.pool() else { return vec![] };
        let far = |r: Rect| {
            if lanes.down { [r.right_top(), r.right_bottom()] } else { [r.left_bottom(), r.right_bottom()] }
        };
        let mut out: Vec<[Pos2; 2]> = self.pool_title().map(far).into_iter().collect();
        for i in 0..self.lane_count() {
            out.extend(self.lane_head(i).map(far));
            if i > 0 {
                out.extend(self.lane_rect(i).map(|r| {
                    if lanes.down { [r.left_top(), r.right_top()] } else { [r.left_top(), r.left_bottom()] }
                }));
            }
        }
        out
    }

    /// Lajur di titik `p`, dan apakah kena bagian namanya.
    pub fn lane_at(&self, p: Pos2) -> Option<(usize, bool)> {
        let i = (0..self.lane_count()).find(|i| self.lane_rect(*i).is_some_and(|r| r.contains(p)))?;
        Some((i, self.lane_head(i)?.contains(p)))
    }

    /// Batas antar lajur yang paling dekat dengan `p`: nomor lajur di sebelum batas itu.
    pub fn lane_border(&self, p: Pos2, within: f32) -> Option<usize> {
        let down = self.pool()?.0.down;
        let off = |i: &usize| {
            let r = self.lane_rect(*i).filter(|r| r.expand(within).contains(p))?;
            Some(if down { (r.max.y - p.y).abs() } else { (r.max.x - p.x).abs() })
        };
        (0..self.lane_count().saturating_sub(1)).find(|i| off(i).is_some_and(|d| d < within))
    }

    /// Bagian yang bisa dipegang: judul, nama lajur, dan garis tepinya. Dalamnya tembus,
    /// supaya isinya gampang dipilih.
    pub fn pool_grip(&self, p: Pos2, tol: f32) -> bool {
        let Some((_, r, _)) = self.pool() else { return false };
        r.expand(tol).contains(p)
            && (!r.shrink(tol).contains(p)
                || self.pool_title().is_some_and(|t| t.contains(p))
                || self.lane_at(p).is_some_and(|l| l.1))
    }
}

/// Tengah sebuah benda, untuk menentukan dia isi lajur yang mana.
fn middle(e: &Element) -> Option<Pos2> {
    let r = match &e.kind {
        Kind::Shape { .. } => e.geo()?.aabb(),
        Kind::Draw { pts } => Rect::from_points(pts),
        // Garis yang menempel mengikuti shape-nya, jadi yang dilihat ujung lepasnya saja.
        Kind::Connector(c) => {
            let free: Vec<Pos2> = [c.a, c.b].iter().filter(|e| e.bind.is_none()).map(|e| e.pos).collect();
            Rect::from_points(&free)
        }
    };
    r.is_finite().then(|| r.center())
}

impl Page {
    /// Swimlane pemilik elemen ke-`i`: yang teratas di antara yang ada di bawahnya. Jadi dua swimlane
    /// yang bertumpuk nggak rebutan isi.
    fn pool_of(&self, i: usize) -> Option<Id> {
        let e = &self.elements[i];
        // Yang menempel mengikuti shape-nya, bukan letaknya sendiri.
        if e.connector().is_some_and(|c| c.a.bind.is_some() || c.b.bind.is_some()) {
            return None;
        }
        let (p, size) = (middle(e)?, e.shape().map_or(0.0, |s| s.1.area()));
        let holds =
            |o: &&Element| o.is_pool() && o.shape().is_some_and(|(_, r)| r.contains(p) && r.area() > size);
        self.elements[..i].iter().rev().find(holds).map(|o| o.id)
    }

    /// Swimlane terdalam tiap isi, dan nomor lajurnya.
    pub fn innermost_lanes(&self) -> HashMap<Id, (Id, usize)> {
        let owned = self.elements.iter().enumerate().filter_map(|(i, e)| {
            let pool = self.pool_of(i)?;
            let lane = self.get(pool)?.lane_at(middle(e)?).map_or(0, |l| l.0);
            Some((e.id, (pool, lane)))
        });
        owned.collect()
    }

    /// Semua yang ada di dalam kotak swimlane `id`, beserta nomor lajurnya. Isi swimlane di dalamnya
    /// ikut terhitung.
    pub fn pool_contents(&self, id: Id) -> Vec<(Id, usize)> {
        let Some(pool) = self.get(id).filter(|e| e.is_pool()) else { return vec![] };
        let area = pool.shape().unwrap().1;
        let lane = |p: Pos2| pool.lane_at(p).map_or(0, |l| l.0);
        let mut out: HashMap<Id, usize> = HashMap::new();
        // Pemiliknya selalu di bawahnya, jadi sudah lewat duluan.
        for (i, e) in self.elements.iter().enumerate() {
            match self.pool_of(i) {
                Some(owner) if owner == id => {
                    out.insert(e.id, middle(e).map_or(0, lane));
                }
                Some(owner) => {
                    out.get(&owner).copied().map(|l| out.insert(e.id, l));
                }
                None => {}
            }
        }
        // Isi kotak auto layout selalu selajur dengan kotaknya.
        for e in &self.elements {
            if let (Some(s), Some(lane)) = (&e.stack, out.get(&e.id).copied()) {
                out.extend(s.items.iter().map(|i| (*i, lane)));
            }
        }
        let links: Vec<(Id, usize)> = self
            .elements
            .iter()
            .filter(|e| !out.contains_key(&e.id))
            .filter_map(|e| {
                let c = e.connector()?;
                let of = |end: &super::End| match end.bind {
                    Some(b) => out.get(&b.id).copied(),
                    None => area.contains(end.pos).then(|| lane(end.pos)),
                };
                Some((e.id, of(&c.a).zip(of(&c.b))?.0))
            })
            .collect();
        out.extend(links);
        self.elements.iter().filter_map(|e| Some((e.id, *out.get(&e.id)?))).collect()
    }

    /// Jalankan `change` yang mengacak urutan depan-belakang, lalu pastikan swimlane tetap di belakang
    /// isinya, supaya nggak kehilangan mereka.
    pub fn keeping_pools(&mut self, change: impl FnOnce(&mut Vec<Element>)) {
        let pools = self.elements.iter().filter(|e| e.is_pool());
        let held: Vec<(Id, Vec<(Id, usize)>)> = pools.map(|e| (e.id, self.pool_contents(e.id))).collect();
        change(&mut self.elements);
        for (id, contents) in held.iter().rev() {
            let inside = |e: &Element| contents.iter().any(|c| c.0 == e.id);
            let at = self.elements.iter().position(|e| e.id == *id);
            let lowest = self.elements.iter().position(inside);
            if let (Some(at), Some(lowest)) = (at, lowest.filter(|l| at.is_some_and(|a| *l < a))) {
                self.elements[lowest..=at].rotate_right(1);
            }
        }
    }

    /// Jaga semua kotak swimlane tetap utuh: tegak, punya lajur, dan lajurnya pas memenuhi kotaknya.
    pub fn settle_pools(&mut self) {
        for e in &mut self.elements {
            if !e.is_pool() {
                e.lanes = None;
                continue;
            }
            let strip = title_height(&e.style) * if e.text.trim().is_empty() { 1.0 } else { 2.0 };
            let lanes = e.lanes.get_or_insert_with(|| Lanes { down: true, list: vec![] });
            if lanes.list.is_empty() {
                lanes.list.push(Lane::new(""));
            }
            let least = join(lanes.down, LANE_MIN * lanes.list.len() as f32, strip + LANE_MIN);
            let Kind::Shape { rect, .. } = &mut e.kind else { continue };
            if rect.width() + 0.01 < least.x || rect.height() + 0.01 < least.y {
                rect.max = rect.min + rect.size().max(least);
            }
            let across = split(lanes.down, rect.size()).0;
            fit(&mut lanes.list, across);
            e.angle = 0.0;
        }
    }

    /// Susun ulang lajur `id`. Tiap lajur baru menyebut nomor lajur lamanya, kalau ada; isinya ikut.
    pub fn arrange_lanes(&mut self, id: Id, new: Vec<(Option<usize>, Lane)>) {
        let contents = self.pool_contents(id);
        let Some(pool) = self.get_mut(id).filter(|e| e.is_pool()) else { return };
        let Some(lanes) = pool.lanes.clone() else { return };
        let mut shift = vec![0.0; lanes.list.len()];
        let starts = |list: &[Lane]| -> Vec<f32> {
            list.iter()
                .scan(0.0, |at, l| {
                    *at += l.size;
                    Some(*at - l.size)
                })
                .collect()
        };
        let old = starts(&lanes.list);
        let (from, list): (Vec<_>, Vec<_>) = new.into_iter().unzip();
        for (from, start) in from.iter().zip(starts(&list)) {
            if let Some(i) = from.filter(|i| *i < old.len()) {
                shift[i] = start - old[i];
            }
        }
        let total: f32 = list.iter().map(|l| l.size).sum();
        if let Kind::Shape { rect, .. } = &mut pool.kind {
            let along = split(lanes.down, rect.size()).1;
            rect.max = rect.min + join(lanes.down, total, along);
        }
        pool.lanes = Some(Lanes { list, ..lanes });
        let by: HashMap<Id, Vec2> =
            contents.iter().map(|(id, lane)| (*id, join(lanes.down, shift[*lane], 0.0))).collect();
        self.shift_each(&by);
    }

    /// Geser tiap elemen sejauh jaraknya sendiri. Belokan garis antar benda yang jaraknya beda dibuang.
    pub fn shift_each(&mut self, by: &HashMap<Id, Vec2>) {
        for e in &mut self.elements {
            let own = by.get(&e.id).copied();
            if let Some(c) = e.connector_mut() {
                let end = |e: &super::End| e.bind.map(|b| by.get(&b.id).copied().unwrap_or_default());
                let (a, b) = (end(&c.a), end(&c.b));
                let loose = own.unwrap_or_default();
                let (a, b) = (a.unwrap_or(loose), b.unwrap_or(loose));
                for (end, d) in [(&mut c.a, a), (&mut c.b, b)] {
                    if end.bind.is_none() {
                        end.pos += d;
                    }
                }
                if (a - b).length() < 0.01 {
                    c.via.iter_mut().for_each(|p| *p += a);
                } else {
                    c.via.clear();
                }
            } else if let Some(d) = own.filter(|d| d.length() > 0.01) {
                e.map_points(|p| p + d);
            }
        }
    }

    pub fn add_lane(&mut self, id: Id, name: &str) {
        let Some(lanes) = self.get(id).and_then(|e| e.lanes.clone()) else { return };
        let size = lanes.list.last().map_or(LANE, |l| l.size);
        let mut new: Vec<_> = lanes.list.into_iter().enumerate().map(|(i, l)| (Some(i), l)).collect();
        new.push((None, Lane { name: name.into(), size }));
        self.arrange_lanes(id, new);
    }

    pub fn move_lane(&mut self, id: Id, from: usize, to: usize) {
        let Some(lanes) = self.get(id).and_then(|e| e.lanes.clone()) else { return };
        if from.max(to) >= lanes.list.len() {
            return;
        }
        let mut new: Vec<_> = lanes.list.into_iter().enumerate().map(|(i, l)| (Some(i), l)).collect();
        let lane = new.remove(from);
        new.insert(to, lane);
        self.arrange_lanes(id, new);
    }

    /// Lajur setelahnya ikut bergeser, jadi nggak ada isi yang ketiban.
    pub fn size_lane(&mut self, id: Id, i: usize, size: f32) {
        let Some(lanes) = self.get(id).and_then(|e| e.lanes.clone()) else { return };
        let mut new: Vec<_> = lanes.list.into_iter().enumerate().map(|(i, l)| (Some(i), l)).collect();
        if let Some((_, l)) = new.get_mut(i) {
            l.size = size.max(LANE_MIN);
        }
        self.arrange_lanes(id, new);
    }

    /// Hapus batasnya saja: tempat dan isinya digabung ke lajur sebelahnya.
    pub fn remove_lane(&mut self, id: Id, i: usize) {
        let Some(lanes) = self.get_mut(id).and_then(|e| e.lanes.as_mut()) else { return };
        if lanes.list.len() < 2 || i >= lanes.list.len() {
            return;
        }
        let gone = lanes.list.remove(i);
        lanes.list[i.saturating_sub(1)].size += gone.size;
    }

    /// Putar arah lajurnya, beserta susunan isinya.
    pub fn turn_lanes(&mut self, id: Id) {
        let contents = self.pool_contents(id);
        let Some(pool) = self.get(id).cloned() else { return };
        let Some(lanes) = pool.lanes.clone() else { return };
        let (down, turned) = (lanes.down, !lanes.down);
        let origin = pool.lane_rect(0).unwrap().min;
        // Letak tiap benda: selisih dari tengah lajurnya, dan jaraknya di sepanjang lajur.
        let spots: Vec<(Id, usize, f32, f32, Vec2)> = contents
            .iter()
            .filter_map(|(id, lane)| {
                let e = self.get(*id)?;
                let (p, r) = (middle(e)?, pool.lane_rect(*lane)?);
                let size = e.geo().map_or(Vec2::ZERO, |g| g.aabb().size());
                Some((*id, *lane, split(down, p - r.center()).0, split(down, p - origin).1, size))
            })
            .collect();
        let k = if down { 1.0 / TURN } else { TURN };
        let mut new = lanes.clone();
        new.down = turned;
        for (_, lane, off, _, size) in &spots {
            let need = (off.abs() * 2.0) + split(turned, *size).0 + 40.0;
            let l = &mut new.list[*lane];
            l.size = l.size.max((need / 20.0).ceil() * 20.0);
        }
        let (_, along) = split(down, pool.shape().unwrap().1.size());
        let reach = spots.iter().map(|s| s.3 * k + split(turned, s.4).1 / 2.0 + 40.0).fold(0.0, f32::max);
        let along = (along * k).max(reach + title_height(&pool.style));
        let across: f32 = new.list.iter().map(|l| l.size).sum();
        let host = self.get_mut(id).unwrap();
        host.lanes = Some(new);
        if let Kind::Shape { rect, .. } = &mut host.kind {
            rect.max = rect.min + join(turned, across, along);
        }
        let host = host.clone();
        let start = host.lane_rect(0).unwrap().min;
        let mut by = HashMap::new();
        for (id, lane, off, far, _) in spots {
            let center = split(turned, host.lane_rect(lane).unwrap().center().to_vec2()).0 + off;
            let far = split(turned, start.to_vec2()).1 + far * k;
            let to = join(turned, center, far).to_pos2();
            by.extend(self.get(id).and_then(middle).map(|now| (id, to - now)));
        }
        // Isi auto layout diatur kotaknya sendiri.
        self.shift_each(&by);
        let inside = |end: &super::End| end.bind.is_some_and(|b| by.contains_key(&b.id));
        for c in self.elements.iter_mut().filter_map(Element::connector_mut) {
            if inside(&c.a) && inside(&c.b) {
                c.via.clear();
                for b in [&mut c.a.bind, &mut c.b.bind].into_iter().flatten() {
                    b.side = b.side.map(super::Side::turned);
                }
            }
        }
    }
}

/// Paskan jumlah tebal lajur ke `total`. Selisihnya ditanggung dari lajur terakhir.
fn fit(list: &mut [Lane], total: f32) {
    let sum: f32 = list.iter().map(|l| l.size).sum();
    if sum <= 0.0 || list.iter().any(|l| !l.size.is_finite()) {
        let n = list.len() as f32;
        list.iter_mut().for_each(|l| l.size = total / n);
        return;
    }
    list.iter_mut().for_each(|l| l.size = l.size.max(LANE_MIN));
    let mut left = total - list.iter().map(|l| l.size).sum::<f32>();
    if left.abs() < 0.01 {
        return;
    }
    for l in list.iter_mut().rev() {
        let size = (l.size + left).max(LANE_MIN);
        left -= size - l.size;
        l.size = size;
        if left.abs() < 0.01 {
            break;
        }
    }
}

/// Swimlane yang siap dipakai, dengan lajur bernama `names`.
pub fn new_lanes(down: bool, names: &[&str]) -> Lanes {
    Lanes { down, list: names.iter().map(|n| Lane::new(*n)).collect() }
}
