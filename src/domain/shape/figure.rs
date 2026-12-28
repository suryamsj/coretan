//! Alat bantu untuk menggambar bentuk shape.
use egui::{Pos2, Rect, pos2};

#[derive(Clone)]
pub struct Path {
    pub pts: Vec<Pos2>,
    pub closed: bool,
    /// true = kurva (titik rapat), false = tiap titik adalah sudut.
    pub smooth: bool,
}

impl Path {
    pub fn polygon(pts: Vec<Pos2>) -> Self {
        Self { pts, closed: true, smooth: false }
    }
    pub fn blob(pts: Vec<Pos2>) -> Self {
        Self { pts, closed: true, smooth: true }
    }
    pub fn line(pts: Vec<Pos2>) -> Self {
        Self { pts, closed: false, smooth: false }
    }
    pub fn curve(pts: Vec<Pos2>) -> Self {
        Self { pts, closed: false, smooth: true }
    }
}

pub enum Label {
    Inside(Rect),
    /// Di bawah gambarnya, untuk shape yang bentuknya seperti ikon.
    Below,
}

/// Hasil gambar sebuah shape.
pub struct Figure {
    /// Batas luar: dipakai untuk klik dan titik potong konektor.
    pub outline: Vec<Pos2>,
    /// Garis yang digambar. Isian mengikuti yang pertama.
    pub strokes: Vec<Path>,
    pub label: Label,
}

impl Figure {
    pub fn new(shape: Path, label: Rect) -> Self {
        Self { outline: shape.pts.clone(), strokes: vec![shape], label: Label::Inside(label) }
    }
    pub fn icon(shape: Path) -> Self {
        Self { outline: shape.pts.clone(), strokes: vec![shape], label: Label::Below }
    }
    /// Batas klik dan sambungan yang beda dari garisnya.
    pub fn bounded_by(mut self, outline: Vec<Pos2>) -> Self {
        self.outline = outline;
        self
    }
    pub fn with(mut self, detail: Path) -> Self {
        self.strokes.push(detail);
        self
    }
}

/// Tempat menggambar shape. Koordinat `at` dalam pecahan 0..1.
pub struct Area {
    pub r: Rect,
    pub w: f32,
    pub h: f32,
    pub c: Pos2,
    /// Tinggi baris judul, untuk shape yang punya judul.
    pub title: f32,
}

impl Area {
    pub fn new(r: Rect, title: f32) -> Self {
        Self { r, w: r.width(), h: r.height(), c: r.center(), title }
    }
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.r.min.x + self.w * x, self.r.min.y + self.h * y)
    }
    pub fn points(&self, pts: &[(f32, f32)]) -> Vec<Pos2> {
        pts.iter().map(|p| self.at(p.0, p.1)).collect()
    }
    pub fn polygon(&self, pts: &[(f32, f32)]) -> Path {
        Path::polygon(self.points(pts))
    }
    pub fn line(&self, pts: &[(f32, f32)]) -> Path {
        Path::line(self.points(pts))
    }
    /// Kotak bersudut tumpul dari (x0, y0) ke (x1, y1).
    pub fn panel(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Path {
        let r = Rect::from_min_max(self.at(x0, y0), self.at(x1, y1));
        Path::blob(round_rect(r, (r.width().min(r.height()) * 0.2).min(8.0)))
    }
    pub fn oval(&self, x: f32, y: f32, rx: f32, ry: f32) -> Path {
        Path::blob(ellipse(self.at(x, y), self.w * rx, self.h * ry, 40))
    }
    pub fn corners(&self) -> Vec<Pos2> {
        let r = self.r;
        vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]
    }
    /// Kotak yang menyusut `x` di kiri-kanan, `top` di atas, `bottom` di bawah.
    pub fn inset(&self, x: f32, top: f32, bottom: f32) -> Rect {
        let r = self.r;
        Rect::from_min_max(pos2(r.min.x + x, r.min.y + top), pos2(r.max.x - x, r.max.y - bottom))
    }
    pub fn label(&self) -> Rect {
        self.inset(9.0, 6.0, 6.0)
    }
    /// Ukuran lekukan: sebanding dengan `side`, tapi nggak pernah lebih dari `max`.
    pub fn notch(side: f32, max: f32) -> f32 {
        (side * 0.16).min(max)
    }
}

/// Titik-titik busur elips dari sudut `from` ke `to`.
pub fn arc(c: Pos2, rx: f32, ry: f32, from: f32, to: f32, n: usize) -> impl Iterator<Item = Pos2> {
    (0..=n).map(move |i| {
        let t = from + (to - from) * i as f32 / n as f32;
        pos2(c.x + rx * t.cos(), c.y + ry * t.sin())
    })
}

pub fn ellipse(c: Pos2, rx: f32, ry: f32, n: usize) -> Vec<Pos2> {
    let mut v: Vec<Pos2> = arc(c, rx, ry, 0.0, std::f32::consts::TAU, n).collect();
    v.pop();
    v
}

pub fn round_rect(r: Rect, radius: f32) -> Vec<Pos2> {
    use std::f32::consts::PI;
    let i = r.shrink(radius);
    [(i.right_top(), -PI / 2.0), (i.right_bottom(), 0.0), (i.left_bottom(), PI / 2.0), (i.left_top(), PI)]
        .into_iter()
        .flat_map(|(c, from)| arc(c, radius, radius, from, from + PI / 2.0, 8))
        .collect()
}
