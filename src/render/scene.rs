//! Element jadi daftar primitif gambar. Dipakai bareng oleh kanvas dan export,
//! jadi hasil export selalu sama persis dengan yang di layar.
use super::rough::{Rng, hachure, stroke_path};
use super::text::text_prims;
use crate::domain::geometry::{self, Geo};
use crate::domain::*;
use egui::{Align2, Context, Pos2, Rect, Vec2, vec2};
use std::collections::HashMap;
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
    },
}

impl Prim {
    fn fill(pts: Vec<Pos2>, paint: Paint) -> Self {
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

type Target = Option<Geo>;

pub struct Cached {
    pub elem: Element,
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

/// Tinggi baris judul shape `Card`.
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
            let paths = shape.strokes(*rect, title_height(st));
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
                let area = shape.label_rect(*rect);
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
                    k if k.label_below() => {
                        text_prims(ctx, &mut out, st, &e.text, area, Align2::CENTER_TOP, area.width())
                    }
                    _ => text_prims(ctx, &mut out, st, &e.text, area, Align2::CENTER_CENTER, area.width()),
                };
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
            let (pts, smooth) = geometry::connector_path(c, sa, sb);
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
        bounds = geometry::rotated_aabb(bounds, rot.1, rot.0);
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
