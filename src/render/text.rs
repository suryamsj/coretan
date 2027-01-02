//! Pemenggalan dan penempatan teks.
use super::scene::Prim;
use crate::domain::{Font, Style};
use egui::text::LayoutJob;
use egui::{Align2, Color32, Context, FontFamily, FontId, Rect, pos2};
use std::sync::Arc;

pub fn family(f: Font) -> FontFamily {
    match f {
        Font::Hand => FontFamily::Name("hand".into()),
        Font::Sans => FontFamily::Proportional,
        Font::Mono => FontFamily::Monospace,
    }
}

/// Huruf tebal untuk catatan.
pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// Tinggi baris paling banyak segini kali ukuran hurufnya. Font tulisan tangan di Windows punya
/// ruang kosong besar di atas dan bawahnya, jadi judul berbaris-baris bakal menimpa isi kotaknya.
const TALLEST: f32 = 1.43;

pub fn job(ctx: &Context, font: FontId, text: &str, color: Color32, wrap: f32) -> LayoutJob {
    let most = font.size * TALLEST;
    let tall = ctx.fonts_mut(|f| f.row_height(&font)) > most;
    let mut job = LayoutJob::simple(text.to_owned(), font, color, wrap);
    for s in job.sections.iter_mut().filter(|_| tall) {
        s.format.line_height = Some(most);
    }
    job
}

/// Pecah teks jadi baris pada ukuran dunia (zoom 1), supaya posisi patahan nggak berubah saat zoom.
pub fn layout(ctx: &Context, st: &Style, text: &str, wrap: f32) -> Arc<egui::Galley> {
    let font = FontId::new(st.font_size, family(st.font));
    let job = job(ctx, font, text, Color32::BLACK, wrap.max(8.0));
    ctx.fonts_mut(|f| f.layout_job(job))
}

/// Tambahkan teks ke `out`, balikin kotak yang ditempatinya.
pub fn text_prims(
    ctx: &Context,
    out: &mut Vec<Prim>,
    st: &Style,
    text: &str,
    area: Rect,
    align: Align2,
    wrap: f32,
) -> Rect {
    let g = layout(ctx, st, text, wrap);
    let h = g.size().y;
    let top = match align.y() {
        egui::Align::Min => area.min.y,
        egui::Align::Center => area.center().y - h / 2.0,
        egui::Align::Max => area.max.y - h,
    };
    let center = align.x() == egui::Align::Center;
    let x = if center { area.center().x } else { area.min.x };
    for row in &g.rows {
        let line = row.row.text().trim_end().to_owned();
        let Some(glyph) = row.row.glyphs.first() else { continue };
        let t = top + row.pos.y;
        out.push(Prim::Text {
            line,
            x,
            // Digambar sebaris-sebaris dengan tinggi asli font-nya, jadi naikkan selisihnya.
            top: t + (glyph.line_height - glyph.font_height) / 2.0,
            baseline: t + glyph.pos.y,
            center,
            size: st.font_size,
            font: st.font,
            color: st.text.unwrap_or(st.stroke),
            up: None,
        });
    }
    let left = if center { x - g.size().x / 2.0 } else { x };
    Rect::from_min_size(pos2(left, top), g.size())
}
