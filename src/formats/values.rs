//! Nilai kecil yang formatnya sama di beberapa jenis file.
use crate::domain::{Bind, Element, Rgb, Side};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use egui::{Pos2, Rect};

pub fn finite(v: f32) -> f32 {
    if v.is_finite() { v.clamp(-1e6, 1e6) } else { 0.0 }
}

pub fn hex(s: &str) -> Option<Rgb> {
    let h = s.trim().strip_prefix('#')?;
    if !h.is_ascii() {
        return None;
    }
    let one = |i: usize| u8::from_str_radix(h.get(i..i + 1)?, 16).ok().map(|v| v * 17);
    let two = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    match h.len() {
        3 | 4 => Some([one(0)?, one(1)?, one(2)?]),
        6 | 8 => Some([two(0)?, two(2)?, two(4)?]),
        _ => None,
    }
}

pub fn data_url(s: &str) -> Option<Vec<u8>> {
    let (head, body) = s.strip_prefix("data:")?.split_once(',')?;
    // draw.io membuang ";base64" karena titik koma dipakai pemisah style.
    if head.contains("base64") || !body.contains(['<', '%']) {
        B64.decode(body.trim().trim_end_matches('=').to_owned() + pad(body)).ok()
    } else {
        Some(percent(body))
    }
}

fn pad(body: &str) -> &'static str {
    ["", "", "==", "="][body.trim().trim_end_matches('=').len() % 4]
}

pub fn percent(s: &str) -> Vec<u8> {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        let code = (b[i] == b'%')
            .then(|| std::str::from_utf8(b.get(i + 1..i + 3)?).ok())
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(code.unwrap_or(b[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    out
}

/// Konektor kita nggak bisa nempel dua ujung ke shape yang sama tanpa sisi yang jelas.
pub fn fix_self_loop(e: &mut Element) {
    if let Some(c) = e.connector_mut() {
        let same = c.a.bind.zip(c.b.bind).is_some_and(|(a, b)| a.id == b.id);
        if same && (c.a.bind.unwrap().side.is_none() || c.b.bind.unwrap().side.is_none()) {
            c.a.bind = c.a.bind.map(|b| Bind { side: Some(Side::Right), ..b });
            c.b.bind = c.b.bind.map(|b| Bind { side: Some(Side::Bottom), ..b });
        }
    }
}

/// Kotak tegak yang dibentuk poligon tertutup ini, kalau memang kotak.
pub fn as_rect(pts: &[Pos2]) -> Option<Rect> {
    let mut p = pts.to_vec();
    if p.len() > 1 && p[0].distance(p[p.len() - 1]) < 0.05 {
        p.pop();
    }
    let r = Rect::from_points(&p);
    let corner = |q: &Pos2| {
        let near = |a: f32, b: f32| (a - b).abs() < 0.05;
        (near(q.x, r.min.x) || near(q.x, r.max.x)) && (near(q.y, r.min.y) || near(q.y, r.max.y))
    };
    let square = (0..p.len()).all(|i| {
        let d = p[(i + 1) % p.len()] - p[i];
        (d.x.abs() < 0.05) != (d.y.abs() < 0.05)
    });
    (p.len() == 4 && square && p.iter().all(corner)).then_some(r)
}

pub fn boundary_side(x: f32, y: f32) -> Option<Side> {
    let d = [(y, Side::Top), (1.0 - x, Side::Right), (1.0 - y, Side::Bottom), (x, Side::Left)];
    let m = d.into_iter().min_by(|a, b| a.0.total_cmp(&b.0))?;
    (m.0 < 0.02).then_some(m.1)
}
