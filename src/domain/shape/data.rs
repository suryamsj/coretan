//! Penyimpanan dan struktur data.
use super::figure::{Area, Figure, Path, arc, round_rect};
use egui::pos2;
use std::f32::consts::{PI, TAU};

pub fn database(a: &Area) -> Figure {
    let (r, k) = (a.r, Area::notch(a.h, 18.0));
    let (top, bottom) = (pos2(a.c.x, r.min.y + k), pos2(a.c.x, r.max.y - k));
    let side = arc(top, a.w / 2.0, k, PI, TAU, 24).chain(arc(bottom, a.w / 2.0, k, 0.0, PI, 24)).collect();
    Figure::new(Path::blob(side), a.inset(8.0, k * 2.0, k * 0.5))
        .with(Path::curve(arc(top, a.w / 2.0, k, PI, 0.0, 24).collect()))
}

pub fn queue(a: &Area) -> Figure {
    let (r, k) = (a.r, Area::notch(a.w, 18.0));
    let (left, right) = (pos2(r.min.x + k, a.c.y), pos2(r.max.x - k, a.c.y));
    let half = PI / 2.0;
    let side = arc(right, k, a.h / 2.0, -half, half, 24)
        .chain(arc(left, k, a.h / 2.0, half, PI * 1.5, 24))
        .collect();
    Figure::new(Path::blob(side), a.inset(k * 1.6, 4.0, 4.0))
        .with(Path::curve(arc(right, k, a.h / 2.0, -half, -PI * 1.5, 24).collect()))
}

pub fn table(a: &Area) -> Figure {
    let y = (a.r.min.y + a.title).min(a.r.max.y - 2.0);
    Figure::new(Path::blob(round_rect(a.r, (a.w.min(a.h) * 0.25).min(7.0))), a.label())
        .with(Path::line(vec![pos2(a.r.min.x, y), pos2(a.r.max.x, y)]))
}

pub fn stored_data(a: &Area) -> Figure {
    let (r, k) = (a.r, Area::notch(a.w, 18.0));
    // Dua sisinya melengkung ke arah yang sama.
    let bend = |x: f32, t: f32| pos2(x - k * 4.0 * t * (1.0 - t), r.min.y + a.h * t);
    let steps = || (0..=20).map(|i| i as f32 / 20.0);
    let left = steps().rev().map(|t| bend(r.min.x + k, t));
    let pts = left.chain(steps().map(|t| bend(r.max.x, t))).collect();
    Figure::new(Path::polygon(pts), a.inset(k * 1.2, 4.0, 4.0))
}

/// Tabung dengan tiga lapis, misalnya untuk replika atau data warehouse.
pub fn stack(a: &Area) -> Figure {
    let k = Area::notch(a.h, 18.0);
    let step = (a.h - k * 2.0) / 3.0;
    let band = |n: f32| {
        let c = pos2(a.c.x, a.r.min.y + k + step * n);
        Path::curve(arc(c, a.w / 2.0, k, PI, 0.0, 24).collect())
    };
    let base = database(a);
    Figure::icon(Path::blob(base.outline)).with(band(0.0)).with(band(1.0)).with(band(2.0))
}

pub fn bucket(a: &Area) -> Figure {
    let k = a.h * 0.12;
    let rim = pos2(a.c.x, a.r.min.y + k);
    let mut pts: Vec<_> = arc(rim, a.w / 2.0, k, PI, TAU, 24).collect();
    pts.extend(arc(a.at(0.5, 0.92), a.w * 0.34, a.h * 0.08, 0.0, PI, 16));
    Figure::new(Path::polygon(pts), a.inset(a.w * 0.14, k * 2.0, a.h * 0.08))
        .with(Path::curve(arc(rim, a.w / 2.0, k, PI, 0.0, 24).collect()))
}

pub fn folder(a: &Area) -> Figure {
    let shape = a.polygon(&[(0.0, 0.0), (0.36, 0.0), (0.46, 0.15), (1.0, 0.15), (1.0, 1.0), (0.0, 1.0)]);
    Figure::new(shape, a.inset(9.0, a.h * 0.3, 6.0)).with(a.line(&[(0.0, 0.28), (1.0, 0.28)]))
}

pub fn file(a: &Area) -> Figure {
    let k = a.w.min(a.h) * 0.3;
    let (r, fold) = (a.r, pos2(a.r.max.x - k, a.r.min.y + k));
    let pts =
        vec![r.left_top(), pos2(fold.x, r.min.y), pos2(r.max.x, fold.y), r.right_bottom(), r.left_bottom()];
    Figure::icon(Path::polygon(pts))
        .with(Path::line(vec![pos2(fold.x, r.min.y), fold, pos2(r.max.x, fold.y)]))
        .with(a.line(&[(0.2, 0.5), (0.8, 0.5)]))
        .with(a.line(&[(0.2, 0.66), (0.8, 0.66)]))
        .with(a.line(&[(0.2, 0.82), (0.55, 0.82)]))
}
