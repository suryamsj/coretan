//! Catatan halaman di PDF: gambarnya di atas, tulisannya di bawah, lanjut ke lembar berikutnya kalau panjang.
use super::export::{Face, esc, hex};
use super::pdf::{A4, MARGIN, Sheet, fit};
use crate::domain::Rgb;
use crate::domain::notes::{self, Block, Look};
use crate::render::text::bold;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, Context, FontFamily, FontId, Rect, Vec2, pos2, vec2};
use std::fmt::Write;

const BODY: f32 = 11.0;
const LEADING: f32 = 1.45;
const INDENT: f32 = 16.0;
/// Jarak gambar ke catatannya.
const GAP: f32 = 20.0;
/// Bagian kertas yang paling banyak dipakai gambar kalau catatannya panjang.
const SHARE: f32 = 0.6;
const INK: Rgb = [33, 37, 41];
const SOFT: Rgb = [92, 99, 106];
const RULE: Rgb = [190, 196, 202];
/// Diukur lebih besar dari aslinya, supaya pembulatan ke piksel layar nggak kelihatan.
const PRECISION: f32 = 4.0;

/// Satu baris yang sudah dipenggal. Isinya SVG dengan titik nol di kiri atas baris.
struct Row {
    svg: String,
    height: f32,
    /// Judul jangan ditinggal sendirian di dasar kertas.
    with_next: bool,
}

#[allow(clippy::too_many_arguments)]
fn text(out: &mut String, faces: &[Face; 2], look: Look, ink: Rgb, size: f32, x: f32, y: f32, s: &str) {
    const SLANT: f32 = 0.2;
    let f = &faces[usize::from(look.bold)];
    // Dimiringkan sendiri: nggak semua sistem punya huruf miring yang lebarnya sama.
    let slant = if look.italic {
        format!(" transform=\"matrix(1 0 {} 1 {:.3} 0)\"", -SLANT, SLANT * y)
    } else {
        String::new()
    };
    let _ = writeln!(
        out,
        "<text{slant} xml:space=\"preserve\" x=\"{x:.2}\" y=\"{y:.2}\" font-family=\"'{}', sans-serif\" font-weight=\"{}\" font-size=\"{size}\" fill=\"{}\">{}</text>",
        esc(&f.family),
        f.weight,
        hex(ink),
        esc(s)
    );
}

/// Penanda daftar, di dalam ruang selebar `INDENT` yang mulai di `x`.
fn marker(out: &mut String, faces: &[Face; 2], line: &notes::Line, x: f32, baseline: f32) {
    let ink = hex(INK);
    match line.block {
        Block::Text | Block::Heading(_) | Block::Quote | Block::Divider => {}
        Block::Bullet => {
            let (x, y) = (x + 4.0, baseline - BODY * 0.33);
            let _ = writeln!(out, "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"1.7\" fill=\"{ink}\"/>");
        }
        Block::Number => text(out, faces, Look::default(), INK, BODY, x, baseline, line.marker.trim_end()),
        Block::Check(done) => {
            let y = baseline - 8.2;
            let pen = format!("fill=\"none\" stroke=\"{ink}\" stroke-width=\"0.9\"");
            let _ = writeln!(
                out,
                "<rect x=\"{:.2}\" y=\"{y:.2}\" width=\"9\" height=\"9\" rx=\"1.5\" {pen}/>",
                x + 0.5
            );
            if done {
                let _ = writeln!(out, "<path d=\"M{:.2} {:.2}l2 2.2l3.8 -4.6\" {pen}/>", x + 2.2, y + 4.7);
            }
        }
    }
}

fn rows(ctx: &Context, faces: &[Face; 2], source: &str, width: f32) -> Vec<Row> {
    let mut out: Vec<Row> = vec![];
    for raw in source.trim_end().lines() {
        // Tab di tengah kalimat nggak ada artinya di SVG.
        let raw = raw.replace('\t', "    ");
        let line = notes::read(&raw);
        if line.body.trim().is_empty() && line.block == Block::Text {
            if !out.is_empty() {
                out.push(Row { svg: String::new(), height: BODY * 0.8, with_next: false });
            }
            continue;
        }
        if line.block == Block::Divider {
            let y = BODY * 0.8;
            let svg = format!(
                "<path d=\"M0 {y}H{width}\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.8\"/>\n",
                hex(RULE)
            );
            out.push(Row { svg, height: y * 2.0, with_next: false });
            continue;
        }
        let heading = match line.block {
            Block::Heading(level) => Some([18.0, 15.0, 12.5][usize::from(level.clamp(1, 3)) - 1]),
            _ => None,
        };
        let size = heading.unwrap_or(BODY);
        let listed = !matches!(line.block, Block::Text | Block::Heading(_));
        let number = if line.block == Block::Number { line.marker.len() as f32 * BODY * 0.6 } else { 0.0 };
        let left = (line.indent.len() as f32 * INDENT / 4.0).min(width / 3.0);
        let inset = left + if listed { INDENT.max(number) } else { 0.0 };

        let mut job = LayoutJob::default();
        let ink = if line.block == Block::Quote { SOFT } else { INK };
        let mut looks: Vec<Look> = vec![];
        for s in notes::spans(line.body).iter().filter(|s| !s.mark) {
            let look = Look { bold: s.look.bold || heading.is_some(), ..s.look };
            let family = if look.bold { bold() } else { FontFamily::Proportional };
            let mut format = TextFormat::simple(FontId::new(size * PRECISION, family), Color32::BLACK);
            format.line_height = Some(size * LEADING * PRECISION);
            job.append(s.text, 0.0, format);
            looks.extend(s.text.chars().map(|_| look));
        }
        job.wrap.max_width = (width - inset) * PRECISION;
        let galley = ctx.fonts_mut(|f| f.layout_job(job));

        if heading.is_some() && !out.is_empty() {
            out.push(Row { svg: String::new(), height: BODY * 0.4, with_next: false });
        }
        let mut looks = looks.into_iter();
        for (i, row) in galley.rows.iter().enumerate() {
            let mut svg = String::new();
            let baseline = row.row.glyphs.first().map_or(size, |g| g.pos.y / PRECISION);
            if i == 0 {
                marker(&mut svg, faces, &line, left, baseline);
            }
            let glyphs: Vec<_> = row.row.glyphs.iter().zip(looks.by_ref()).collect();
            for run in glyphs.chunk_by(|a, b| a.1 == b.1) {
                let words: String = run.iter().map(|g| g.0.chr).collect();
                let x = inset + (row.pos.x + run[0].0.pos.x) / PRECISION;
                text(&mut svg, faces, run[0].1, ink, size, x, baseline, words.trim_end());
                let last = run.iter().rfind(|g| !g.0.chr.is_whitespace()).filter(|_| run[0].1.strike);
                if let Some((g, _)) = last {
                    let to = inset + (row.pos.x + g.pos.x + g.advance_width) / PRECISION;
                    let y = baseline - size * 0.28;
                    let _ = writeln!(
                        svg,
                        "<path d=\"M{x:.2} {y:.2}H{to:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.8\"/>",
                        hex(ink)
                    );
                }
            }
            let height = row.row.size.y.max(size * LEADING * PRECISION) / PRECISION;
            if line.block == Block::Quote {
                let _ = writeln!(
                    svg,
                    "<rect x=\"{:.2}\" y=\"0\" width=\"2\" height=\"{height:.2}\" fill=\"{}\"/>",
                    left + 2.0,
                    hex(RULE)
                );
            }
            out.push(Row { svg, height, with_next: heading.is_some() });
        }
    }
    out
}

/// Ambil baris sebanyak yang muat di `room`; paling sedikit satu, supaya selalu maju.
fn take(rows: &mut std::vec::IntoIter<Row>, room: f32) -> Vec<Row> {
    let left = rows.as_slice();
    let mut used = 0.0;
    let mut n = left
        .iter()
        .take_while(|r| {
            used += r.height;
            used <= room
        })
        .count();
    if n < left.len() {
        let kept = left[..n].iter().rposition(|r| !r.with_next).map_or(0, |i| i + 1);
        n = if kept > 0 { kept } else { n };
    }
    rows.take(n.max(1)).collect()
}

fn block(rows: &[Row], width: f32, top: f32) -> (String, Rect) {
    let height: f32 = rows.iter().map(|r| r.height).sum();
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width:.2} {height:.2}\" width=\"{width:.2}\" height=\"{height:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\">\n"
    );
    let mut y = 0.0;
    for r in rows {
        let _ = writeln!(svg, "<g transform=\"translate(0 {y:.2})\">\n{}</g>", r.svg);
        y += r.height;
    }
    svg.push_str("</svg>\n");
    (svg, Rect::from_min_size(pos2(MARGIN, top), vec2(width, height)))
}

pub fn sheets(ctx: &Context, faces: &[Face; 2], drawing: Option<(String, Vec2)>, source: &str) -> Vec<Sheet> {
    let room = A4 - Vec2::splat(MARGIN * 2.0);
    let rows = rows(ctx, faces, source, room.x);
    let wanted: f32 = rows.iter().map(|r| r.height).sum();
    let mut rows = rows.into_iter();
    let mut out = vec![];
    let mut first = Sheet { paper: A4, parts: vec![] };
    let mut top = MARGIN;
    if let Some((svg, size)) = drawing {
        // Catatan yang pendek nggak perlu bikin gambarnya mengecil.
        let tallest = (room.y - GAP - wanted).max(room.y * SHARE);
        let size = fit(size, vec2(room.x, tallest));
        first.parts.push((svg, Rect::from_min_size(pos2((A4.x - size.x) / 2.0, top), size)));
        top += size.y + GAP;
    }
    let mut sheet = first;
    while !rows.as_slice().is_empty() {
        let part = take(&mut rows, A4.y - MARGIN - top);
        sheet.parts.push(block(&part, room.x, top));
        out.push(std::mem::replace(&mut sheet, Sheet { paper: A4, parts: vec![] }));
        top = MARGIN;
        // Lembar baru nggak dimulai dengan baris kosong.
        while rows.as_slice().first().is_some_and(|r| r.svg.is_empty()) {
            rows.next();
        }
    }
    out
}
