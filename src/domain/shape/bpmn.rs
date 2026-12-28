//! Notasi BPMN 2.0: kejadian, pekerjaan, gerbang, dan data.
use super::figure::{Area, Figure, Path, arc, ellipse, round_rect};
use egui::{Pos2, Rect, pos2, vec2};
use std::f32::consts::{PI, TAU};

/// Lingkaran yang menyusut `by` dari tepinya.
fn ring(a: &Area, by: f32) -> Path {
    Path::blob(ellipse(a.c, (a.w / 2.0 - by).max(1.0), (a.h / 2.0 - by).max(1.0), 40))
}

fn smaller(a: &Area) -> f32 {
    a.w.min(a.h)
}

fn envelope(r: Rect) -> [Path; 2] {
    let fold = pos2(r.center().x, r.min.y + r.height() * 0.55);
    [Path::polygon(Area::new(r, 0.0).corners()), Path::line(vec![r.left_top(), fold, r.right_top()])]
}

fn add(mut f: Figure, more: impl IntoIterator<Item = Path>) -> Figure {
    f.strokes.extend(more);
    f
}

pub fn start(a: &Area) -> Figure {
    Figure::icon(ring(a, 0.0))
}

pub fn message_start(a: &Area) -> Figure {
    let size = vec2(0.5, 0.34) * smaller(a);
    add(start(a), envelope(Rect::from_center_size(a.c, size)))
}

pub fn timer_start(a: &Area) -> Figure {
    let r = smaller(a) * 0.32;
    let marks = (0..12).map(|i| {
        let d = egui::Vec2::angled(i as f32 / 12.0 * TAU);
        Path::line(vec![a.c + d * r * 0.82, a.c + d * r])
    });
    let hands = Path::line(vec![a.c + vec2(0.12, -0.7) * r, a.c, a.c + vec2(0.5, 0.0) * r]);
    add(add(start(a), [Path::blob(ellipse(a.c, r, r, 32)), hands]), marks)
}

/// Dua lingkaran.
pub fn intermediate(a: &Area) -> Figure {
    start(a).with(ring(a, smaller(a) * 0.08))
}

/// Garis tepi tebal, jadi digambar berlapis.
pub fn end(a: &Area) -> Figure {
    add(start(a), [1.5, 3.0, 4.5].map(|by| ring(a, by)))
}

pub fn terminate(a: &Area) -> Figure {
    let r = smaller(a) * 0.27;
    let filled = (0..).map(|i| r - i as f32 * 1.5).take_while(|r| *r > 0.5);
    add(end(a), filled.map(|r| Path::blob(ellipse(a.c, r, r, 28))))
}

fn frame(a: &Area) -> Path {
    Path::blob(round_rect(a.r, (smaller(a) * 0.14).min(12.0)))
}

pub fn task(a: &Area) -> Figure {
    Figure::new(frame(a), a.label())
}

/// Tempat penanda jenis pekerjaan di pojok kiri atas.
fn marker(a: &Area) -> Area {
    let k = (smaller(a) * 0.24).min(20.0);
    Area::new(Rect::from_min_size(a.r.min + vec2(7.0, 6.0), vec2(k, k)), 0.0)
}

fn marked(a: &Area, m: &Area) -> Figure {
    Figure::new(frame(a), a.inset(9.0, (m.h + 4.0).min(a.h * 0.3), 6.0))
}

pub fn user_task(a: &Area) -> Figure {
    let m = marker(a);
    let body: Vec<Pos2> = arc(m.at(0.5, 1.0), m.w * 0.46, m.h * 0.48, PI, TAU, 16).collect();
    add(marked(a, &m), [m.oval(0.5, 0.26, 0.24, 0.24), Path::polygon(body)])
}

pub fn service_task(a: &Area) -> Figure {
    let m = marker(a);
    add(marked(a, &m), super::software::gear(&m).strokes)
}

/// Tanda plus di bawah: di dalamnya masih ada proses lain.
pub fn collapsed(a: &Area) -> Figure {
    let k = (smaller(a) * 0.2).min(16.0);
    let r = Rect::from_min_size(pos2(a.c.x - k / 2.0, a.r.max.y - k), vec2(k, k));
    let box_ = Area::new(r, 0.0);
    Figure::new(frame(a), a.inset(9.0, 6.0, k + 2.0))
        .with(Path::polygon(box_.corners()))
        .with(box_.line(&[(0.5, 0.2), (0.5, 0.8)]))
        .with(box_.line(&[(0.2, 0.5), (0.8, 0.5)]))
}

fn gateway(a: &Area) -> Figure {
    Figure::icon(a.polygon(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)]))
}

pub fn exclusive(a: &Area) -> Figure {
    gateway(a).with(a.line(&[(0.36, 0.34), (0.64, 0.66)])).with(a.line(&[(0.64, 0.34), (0.36, 0.66)]))
}

pub fn parallel(a: &Area) -> Figure {
    gateway(a).with(a.line(&[(0.5, 0.26), (0.5, 0.74)])).with(a.line(&[(0.26, 0.5), (0.74, 0.5)]))
}

pub fn inclusive(a: &Area) -> Figure {
    gateway(a).with(a.oval(0.5, 0.5, 0.21, 0.21)).with(a.oval(0.5, 0.5, 0.19, 0.19))
}

pub fn event_gateway(a: &Area) -> Figure {
    let five = |i: usize| Pos2::ZERO + egui::Vec2::angled(-PI / 2.0 + i as f32 / 5.0 * TAU);
    let star = (0..5).map(|i| a.at(0.5 + five(i).x * 0.11, 0.5 + five(i).y * 0.11)).collect();
    gateway(a).with(a.oval(0.5, 0.5, 0.24, 0.24)).with(a.oval(0.5, 0.5, 0.19, 0.19)).with(Path::polygon(star))
}

pub fn data_object(a: &Area) -> Figure {
    let (r, k) = (a.r, smaller(a) * 0.3);
    let (x, y) = (r.max.x - k, r.min.y + k);
    let pts = vec![r.left_top(), pos2(x, r.min.y), pos2(r.max.x, y), r.right_bottom(), r.left_bottom()];
    Figure::icon(Path::polygon(pts)).with(Path::line(vec![pos2(x, r.min.y), pos2(x, y), pos2(r.max.x, y)]))
}

pub fn message(a: &Area) -> Figure {
    let [body, flap] = envelope(a.r);
    Figure::icon(body).with(flap)
}

/// Kurung di kiri, sisanya terbuka.
pub fn annotation(a: &Area) -> Figure {
    let x = (a.w * 0.12).min(14.0);
    let (r, open) = (a.r, a.r.min.x + x);
    let pts = vec![pos2(open, r.min.y), r.left_top(), r.left_bottom(), pos2(open, r.max.y)];
    let label = Rect::from_min_max(r.min + vec2(9.0, 4.0), r.max - vec2(4.0, 4.0));
    Figure::new(Path::line(pts), label).bounded_by(a.corners())
}
