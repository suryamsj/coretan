//! Urutan munculnya isi halaman di presentasi bertahap.
use super::*;
use egui::{Pos2, Rect};
use std::collections::HashMap;

/// Beberapa elemen yang munculnya bareng.
struct Unit {
    ids: Vec<Id>,
    at: Pos2,
    step: Option<u32>,
}

fn rect(e: &Element) -> Rect {
    match &e.kind {
        Kind::Shape { .. } => e.geo().map_or(Rect::NOTHING, |g| g.aabb()),
        Kind::Draw { pts } => Rect::from_points(pts),
        Kind::Connector(c) => Rect::from_two_pos(c.a.pos, c.b.pos),
    }
}

/// Urutan baca: baris demi baris, dari kiri. Yang tingginya hampir sama dianggap sebaris.
fn reading(p: Pos2) -> (i32, i32) {
    ((p.y / 40.0).round() as i32, p.x as i32)
}

/// Kelompok elemen, sesuai urutan munculnya. Semua elemen ada di tepat satu kelompok.
pub fn reveal(elems: &[Element]) -> Vec<Vec<Id>> {
    let units = if elems.iter().any(Element::is_lifeline) { by_time(elems) } else { by_flow(elems) };
    let mut steps: Vec<Vec<Id>> = vec![];
    let (mut chosen, auto): (Vec<Unit>, Vec<Unit>) = units.into_iter().partition(|u| u.step.is_some());
    steps.extend(auto.into_iter().map(|u| u.ids));
    // Yang ditentukan orangnya disisipkan di nomor itu; nomor yang sama muncul bareng.
    chosen.sort_by_key(|u| u.step);
    let mut last = None;
    for u in chosen {
        let i = (u.step.unwrap_or(1).max(1) as usize - 1).min(steps.len());
        match last {
            Some((step, i)) if step == u.step => {
                let slot: &mut Vec<Id> = &mut steps[i];
                slot.extend(u.ids);
            }
            _ => {
                steps.insert(i, u.ids);
                last = Some((u.step, i));
            }
        }
    }
    attach_connectors(elems, &mut steps);
    steps
}

/// Konektor muncul begitu kedua ujungnya kelihatan.
fn attach_connectors(elems: &[Element], steps: &mut Vec<Vec<Id>>) {
    let at: HashMap<Id, usize> =
        steps.iter().enumerate().flat_map(|(i, s)| s.iter().map(move |id| (*id, i))).collect();
    for e in elems.iter().filter(|e| !at.contains_key(&e.id)) {
        let Some(c) = e.connector() else { continue };
        let ends = [c.a.bind, c.b.bind].into_iter().flatten().filter_map(|b| at.get(&b.id)).max();
        let i = ends.copied().unwrap_or(0).max(e.step.map_or(0, |s| s.max(1) as usize - 1));
        if steps.is_empty() {
            steps.push(vec![]);
        }
        let last = steps.len() - 1;
        steps[i.min(last)].push(e.id);
    }
}

fn by_flow(elems: &[Element]) -> Vec<Unit> {
    let bound = |c: &Connector| [c.a.bind, c.b.bind].map(|b| b.map(|b| b.id));
    let linked: Vec<Id> = elems.iter().filter_map(Element::connector).flat_map(bound).flatten().collect();
    // Konektor yang nggak nempel ke mana-mana berdiri sendiri.
    let solo = |e: &Element| e.connector().is_none_or(|c| bound(c) == [None, None]);
    let own: Vec<(&Element, Rect)> = elems.iter().filter(|e| solo(e)).map(|e| (e, rect(e))).collect();

    // Kotak terkecil yang memuat tiap elemen.
    let holder = |i: usize| {
        let (e, r) = own[i];
        let holds = |(j, (b, br)): &(usize, &(&Element, Rect))| {
            *j != i
                && b.id != e.id
                && b.shape().is_some()
                && !b.is_text()
                && br.contains_rect(r)
                && br.area() > r.area()
        };
        own.iter().enumerate().filter(holds).min_by(|a, b| a.1.1.area().total_cmp(&b.1.1.area())).map(|b| b.0)
    };
    let holders: Vec<Option<usize>> = (0..own.len()).map(holder).collect();

    // Anggota grup muncul bareng, begitu juga tulisan dan hiasan di dalam sebuah shape.
    let mut lead: Vec<usize> = (0..own.len()).collect();
    let root = |lead: &[usize], mut i: usize| {
        while lead[i] != i {
            i = lead[i];
        }
        i
    };
    let mut groups: HashMap<Id, usize> = HashMap::new();
    for (i, (e, _)) in own.iter().enumerate() {
        let mut join = |j: usize| {
            let (a, b) = (root(&lead, i), root(&lead, j));
            lead[a.max(b)] = a.min(b);
        };
        if let Some(g) = e.group {
            join(*groups.entry(g).or_insert(i));
        }
        if let Some(h) = holders[i]
            && (e.is_text() || linked.contains(&own[h].0.id) && !linked.contains(&e.id))
        {
            join(h);
        }
    }
    let mut units: Vec<Unit> = vec![];
    let mut unit_of = vec![0; own.len()];
    let mut seen: HashMap<usize, usize> = HashMap::new();
    for (i, (e, r)) in own.iter().enumerate() {
        let u = *seen.entry(root(&lead, i)).or_insert_with(|| {
            units.push(Unit { ids: vec![], at: r.center(), step: None });
            units.len() - 1
        });
        units[u].ids.push(e.id);
        units[u].step = [units[u].step, e.step].into_iter().flatten().min();
        unit_of[i] = u;
    }

    // Kotak sebelum isinya, asal panah sebelum tujuannya.
    let mut before: Vec<Vec<usize>> = vec![vec![]; units.len()];
    let index: HashMap<Id, usize> = own.iter().enumerate().map(|(i, (e, _))| (e.id, unit_of[i])).collect();
    let mut inside: Vec<(usize, usize)> = vec![];
    for (i, h) in holders.iter().enumerate() {
        if let Some(h) = h.map(|h| unit_of[h]).filter(|h| *h != unit_of[i]) {
            inside.push((h, unit_of[i]));
        }
    }
    let mut arrows: Vec<(usize, usize)> = vec![];
    for c in elems.iter().filter_map(Element::connector) {
        if let [Some(a), Some(b)] = bound(c).map(|id| id.and_then(|id| index.get(&id)).copied())
            && a != b
        {
            // Panah yang kepalanya cuma di awal dibaca terbalik.
            let back = c.a.head == Head::Arrow && c.b.head == Head::None;
            arrows.push(if back { (b, a) } else { (a, b) });
        }
    }
    for (a, b) in inside.iter().chain(&arrows) {
        before[*b].push(*a);
    }
    let mut left: Vec<usize> = (0..units.len()).collect();
    left.sort_by_key(|u| reading(units[*u].at));
    let mut done = vec![false; units.len()];
    let mut order = vec![];
    while !left.is_empty() {
        let ready = |u: &usize| before[*u].iter().all(|b| done[*b]);
        // Kalau semuanya saling menunggu, mulai dari yang paling atas yang kotaknya sudah ada.
        let boxed = |u: &usize| inside.iter().all(|(h, i)| i != u || done[*h]);
        let i = left.iter().position(ready).or_else(|| left.iter().position(boxed)).unwrap_or(0);
        let u = left.remove(i);
        done[u] = true;
        order.push(u);
    }
    let mut slots: Vec<Option<Unit>> = units.into_iter().map(Some).collect();
    order.into_iter().filter_map(|u| slots[u].take()).collect()
}

/// Sequence diagram: semua peserta dulu, lalu dari atas ke bawah.
fn by_time(elems: &[Element]) -> Vec<Unit> {
    let mut first = Unit { ids: vec![], at: Pos2::ZERO, step: None };
    let mut rest: Vec<(bool, Unit)> = vec![];
    for e in elems {
        if e.is_lifeline() {
            first.ids.push(e.id);
            continue;
        }
        let bind = e.connector().and_then(|c| c.a.bind.or(c.b.bind));
        let shape = bind.and_then(|b| Some((elems.iter().find(|e| e.id == b.id)?, b.row)));
        let y = shape.and_then(|(s, row)| s.row_middle(row?));
        let at = Pos2::new(0.0, y.unwrap_or(rect(e).min.y));
        rest.push((bind.is_some(), Unit { ids: vec![e.id], at, step: e.step }));
    }
    rest.sort_by(|a, b| a.1.at.y.total_cmp(&b.1.at.y));
    let mut out = vec![first];
    let mut frame = false;
    for (message, u) in rest {
        // Kotak dan judulnya muncul bareng.
        match out.last_mut() {
            Some(last) if frame && !message && u.at.y - last.at.y < 30.0 => {
                last.ids.extend(u.ids);
                last.step = [last.step, u.step].into_iter().flatten().min();
            }
            _ => out.push(u),
        }
        frame = !message;
    }
    out
}
