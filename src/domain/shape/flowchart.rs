//! Simbol flowchart.
use super::figure::{Area, Figure, Path, arc, round_rect};
use egui::{Pos2, Rect, pos2, vec2};
use std::f32::consts::{FRAC_1_SQRT_2, PI, TAU};

/// Kemiringan sisi, supaya shape yang lebar tetap proporsional.
fn slant(a: &Area) -> f32 {
    (a.h * 0.35).min(a.w * 0.3)
}

/// Swimlane. Lajur yang sebenarnya digambar dari `Lanes`; ini cuma untuk palet.
pub fn pool(a: &Area) -> Figure {
    Figure::new(Path::polygon(a.corners()), a.label())
        .with(a.line(&[(0.2, 0.0), (0.2, 1.0)]))
        .with(a.line(&[(0.0, 0.33), (1.0, 0.33)]))
        .with(a.line(&[(0.0, 0.67), (1.0, 0.67)]))
}

pub fn decision(a: &Area) -> Figure {
    let pts = a.points(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)]);
    Figure::new(Path::polygon(pts), a.inset(a.w * 0.2, a.h * 0.2, a.h * 0.2))
}

pub fn input_output(a: &Area) -> Figure {
    let (r, k) = (a.r, slant(a));
    let pts = vec![pos2(r.min.x + k, r.min.y), r.right_top(), pos2(r.max.x - k, r.max.y), r.left_bottom()];
    Figure::new(Path::polygon(pts), a.inset((a.h * 0.3).min(a.w * 0.25), 4.0, 4.0))
}

pub fn preparation(a: &Area) -> Figure {
    let (r, k) = (a.r, slant(a));
    let pts = vec![
        pos2(r.min.x + k, r.min.y),
        pos2(r.max.x - k, r.min.y),
        r.right_center(),
        pos2(r.max.x - k, r.max.y),
        pos2(r.min.x + k, r.max.y),
        r.left_center(),
    ];
    Figure::new(Path::polygon(pts), a.inset((a.h * 0.3).min(a.w * 0.25), 4.0, 4.0))
}

pub fn subprocess(a: &Area) -> Figure {
    let (r, k) = (a.r, (a.w * 0.1).min(14.0));
    let bar = |x: f32| Path::line(vec![pos2(x, r.min.y), pos2(x, r.max.y)]);
    Figure::new(Path::polygon(a.corners()), a.inset(k + 5.0, 4.0, 4.0))
        .with(bar(r.min.x + k))
        .with(bar(r.max.x - k))
}

/// Kertas dengan tepi bawah bergelombang, di dalam kotak `r`.
fn paper(r: Rect, k: f32) -> Vec<Pos2> {
    let mut v = vec![r.left_top(), r.right_top()];
    v.extend((0..=24).map(|i| {
        let t = i as f32 / 24.0;
        pos2(r.max.x - r.width() * t, r.max.y - k - k * (t * TAU).sin())
    }));
    v
}

pub fn document(a: &Area) -> Figure {
    let k = Area::notch(a.h, 16.0);
    Figure::new(Path::polygon(paper(a.r, k)), a.inset(8.0, 4.0, k * 1.6))
}

pub fn documents(a: &Area) -> Figure {
    let d = vec2(a.w * 0.06, a.h * 0.09);
    let k = Area::notch(a.h, 16.0);
    let front = Rect::from_min_max(a.r.min + vec2(0.0, d.y * 2.0), a.r.max - vec2(d.x * 2.0, 0.0));
    // Kertas di belakang cuma kelihatan tepi atas dan kanannya.
    let behind = |n: f32| {
        let (min, right) = (front.min + vec2(d.x, -d.y) * n, front.max.x + d.x * n);
        let bottom = front.max.y - k - d.y * n;
        let inner = pos2(min.x, min.y + d.y);
        Path::line(vec![inner, min, pos2(right, min.y), pos2(right, bottom), pos2(right - d.x, bottom)])
    };
    let label = Rect::from_min_max(front.min + vec2(8.0, 4.0), front.max - vec2(8.0, k * 1.6));
    Figure::new(Path::polygon(paper(front, k)), label).with(behind(1.0)).with(behind(2.0))
}

pub fn terminator(a: &Area) -> Figure {
    let radius = a.w.min(a.h) / 2.0 - 0.01;
    Figure::new(Path::blob(round_rect(a.r, radius)), a.inset(radius * 0.6, 4.0, 4.0))
}

pub fn manual_input(a: &Area) -> Figure {
    let shape = a.polygon(&[(0.0, 0.28), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]);
    Figure::new(shape, a.inset(8.0, a.h * 0.24, 4.0))
}

pub fn manual_operation(a: &Area) -> Figure {
    let shape = a.polygon(&[(0.0, 0.0), (1.0, 0.0), (0.82, 1.0), (0.18, 1.0)]);
    Figure::new(shape, a.inset(a.w * 0.14, 4.0, 4.0))
}

/// Sisi kanan melengkung setengah lingkaran.
fn bulge(a: &Area) -> (Pos2, f32) {
    let k = (a.h / 2.0).min(a.w * 0.45);
    (pos2(a.r.max.x - k, a.c.y), k)
}

pub fn delay(a: &Area) -> Figure {
    let (c, k) = bulge(a);
    let mut pts = vec![a.r.left_bottom(), a.r.left_top()];
    pts.extend(arc(c, k, a.h / 2.0, -PI / 2.0, PI / 2.0, 24));
    let mut label = a.label();
    label.max.x -= k * 0.3;
    Figure::new(Path::polygon(pts), label)
}

pub fn display(a: &Area) -> Figure {
    let (c, k) = bulge(a);
    let left = a.w * 0.16;
    let mut pts =
        vec![pos2(a.r.min.x + left, a.r.max.y), a.r.left_center(), pos2(a.r.min.x + left, a.r.min.y)];
    pts.extend(arc(pos2(c.x + k * 0.5, c.y), k * 0.5, a.h / 2.0, -PI / 2.0, PI / 2.0, 24));
    Figure::new(Path::polygon(pts), a.inset(left, 4.0, 4.0))
}

pub fn internal_storage(a: &Area) -> Figure {
    let k = Area::notch(a.w.min(a.h), 14.0);
    let (x, y) = (a.r.min.x + k, a.r.min.y + k);
    Figure::new(
        Path::polygon(a.corners()),
        Rect::from_min_max(pos2(x + 4.0, y + 3.0), a.r.max - vec2(6.0, 4.0)),
    )
    .with(Path::line(vec![pos2(x, a.r.min.y), pos2(x, a.r.max.y)]))
    .with(Path::line(vec![pos2(a.r.min.x, y), pos2(a.r.max.x, y)]))
}

pub fn punched_card(a: &Area) -> Figure {
    let (r, k) = (a.r, a.w.min(a.h) * 0.25);
    let pts = vec![
        pos2(r.min.x + k, r.min.y),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        pos2(r.min.x, r.min.y + k),
    ];
    Figure::new(Path::polygon(pts), a.label())
}

pub fn merge(a: &Area) -> Figure {
    Figure::new(a.polygon(&[(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)]), a.inset(a.w * 0.22, 4.0, a.h * 0.42))
}

pub fn on_page(a: &Area) -> Figure {
    Figure::new(a.oval(0.5, 0.5, 0.5, 0.5), a.inset(a.w * 0.14, a.h * 0.14, a.h * 0.14))
}

pub fn junction(a: &Area) -> Figure {
    let (lo, hi) = (0.5 - FRAC_1_SQRT_2 / 2.0, 0.5 + FRAC_1_SQRT_2 / 2.0);
    Figure::icon(a.oval(0.5, 0.5, 0.5, 0.5))
        .with(a.line(&[(lo, lo), (hi, hi)]))
        .with(a.line(&[(lo, hi), (hi, lo)]))
}

pub fn or(a: &Area) -> Figure {
    Figure::icon(a.oval(0.5, 0.5, 0.5, 0.5))
        .with(a.line(&[(0.5, 0.0), (0.5, 1.0)]))
        .with(a.line(&[(0.0, 0.5), (1.0, 0.5)]))
}

pub fn off_page(a: &Area) -> Figure {
    let shape = a.polygon(&[(0.0, 0.0), (1.0, 0.0), (1.0, 0.62), (0.5, 1.0), (0.0, 0.62)]);
    Figure::new(shape, a.inset(6.0, 4.0, a.h * 0.3))
}
