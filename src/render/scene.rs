//! Element jadi daftar primitif gambar. Dipakai bareng oleh kanvas dan export,
//! jadi hasil export selalu sama persis dengan yang di layar.
use super::gantt::gantt_prims;
use super::rough::{Rng, hachure, stroke_path};
use super::text::{layout, text_prims};
use crate::domain::brand::Brand;
use crate::domain::geometry::{self, COPY_STEP, Spot};
use crate::domain::sim::Sim;
use crate::domain::*;
use egui::{Align2, Context, Pos2, Rect, Vec2, pos2, vec2};
use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paint {
    Rgb(Rgb),
    /// Warna kertas, untuk kepala panah berongga dan alas label.
    Paper,
}

pub enum Prim {
    Fill {
        pts: Vec<Pos2>,
        tris: Vec<u32>,
        paint: Paint,
    },
    /// `rect` belum diputar; rotasinya ikut `Cached::rot`.
    Image {
        key: String,
        rect: Rect,
    },
    /// Logo teknologi; seperti `Image`, `rect` belum diputar.
    Logo {
        brand: &'static Brand,
        rect: Rect,
    },
    Stroke {
        pts: Vec<Pos2>,
        closed: bool,
        width: f32,
        color: Rgb,
    },
    /// `x` adalah kiri atau tengah baris, tergantung `center`.
    Text {
        line: String,
        x: f32,
        top: f32,
        baseline: f32,
        center: bool,
        size: f32,
        font: Font,
        color: Rgb,
        /// Dibaca dari bawah ke atas: diputar seperempat lingkaran berporos di titik ini.
        up: Option<Pos2>,
    },
}

impl Prim {
    pub fn fill(pts: Vec<Pos2>, paint: Paint) -> Self {
        Prim::Fill { tris: geometry::triangulate(&pts), pts, paint }
    }
}

fn head(out: &mut Vec<Prim>, st: &Style, kind: Head, tip: Pos2, dir: Vec2) {
    let s = 9.0 + st.width * 2.2;
    let n = dir.rot90();
    let at = |back: f32, side: f32| tip - dir * (s * back) + n * (s * side);
    let mut poly = |pts: Vec<Pos2>, paint: Paint| {
        out.push(Prim::fill(pts.clone(), paint));
        out.push(Prim::Stroke { pts, closed: true, width: st.width, color: st.stroke });
    };
    let ink = Paint::Rgb(st.stroke);
    match kind {
        Head::None => {}
        Head::Triangle => poly(vec![tip, at(1.0, 0.42), at(1.0, -0.42)], ink),
        Head::Hollow => poly(vec![tip, at(1.25, 0.6), at(1.25, -0.6)], Paint::Paper),
        Head::Diamond => poly(vec![tip, at(0.75, 0.42), at(1.5, 0.0), at(0.75, -0.42)], ink),
        Head::OpenDiamond => poly(vec![tip, at(0.75, 0.42), at(1.5, 0.0), at(0.75, -0.42)], Paint::Paper),
        Head::Dot => {
            let (c, r) = (at(0.35, 0.0), s * 0.35);
            poly((0..20).map(|i| c + Vec2::angled(i as f32 / 20.0 * TAU) * r).collect(), ink)
        }
        Head::Arrow => out.push(Prim::Stroke {
            pts: vec![at(1.1, 0.5), tip, at(1.1, -0.5)],
            closed: false,
            width: st.width,
            color: st.stroke,
        }),
        // Notasi crow's foot: yang terdekat ke shape tanda terbanyaknya, di luarnya tanda tersedikitnya.
        Head::One | Head::ZeroOne | Head::Many | Head::OneMany | Head::ZeroMany => {
            let t = tip + dir * 2.0;
            let foot = matches!(kind, Head::Many | Head::OneMany | Head::ZeroMany);
            let bars: &[f32] = match kind {
                Head::One => &[0.55, 0.95],
                Head::ZeroOne => &[0.55],
                Head::OneMany => &[1.4],
                _ => &[],
            };
            for back in bars {
                let pts = vec![at(*back, 0.5), at(*back, -0.5)];
                out.push(Prim::Stroke { pts, closed: false, width: st.width, color: st.stroke });
            }
            if matches!(kind, Head::ZeroOne | Head::ZeroMany) {
                let (c, r) = (at(if foot { 1.55 } else { 1.0 }, 0.0), s * 0.35);
                let ring: Vec<Pos2> = (0..20).map(|i| c + Vec2::angled(i as f32 / 20.0 * TAU) * r).collect();
                out.push(Prim::fill(ring.clone(), Paint::Paper));
                out.push(Prim::Stroke { pts: ring, closed: true, width: st.width, color: st.stroke });
            }
            for side in [0.55, -0.55].into_iter().filter(|_| foot) {
                let pts = vec![at(1.2, 0.0), t + n * (s * side)];
                out.push(Prim::Stroke { pts, closed: false, width: st.width, color: st.stroke });
            }
        }
    }
}

type Target = Option<Spot>;

pub struct Cached {
    pub elem: Element,
    sa: Target,
    sb: Target,
    /// Jalur konektor / coretan; kosong untuk shape.
    pub path: Vec<Pos2>,
    /// Sudut-sudut jalur siku sebelum ditumpulkan.
    pub corners: Vec<Pos2>,
    pub prims: Vec<Prim>,
    pub bounds: Rect,
    /// Dalam koordinat lokal (sebelum rotasi).
    pub label: Rect,
    /// Tulisan di ujung awal dan akhir konektor.
    pub ends: [Rect; 2],
    /// Sudut dan poros untuk `Prim::Text`; prim lain titiknya sudah diputar.
    pub rot: (f32, Pos2),
}

fn build(ctx: &Context, e: &Element, sa: Target, sb: Target, walls: &[Rect]) -> Cached {
    let st = &e.style;
    let mut rng = Rng(e.seed);
    let mut out = vec![];
    let (mut path, mut corners) = (vec![], vec![]);
    let (mut label, mut ends) = (Rect::NOTHING, [Rect::NOTHING; 2]);
    let mut bounds;
    match &e.kind {
        Kind::Shape { shape, rect, wrap } => {
            bounds = *rect;
            let copies = Sim::copies_of(e);
            if copies > 1 {
                bounds = bounds.union(copies_behind(&mut out, e, *shape, *rect, copies));
            }
            let mut paths = shape.strokes(*rect, title_height(st));
            if e.is_pool() {
                paths.truncate(1);
                lane_heads(&mut out, &mut rng, e);
            } else if !e.is_gantt() {
                fill_shape(&mut out, &mut rng, st, &paths);
            }
            if let Some(key) = &e.image {
                out.push(Prim::Image { key: key.clone(), rect: *rect });
            }
            if e.is_gantt() {
                gantt_prims(ctx, &mut out, &mut rng, e);
            }
            for p in &paths {
                stroke_path(&mut out, &mut rng, st, p);
            }
            if e.is_pool() {
                lane_prims(ctx, &mut out, &mut rng, e);
            }
            let (logo, area) = label_layout(ctx, e, &e.text).unwrap_or((None, *rect));
            if let (Some(rect), Some(brand)) = (logo, e.logo()) {
                out.push(Prim::Logo { brand, rect });
            }
            if !e.text.is_empty() {
                label = match shape {
                    ShapeKind::Pool => e.pool_title().unwrap_or(Rect::NOTHING),
                    ShapeKind::Gantt => e.gantt_title().unwrap_or(Rect::NOTHING),
                    _ if e.stack.is_some() => {
                        text_prims(ctx, &mut out, st, &e.text, area, Align2::LEFT_TOP, area.width())
                    }
                    ShapeKind::Text => {
                        let w = if *wrap { rect.width() + 0.5 } else { f32::INFINITY };
                        text_prims(ctx, &mut out, st, &e.text, *rect, Align2::LEFT_TOP, w)
                    }
                    ShapeKind::Card => {
                        table_prims(ctx, &mut out, &mut rng, e, *rect);
                        *rect
                    }
                    k if k.label_below() => {
                        text_prims(ctx, &mut out, st, &e.text, area, Align2::CENTER_TOP, area.width())
                    }
                    _ => text_prims(ctx, &mut out, st, &e.text, area, Align2::CENTER_CENTER, area.width()),
                };
            }
            if let Some(sim) = Sim::set_on(e).filter(|s| s.copies > 1 || s.down > 0) {
                bounds = bounds.union(copies_badge(ctx, &mut out, st, *rect, &sim));
            }
        }
        Kind::Draw { pts } => {
            path = pts.clone();
            let mut smooth = geometry::catmull(pts);
            if smooth.len() == 1 {
                smooth.push(smooth[0] + vec2(0.5, 0.5));
            }
            bounds = Rect::from_points(pts);
            let clean = Style { sketch: 0, width: st.width * 1.4, ..st.clone() };
            stroke_path(&mut out, &mut rng, &clean, &Path { pts: smooth, closed: false, smooth: true });
        }
        Kind::Connector(c) => {
            let (mut pts, smooth) = if c.route == Route::Elbow {
                corners = geometry::elbow_corners(c, sa, sb, walls);
                (geometry::round_corners(&corners, geometry::CORNER), true)
            } else {
                geometry::connector_path(c, sa, sb, walls)
            };
            for spot in [sb, sa] {
                if let Some(spot) = spot.filter(|s| s.behind > 0) {
                    spot.stop_outside(&mut pts);
                }
                pts.reverse();
            }
            stroke_path(&mut out, &mut rng, st, &Path { pts: pts.clone(), closed: false, smooth });
            // Arah kepala panah diambil sedikit ke belakang supaya stabil di kurva.
            let dir = |tip: Pos2, back: Option<&Pos2>| {
                (tip - back.copied().unwrap_or(tip - vec2(1.0, 0.0))).normalized()
            };
            let far = |tip: Pos2| move |p: &&Pos2| p.distance(tip) > 6.0;
            let (a, b) = (pts[0], pts[pts.len() - 1]);
            head(&mut out, st, c.a.head, a, dir(a, pts.iter().find(far(a))));
            head(&mut out, st, c.b.head, b, dir(b, pts.iter().rev().find(far(b))));
            bounds = Rect::from_points(&pts);
            if !e.text.is_empty() {
                let mid = geometry::along(&pts, 0.5);
                // Panah ke diri sendiri terlalu kecil untuk ditimpa tulisan, jadi ditaruh di sampingnya.
                let row = |e: &End| e.bind.and_then(|b| Some((b.id, b.row?)));
                let beside = row(&c.a).zip(row(&c.b)).is_some_and(|(a, b)| a.0 == b.0);
                let (mid, align) = if beside {
                    (mid + vec2(8.0, 0.0), Align2::LEFT_CENTER)
                } else {
                    (mid, Align2::CENTER_CENTER)
                };
                let area = Rect::from_center_size(mid, Vec2::ZERO);
                let mut t = vec![];
                label = text_prims(ctx, &mut t, st, &e.text, area, align, 220.0);
                let r = label.expand2(vec2(5.0, 1.0));
                let quad = vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
                out.push(Prim::fill(quad, Paint::Paper));
                out.extend(t);
            }
            for (i, text) in c.ends.iter().enumerate().filter(|t| !t.1.is_empty()) {
                let area = end_label_area(ctx, e, &pts, i == 0, text);
                ends[i] = text_prims(ctx, &mut out, st, text, area, Align2::CENTER_CENTER, END_WIDTH);
                bounds = bounds.union(ends[i]);
            }
            path = pts;
        }
    }
    if label.is_positive() {
        bounds = bounds.union(label);
    }
    let rot = (e.angle, e.shape().map_or(Pos2::ZERO, |s| s.1.center()));
    if let Some(g) = e.geo().filter(|g| g.angle != 0.0) {
        for p in &mut out {
            if let Prim::Fill { pts, .. } | Prim::Stroke { pts, .. } = p {
                pts.iter_mut().for_each(|q| *q = g.place(*q));
            }
        }
        bounds = geometry::rotated_aabb(bounds, rot.1, rot.0);
    }
    Cached { elem: e.clone(), sa, sb, path, corners, prims: out, bounds, label, ends, rot }
}

/// Tulisan ujung dibungkus kalau lebih lebar dari ini.
const END_WIDTH: f32 = 160.0;

/// Tempat tulisan di ujung konektor: di samping garisnya, dekat shape yang ditempel.
/// Garis mendatar ditulisi di atasnya, garis tegak di kanannya.
pub fn end_label_area(ctx: &Context, e: &Element, path: &[Pos2], first: bool, text: &str) -> Rect {
    let Some(c) = e.connector() else { return Rect::NOTHING };
    let size = layout(ctx, &e.style, if text.is_empty() { " " } else { text }, END_WIDTH).size();
    let mut pts = path.to_vec();
    if !first {
        pts.reverse();
    }
    let Some(tip) = pts.first().copied() else { return Rect::NOTHING };
    let next = pts.iter().find(|p| p.distance(tip) > 6.0).copied().unwrap_or(tip + vec2(1.0, 0.0));
    let dir = (next - tip).normalized();
    let flat = dir.x.abs() >= dir.y.abs();
    let mut side = dir.rot90();
    if if flat { side.y > 0.0 } else { side.x < 0.0 } {
        side = -side;
    }
    let reach = |d: Vec2| (d.x.abs() * size.x + d.y.abs() * size.y) / 2.0;
    // Kepala panah lebih lebar dari garisnya.
    let head = if first { c.a.head } else { c.b.head };
    let off = if head == Head::None { 3.0 } else { 3.0 + (9.0 + e.style.width * 2.2) * 0.5 };
    Rect::from_center_size(tip + dir * (8.0 + reach(dir)) + side * (off + reach(side)), size)
}

/// Warna isian swimlane cuma dipakai di bagian namanya, supaya isi lajurnya tetap terbaca.
fn lane_heads(out: &mut Vec<Prim>, rng: &mut Rng, e: &Element) {
    let heads = e.pool_title().into_iter().chain((0..e.lane_count()).filter_map(|i| e.lane_head(i)));
    for r in heads {
        let pts = vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
        fill_shape(out, rng, &e.style, &[Path::polygon(pts)]);
    }
}

/// Garis antar lajur, judul, dan nama tiap lajurnya. Nama lajur mendatar ditulis dari bawah ke atas.
fn lane_prims(ctx: &Context, out: &mut Vec<Prim>, rng: &mut Rng, e: &Element) {
    let st = &e.style;
    for line in e.lane_lines() {
        stroke_path(out, rng, st, &Path::line(line.to_vec()));
    }
    let Some(lanes) = &e.lanes else { return };
    let names = lanes.list.iter().enumerate().filter_map(|(i, l)| Some((l.name.as_str(), e.lane_head(i)?)));
    for (text, r) in e.pool_title().map(|r| (e.text.as_str(), r)).into_iter().chain(names) {
        let text = text.replace('\n', " ");
        let long = if lanes.down { r.height() } else { r.width() };
        let text = elided(ctx, st, text.trim(), long - 12.0);
        let from = out.len();
        text_prims(ctx, out, st, &text, r, Align2::CENTER_CENTER, f32::INFINITY);
        for p in &mut out[from..] {
            if let Prim::Text { up, .. } = p {
                *up = lanes.down.then_some(r.center());
            }
        }
    }
}

/// Fill ikut bentuk pertama (kepala, untuk Actor).
fn fill_shape(out: &mut Vec<Prim>, rng: &mut Rng, st: &Style, paths: &[Path]) {
    let (Some(c), Some(first)) = (st.fill, paths.first()) else { return };
    match st.fill_style {
        FillStyle::Solid => out.push(Prim::fill(first.pts.clone(), Paint::Rgb(c))),
        FillStyle::Hachure => hachure(out, rng, st, &first.pts, c, -0.72),
        FillStyle::Cross => {
            hachure(out, rng, st, &first.pts, c, -0.72);
            hachure(out, rng, st, &first.pts, c, 0.85);
        }
    }
}

/// Berapa yang digambar di belakang. Paling banyak tiga; jumlah pastinya ada di lencana.
fn behind(copies: u32) -> u32 {
    copies.saturating_sub(1).min(3)
}

/// Salinan yang mengintip di belakang shape.
fn copies_behind(out: &mut Vec<Prim>, e: &Element, shape: ShapeKind, rect: Rect, copies: u32) -> Rect {
    let st = &e.style;
    let behind = behind(copies);
    for i in (0..=behind).rev() {
        let r = rect.translate(COPY_STEP * i as f32);
        // Alas kertas supaya yang di belakang nggak tembus. Tanpa garis tepi, alasnya jadi celah pemisah.
        let gap = if st.width > 0.0 { 0.0 } else { 1.5 };
        if let Some(p) = shape.strokes(r.expand(gap), title_height(st)).into_iter().next() {
            out.push(Prim::fill(p.pts, Paint::Paper));
        }
        if i > 0 {
            let mut rng = Rng(e.seed.wrapping_add(i as u64));
            let paths = shape.strokes(r, title_height(st));
            fill_shape(out, &mut rng, st, &paths);
            paths.iter().for_each(|p| stroke_path(out, &mut rng, st, p));
        }
    }
    rect.union(rect.translate(COPY_STEP * behind as f32))
}

/// Jumlah salinan di pojok kanan atas shape. Kalau ada yang mati: yang hidup dari semuanya.
fn copies_badge(ctx: &Context, out: &mut Vec<Prim>, st: &Style, rect: Rect, sim: &Sim) -> Rect {
    let small = Style { font_size: 13.0, font: Font::Sans, text: None, ..st.clone() };
    let text = match sim.down {
        0 => format!("×{}", sim.copies),
        _ => format!("{}/{}", sim.alive(), sim.copies),
    };
    let size = vec2(text_width(ctx, &small, &text) + 12.0, 19.0);
    // Sedikit di atas tepinya, supaya nggak tercoret garis penanda simulasi.
    let r = Rect::from_min_size(rect.right_top() - vec2(10.0, size.y + 3.0), size);
    let pill = ShapeKind::Terminator.strokes(r, 0.0).remove(0).pts;
    out.push(Prim::fill(pill.clone(), Paint::Paper));
    out.push(Prim::Stroke { pts: pill, closed: true, width: 1.25, color: st.stroke });
    text_prims(ctx, out, &small, &text, r, Align2::CENTER_CENTER, f32::INFINITY);
    r
}

/// Tempat logo dan tulisan `text` di dalam shape. Tanpa logo, tulisannya memakai seluruh area label.
pub fn label_layout(ctx: &Context, e: &Element, text: &str) -> Option<(Option<Rect>, Rect)> {
    let (kind, rect) = e.shape()?;
    let font = e.style.font_size;
    let stack = e.title_area();
    let area = stack.unwrap_or_else(|| kind.label_rect(rect));
    if e.logo().is_none() {
        return Some((None, area));
    }
    let square = |center: Pos2, side: f32| Rect::from_center_size(center, Vec2::splat(side.max(4.0)));
    if kind == ShapeKind::Card {
        let side = title_height(&e.style) * 0.62;
        let middle = rect.min + vec2(CELL + side / 2.0, title_height(&e.style) / 2.0);
        return Some((Some(square(middle, side)), area));
    }
    let gap = font * 0.5;
    if stack.is_some() {
        let side = font * 1.25;
        let logo = square(area.min + Vec2::splat(side / 2.0), side);
        let rest = Rect::from_min_max(pos2(logo.max.x + gap, area.min.y), area.max);
        return Some(((!text.is_empty()).then_some(logo), rest));
    }
    if text.is_empty() {
        return Some((Some(square(area.center(), area.size().min_elem() * 0.8)), area));
    }
    let size = |wrap: f32| layout(ctx, &e.style, text, wrap).size();
    let below = kind.label_below();
    let side = if below { font * 1.25 } else { (font * 1.8).min(area.height()) };
    let room = area.width() - side - gap;
    // Kata yang nggak muat di samping logo bakal terpenggal, jadi logonya pindah ke atas.
    let word = text.split_whitespace().map(|w| text_width(ctx, &e.style, w)).fold(0.0, f32::max);
    if below || area.width() > area.height() * 1.3 && word <= room {
        // Berdampingan: logo dan tulisan ditengahkan sebagai satu kesatuan.
        let t = size(room);
        let left = area.center().x - (side + gap + t.x) / 2.0;
        let y = if below { area.min.y + (font * 1.3).max(side) / 2.0 } else { area.center().y };
        let words = Rect::from_min_size(pos2(left + side + gap, area.min.y), vec2(t.x + 1.0, area.height()));
        return Some((Some(square(pos2(left + side / 2.0, y), side)), words));
    }
    let t = size(area.width());
    let side = (area.height() - t.y - gap).min(font * 2.4).min(area.width() * 0.8).max(font * 0.8);
    let top = area.center().y - (side + gap + t.y) / 2.0;
    let words = Rect::from_min_size(pos2(area.min.x, top + side + gap), vec2(area.width(), t.y));
    Some((Some(square(pos2(area.center().x, top + side / 2.0), side)), words))
}

/// Judul di tengah, lalu tiap kolom: nama, tipe, dan tanda kunci di kanan.
fn table_prims(ctx: &Context, out: &mut Vec<Prim>, rng: &mut Rng, e: &Element, r: Rect) {
    let st = &e.style;
    let title = e.text.split('\n').next().unwrap_or_default();
    let head = Rect::from_min_max(r.min, pos2(r.max.x, r.min.y + title_height(st)));
    let mut line = |text: &str, x: f32, area: Rect, align| {
        let area = Rect::from_x_y_ranges(x..=area.max.x, area.y_range());
        let text = elided(ctx, st, text, area.width() - 4.0);
        text_prims(ctx, out, st, &text, area, align, f32::INFINITY)
    };
    line(title, r.min.x, head, Align2::CENTER_CENTER);
    let columns: Vec<Option<Column>> = rows(&e.text).map(Column::parse).collect();
    let names = columns.iter().flatten().filter(|c| !(c.kind.is_empty() && c.marks().is_empty()));
    let kind_at = r.min.x + CELL + names.map(|c| text_width(ctx, st, &c.name)).fold(0.0, f32::max) + 16.0;
    let mut dividers = vec![];
    for (i, row) in rows(&e.text).enumerate() {
        let Some(area) = e.row_rect(i).filter(|a| a.max.y <= r.max.y + 1.0) else { break };
        let left = r.min.x + CELL;
        if is_divider(row) {
            let y = area.center().y;
            dividers.push(Path::line(vec![pos2(r.min.x, y), pos2(r.max.x, y)]));
            continue;
        }
        match &columns[i] {
            Some(c) => {
                line(&c.name, left, area, Align2::LEFT_CENTER);
                let marks = r.max.x - CELL - text_width(ctx, st, c.marks());
                let kind = Rect::from_min_max(area.min, pos2(marks, area.max.y));
                if kind_at < marks {
                    line(&c.kind, kind_at, kind, Align2::LEFT_CENTER);
                }
                line(c.marks(), marks, area.expand2(vec2(4.0, 0.0)), Align2::LEFT_CENTER);
            }
            None => {
                line(row.trim(), left, area, Align2::LEFT_CENTER);
            }
        }
    }
    dividers.iter().for_each(|p| stroke_path(out, rng, st, p));
}

/// Jarak tulisan dari tepi tabel.
const CELL: f32 = 10.0;

/// Ukuran terkecil yang memuat semua baris tabel. Lebarnya dibatasi; sisanya dipotong dengan "…".
pub fn table_size(ctx: &Context, e: &Element) -> Vec2 {
    let st = &e.style;
    let width = |s: &str| text_width(ctx, st, s);
    let (mut name, mut kind, mut marks, mut plain) = (0f32, 0f32, 0f32, 0f32);
    for row in rows(&e.text) {
        match Column::parse(row) {
            Some(c) if c.kind.is_empty() && c.marks().is_empty() => plain = plain.max(width(&c.name)),
            Some(c) => {
                name = name.max(width(&c.name));
                kind = kind.max(width(&c.kind));
                marks = marks.max(width(c.marks()));
            }
            None if is_divider(row) => {}
            None => plain = plain.max(width(row.trim())),
        }
    }
    let gaps = 16.0 * [kind, marks].iter().filter(|w| **w > 0.0).count() as f32;
    let title = width(e.text.split('\n').next().unwrap_or_default());
    let w = (name + kind + marks + gaps).max(plain).max(title) + CELL * 2.0 + 6.0;
    let n = rows(&e.text).count() as f32;
    let body = if n > 0.0 { n * row_height(st) + ROWS_PAD * 2.0 } else { 0.0 };
    vec2(w.min(480.0), title_height(st) + body)
}

pub fn text_width(ctx: &Context, st: &Style, s: &str) -> f32 {
    if s.is_empty() { 0.0 } else { layout(ctx, st, s, f32::INFINITY).size().x }
}

/// Potong supaya muat di `width`.
pub fn elided<'a>(ctx: &Context, st: &Style, s: &'a str, width: f32) -> std::borrow::Cow<'a, str> {
    if text_width(ctx, st, s) <= width {
        return s.into();
    }
    let chars: Vec<char> = s.chars().collect();
    let cut = |n: usize| chars[..n].iter().collect::<String>() + "…";
    let fits =
        (0..chars.len()).collect::<Vec<_>>().partition_point(|n| text_width(ctx, st, &cut(*n)) <= width);
    cut(fits.saturating_sub(1)).into()
}

/// Shape yang dihindari garis.
#[derive(Clone, Copy, PartialEq)]
struct Wall {
    id: Id,
    rect: Rect,
}

/// Semua shape kecuali teks dan kotak pengelompok, yang memang boleh dilewati.
fn walls(elems: &[Element]) -> Vec<Wall> {
    let shapes: Vec<Wall> = elems
        .iter()
        .filter(|e| !e.is_text() && !e.is_lifeline() && !e.is_pool())
        .filter_map(|e| Some(Wall { id: e.id, rect: e.geo()?.body() }))
        .collect();
    let bound: HashSet<Id> = elems
        .iter()
        .filter_map(Element::connector)
        .flat_map(|c| [c.a.bind, c.b.bind])
        .flatten()
        .map(|b| b.id)
        .collect();
    let holds = |w: &Wall| {
        let mut inner = shapes.iter().filter(|s| s.id != w.id && w.rect.contains_rect(s.rect)).peekable();
        // Ikon hiasan di atas sebuah kotak nggak bikin kotak itu jadi pengelompok.
        inner.peek().is_some() && (!bound.contains(&w.id) || inner.any(|s| bound.contains(&s.id)))
    };
    shapes.iter().filter(|w| !holds(w)).copied().collect()
}

/// Dinding untuk satu konektor: bukan shape ujungnya sendiri, bukan yang menumpuk dengannya.
fn walls_for(all: &[Wall], c: &Connector, ends: [Target; 2]) -> Vec<Rect> {
    let own = |w: &Wall| {
        [(c.a, ends[0]), (c.b, ends[1])].iter().any(|(end, target)| match target {
            Some(s) => {
                let r = s.geo.body();
                end.bind.is_some_and(|b| b.id == w.id)
                    || w.rect.contains(r.center())
                    || r.contains(w.rect.center())
            }
            None => w.rect.contains(end.pos),
        })
    };
    all.iter().filter(|w| !own(w)).map(|w| w.rect).collect()
}

#[derive(Default)]
pub struct Scene {
    map: HashMap<Id, Cached>,
    walls: Vec<Wall>,
}

impl Scene {
    pub fn take(&mut self, id: Id) -> Option<Cached> {
        self.map.remove(&id)
    }

    pub fn get(&self, id: Id) -> Option<&Cached> {
        self.map.get(&id)
    }

    /// Bangun ulang hanya elemen yang berubah, konektor yang shape tempelannya berubah,
    /// dan konektor yang di dekatnya ada shape bergeser.
    pub fn update(&mut self, ctx: &Context, elems: &[Element]) {
        let spots: HashMap<Id, &Element> =
            elems.iter().filter(|e| e.geo().is_some()).map(|e| (e.id, e)).collect();
        let ids: HashSet<Id> = elems.iter().map(|e| e.id).collect();
        self.map.retain(|id, _| ids.contains(id));

        let walls = walls(elems);
        let moved: Vec<Rect> = if walls == self.walls {
            vec![]
        } else {
            let old: HashMap<Id, Rect> = self.walls.iter().map(|w| (w.id, w.rect)).collect();
            let new: HashMap<Id, Rect> = walls.iter().map(|w| (w.id, w.rect)).collect();
            let gone = old.iter().filter(|(id, r)| new.get(id) != Some(r));
            gone.chain(new.iter().filter(|(id, r)| old.get(id) != Some(r))).map(|(_, r)| *r).collect()
        };
        self.walls = walls;

        for e in elems {
            let find = |end: &End| {
                let b = end.bind?;
                let shape = spots.get(&b.id)?;
                Some(Spot {
                    geo: shape.geo()?,
                    row: b.row.and_then(|r| shape.row_middle(r)),
                    behind: behind(Sim::copies_of(shape)),
                })
            };
            let (sa, sb) = e.connector().map_or((None, None), |c| (find(&c.a), find(&c.b)));
            let fresh = self.map.get(&e.id).is_some_and(|c| {
                let near = |r: &Rect| {
                    let r = r.expand(30.0);
                    c.path.windows(2).any(|w| r.intersects(Rect::from_two_pos(w[0], w[1])))
                };
                let disturbed = e.connector().is_some() && moved.iter().any(near);
                c.sa == sa && c.sb == sb && !disturbed && c.elem == *e
            });
            if !fresh {
                let walls = match e.connector() {
                    Some(c) if c.route != Route::Straight => walls_for(&self.walls, c, [sa, sb]),
                    _ => vec![],
                };
                self.map.insert(e.id, build(ctx, e, sa, sb, &walls));
            }
        }
    }

    pub fn bounds<'a>(&self, ids: impl IntoIterator<Item = &'a Id>) -> Option<Rect> {
        ids.into_iter().filter_map(|i| self.get(*i)).map(|c| c.bounds).reduce(|a, b| a.union(b))
    }
}
