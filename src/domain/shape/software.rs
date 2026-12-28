//! UML dan bagian-bagian perangkat lunak.
use super::figure::{Area, Figure, Label, Path, ellipse};
use egui::{Pos2, Rect, pos2, vec2};
use std::f32::consts::TAU;

fn corners(r: Rect) -> Vec<Pos2> {
    Area::new(r, 0.0).corners()
}

pub fn actor(a: &Area) -> Figure {
    let (r, x) = (a.r, a.c.x);
    let head = (a.h * 0.16).min(a.w * 0.35);
    let (neck, hip) = (r.min.y + head * 2.0, r.min.y + a.h * 0.66);
    Figure {
        outline: a.corners(),
        strokes: vec![
            Path::blob(ellipse(pos2(x, r.min.y + head), head, head, 32)),
            Path::line(vec![pos2(x, neck), pos2(x, hip)]),
            Path::line(a.points(&[(0.0, 0.44), (1.0, 0.44)])),
            Path::line(vec![pos2(x, hip), a.at(0.1, 1.0)]),
            Path::line(vec![pos2(x, hip), a.at(0.9, 1.0)]),
        ],
        label: Label::Below,
    }
}

pub fn note(a: &Area) -> Figure {
    let (r, k) = (a.r, (a.w.min(a.h) * 0.22).min(22.0));
    let fold = pos2(r.max.x - k, r.min.y + k);
    let pts =
        vec![r.left_top(), pos2(fold.x, r.min.y), pos2(r.max.x, fold.y), r.right_bottom(), r.left_bottom()];
    Figure::new(Path::polygon(pts), a.label()).with(Path::line(vec![
        pos2(fold.x, r.min.y),
        fold,
        pos2(r.max.x, fold.y),
    ]))
}

pub fn package(a: &Area) -> Figure {
    let tab = (a.h * 0.2).min(24.0);
    let (r, y, x) = (a.r, a.r.min.y + tab, a.at(0.4, 0.0).x);
    let pts =
        vec![r.left_top(), pos2(x, r.min.y), pos2(x, y), pos2(r.max.x, y), r.right_bottom(), r.left_bottom()];
    Figure::new(Path::polygon(pts), a.inset(9.0, tab + 6.0, 6.0))
        .with(Path::line(vec![pos2(r.min.x, y), pos2(x, y)]))
}

pub fn component(a: &Area) -> Figure {
    let k = (a.w.min(a.h) * 0.2).min(18.0);
    let min = pos2(a.r.max.x - k * 1.8, a.r.min.y + k * 0.5);
    let plug = |x: f32, y: f32, w: f32, h: f32| {
        let p = min + vec2(x, y) * k;
        Path::polygon(corners(Rect::from_min_size(p, vec2(w, h) * k)))
    };
    Figure::new(Path::polygon(a.corners()), a.inset(9.0, k * 0.8, 6.0))
        .with(plug(0.2, 0.0, 1.0, 1.3))
        .with(plug(-0.1, 0.25, 0.6, 0.28))
        .with(plug(-0.1, 0.78, 0.6, 0.28))
}

pub fn cube(a: &Area) -> Figure {
    let (r, k) = (a.r, (a.w.min(a.h) * 0.18).min(24.0));
    let corner = pos2(r.max.x - k, r.min.y + k);
    let pts = vec![
        pos2(r.min.x, corner.y),
        pos2(r.min.x + k, r.min.y),
        r.right_top(),
        pos2(r.max.x, r.max.y - k),
        pos2(corner.x, r.max.y),
        r.left_bottom(),
    ];
    let front = Rect::from_min_max(pos2(r.min.x, corner.y), pos2(corner.x, r.max.y));
    Figure::new(Path::polygon(pts), front.shrink2(vec2(8.0, 4.0)))
        .with(Path::line(vec![front.left_top(), corner, pos2(corner.x, r.max.y)]))
        .with(Path::line(vec![corner, r.right_top()]))
}

/// Jendela aplikasi: kerangka dan tinggi baris judulnya.
fn window(a: &Area) -> (Path, f32) {
    (a.panel(0.0, 0.0, 1.0, 1.0), (a.h * 0.2).min(24.0))
}

pub fn browser(a: &Area) -> Figure {
    let (frame, bar) = window(a);
    let (x, y) = (a.r.min.x, a.r.min.y);
    let mut f = Figure::new(frame, a.inset(9.0, bar + 6.0, 6.0))
        .with(Path::line(vec![pos2(x, y + bar), pos2(a.r.max.x, y + bar)]));
    for i in 0..3 {
        let c = pos2(x + bar * (0.55 + 0.45 * i as f32), y + bar / 2.0);
        f = f.with(Path::blob(ellipse(c, bar * 0.12, bar * 0.12, 16)));
    }
    let left = x + bar * 2.1;
    if left < a.r.max.x - bar {
        let field =
            Rect::from_min_max(pos2(left, y + bar * 0.25), pos2(a.r.max.x - bar * 0.5, y + bar * 0.75));
        f = f.with(Path::polygon(corners(field)));
    }
    f
}

pub fn terminal(a: &Area) -> Figure {
    let (frame, bar) = window(a);
    let (x, y, k) = (a.r.min.x + bar * 0.6, a.r.min.y + bar * 1.6, bar * 0.35);
    Figure::new(frame, a.inset(9.0, bar * 2.4, 6.0))
        .with(Path::line(vec![pos2(a.r.min.x, a.r.min.y + bar), pos2(a.r.max.x, a.r.min.y + bar)]))
        .with(Path::line(vec![pos2(x, y), pos2(x + k, y + k), pos2(x, y + k * 2.0)]))
        .with(Path::line(vec![pos2(x + k * 1.6, y + k * 2.0), pos2(x + k * 3.6, y + k * 2.0)]))
}

pub fn gear(a: &Area) -> Figure {
    const TEETH: usize = 8;
    let tooth = [(-0.28, 0.38), (-0.17, 0.5), (0.17, 0.5), (0.28, 0.38)];
    let pts = (0..TEETH).flat_map(|i| {
        tooth.map(|(off, radius)| {
            let t = (i as f32 + off) / TEETH as f32 * TAU;
            a.at(0.5 + t.cos() * radius, 0.5 + t.sin() * radius)
        })
    });
    Figure::icon(Path::polygon(pts.collect())).with(a.oval(0.5, 0.5, 0.17, 0.17))
}

/// Tinggi kotak nama di atas garis hidup.
pub fn lifeline_head(r: Rect) -> f32 {
    (r.height() * 0.4).min(50.0)
}

/// Peserta di sequence diagram: kotak nama, lalu garis putus-putus ke bawah.
pub fn lifeline(a: &Area) -> Figure {
    let (r, h) = (a.r, lifeline_head(a.r));
    let head = Rect::from_min_max(r.min, pos2(r.max.x, r.min.y + h));
    let half = 1f32.min(a.w / 4.0);
    let outline = vec![
        head.left_top(),
        head.right_top(),
        head.right_bottom(),
        pos2(a.c.x + half, head.max.y),
        pos2(a.c.x + half, r.max.y),
        pos2(a.c.x - half, r.max.y),
        pos2(a.c.x - half, head.max.y),
        head.left_bottom(),
    ];
    let corners = vec![head.left_top(), head.right_top(), head.right_bottom(), head.left_bottom()];
    let label = head.shrink2(vec2(6.0, 3.0));
    let mut f = Figure::new(Path::polygon(corners), label).bounded_by(outline);
    let mut y = head.max.y;
    while y < r.max.y {
        f = f.with(Path::line(vec![pos2(a.c.x, y), pos2(a.c.x, (y + 8.0).min(r.max.y))]));
        y += 14.0;
    }
    f
}
