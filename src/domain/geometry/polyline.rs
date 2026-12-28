//! Operasi pada deretan titik dan poligon.
use egui::{Pos2, Vec2, pos2};

pub fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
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

pub fn round_corners(p: &[Pos2], rad: f32) -> Vec<Pos2> {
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

pub fn simplify(p: &[Pos2]) -> Vec<Pos2> {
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
