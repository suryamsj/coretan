//! Susun hasil perbandingan jadi gambar: kedua diagramnya, lalu tabel angkanya.
use crate::domain::geometry::Geo;
use crate::domain::*;
use crate::lang::tr;
use egui::{Pos2, Rect, Vec2, pos2, vec2};

pub const GOOD: Rgb = [43, 138, 62];
pub const BAD: Rgb = [201, 42, 42];
const GRAY: Rgb = [110, 118, 128];
const RULE: Rgb = [206, 212, 218];
const COLUMNS: [f32; 4] = [260.0, 230.0, 230.0, 210.0];
const ROW: f32 = 38.0;
const GAP: f32 = 110.0;

/// Satu baris tabel: nama, sebelum, sesudah, bedanya, dan warna bedanya.
pub struct Line {
    pub cells: [String; 4],
    pub ink: Option<Rgb>,
}

pub struct Report {
    pub title: String,
    pub note: String,
    pub figures: Vec<Line>,
    pub parts: Vec<Line>,
}

struct Sheet {
    out: Vec<Element>,
    next: Id,
}

impl Sheet {
    fn push(&mut self, style: Style, text: &str, kind: Kind) {
        self.next += 1;
        self.out.push(Element::new(self.next, style, text, kind));
    }

    fn text(&mut self, at: Pos2, width: f32, size: f32, text: &str, ink: Rgb) {
        let style = Style { stroke: ink, sketch: 0, font: Font::Sans, font_size: size, ..Style::default() };
        let rect = Rect::from_min_size(at, vec2(width, size * 1.4));
        self.push(style, text, Kind::Shape { shape: ShapeKind::Text, rect, wrap: true });
    }

    fn rule(&mut self, y: f32, from: f32, to: f32) {
        let style = Style { stroke: RULE, sketch: 0, width: 1.0, ..Style::default() };
        let end = |x| End { pos: pos2(x, y), bind: None, head: Head::None };
        self.push(style, "", Kind::Connector(Connector::new(end(from), end(to), Route::Straight)));
    }

    /// Tempel diagram dengan pojok kiri atas di `at`.
    fn diagram(&mut self, elems: &[Element], from: Pos2, at: Pos2) {
        for mut e in remap(elems, &mut self.next) {
            e.map_points(|p| p + (at - from));
            // Tautan ke halaman nggak ada artinya di sini.
            (e.locked, e.link) = (false, None);
            self.out.push(e);
        }
    }

    fn table(&mut self, mut y: f32, x: f32, head: &str, lines: &[Line]) -> f32 {
        let width: f32 = COLUMNS.iter().sum();
        let heads = [head, tr("Before"), tr("After"), tr("Change")];
        let row = |sheet: &mut Self, y: f32, cells: [&str; 4], ink: [Rgb; 4], size: f32| {
            let mut left = x;
            for ((cell, ink), w) in cells.into_iter().zip(ink).zip(COLUMNS) {
                if !cell.is_empty() {
                    sheet.text(pos2(left, y + (ROW - size * 1.4) / 2.0), w - 12.0, size, cell, ink);
                }
                left += w;
            }
        };
        row(self, y, heads, [GRAY; 4], 14.0);
        for line in lines {
            y += ROW;
            self.rule(y, x, x + width);
            let cells = [0, 1, 2, 3].map(|i| line.cells[i].as_str());
            row(self, y, cells, [INK, INK, INK, line.ink.unwrap_or(GRAY)], 17.0);
        }
        y + ROW
    }
}

/// Kotak yang memuat semuanya, termasuk konektor yang keluar dari shape-nya.
fn area(elems: &[Element]) -> Rect {
    let shapes = elems.iter().filter_map(Element::geo).map(|g: Geo| g.aabb());
    let points = elems.iter().filter_map(|e| match &e.kind {
        Kind::Draw { pts } => Some(Rect::from_points(pts)),
        Kind::Connector(c) => Some(Rect::from_points(&c.via)),
        Kind::Shape { .. } => None,
    });
    let all = shapes.chain(points).filter(|r| r.is_finite()).reduce(|a, b| a.union(b));
    all.unwrap_or(Rect::from_min_size(Pos2::ZERO, Vec2::ZERO))
}

pub fn draw(before: &[Element], after: &[Element], r: &Report) -> Vec<Element> {
    let mut sheet = Sheet { out: vec![], next: 0 };
    let table: f32 = COLUMNS.iter().sum();
    let (a, b) = (area(before), area(after));
    // Tulisan di bawah ikon menjorok keluar kotaknya.
    let height = a.height().max(b.height()) + 50.0;
    let width = (a.width() + GAP + b.width()).max(table);
    let left = [0.0, (a.width() + GAP).max(width - b.width())];
    sheet.text(pos2(0.0, 0.0), width, 28.0, &r.title, INK);
    sheet.text(pos2(0.0, 44.0), width, 15.0, &r.note, GRAY);
    for ((x, name), (elems, area)) in left.into_iter().zip(["Before", "After"]).zip([(before, a), (after, b)])
    {
        sheet.text(pos2(x, 96.0), area.width().max(120.0), 20.0, tr(name), INK);
        sheet.diagram(elems, area.min, pos2(x, 142.0));
    }
    let x = (width - table) / 2.0;
    let y = sheet.table(142.0 + height + 24.0, x, tr("Result"), &r.figures);
    if !r.parts.is_empty() {
        sheet.table(y + 26.0, x, tr("How busy"), &r.parts);
    }
    sheet.out
}
