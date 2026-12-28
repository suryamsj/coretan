//! Baris di dalam shape: kolom tabel di `Card`, dan titik waktu di `Lifeline`.
//! Konektor bisa menempel ke satu baris, bukan cuma ke kotaknya.
use super::element::Element;
use super::shape::{ShapeKind, lifeline_head};
use super::style::Style;
use egui::{Pos2, Rect};

/// Jarak antara judul dan baris pertama, juga di bawah baris terakhir.
pub const ROWS_PAD: f32 = 6.0;
/// Jarak antar titik waktu di `Lifeline`.
pub const TICK: f32 = 10.0;

pub fn title_height(st: &Style) -> f32 {
    st.font_size * 1.35 + 10.0
}

pub fn row_height(st: &Style) -> f32 {
    st.font_size * 1.35
}

/// Baris isi tabel, tanpa judulnya.
pub fn rows(text: &str) -> impl Iterator<Item = &str> {
    text.split_once('\n').into_iter().flat_map(|t| t.1.split('\n'))
}

/// Garis pemisah, misalnya antara atribut dan metode sebuah class.
pub fn is_divider(row: &str) -> bool {
    let row = row.trim();
    row.len() >= 2 && row.chars().all(|c| c == '-')
}

/// Satu kolom tabel, ditulis `nama: tipe PK FK`.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Column {
    pub name: String,
    pub kind: String,
    pub primary: bool,
    pub foreign: bool,
}

impl Column {
    /// `None` kalau barisnya bukan kolom, misalnya metode sebuah class.
    pub fn parse(row: &str) -> Option<Self> {
        let (name, rest) = row.split_once(':').unwrap_or((row, ""));
        let plain = |c: char| c.is_alphanumeric() || matches!(c, '_' | ' ' | '$' | '.');
        if name.trim().is_empty() && !row.contains(':') || !name.chars().all(plain) {
            return None;
        }
        let mut words: Vec<&str> = rest.split_whitespace().collect();
        let mut take = |mark: &str| {
            let n = words.len();
            words.retain(|w| *w != mark);
            words.len() < n
        };
        let (primary, foreign) = (take("PK"), take("FK"));
        Some(Self { name: name.trim().into(), kind: words.join(" "), primary, foreign })
    }

    pub fn marks(&self) -> &'static str {
        match (self.primary, self.foreign) {
            (true, true) => "PK FK",
            (true, false) => "PK",
            (false, true) => "FK",
            _ => "",
        }
    }
}

impl std::fmt::Display for Column {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let rest = [self.kind.as_str(), self.marks()].join(" ");
        match rest.trim() {
            "" => write!(f, "{}", self.name),
            rest => write!(f, "{}: {rest}", self.name),
        }
    }
}

/// Nama baris, untuk mengenali baris yang sama setelah teksnya diubah.
pub fn row_name(row: &str) -> &str {
    row.split(':').next().unwrap_or(row).trim()
}

impl Element {
    pub fn is_table(&self) -> bool {
        matches!(self.shape(), Some((ShapeKind::Card, _)))
    }

    pub fn is_lifeline(&self) -> bool {
        matches!(self.shape(), Some((ShapeKind::Lifeline, _)))
    }

    /// Kotak baris ke-`i` di tabel, sebelum diputar.
    pub fn row_rect(&self, i: usize) -> Option<Rect> {
        let (_, r) = self.shape().filter(|_| self.is_table())?;
        let h = row_height(&self.style);
        let top = r.min.y + title_height(&self.style) + ROWS_PAD + h * i as f32;
        (i < rows(&self.text).count()).then(|| Rect::from_x_y_ranges(r.x_range(), top..=top + h))
    }

    /// Tinggi tempat konektor menempel di baris ke-`i`, sebelum diputar.
    pub fn row_middle(&self, i: usize) -> Option<f32> {
        let (_, r) = self.shape()?;
        let y = if self.is_lifeline() {
            r.min.y + lifeline_head(r) + TICK * i as f32
        } else {
            self.row_rect(i)?.center().y
        };
        Some(y.min(r.max.y))
    }

    /// Baris di titik lokal `p`.
    pub fn row_at(&self, p: Pos2) -> Option<usize> {
        let (_, r) = self.shape()?;
        if self.is_lifeline() {
            let y = p.y.min(r.max.y) - r.min.y - lifeline_head(r);
            return (y >= 0.0).then(|| (y / TICK).round() as usize);
        }
        let row = |i: &usize| self.row_rect(*i).is_some_and(|r| r.y_range().contains(p.y));
        let i = (0..rows(&self.text).count()).find(row)?;
        (p.y <= r.max.y && !rows(&self.text).nth(i).is_some_and(is_divider)).then_some(i)
    }
}
