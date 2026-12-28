//! Bentuk dasar.
use super::figure::{Area, Figure, Label, Path, ellipse as ring, round_rect};
use egui::pos2;
use std::f32::consts::{PI, TAU};

pub fn rect(a: &Area) -> Figure {
    Figure::new(Path::polygon(a.corners()), a.label())
}

pub fn rounded(a: &Area) -> Figure {
    Figure::new(Path::blob(round_rect(a.r, (a.w.min(a.h) * 0.25).min(18.0))), a.label())
}

pub fn ellipse(a: &Area) -> Figure {
    let label = a.inset(a.w * 0.14, a.h * 0.12, a.h * 0.12);
    Figure::new(Path::blob(ring(a.c, a.w / 2.0, a.h / 2.0, 64)), label)
}

pub fn triangle(a: &Area) -> Figure {
    let pts = a.points(&[(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)]);
    Figure::new(Path::polygon(pts), a.inset(a.w * 0.22, a.h * 0.42, 4.0))
}

/// Tanpa garis sama sekali: teks lepas.
pub fn bare(a: &Area) -> Figure {
    Figure { outline: a.corners(), strokes: vec![], label: Label::Inside(a.r) }
}

pub fn image(a: &Area) -> Figure {
    Figure { label: Label::Below, ..bare(a) }
}

pub fn trapezoid(a: &Area) -> Figure {
    Figure::new(a.polygon(&[(0.2, 0.0), (0.8, 0.0), (1.0, 1.0), (0.0, 1.0)]), a.inset(a.w * 0.16, 4.0, 4.0))
}

pub fn pentagon(a: &Area) -> Figure {
    let shape = a.polygon(&[(0.5, 0.0), (1.0, 0.38), (0.81, 1.0), (0.19, 1.0), (0.0, 0.38)]);
    Figure::new(shape, a.inset(a.w * 0.17, a.h * 0.28, a.h * 0.06))
}

pub fn octagon(a: &Area) -> Figure {
    const K: f32 = 0.293;
    let shape = a.polygon(&[
        (K, 0.0),
        (1.0 - K, 0.0),
        (1.0, K),
        (1.0, 1.0 - K),
        (1.0 - K, 1.0),
        (K, 1.0),
        (0.0, 1.0 - K),
        (0.0, K),
    ]);
    Figure::new(shape, a.inset(a.w * 0.12, a.h * 0.14, a.h * 0.14))
}

pub fn star(a: &Area) -> Figure {
    let pts = (0..10).map(|i| {
        let (t, k) = (i as f32 / 10.0 * TAU - PI / 2.0, if i % 2 == 0 { 0.5 } else { 0.23 });
        a.at(0.5 + t.cos() * k, 0.5 + t.sin() * k)
    });
    Figure::new(Path::polygon(pts.collect()), a.inset(a.w * 0.28, a.h * 0.34, a.h * 0.28))
}

pub fn heart(a: &Area) -> Figure {
    // Titik yang terlalu rapat di dua lancipnya bikin sambungan garis jadi duri.
    let crowded = |i: &usize| !i.is_multiple_of(32) && (*i as f32 / 64.0 * TAU).sin().abs() < 0.35;
    let pts = (0..64).filter(|i| !crowded(i)).map(|i| {
        let t = i as f32 / 64.0 * TAU;
        let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
        a.at(0.5 + t.sin().powi(3) / 2.0, (11.93 - y) / 28.93)
    });
    Figure::new(Path::blob(pts.collect()), a.inset(a.w * 0.17, a.h * 0.2, a.h * 0.34))
}

pub fn plus(a: &Area) -> Figure {
    const K: f32 = 0.3;
    const L: f32 = 1.0 - K;
    let shape = a.polygon(&[
        (K, 0.0),
        (L, 0.0),
        (L, K),
        (1.0, K),
        (1.0, L),
        (L, L),
        (L, 1.0),
        (K, 1.0),
        (K, L),
        (0.0, L),
        (0.0, K),
        (K, K),
    ]);
    Figure::new(shape, a.inset(6.0, a.h * K, a.h * K))
}

/// Panjang kepala panah, dalam pecahan lebar.
fn head(a: &Area) -> f32 {
    (a.h * 0.5 / a.w.max(0.1)).min(0.45)
}

pub fn block_arrow(a: &Area) -> Figure {
    let x = 1.0 - head(a);
    let shape = a.polygon(&[(0.0, 0.25), (x, 0.25), (x, 0.0), (1.0, 0.5), (x, 1.0), (x, 0.75), (0.0, 0.75)]);
    Figure::new(shape, a.inset(6.0, a.h * 0.25, a.h * 0.25))
}

pub fn double_arrow(a: &Area) -> Figure {
    let (l, r) = (head(a), 1.0 - head(a));
    let shape = a.polygon(&[
        (0.0, 0.5),
        (l, 0.0),
        (l, 0.25),
        (r, 0.25),
        (r, 0.0),
        (1.0, 0.5),
        (r, 1.0),
        (r, 0.75),
        (l, 0.75),
        (l, 1.0),
    ]);
    Figure::new(shape, a.inset(a.w * l * 0.5, a.h * 0.25, a.h * 0.25))
}

pub fn chevron(a: &Area) -> Figure {
    let k = head(a) * 0.8;
    let shape = a.polygon(&[(0.0, 0.0), (1.0 - k, 0.0), (1.0, 0.5), (1.0 - k, 1.0), (0.0, 1.0), (k, 0.5)]);
    Figure::new(shape, a.inset(a.w * k, 4.0, 4.0))
}

pub fn step(a: &Area) -> Figure {
    let k = head(a) * 0.8;
    let mut label = a.label();
    label.max.x -= a.w * k * 0.5;
    Figure::new(a.polygon(&[(0.0, 0.0), (1.0 - k, 0.0), (1.0, 0.5), (1.0 - k, 1.0), (0.0, 1.0)]), label)
}

/// Balon obrolan; ekornya di kiri bawah.
pub fn speech(a: &Area) -> Figure {
    let bubble = a.inset(0.0, 0.0, a.h * 0.22);
    let mut pts = round_rect(bubble, (bubble.width().min(bubble.height()) * 0.25).min(16.0));
    // Sudut ketiga berawal di kiri bawah, jadi ekornya disisipkan sebelum itu.
    let corner = pts.len() / 2;
    pts.splice(
        corner..corner,
        [pos2(a.at(0.42, 0.0).x, bubble.max.y), a.at(0.2, 1.0), pos2(a.at(0.26, 0.0).x, bubble.max.y)],
    );
    Figure::new(Path::polygon(pts), a.inset(9.0, 6.0, a.h * 0.22 + 6.0))
}
