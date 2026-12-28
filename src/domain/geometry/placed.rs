//! Shape yang sudah punya posisi dan sudut.
use super::polyline::cross;
use crate::domain::{ShapeKind, Side};
use egui::{Pos2, Rect, Vec2, emath::Rot2};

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
        self.kind.outline(self.rect).into_iter().map(|p| self.place(p)).collect()
    }
    pub fn dir(self, side: Side) -> Vec2 {
        self.turn(side.dir())
    }
    pub fn anchor(self, side: Side) -> Pos2 {
        self.place(raycast(self.kind, self.rect, side.dir()))
    }
    pub fn raycast(self, dir: Vec2) -> Pos2 {
        let d = Geo { angle: -self.angle, ..self }.turn(dir);
        self.place(raycast(self.kind, self.rect, d))
    }
    pub fn aabb(self) -> Rect {
        rotated_aabb(self.rect, self.rect.center(), self.angle)
    }
    /// Yang nggak boleh dilewati garis. Untuk lifeline cuma garisnya, bukan ruang kosong di sampingnya.
    pub fn body(self) -> Rect {
        match self.kind {
            ShapeKind::Lifeline => {
                let c = self.rect.center();
                let r = Rect::from_x_y_ranges(c.x - 1.5..=c.x + 1.5, self.rect.y_range());
                rotated_aabb(r, c, self.angle)
            }
            _ => self.aabb(),
        }
    }
}

/// Titik outline terluar dari pusat shape ke arah `dir`.
fn raycast(kind: ShapeKind, r: Rect, dir: Vec2) -> Pos2 {
    let (c, poly) = (r.center(), kind.outline(r));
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

pub fn rotated_aabb(r: Rect, c: Pos2, angle: f32) -> Rect {
    if angle == 0.0 {
        return r;
    }
    let rot = Rot2::from_angle(angle);
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].map(|p| c + rot * (p - c));
    Rect::from_points(&pts)
}
