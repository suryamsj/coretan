//! Efek garis tangan: goyang, garis putus, dan arsiran.
use super::scene::Prim;
use crate::domain::{Dash, Path, Rgb, Style, geometry};
use egui::{Pos2, Rect, Vec2, vec2};

/// Acak yang selalu sama untuk seed yang sama, jadi goyangannya nggak berubah tiap frame.
pub struct Rng(pub u64);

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

pub fn stroke_path(out: &mut Vec<Prim>, rng: &mut Rng, st: &Style, path: &Path) {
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
            for pts in geometry::dash(&pts, on, off) {
                out.push(Prim::Stroke { pts, closed: false, width: st.width, color: st.stroke });
            }
        }
    }
}

pub fn hachure(out: &mut Vec<Prim>, rng: &mut Rng, st: &Style, poly: &[Pos2], color: Rgb, angle: f32) {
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
        for w in xs.as_chunks::<2>().0 {
            let (a, b) = (c + rot * vec2(w[0], y), c + rot * vec2(w[1], y));
            let pts = if st.sketch == 0 { vec![a, b] } else { rough_line(rng, a, b, st.sketch as f32) };
            out.push(Prim::Stroke { pts, closed: false, width: (st.width * 0.7).max(0.8), color });
        }
        y += gap;
    }
}
