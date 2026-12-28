//! Element -> daftar primitif gambar. Dipakai bareng oleh kanvas egui dan export SVG,
//! jadi hasil export selalu sama persis dengan yang di layar.
use crate::geom::{self, Geo, Path};
use crate::images::Textures;
use crate::model::*;
use egui::epaint::{Mesh, PathShape, PathStroke, TextShape};
use egui::text::LayoutJob;
use egui::{Align2, Color32, Context, FontFamily, FontId, Painter, Pos2, Rect, Shape, Vec2, pos2, vec2};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paint {
    Rgb(Rgb),
    /// Warna kertas, untuk kepala panah berongga dan alas label.
    Paper,
}

pub enum Prim {
    Fill { pts: Vec<Pos2>, tris: Vec<u32>, paint: Paint },
    /// `rect` belum diputar; rotasinya ikut `Cached::rot`.
    Image { key: String, rect: Rect },
    Stroke { pts: Vec<Pos2>, closed: bool, width: f32, color: Rgb },
    /// `x` adalah kiri atau tengah baris, tergantung `center`.
    Text { line: String, x: f32, top: f32, baseline: f32, center: bool, size: f32, font: Font, color: Rgb },
}

impl Prim {
    fn fill(pts: Vec<Pos2>, paint: Paint) -> Self {
        Prim::Fill { tris: geom::triangulate(&pts), pts, paint }
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32 * 2.0 - 1.0
    }
    fn vec(&mut self, k: f32) -> Vec2 {
        vec2(self.next(), self.next()) * k
    }
}

/// Satu tarikan garis tangan: ujung meleset sedikit, badan agak melengkung.
fn rough_line(rng: &mut Rng, a: Pos2, b: Pos2, amp: f32) -> Vec<Pos2> {
    let len = a.distance(b);
    let k = amp.min(len * 0.08);
    let (p, q) = (a + rng.vec(k), b + rng.vec(k));
    let bow = (b - a).normalized().rot90() * rng.next() * amp * (len / 130.0).min(1.6);
    let mid = a.lerp(b, 0.5 + rng.next() * 0.15) + bow * 2.0 + rng.vec(k * 0.5);
    let n = ((len / 14.0) as usize).clamp(4, 28);
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            p.lerp(mid, t).lerp(mid.lerp(q, t), t)
        })
        .collect()
}

/// Kurva goyang: geser titik dengan noise halus. Lingkaran ditutup agak lewat, kayak gambar tangan.
fn rough_curve(rng: &mut Rng, pts: &[Pos2], closed: bool, amp: f32) -> Vec<Pos2> {
    let mut src = pts.to_vec();
    if closed {
        src.push(pts[0]);
        src.extend(pts.iter().skip(1).take(pts.len() / 24 + 1));
    }
    const STEP: f32 = 42.0;
    let mut knots = vec![rng.vec(amp), rng.vec(amp)];
    let (mut dist, mut out) = (0.0f32, Vec::with_capacity(src.len()));
    for i in 0..src.len() {
        if i > 0 {
            dist += src[i].distance(src[i - 1]);
        }
        let k = (dist / STEP) as usize;
        while knots.len() < k + 2 {
            knots.push(rng.vec(amp));
        }
        let t = dist / STEP - k as f32;
        let t = t * t * (3.0 - 2.0 * t);
        out.push(src[i] + knots[k] * (1.0 - t) + knots[k + 1] * t);
    }
    out
}

fn stroke_path(out: &mut Vec<Prim>, rng: &mut Rng, st: &Style, path: &Path) {
    if st.width <= 0.0 {
        return;
    }
    let amp = [0.0, 1.5, 3.2][st.sketch.min(2) as usize];
    let mut lines: Vec<(Vec<Pos2>, bool)> = vec![];
    if st.sketch == 0 {
        lines.push((path.pts.clone(), path.closed));
    } else {
        // Garis putus-putus cukup sekali tarik, dobel malah jadi berantakan.
        for _ in 0..if st.dash == Dash::Solid { 2 } else { 1 } {
            if path.smooth {
                lines.push((rough_curve(rng, &path.pts, path.closed, amp), false));
            } else {
                let n = path.pts.len();
                for i in 0..if path.closed { n } else { n - 1 } {
                    lines.push((rough_line(rng, path.pts[i], path.pts[(i + 1) % n], amp), false));
                }
            }
        }
    }
    let (on, off) = match st.dash {
        Dash::Solid => (0.0, 0.0),
        Dash::Dashed => (6.0 + st.width * 2.0, 5.0 + st.width * 1.5),
        Dash::Dotted => (st.width.max(1.0), 3.0 + st.width * 1.8),
    };
    for (mut pts, closed) in lines {
        if on == 0.0 {
            out.push(Prim::Stroke { pts, closed, width: st.width, color: st.stroke });
        } else {
            if closed {
                pts.push(pts[0]);
            }
            for pts in geom::dash(&pts, on, off) {
                out.push(Prim::Stroke { pts, closed: false, width: st.width, color: st.stroke });
            }
        }
    }
}

fn hachure(out: &mut Vec<Prim>, rng: &mut Rng, st: &Style, poly: &[Pos2], color: Rgb, angle: f32) {
    let gap = 5.0 + st.width * 1.6;
    let c = Rect::from_points(poly).center();
    let rot = egui::emath::Rot2::from_angle(angle);
    let inv = rot.inverse();
    let p: Vec<Pos2> = poly.iter().map(|q| (inv * (*q - c)).to_pos2()).collect();
    let b = Rect::from_points(&p);
    let mut y = b.min.y + gap * 0.5;
    while y < b.max.y {
        let mut xs: Vec<f32> = (0..p.len())
            .filter_map(|i| {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                ((a.y > y) != (b.y > y)).then(|| a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x))
            })
            .collect();
        xs.sort_by(f32::total_cmp);
        for w in xs.chunks_exact(2) {
            let (a, b) = (c + rot * vec2(w[0], y), c + rot * vec2(w[1], y));
            let pts = if st.sketch == 0 { vec![a, b] } else { rough_line(rng, a, b, st.sketch as f32) };
            out.push(Prim::Stroke { pts, closed: false, width: (st.width * 0.7).max(0.8), color });
        }
        y += gap;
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
        Head::Many => {
            let t = tip + dir * 2.0;
            for side in [0.55, -0.55] {
                let pts = vec![at(1.2, 0.0), t + n * (s * side)];
                out.push(Prim::Stroke { pts, closed: false, width: st.width, color: st.stroke });
            }
        }
    }
}

pub fn family(f: Font) -> FontFamily {
    match f {
        Font::Hand => FontFamily::Name("hand".into()),
        Font::Sans => FontFamily::Proportional,
        Font::Mono => FontFamily::Monospace,
    }
}

/// Pecah teks jadi baris pada ukuran dunia (zoom 1), supaya posisi patahan nggak berubah saat zoom.
pub fn layout(ctx: &Context, st: &Style, text: &str, wrap: f32) -> Arc<egui::Galley> {
    let font = FontId::new(st.font_size, family(st.font));
    let job = LayoutJob::simple(text.to_owned(), font, Color32::BLACK, wrap.max(8.0));
    ctx.fonts_mut(|f| f.layout_job(job))
}

fn text_prims(
    ctx: &Context,
    out: &mut Vec<Prim>,
    st: &Style,
    text: &str,
    area: Rect,
    align: Align2,
    wrap: f32,
) -> Rect {
    let g = layout(ctx, st, text, wrap);
    let h = g.size().y;
    let top = match align.y() {
        egui::Align::Min => area.min.y,
        egui::Align::Center => area.center().y - h / 2.0,
        egui::Align::Max => area.max.y - h,
    };
    let center = align.x() == egui::Align::Center;
    let x = if center { area.center().x } else { area.min.x };
    for row in &g.rows {
        let line = row.row.text().trim_end().to_owned();
        let Some(glyph) = row.row.glyphs.first() else { continue };
        let t = top + row.pos.y;
        out.push(Prim::Text {
            line,
            x,
            top: t,
            baseline: t + glyph.pos.y,
            center,
            size: st.font_size,
            font: st.font,
            color: st.text.unwrap_or(st.stroke),
        });
    }
    let left = if center { x - g.size().x / 2.0 } else { x };
    Rect::from_min_size(pos2(left, top), g.size())
}

type Target = Option<Geo>;

pub struct Cached {
    elem: Element,
    sa: Target,
    sb: Target,
    /// Jalur konektor / coretan; kosong untuk shape.
    pub path: Vec<Pos2>,
    pub prims: Vec<Prim>,
    pub bounds: Rect,
    /// Dalam koordinat lokal (sebelum rotasi).
    pub label: Rect,
    /// Sudut dan poros untuk `Prim::Text`; prim lain titiknya sudah diputar.
    pub rot: (f32, Pos2),
}

pub fn title_height(st: &Style) -> f32 {
    st.font_size * 1.35 + 10.0
}

fn build(ctx: &Context, e: &Element, sa: Target, sb: Target) -> Cached {
    let st = &e.style;
    let mut rng = Rng(e.seed);
    let mut out = vec![];
    let (mut path, mut label) = (vec![], Rect::NOTHING);
    let mut bounds;
    match &e.kind {
        Kind::Shape { shape, rect, wrap } => {
            bounds = *rect;
            let paths = geom::strokes(*shape, *rect, title_height(st));
            // Fill ikut bentuk pertama (kepala, untuk Actor).
            if let (Some(c), Some(first)) = (st.fill, paths.first()) {
                match st.fill_style {
                    FillStyle::Solid => out.push(Prim::fill(first.pts.clone(), Paint::Rgb(c))),
                    FillStyle::Hachure => hachure(&mut out, &mut rng, st, &first.pts, c, -0.72),
                    FillStyle::Cross => {
                        hachure(&mut out, &mut rng, st, &first.pts, c, -0.72);
                        hachure(&mut out, &mut rng, st, &first.pts, c, 0.85);
                    }
                }
            }
            if let Some(key) = &e.image {
                out.push(Prim::Image { key: key.clone(), rect: *rect });
            }
            for p in &paths {
                stroke_path(&mut out, &mut rng, st, p);
            }
            if !e.text.is_empty() {
                let area = geom::text_rect(*shape, *rect);
                label = match shape {
                    ShapeKind::Text => {
                        let w = if *wrap { rect.width() + 0.5 } else { f32::INFINITY };
                        text_prims(ctx, &mut out, st, &e.text, *rect, Align2::LEFT_TOP, w)
                    }
                    ShapeKind::Card => {
                        let (title, body) = e.text.split_once('\n').unwrap_or((&e.text, ""));
                        let h = title_height(st);
                        let mut head = *rect;
                        head.max.y = head.min.y + h;
                        text_prims(ctx, &mut out, st, title, head, Align2::CENTER_CENTER, f32::INFINITY);
                        let body_area = Rect::from_min_max(rect.min + vec2(10.0, h + 6.0), rect.max);
                        text_prims(ctx, &mut out, st, body, body_area, Align2::LEFT_TOP, body_area.width());
                        *rect
                    }
                    ShapeKind::Actor | ShapeKind::Image => {
                        text_prims(ctx, &mut out, st, &e.text, area, Align2::CENTER_TOP, area.width())
                    }
                    _ => text_prims(ctx, &mut out, st, &e.text, area, Align2::CENTER_CENTER, area.width()),
                };
            }
        }
        Kind::Draw { pts } => {
            path = pts.clone();
            let mut smooth = geom::catmull(pts);
            if smooth.len() == 1 {
                smooth.push(smooth[0] + vec2(0.5, 0.5));
            }
            bounds = Rect::from_points(pts);
            let clean = Style { sketch: 0, width: st.width * 1.4, ..st.clone() };
            stroke_path(&mut out, &mut rng, &clean, &Path { pts: smooth, closed: false, smooth: true });
        }
        Kind::Connector(c) => {
            let (pts, smooth) = geom::connector_path(c, sa, sb);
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
                let mid = geom::along(&pts, 0.5);
                let area = Rect::from_center_size(mid, Vec2::ZERO);
                let mut t = vec![];
                label = text_prims(ctx, &mut t, st, &e.text, area, Align2::CENTER_CENTER, 220.0);
                let r = label.expand2(vec2(5.0, 1.0));
                let quad = vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
                out.push(Prim::fill(quad, Paint::Paper));
                out.extend(t);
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
        bounds = geom::rotated_aabb(bounds, rot.1, rot.0);
    }
    Cached { elem: e.clone(), sa, sb, path, prims: out, bounds, label, rot }
}

#[derive(Default)]
pub struct Scene {
    map: HashMap<Id, Cached>,
}

impl Scene {
    pub fn get(&self, id: Id) -> Option<&Cached> {
        self.map.get(&id)
    }

    /// Bangun ulang hanya elemen yang berubah (atau yang shape tempelannya berubah).
    pub fn update(&mut self, ctx: &Context, elems: &[Element]) {
        let shapes: HashMap<Id, Geo> = elems.iter().filter_map(|e| Some((e.id, e.geo()?))).collect();
        self.map.retain(|id, _| elems.iter().any(|e| e.id == *id));
        for e in elems {
            let find = |end: &End| end.bind.and_then(|b| shapes.get(&b.id).copied());
            let (sa, sb) = e.connector().map_or((None, None), |c| (find(&c.a), find(&c.b)));
            let fresh = self.map.get(&e.id).is_some_and(|c| c.sa == sa && c.sb == sb && c.elem == *e);
            if !fresh {
                self.map.insert(e.id, build(ctx, e, sa, sb));
            }
        }
    }

    pub fn bounds<'a>(&self, ids: impl IntoIterator<Item = &'a Id>) -> Option<Rect> {
        ids.into_iter().filter_map(|i| self.get(*i)).map(|c| c.bounds).reduce(|a, b| a.union(b))
    }
}

/// Balik terang-gelap tapi hue tetap, supaya diagram yang sama enak dilihat di mode gelap.
pub fn themed(c: Rgb, dark: bool) -> Color32 {
    let [r, g, b] = c;
    if !dark {
        return Color32::from_rgb(r, g, b);
    }
    let f = [r, g, b].map(|v| v as f32 / 255.0);
    let (max, min) = (f[0].max(f[1]).max(f[2]), f[0].min(f[1]).min(f[2]));
    let shift = (0.98 - (max + min) * 0.43) - (max + min) / 2.0;
    let l = (max + min) / 2.0 + shift;
    // Jaga saturasi HSL saat lightness digeser.
    let room = |l: f32| 1.0 - (2.0 * l - 1.0).abs();
    let k = (room(l) / room((max + min) / 2.0).max(0.02)).min(1.0);
    let mid = (max + min) / 2.0;
    let o = f.map(|v| ((l + (v - mid) * k).clamp(0.0, 1.0) * 255.0) as u8);
    Color32::from_rgb(o[0], o[1], o[2])
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    pub pan: Vec2,
    pub zoom: f32,
}

impl View {
    pub fn to_screen(self, p: Pos2) -> Pos2 {
        (p.to_vec2() * self.zoom + self.pan).to_pos2()
    }
    pub fn to_world(self, p: Pos2) -> Pos2 {
        ((p.to_vec2() - self.pan) / self.zoom).to_pos2()
    }
    pub fn rect(self, r: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(r.min), self.to_screen(r.max))
    }
}

pub fn paint(p: &Painter, c: &Cached, v: View, dark: bool, paper: Color32, skip_text: bool, tex: &Textures) {
    let alpha = c.elem.style.opacity;
    let col = |rgb: Rgb| themed(rgb, dark).gamma_multiply(alpha);
    for prim in &c.prims {
        match prim {
            Prim::Fill { pts, tris, paint } => {
                let color = match paint {
                    Paint::Rgb(c) => col(*c),
                    Paint::Paper => paper,
                };
                let mut m = Mesh::default();
                for q in pts {
                    m.colored_vertex(v.to_screen(*q), color);
                }
                m.indices = tris.clone();
                p.add(Shape::mesh(m));
            }
            Prim::Image { rect, key } => {
                let g = Geo { kind: ShapeKind::Image, rect: *rect, angle: c.rot.0 };
                let pts: Vec<Pos2> = g.outline().iter().map(|q| v.to_screen(*q)).collect();
                if let Some(t) = tex.get(key) {
                    let mut m = Mesh::with_texture(t.id());
                    let uv = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
                    for (pos, uv) in pts.into_iter().zip(uv) {
                        let color = Color32::WHITE.gamma_multiply(alpha);
                        m.vertices.push(egui::epaint::Vertex { pos, uv: uv.into(), color });
                    }
                    m.indices = vec![0, 1, 2, 0, 2, 3];
                    p.add(Shape::mesh(m));
                } else {
                    // Gambar rusak atau hilang: kotak silang, jangan diam-diam kosong.
                    let s = egui::Stroke::new(1.0, col([134, 142, 150]));
                    p.line_segment([pts[0], pts[2]], s);
                    p.line_segment([pts[1], pts[3]], s);
                    p.add(Shape::closed_line(pts, s));
                }
            }
            Prim::Stroke { pts, closed, width, color } => {
                p.add(PathShape {
                    points: pts.iter().map(|q| v.to_screen(*q)).collect(),
                    closed: *closed,
                    fill: Color32::TRANSPARENT,
                    stroke: PathStroke::new((width * v.zoom).max(0.6), col(*color)),
                });
            }
            Prim::Text { line, x, top, center, size, font, color, .. } => {
                let px = size * v.zoom;
                if !skip_text && px > 2.0 {
                    let id = FontId::new(px, family(*font));
                    let g = p.layout_no_wrap(line.clone(), id, col(*color));
                    let mut at = v.to_screen(pos2(*x, *top));
                    if *center {
                        at.x -= g.size().x / 2.0;
                    }
                    let (angle, pivot) = (c.rot.0, v.to_screen(c.rot.1));
                    let at = pivot + egui::emath::Rot2::from_angle(angle) * (at - pivot);
                    p.add(TextShape::new(at, g, col(*color)).with_angle(angle));
                }
            }
        }
    }
}
