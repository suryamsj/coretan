//! Ikon digambar langsung, jadi nggak butuh file aset.
use crate::domain::{Dash, FillStyle, Font, Route, ShapeKind};
use crate::render::text::{bold, family};
use egui::{Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2, vec2};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icon {
    Select,
    Hand,
    Arrow,
    Line,
    Draw,
    Eraser,
    Shape(ShapeKind),
    Lock,
    /// Dua mata rantai.
    Link,
    RightSidebar,
    /// Dua penggeser.
    Settings,
    /// Tingkat coretan, 0 = rapi.
    Look(u8),
    Fill(FillStyle),
    /// Tebal garis; 0 = tanpa garis.
    Width(f32),
    Dash(Dash),
    Font(Font),
    Route(Route),
    RotateLeft,
    RotateRight,
    /// -2 paling belakang sampai 2 paling depan.
    Order(i32),
    /// Rata -1/0/1, mendatar atau tegak.
    Align {
        vertical: bool,
        at: i32,
    },
    Distribute {
        vertical: bool,
    },
    /// Rapikan otomatis ke bawah, atau ke kanan.
    Tidy {
        down: bool,
    },
    Group,
    Ungroup,
    Duplicate,
    Delete,
    Menu,
    /// Laci semua bentuk.
    Shapes,
    Play,
    Pause,
    Close,
    Help,
    /// Garis denyut, untuk simulasi.
    Pulse,
    /// Lembar bertulisan.
    Notes,
    Heading,
    Bold,
    Italic,
    Strike,
    Bullets,
    Numbers,
    Checks,
    Tick,
    Quote,
    Divider,
    Plus,
    Minus,
    Fit,
    /// Auto layout ke bawah atau ke kanan.
    Stack {
        down: bool,
    },
    /// Isi dibikin sama lebar, atau sama tinggi.
    Stretch {
        down: bool,
    },
}

/// Pena dengan koordinat 0..1 di dalam kotak ikon.
struct Pen<'a> {
    p: &'a Painter,
    r: Rect,
    s: Stroke,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.r.min + self.r.size() * vec2(x, y)
    }
    fn points(&self, pts: &[(f32, f32)]) -> Vec<Pos2> {
        pts.iter().map(|q| self.at(q.0, q.1)).collect()
    }
    fn line(&self, pts: &[(f32, f32)]) {
        self.p.line(self.points(pts), self.s);
    }
    fn thick(&self, pts: &[(f32, f32)], width: f32) {
        self.p.line(self.points(pts), Stroke::new(width, self.s.color));
    }
    fn closed(&self, pts: &[(f32, f32)]) {
        self.p.add(Shape::closed_line(self.points(pts), self.s));
    }
    fn solid(&self, x: f32, y: f32, w: f32, h: f32) {
        self.p.rect_filled(Rect::from_min_max(self.at(x, y), self.at(x + w, y + h)), 1.0, self.s.color);
    }
    fn frame(&self, x: f32, y: f32, w: f32, h: f32) {
        self.closed(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)]);
    }
    /// Busur dari `from` sejauh `sweep`, dalam putaran penuh.
    fn arc(&self, c: (f32, f32), radius: f32, from: f32, sweep: f32) {
        let pts: Vec<_> = (0..=20)
            .map(|i| {
                let t = (from + sweep * i as f32 / 20.0) * TAU;
                (c.0 + radius * t.cos(), c.1 + radius * t.sin())
            })
            .collect();
        self.line(&pts);
    }
    fn dot(&self, x: f32, y: f32, radius: f32) {
        self.p.circle_filled(self.at(x, y), radius, self.s.color);
    }
}

pub fn paint(p: &Painter, icon: Icon, r: Rect, color: Color32) {
    let pen = Pen { p, r, s: Stroke::new(1.4, color) };
    match icon {
        Icon::Select => pen.closed(&[
            (0.22, 0.08),
            (0.22, 0.82),
            (0.42, 0.63),
            (0.56, 0.93),
            (0.69, 0.87),
            (0.55, 0.58),
            (0.82, 0.56),
        ]),
        Icon::Hand => {
            pen.line(&[(0.5, 0.05), (0.5, 0.95)]);
            pen.line(&[(0.05, 0.5), (0.95, 0.5)]);
            pen.line(&[(0.36, 0.2), (0.5, 0.05), (0.64, 0.2)]);
            pen.line(&[(0.36, 0.8), (0.5, 0.95), (0.64, 0.8)]);
            pen.line(&[(0.2, 0.36), (0.05, 0.5), (0.2, 0.64)]);
            pen.line(&[(0.8, 0.36), (0.95, 0.5), (0.8, 0.64)]);
        }
        Icon::Arrow => {
            pen.line(&[(0.1, 0.85), (0.1, 0.5), (0.9, 0.5)]);
            pen.line(&[(0.68, 0.28), (0.9, 0.5), (0.68, 0.72)]);
        }
        Icon::Line => pen.line(&[(0.1, 0.85), (0.9, 0.15)]),
        Icon::Draw => {
            pen.closed(&[(0.1, 0.9), (0.18, 0.62), (0.72, 0.08), (0.92, 0.28), (0.38, 0.82)]);
            pen.line(&[(0.6, 0.2), (0.8, 0.4)]);
        }
        Icon::Eraser => {
            pen.closed(&[(0.32, 0.88), (0.08, 0.62), (0.58, 0.1), (0.92, 0.42), (0.48, 0.88)]);
            pen.line(&[(0.33, 0.36), (0.68, 0.68)]);
            pen.line(&[(0.32, 0.88), (0.92, 0.88)]);
        }
        Icon::Shape(ShapeKind::Text) => {
            pen.line(&[(0.15, 0.28), (0.15, 0.14), (0.85, 0.14), (0.85, 0.28)]);
            pen.line(&[(0.5, 0.14), (0.5, 0.88)]);
            pen.line(&[(0.36, 0.88), (0.64, 0.88)]);
        }
        Icon::Shape(ShapeKind::Image) => {
            pen.frame(0.05, 0.14, 0.9, 0.72);
            pen.line(&[(0.05, 0.74), (0.35, 0.44), (0.58, 0.68), (0.7, 0.56), (0.95, 0.8)]);
            pen.dot(0.72, 0.34, 1.6);
        }
        Icon::Shape(k) => shape(p, k, r, pen.s),
        Icon::Lock => {
            pen.frame(0.15, 0.45, 0.7, 0.48);
            pen.arc((0.5, 0.45), 0.24, 0.5, 0.5);
        }
        Icon::Link => {
            pen.line(&[
                (0.44, 0.3),
                (0.58, 0.16),
                (0.7, 0.12),
                (0.84, 0.2),
                (0.88, 0.34),
                (0.8, 0.46),
                (0.66, 0.6),
            ]);
            pen.line(&[
                (0.56, 0.7),
                (0.42, 0.84),
                (0.3, 0.88),
                (0.16, 0.8),
                (0.12, 0.66),
                (0.2, 0.54),
                (0.34, 0.4),
            ]);
            pen.line(&[(0.37, 0.63), (0.63, 0.37)]);
        }
        Icon::RightSidebar => {
            pen.frame(0.05, 0.14, 0.9, 0.72);
            pen.solid(0.65, 0.14, 0.3, 0.72);
        }
        Icon::Settings => {
            for (y, x) in [(0.28, 0.66), (0.72, 0.34)] {
                pen.line(&[(0.05, y), (x - 0.13, y)]);
                pen.line(&[(x + 0.13, y), (0.95, y)]);
                pen.arc((x, y), 0.13, 0.0, 1.0);
            }
        }
        Icon::Look(0) => pen.frame(0.1, 0.2, 0.8, 0.6),
        Icon::Look(level) => {
            let k = 0.06 * level as f32;
            // Garis lepas yang kebablasan di tiap sudut, seperti kotak yang digambar tangan.
            for f in [-k, k] {
                pen.line(&[(0.02, 0.2 - f), (0.98, 0.2 + f)]);
                pen.line(&[(0.9 + f, 0.08), (0.9 - f, 0.92)]);
                pen.line(&[(0.98, 0.8 + f), (0.02, 0.8 - f)]);
                pen.line(&[(0.1 - f, 0.92), (0.1 + f, 0.08)]);
            }
        }
        Icon::Fill(style) => fill(&pen, style),
        Icon::Width(w) if w <= 0.0 => {
            pen.arc((0.5, 0.5), 0.38, 0.0, 1.0);
            pen.line(&[(0.23, 0.77), (0.77, 0.23)]);
        }
        Icon::Width(w) => pen.thick(&[(0.02, 0.5), (0.98, 0.5)], w),
        Icon::Dash(Dash::Solid) => pen.thick(&[(0.0, 0.5), (1.0, 0.5)], 1.8),
        Icon::Dash(Dash::Dashed) => {
            for x in [0.0, 0.38, 0.76] {
                pen.thick(&[(x, 0.5), (x + 0.24, 0.5)], 1.8);
            }
        }
        Icon::Dash(Dash::Dotted) => {
            for i in 0..5 {
                pen.dot(0.06 + i as f32 * 0.22, 0.5, 1.2);
            }
        }
        Icon::Font(f) => {
            // Tiap font punya jarak atas sendiri, jadi yang ditengahkan tintanya.
            let text = p.layout_no_wrap("Aa".into(), FontId::new(15.0, family(f)), color);
            p.galley(r.center() - text.mesh_bounds.center().to_vec2(), text, color);
        }
        Icon::Route(Route::Straight) => pen.line(&[(0.05, 0.85), (0.95, 0.15)]),
        Icon::Route(Route::Elbow) => pen.line(&[(0.05, 0.82), (0.5, 0.82), (0.5, 0.18), (0.95, 0.18)]),
        Icon::Route(Route::Curved) => {
            let pts: Vec<_> = (0..=20)
                .map(|i| {
                    let t = i as f32 / 20.0;
                    (0.05 + 0.9 * t, 0.85 - 0.7 * t * t * (3.0 - 2.0 * t))
                })
                .collect();
            pen.line(&pts);
        }
        Icon::RotateLeft => {
            pen.arc((0.5, 0.54), 0.36, 0.55, 0.75);
            pen.line(&[(0.02, 0.2), (0.14, 0.46), (0.42, 0.38)]);
        }
        Icon::RotateRight => {
            pen.arc((0.5, 0.54), 0.36, -0.05, -0.75);
            pen.line(&[(0.98, 0.2), (0.86, 0.46), (0.58, 0.38)]);
        }
        Icon::Order(to) => order(&pen, to),
        Icon::Align { vertical, at } => align(&pen, vertical, at),
        Icon::Distribute { vertical } => {
            for (x, y, w, h) in [(0.04, 0.05, 0.0, 0.9), (0.96, 0.05, 0.0, 0.9)] {
                let (a, b) = ((x, y), (x + w, y + h));
                pen.line(&if vertical { [(a.1, a.0), (b.1, b.0)] } else { [a, b] });
            }
            if vertical { pen.solid(0.2, 0.36, 0.6, 0.28) } else { pen.solid(0.36, 0.2, 0.28, 0.6) }
        }
        Icon::Tidy { down } => {
            let turn = |x: f32, y: f32| if down { (x, y) } else { (y, x) };
            for (x, y) in [(0.33, 0.02), (0.0, 0.66), (0.66, 0.66)] {
                let (x, y) = turn(x, y);
                pen.solid(x, y, 0.34, 0.32);
            }
            pen.line(&[turn(0.5, 0.34), turn(0.5, 0.5)]);
            pen.line(&[turn(0.17, 0.66), turn(0.17, 0.5), turn(0.83, 0.5), turn(0.83, 0.66)]);
        }
        Icon::Group | Icon::Ungroup => {
            pen.solid(0.2, 0.2, 0.3, 0.3);
            pen.solid(0.5, 0.5, 0.3, 0.3);
            if icon == Icon::Group {
                pen.frame(0.04, 0.04, 0.92, 0.92);
            }
        }
        Icon::Duplicate => {
            pen.frame(0.32, 0.32, 0.6, 0.6);
            pen.line(&[(0.18, 0.68), (0.08, 0.68), (0.08, 0.08), (0.68, 0.08), (0.68, 0.18)]);
        }
        Icon::Menu => {
            for y in [0.22, 0.5, 0.78] {
                pen.line(&[(0.08, y), (0.92, y)]);
            }
        }
        Icon::Shapes => {
            pen.closed(&[(0.5, 0.04), (0.76, 0.44), (0.24, 0.44)]);
            pen.frame(0.06, 0.58, 0.36, 0.36);
            pen.arc((0.76, 0.76), 0.2, 0.0, 1.0);
        }
        Icon::Play => pen.closed(&[(0.22, 0.1), (0.88, 0.5), (0.22, 0.9)]),
        Icon::Pause => {
            pen.solid(0.2, 0.12, 0.2, 0.76);
            pen.solid(0.6, 0.12, 0.2, 0.76);
        }
        Icon::Close => {
            pen.line(&[(0.16, 0.16), (0.84, 0.84)]);
            pen.line(&[(0.84, 0.16), (0.16, 0.84)]);
        }
        Icon::Help => {
            pen.arc((0.5, 0.3), 0.24, 0.5, 0.68);
            pen.line(&[(0.6, 0.52), (0.5, 0.62), (0.5, 0.7)]);
            pen.dot(0.5, 0.9, 1.1);
        }
        Icon::Pulse => {
            pen.line(&[(0.0, 0.54), (0.24, 0.54), (0.38, 0.12), (0.6, 0.9), (0.74, 0.54), (1.0, 0.54)])
        }
        Icon::Notes => {
            pen.frame(0.14, 0.06, 0.72, 0.88);
            for (y, to) in [(0.3, 0.7), (0.5, 0.7), (0.7, 0.54)] {
                pen.line(&[(0.3, y), (to, y)]);
            }
        }
        Icon::Heading | Icon::Bold => {
            let letter = if icon == Icon::Bold { "B" } else { "H" };
            let text = p.layout_no_wrap(letter.into(), FontId::new(15.0, bold()), color);
            p.galley(r.center() - text.mesh_bounds.center().to_vec2(), text, color);
        }
        Icon::Italic => {
            pen.line(&[(0.38, 0.1), (0.8, 0.1)]);
            pen.line(&[(0.59, 0.1), (0.41, 0.9)]);
            pen.line(&[(0.2, 0.9), (0.62, 0.9)]);
        }
        Icon::Strike => {
            let text = p.layout_no_wrap("S".into(), FontId::new(15.0, family(Font::Sans)), color);
            p.galley(r.center() - text.mesh_bounds.center().to_vec2(), text, color);
            pen.line(&[(0.02, 0.5), (0.98, 0.5)]);
        }
        Icon::Numbers => {
            for (y, n) in [(0.2, "1"), (0.8, "2")] {
                let text = p.layout_no_wrap(n.into(), FontId::new(9.0, bold()), color);
                p.galley(pen.at(0.1, y) - text.mesh_bounds.center().to_vec2(), text, color);
                pen.line(&[(0.38, y), (0.96, y)]);
            }
        }
        Icon::Quote => {
            pen.thick(&[(0.1, 0.1), (0.1, 0.9)], 2.4);
            for (y, to) in [(0.24, 0.94), (0.5, 0.94), (0.76, 0.66)] {
                pen.line(&[(0.34, y), (to, y)]);
            }
        }
        Icon::Divider => {
            pen.thick(&[(0.0, 0.5), (1.0, 0.5)], 1.8);
            for y in [0.16, 0.84] {
                pen.thick(&[(0.2, y), (0.8, y)], 1.0);
            }
        }
        Icon::Bullets => {
            for y in [0.2, 0.5, 0.8] {
                pen.dot(0.1, y, 1.4);
                pen.line(&[(0.34, y), (0.96, y)]);
            }
        }
        Icon::Tick => pen.thick(&[(0.18, 0.5), (0.42, 0.74), (0.84, 0.26)], 1.8),
        Icon::Checks => {
            pen.frame(0.1, 0.1, 0.8, 0.8);
            pen.line(&[(0.28, 0.5), (0.45, 0.67), (0.74, 0.34)]);
        }
        Icon::Plus => {
            pen.line(&[(0.5, 0.14), (0.5, 0.86)]);
            pen.line(&[(0.14, 0.5), (0.86, 0.5)]);
        }
        Icon::Minus => pen.line(&[(0.14, 0.5), (0.86, 0.5)]),
        Icon::Fit => {
            for (x, y) in [(0.08, 0.08), (0.92, 0.08), (0.92, 0.92), (0.08, 0.92)] {
                let inward = |v: f32| if v < 0.5 { v + 0.26 } else { v - 0.26 };
                pen.line(&[(inward(x), y), (x, y), (x, inward(y))]);
            }
        }
        Icon::Stack { down } => {
            for at in [0.02, 0.37, 0.72] {
                if down { pen.solid(0.12, at, 0.76, 0.26) } else { pen.solid(at, 0.12, 0.26, 0.76) }
            }
        }
        Icon::Stretch { down } => {
            for at in [0.0, 1.0] {
                pen.line(&if down { [(at, 0.0), (at, 1.0)] } else { [(0.0, at), (1.0, at)] });
            }
            for at in [0.18, 0.58] {
                if down { pen.solid(0.16, at, 0.68, 0.24) } else { pen.solid(at, 0.16, 0.24, 0.68) }
            }
        }
        Icon::Delete => {
            pen.line(&[(0.08, 0.22), (0.92, 0.22)]);
            pen.line(&[(0.36, 0.22), (0.36, 0.08), (0.64, 0.08), (0.64, 0.22)]);
            pen.line(&[(0.18, 0.22), (0.25, 0.94), (0.75, 0.94), (0.82, 0.22)]);
            pen.line(&[(0.41, 0.4), (0.43, 0.76)]);
            pen.line(&[(0.59, 0.4), (0.57, 0.76)]);
        }
    }
}

/// Miniatur shape, dengan perbandingan sisi yang sama seperti ukuran bawaannya.
fn shape(p: &Painter, k: ShapeKind, r: Rect, s: Stroke) {
    let size = k.default_size();
    let b = Rect::from_center_size(r.center(), r.size() * (size / size.max_elem()).max(Vec2::splat(0.55)));
    for path in k.strokes(b, b.height() * 0.32) {
        p.add(if path.closed { Shape::closed_line(path.pts, s) } else { Shape::line(path.pts, s) });
    }
}

fn fill(pen: &Pen, style: FillStyle) {
    const LINES: [[(f32, f32); 2]; 5] = [
        [(0.1, 0.38), (0.28, 0.2)],
        [(0.1, 0.65), (0.55, 0.2)],
        [(0.22, 0.8), (0.82, 0.2)],
        [(0.49, 0.8), (0.9, 0.39)],
        [(0.76, 0.8), (0.9, 0.66)],
    ];
    if style == FillStyle::Solid {
        return pen.solid(0.1, 0.2, 0.8, 0.6);
    }
    pen.frame(0.1, 0.2, 0.8, 0.6);
    for [a, b] in LINES {
        pen.thick(&[a, b], 1.0);
        if style == FillStyle::Cross {
            pen.thick(&[(1.0 - a.0, a.1), (1.0 - b.0, b.1)], 1.0);
        }
    }
}

/// Panah naik/turun; garis di ujungnya berarti sampai mentok.
fn order(pen: &Pen, to: i32) {
    let y = |v: f32| if to > 0 { v } else { 1.0 - v };
    pen.line(&[(0.5, y(0.92)), (0.5, y(0.22))]);
    pen.line(&[(0.24, y(0.48)), (0.5, y(0.22)), (0.76, y(0.48))]);
    if to.abs() > 1 {
        pen.line(&[(0.14, y(0.06)), (0.86, y(0.06))]);
    }
}

fn align(pen: &Pen, vertical: bool, at: i32) {
    let edge = [0.05, 0.5, 0.95][(at + 1) as usize];
    let start = |len: f32| edge - len * (at + 1) as f32 / 2.0;
    if vertical {
        pen.line(&[(0.0, edge), (1.0, edge)]);
        pen.solid(0.18, start(0.8), 0.24, 0.8);
        pen.solid(0.58, start(0.45), 0.24, 0.45);
    } else {
        pen.line(&[(edge, 0.0), (edge, 1.0)]);
        pen.solid(start(0.8), 0.18, 0.8, 0.24);
        pen.solid(start(0.45), 0.58, 0.45, 0.24);
    }
}
