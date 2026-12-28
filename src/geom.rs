//! Geometri murni: outline shape, hit-test, dan routing konektor.
use crate::model::*;
use egui::{Pos2, Rect, Vec2, emath::Rot2, pos2, vec2};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f32::consts::{PI, TAU};

pub struct Path {
    pub pts: Vec<Pos2>,
    pub closed: bool,
    /// true = kurva (titik rapat), false = tiap titik adalah sudut.
    pub smooth: bool,
}

fn arc(out: &mut Vec<Pos2>, c: Pos2, rx: f32, ry: f32, from: f32, to: f32, n: usize) {
    for i in 0..=n {
        let t = from + (to - from) * i as f32 / n as f32;
        out.push(pos2(c.x + rx * t.cos(), c.y + ry * t.sin()));
    }
}

fn round_rect(r: Rect, rad: f32) -> Vec<Pos2> {
    let mut v = vec![];
    let i = r.shrink(rad);
    arc(&mut v, i.right_top(), rad, rad, -PI / 2.0, 0.0, 8);
    arc(&mut v, i.right_bottom(), rad, rad, 0.0, PI / 2.0, 8);
    arc(&mut v, i.left_bottom(), rad, rad, PI / 2.0, PI, 8);
    arc(&mut v, i.left_top(), rad, rad, PI, PI * 1.5, 8);
    v
}

fn cap(r: f32, max: f32) -> f32 {
    (r * 0.16).min(max)
}

/// Sisi luar shape sebagai poligon tertutup (untuk fill, hit-test, dan potongan konektor).
pub fn outline(kind: ShapeKind, r: Rect) -> Vec<Pos2> {
    let (w, h, c) = (r.width(), r.height(), r.center());
    let at = |x: f32, y: f32| pos2(r.min.x + w * x, r.min.y + h * y);
    let mut v = vec![];
    match kind {
        ShapeKind::Rect | ShapeKind::Process | ShapeKind::Actor | ShapeKind::Text | ShapeKind::Image => {
            v = vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]
        }
        ShapeKind::Rounded => v = round_rect(r, (w.min(h) * 0.25).min(18.0)),
        ShapeKind::Card => v = round_rect(r, (w.min(h) * 0.25).min(7.0)),
        ShapeKind::Ellipse => {
            arc(&mut v, c, w / 2.0, h / 2.0, 0.0, TAU, 64);
            v.pop();
        }
        ShapeKind::Diamond => v = vec![r.center_top(), r.right_center(), r.center_bottom(), r.left_center()],
        ShapeKind::Triangle => v = vec![r.center_top(), r.right_bottom(), r.left_bottom()],
        ShapeKind::Parallelogram => {
            let k = (h * 0.35).min(w * 0.3);
            v = vec![
                pos2(r.min.x + k, r.min.y),
                r.right_top(),
                pos2(r.max.x - k, r.max.y),
                r.left_bottom(),
            ]
        }
        ShapeKind::Hexagon => {
            let k = (h * 0.35).min(w * 0.3);
            v = vec![
                pos2(r.min.x + k, r.min.y),
                pos2(r.max.x - k, r.min.y),
                r.right_center(),
                pos2(r.max.x - k, r.max.y),
                pos2(r.min.x + k, r.max.y),
                r.left_center(),
            ]
        }
        ShapeKind::Cylinder => {
            let k = cap(h, 18.0);
            arc(&mut v, pos2(c.x, r.min.y + k), w / 2.0, k, PI, TAU, 24);
            arc(&mut v, pos2(c.x, r.max.y - k), w / 2.0, k, 0.0, PI, 24);
        }
        ShapeKind::Queue => {
            let k = cap(w, 18.0);
            arc(&mut v, pos2(r.max.x - k, c.y), k, h / 2.0, -PI / 2.0, PI / 2.0, 24);
            arc(&mut v, pos2(r.min.x + k, c.y), k, h / 2.0, PI / 2.0, PI * 1.5, 24);
        }
        ShapeKind::Document => {
            let k = cap(h, 16.0);
            v = vec![r.left_top(), r.right_top()];
            for i in 0..=24 {
                let t = i as f32 / 24.0;
                v.push(pos2(r.max.x - w * t, r.max.y - k - k * (t * TAU).sin()));
            }
        }
        ShapeKind::Cloud => {
            for i in 0..112 {
                let t = i as f32 / 112.0 * TAU;
                let k = (0.84 + 0.16 * (t * 4.0 + 0.4).sin().abs()) / 2.0;
                v.push(at(0.5 + t.cos() * k, 0.5 + t.sin() * k));
            }
        }
        ShapeKind::Note => {
            let k = (w.min(h) * 0.22).min(22.0);
            v = vec![
                r.left_top(),
                pos2(r.max.x - k, r.min.y),
                pos2(r.max.x, r.min.y + k),
                r.right_bottom(),
                r.left_bottom(),
            ]
        }
    }
    v
}

fn line(a: Pos2, b: Pos2) -> Path {
    Path { pts: vec![a, b], closed: false, smooth: false }
}

/// Garis yang digambar. `title_h` = tinggi baris judul untuk Card.
pub fn strokes(kind: ShapeKind, r: Rect, title_h: f32) -> Vec<Path> {
    let (w, h, c) = (r.width(), r.height(), r.center());
    let smooth = matches!(
        kind,
        ShapeKind::Rounded
            | ShapeKind::Card
            | ShapeKind::Ellipse
            | ShapeKind::Cylinder
            | ShapeKind::Queue
            | ShapeKind::Cloud
    );
    let mut out = vec![Path { pts: outline(kind, r), closed: true, smooth }];
    match kind {
        ShapeKind::Text | ShapeKind::Image => out.clear(),
        ShapeKind::Actor => {
            out.clear();
            let (hr, x) = ((h * 0.16).min(w * 0.35), c.x);
            let mut head = vec![];
            arc(&mut head, pos2(x, r.min.y + hr), hr, hr, 0.0, TAU, 32);
            head.pop();
            let (neck, hip) = (r.min.y + hr * 2.0, r.min.y + h * 0.66);
            out.push(Path { pts: head, closed: true, smooth: true });
            out.push(line(pos2(x, neck), pos2(x, hip)));
            out.push(line(pos2(r.min.x, r.min.y + h * 0.44), pos2(r.max.x, r.min.y + h * 0.44)));
            out.push(line(pos2(x, hip), pos2(r.min.x + w * 0.1, r.max.y)));
            out.push(line(pos2(x, hip), pos2(r.max.x - w * 0.1, r.max.y)));
        }
        ShapeKind::Process => {
            let k = (w * 0.1).min(14.0);
            out.push(line(pos2(r.min.x + k, r.min.y), pos2(r.min.x + k, r.max.y)));
            out.push(line(pos2(r.max.x - k, r.min.y), pos2(r.max.x - k, r.max.y)));
        }
        ShapeKind::Cylinder => {
            let k = cap(h, 18.0);
            let mut p = vec![];
            arc(&mut p, pos2(c.x, r.min.y + k), w / 2.0, k, PI, 0.0, 24);
            out.push(Path { pts: p, closed: false, smooth: true });
        }
        ShapeKind::Queue => {
            let k = cap(w, 18.0);
            let mut p = vec![];
            arc(&mut p, pos2(r.max.x - k, c.y), k, h / 2.0, -PI / 2.0, -PI * 1.5, 24);
            out.push(Path { pts: p, closed: false, smooth: true });
        }
        ShapeKind::Note => {
            let k = (w.min(h) * 0.22).min(22.0);
            let m = pos2(r.max.x - k, r.min.y + k);
            out.push(Path {
                pts: vec![pos2(m.x, r.min.y), m, pos2(r.max.x, m.y)],
                closed: false,
                smooth: false,
            });
        }
        ShapeKind::Card => {
            let y = (r.min.y + title_h).min(r.max.y - 2.0);
            out.push(line(pos2(r.min.x, y), pos2(r.max.x, y)));
        }
        _ => {}
    }
    out
}

/// Area label di dalam shape.
pub fn text_rect(kind: ShapeKind, r: Rect) -> Rect {
    let (w, h) = (r.width(), r.height());
    let inset = |x: f32, top: f32, bot: f32| {
        Rect::from_min_max(pos2(r.min.x + x, r.min.y + top), pos2(r.max.x - x, r.max.y - bot))
    };
    match kind {
        ShapeKind::Text => r,
        ShapeKind::Ellipse | ShapeKind::Cloud => inset(w * 0.14, h * 0.12, h * 0.12),
        ShapeKind::Diamond => inset(w * 0.2, h * 0.2, h * 0.2),
        ShapeKind::Triangle => inset(w * 0.22, h * 0.42, 4.0),
        ShapeKind::Parallelogram | ShapeKind::Hexagon => inset((h * 0.3).min(w * 0.25), 4.0, 4.0),
        ShapeKind::Process => inset((w * 0.1).min(14.0) + 5.0, 4.0, 4.0),
        ShapeKind::Cylinder => inset(8.0, cap(h, 18.0) * 2.0, cap(h, 18.0) * 0.5),
        ShapeKind::Queue => inset(cap(w, 18.0) * 1.6, 4.0, 4.0),
        ShapeKind::Document => inset(8.0, 4.0, cap(h, 16.0) * 1.6),
        // Keterangan di bawah gambarnya.
        ShapeKind::Actor | ShapeKind::Image => {
            let w = w.max(180.0);
            Rect::from_min_size(pos2(r.center().x - w / 2.0, r.max.y + 4.0), vec2(w, 28.0))
        }
        _ => inset(9.0, 6.0, 6.0),
    }
}

pub fn dist_seg(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let d = b - a;
    let t = if d.length_sq() < 1e-6 { 0.0 } else { ((p - a).dot(d) / d.length_sq()).clamp(0.0, 1.0) };
    p.distance(a + d * t)
}

pub fn dist_polyline(p: Pos2, pts: &[Pos2], closed: bool) -> f32 {
    let mut best = pts.windows(2).map(|w| dist_seg(p, w[0], w[1])).fold(f32::MAX, f32::min);
    if let (true, Some(&a), Some(&b)) = (closed || pts.len() == 1, pts.last(), pts.first()) {
        best = best.min(dist_seg(p, a, b));
    }
    best
}

pub fn inside(p: Pos2, poly: &[Pos2]) -> bool {
    let mut hit = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            hit = !hit;
        }
    }
    hit
}

fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

/// Titik outline terluar dari pusat shape ke arah `dir`.
pub fn raycast(kind: ShapeKind, r: Rect, dir: Vec2) -> Pos2 {
    let (c, poly) = (r.center(), outline(kind, r));
    let mut best = 0.0f32;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let den = cross(dir, b - a);
        if den.abs() > 1e-6 {
            let t = cross(a - c, b - a) / den;
            let u = cross(a - c, dir) / den;
            if (-1e-3..=1.001).contains(&u) {
                best = best.max(t);
            }
        }
    }
    c + dir * best
}

pub fn anchor(kind: ShapeKind, r: Rect, side: Side) -> Pos2 {
    raycast(kind, r, side.dir())
}

/// Shape beserta rotasinya. Semua hasilnya dalam koordinat dunia.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Geo {
    pub kind: ShapeKind,
    pub rect: Rect,
    pub angle: f32,
}

impl Geo {
    pub fn turn(self, v: Vec2) -> Vec2 {
        if self.angle == 0.0 { v } else { Rot2::from_angle(self.angle) * v }
    }
    /// Koordinat lokal (belum diputar) ke dunia.
    pub fn place(self, p: Pos2) -> Pos2 {
        let c = self.rect.center();
        c + self.turn(p - c)
    }
    pub fn local(self, p: Pos2) -> Pos2 {
        Geo { angle: -self.angle, ..self }.place(p)
    }
    pub fn outline(self) -> Vec<Pos2> {
        outline(self.kind, self.rect).into_iter().map(|p| self.place(p)).collect()
    }
    pub fn dir(self, side: Side) -> Vec2 {
        self.turn(side.dir())
    }
    pub fn anchor(self, side: Side) -> Pos2 {
        self.place(anchor(self.kind, self.rect, side))
    }
    pub fn raycast(self, dir: Vec2) -> Pos2 {
        let d = Geo { angle: -self.angle, ..self }.turn(dir);
        self.place(raycast(self.kind, self.rect, d))
    }
    pub fn aabb(self) -> Rect {
        rotated_aabb(self.rect, self.rect.center(), self.angle)
    }
}

pub fn rotated_aabb(r: Rect, c: Pos2, angle: f32) -> Rect {
    if angle == 0.0 {
        return r;
    }
    let rot = Rot2::from_angle(angle);
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].map(|p| c + rot * (p - c));
    Rect::from_points(&pts)
}

/// Titik pada jarak `t` (0..1) sepanjang garis.
pub fn along(pts: &[Pos2], t: f32) -> Pos2 {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = total * t;
    for w in pts.windows(2) {
        let l = w[0].distance(w[1]);
        if l >= left && l > 0.0 {
            return w[0] + (w[1] - w[0]) * (left / l);
        }
        left -= l;
    }
    pts.last().copied().unwrap_or_default()
}

pub fn catmull(p: &[Pos2]) -> Vec<Pos2> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let mut out = vec![p[0]];
    for i in 0..p.len() - 1 {
        let (p0, p1, p2) = (p[i.saturating_sub(1)], p[i], p[i + 1]);
        let p3 = p[(i + 2).min(p.len() - 1)];
        let n = ((p1.distance(p2) / 5.0) as usize).clamp(1, 24);
        for k in 1..=n {
            let t = k as f32 / n as f32;
            let f = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            };
            out.push(pos2(f(p0.x, p1.x, p2.x, p3.x), f(p0.y, p1.y, p2.y, p3.y)));
        }
    }
    out
}

fn round_corners(p: &[Pos2], rad: f32) -> Vec<Pos2> {
    let mut out = vec![p[0]];
    for w in p.windows(3) {
        let (d1, d2) = (w[0] - w[1], w[2] - w[1]);
        let r = rad.min(d1.length() / 2.0).min(d2.length() / 2.0);
        let (s, e) = (w[1] + d1.normalized() * r, w[1] + d2.normalized() * r);
        for i in 0..=6 {
            let t = i as f32 / 6.0;
            out.push(s.lerp(w[1], t).lerp(w[1].lerp(e, t), t));
        }
    }
    out.push(p[p.len() - 1]);
    out
}

type Target = Option<Geo>;
const GAP: f32 = 3.0;
const STUB: f32 = 22.0;

fn dominant(d: Vec2) -> Vec2 {
    if d.x.abs() >= d.y.abs() { vec2(d.x.signum(), 0.0) } else { vec2(0.0, d.y.signum()) }
}

/// Sisi paling wajar untuk keluar dari `from` menuju `to`: pilih sumbu yang celahnya paling lebar.
fn exit_dir(from: Rect, to: Rect) -> Vec2 {
    let d = to.center() - from.center();
    let gap = vec2(
        d.x.abs() - (from.width() + to.width()) / 2.0,
        d.y.abs() - (from.height() + to.height()) / 2.0,
    );
    if gap.x >= gap.y { vec2(d.x.signum(), 0.0) } else { vec2(0.0, d.y.signum()) }
}

/// Hitung jalur konektor jadi polyline. Return (titik, smooth).
pub fn connector_path(c: &Connector, sa: Target, sb: Target) -> (Vec<Pos2>, bool) {
    let point = |p: Pos2| Rect::from_min_max(p, p);
    let ra = sa.map_or(point(c.a.pos), Geo::aabb);
    let rb = sb.map_or(point(c.b.pos), Geo::aabb);
    let side = |e: &End| e.bind.and_then(|b| b.side);
    let to_a = c.via.first().map_or(rb, |p| point(*p));
    let to_b = c.via.last().map_or(ra, |p| point(*p));

    // Straight yang mengambang mengarah langsung ke lawan; sisanya keluar tegak lurus sisi.
    let resolve = |s: Target, e: &End, own: Rect, other: Rect| -> (Pos2, Vec2) {
        match s {
            None => (e.pos, dominant(other.center() - e.pos)),
            Some(g) => {
                let dir = match side(e) {
                    // Jalur siku cuma kenal empat arah, jadi sisi yang miring dibulatkan.
                    Some(s) if c.route == Route::Elbow => {
                        let d = dominant(g.dir(s));
                        return (g.anchor(s) + d * GAP, d);
                    }
                    Some(s) => return (g.anchor(s) + g.dir(s) * GAP, g.dir(s)),
                    None if c.route == Route::Straight => {
                        let d = (other.center() - own.center()).normalized();
                        if d == Vec2::ZERO { vec2(1.0, 0.0) } else { d }
                    }
                    None => exit_dir(own, other),
                };
                (g.raycast(dir) + dir * GAP, dir)
            }
        }
    };
    let (mut a, da) = resolve(sa, &c.a, ra, to_a);
    let (mut b, db) = resolve(sb, &c.b, rb, to_b);
    // Ujung yang sisinya terkunci bikin arah sebenarnya bukan pusat shape; bidik ulang ujung satunya.
    if c.route == Route::Straight && c.via.is_empty() {
        let aim = |s: Target, e: &End, p: Pos2, cur: Pos2| match s {
            Some(g) if side(e).is_none() && !inside(p, &g.outline()) => {
                let d = (p - g.rect.center()).normalized();
                g.raycast(d) + d * GAP
            }
            _ => cur,
        };
        if side(&c.b).is_some() || sb.is_none() {
            a = aim(sa, &c.a, b, a);
        }
        if side(&c.a).is_some() || sa.is_none() {
            b = aim(sb, &c.b, a, b);
        }
    }

    match c.route {
        Route::Straight => {
            let mut p = vec![a];
            p.extend(&c.via);
            p.push(b);
            (p, false)
        }
        Route::Curved if c.via.is_empty() => {
            let k = (a.distance(b) * 0.45).max(30.0).min(a.distance(b).max(1.0) * 1.5);
            let (c1, c2) = (a + da * k, b + db * k);
            let p = (0..=40)
                .map(|i| {
                    let (t, s) = (i as f32 / 40.0, 1.0 - i as f32 / 40.0);
                    (a.to_vec2() * (s * s * s)
                        + c1.to_vec2() * (3.0 * s * s * t)
                        + c2.to_vec2() * (3.0 * s * t * t)
                        + b.to_vec2() * (t * t * t))
                        .to_pos2()
                })
                .collect();
            (p, true)
        }
        Route::Curved => {
            let mut p = vec![a];
            p.extend(&c.via);
            p.push(b);
            (catmull(&p), true)
        }
        Route::Elbow => {
            let mut stub = STUB;
            // Shape miring: keluar dulu dari kotak luarnya sebelum belok.
            let clear = |g: Target, p: Pos2, d: Vec2| {
                g.map_or(0.0, |g| {
                    let r = g.aabb();
                    let edge = if d.x > 0.0 { r.max.x - p.x } else if d.x < 0.0 { p.x - r.min.x }
                        else if d.y > 0.0 { r.max.y - p.y } else { p.y - r.min.y };
                    edge.max(0.0)
                })
            };
            let (ca, cb) = (clear(sa, a, da), clear(sb, b, db));
            let facing = (b - a).dot(da) - ca - cb;
            if c.via.is_empty() && da == -db && facing > 0.0 {
                stub = stub.min(facing / 2.0);
            }
            let sa_stub = if sa.is_some() { stub + ca } else { 0.0 };
            let sb_stub = if sb.is_some() { stub + cb } else { 0.0 };
            let obs: Vec<Rect> = [sa, sb].into_iter().flatten().map(Geo::aabb).collect();
            let mut stops = vec![a + da * sa_stub];
            stops.extend(&c.via);
            stops.push(b + db * sb_stub);
            let mut p = vec![a, stops[0]];
            let mut dir = da;
            for i in 1..stops.len() {
                let end = (i == stops.len() - 1).then_some(-db);
                let leg = ortho(stops[i - 1], dir, stops[i], end, &obs);
                if let [.., x, y] = leg[..] {
                    if x != y {
                        dir = dominant(y - x);
                    }
                }
                p.extend(&leg[1..]);
            }
            p.push(b);
            (round_corners(&simplify(&p), 9.0), true)
        }
    }
}

fn simplify(p: &[Pos2]) -> Vec<Pos2> {
    let mut out: Vec<Pos2> = vec![];
    for &q in p {
        if out.last().is_some_and(|l| l.distance(q) < 0.05) {
            continue;
        }
        while let [.., a, b] = out[..] {
            let (u, v) = (b - a, q - b);
            if cross(u, v).abs() < 0.01 * u.length() * v.length().max(1.0) && u.dot(v) > 0.0 {
                out.pop();
            } else {
                break;
            }
        }
        out.push(q);
    }
    if out.len() < 2 {
        out = vec![p[0], p[p.len() - 1]];
    }
    out
}

/// Dijkstra di grid kecil (sisi-sisi shape + garis tengah) supaya jalur siku nggak nabrak shape.
fn ortho(a: Pos2, da: Vec2, b: Pos2, db: Option<Vec2>, obs: &[Rect]) -> Vec<Pos2> {
    let axis = |a: f32, b: f32, lo: fn(&Rect) -> f32, hi: fn(&Rect) -> f32| {
        let mut v = vec![a, b, (a + b) / 2.0];
        for r in obs {
            v.extend([lo(r) - STUB, hi(r) + STUB]);
        }
        v.sort_by(f32::total_cmp);
        v.dedup_by(|x, y| (*x - *y).abs() < 0.01);
        v
    };
    let xs = axis(a.x, b.x, |r| r.min.x, |r| r.max.x);
    let ys = axis(a.y, b.y, |r| r.min.y, |r| r.max.y);
    let near = |v: &[f32], t: f32| {
        (0..v.len()).min_by(|&i, &j| (v[i] - t).abs().total_cmp(&(v[j] - t).abs())).unwrap()
    };
    let mid = (near(&xs, (a.x + b.x) / 2.0), near(&ys, (a.y + b.y) / 2.0));
    const DIRS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    let dir_ix = |d: Vec2| {
        DIRS.iter().position(|v| v.0 as f32 == d.x.round() && v.1 as f32 == d.y.round()).unwrap_or(0)
    };
    let (nx, ny) = (xs.len(), ys.len());
    let ix = |x: usize, y: usize, d: usize| (y * nx + x) * 4 + d;
    let blocked = |p: Pos2, q: Pos2| {
        let s = Rect::from_two_pos(p, q);
        obs.iter().any(|r| {
            let r = r.shrink(1.0);
            s.min.x < r.max.x && s.max.x > r.min.x && s.min.y < r.max.y && s.max.y > r.min.y
        })
    };

    let mut cost = vec![u64::MAX; nx * ny * 4];
    let mut prev = vec![usize::MAX; nx * ny * 4];
    let start = ix(near(&xs, a.x), near(&ys, a.y), dir_ix(da));
    let goal = (near(&xs, b.x), near(&ys, b.y));
    let goal_dir = db.map(dir_ix);
    cost[start] = 0;
    let mut heap = BinaryHeap::from([Reverse((0u64, start))]);
    let mut best: Option<(u64, usize)> = None;
    while let Some(Reverse((c, s))) = heap.pop() {
        if c > cost[s] {
            continue;
        }
        if best.is_some_and(|b| c >= b.0) {
            break;
        }
        let (x, y, d) = (s / 4 % nx, s / 4 / nx, s % 4);
        if (x, y) == goal {
            let extra = match goal_dir {
                Some(g) if g == d => 0,
                Some(g) if (g + 2) % 4 == d => 50_000,
                Some(_) => 4_000,
                None => 0,
            };
            if best.is_none_or(|b| c + extra < b.0) {
                best = Some((c + extra, s));
            }
        }
        for (nd, (dx, dy)) in DIRS.iter().enumerate() {
            let (tx, ty) = (x as i32 + dx, y as i32 + dy);
            if (nd + 2) % 4 == d || tx < 0 || ty < 0 || tx >= nx as i32 || ty >= ny as i32 {
                continue;
            }
            let (tx, ty) = (tx as usize, ty as usize);
            let (p, q) = (pos2(xs[x], ys[y]), pos2(xs[tx], ys[ty]));
            // Belok di garis tengah sedikit lebih murah, hasilnya bentuk Z yang simetris.
            let on_mid = if *dx == 0 { x == mid.0 } else { y == mid.1 };
            let turn = if nd == d { 0 } else if on_mid { 3_900 } else { 4_000 };
            let c2 = c + (p.distance(q) * 100.0) as u64 + turn + if blocked(p, q) { 200_000 } else { 0 };
            let t = ix(tx, ty, nd);
            if c2 < cost[t] {
                cost[t] = c2;
                prev[t] = s;
                heap.push(Reverse((c2, t)));
            }
        }
    }
    let mut out = vec![];
    let mut s = best.map_or(start, |b| b.1);
    while s != usize::MAX {
        out.push(pos2(xs[s / 4 % nx], ys[s / 4 / nx]));
        s = prev[s];
    }
    out.reverse();
    out[0] = a;
    out
}

pub fn dash(pts: &[Pos2], on: f32, off: f32) -> Vec<Vec<Pos2>> {
    let (mut out, mut cur, mut drawing, mut left) = (vec![], vec![pts[0]], true, on);
    for w in pts.windows(2) {
        let (mut p, mut len) = (w[0], w[0].distance(w[1]));
        let dir = (w[1] - w[0]).normalized();
        while len > left {
            p += dir * left;
            len -= left;
            if drawing {
                cur.push(p);
                out.push(std::mem::take(&mut cur));
            } else {
                cur = vec![p];
            }
            drawing = !drawing;
            left = if drawing { on } else { off };
        }
        left -= len;
        if drawing {
            cur.push(w[1]);
        }
    }
    if drawing && cur.len() > 1 {
        out.push(cur);
    }
    out
}

/// Ear clipping, untuk fill poligon cekung (awan, dokumen).
pub fn triangulate(p: &[Pos2]) -> Vec<u32> {
    let area: f32 = (0..p.len()).map(|i| cross(p[i].to_vec2(), p[(i + 1) % p.len()].to_vec2())).sum();
    let mut ix: Vec<usize> = (0..p.len()).collect();
    if area < 0.0 {
        ix.reverse();
    }
    let mut out = vec![];
    while ix.len() >= 3 {
        let n = ix.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (p[ix[(i + n - 1) % n]], p[ix[i]], p[ix[(i + 1) % n]]);
            cross(b - a, c - b) >= 0.0
                && !ix.iter().any(|&k| {
                    let q = p[k];
                    q != a
                        && q != b
                        && q != c
                        && cross(b - a, q - a) > 0.0
                        && cross(c - b, q - b) > 0.0
                        && cross(a - c, q - c) > 0.0
                })
        });
        let i = ear.unwrap_or(0);
        out.extend([ix[(i + n - 1) % n] as u32, ix[i] as u32, ix[(i + 1) % n] as u32]);
        ix.remove(i);
    }
    out
}
