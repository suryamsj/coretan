//! Export SVG (teks tetap teks) dan PNG (SVG yang sama dirender resvg).
use super::image_file::data_url;
use super::{notes, pdf};
use crate::domain::images::Images;
use crate::domain::{Element, Font, Goto, Rgb, web_address};
use crate::lang::tr;
use crate::render::fonts::Fonts;
use crate::render::scene::{Paint, Prim, Scene};
use egui::{Context, Pos2, Rect, Vec2};
use resvg::{tiny_skia, usvg};
use std::fmt::Write;
use std::sync::Arc;

pub struct Options {
    pub background: bool,
    /// Daerah yang diambil; `None` = semuanya dengan sedikit tepi.
    pub crop: Option<Rect>,
}

pub(super) struct Face {
    pub family: String,
    pub weight: u16,
}

pub struct Exporter {
    db: Arc<usvg::fontdb::Database>,
    faces: Vec<Face>,
    /// Font catatan: biasa dan tebal.
    notes: [Face; 2],
    pdf_fonts: pdf::Fonts,
}

pub(super) fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub(super) fn esc(s: &str) -> String {
    // Karakter kontrol nggak valid di XML 1.0.
    s.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn d(pts: &[Pos2], closed: bool) -> String {
    let mut s = String::new();
    for (i, p) in pts.iter().enumerate() {
        let _ = write!(s, "{}{:.2} {:.2}", if i == 0 { "M" } else { "L" }, p.x, p.y);
    }
    if closed {
        s.push('Z');
    }
    s
}

impl Exporter {
    pub fn new(fonts: &Fonts) -> Self {
        let mut db = usvg::fontdb::Database::new();
        let mut pdf_fonts = pdf::Fonts::default();
        let mut face = |data: &egui::FontData| {
            let bytes = (*data.font).as_ref().to_vec();
            pdf_fonts.add(bytes.clone());
            let ids = db.load_font_source(usvg::fontdb::Source::Binary(Arc::new(bytes)));
            let info = ids.iter().filter_map(|i| db.face(*i)).find(|i| i.index == data.index);
            Face {
                family: info.and_then(|i| i.families.first()).map_or("sans-serif".into(), |f| f.0.clone()),
                weight: info.map_or(400, |i| i.weight.0),
            }
        };
        let faces = Font::ALL.iter().map(|f| face(fonts.primary(*f))).collect();
        let notes = [face(fonts.primary(Font::Sans)), face(fonts.bold())];
        // Cadangan untuk glyph yang nggak ada di font utama (emoji, simbol).
        for data in fonts.defs.font_data.values() {
            db.load_font_data((*data.font).as_ref().to_vec());
            pdf_fonts.add((*data.font).as_ref().to_vec());
        }
        Self { db: Arc::new(db), faces, notes, pdf_fonts }
    }

    /// `None` kalau nggak ada yang bisa diexport.
    pub fn svg(
        &self,
        elems: &[&Element],
        scene: &Scene,
        images: &Images,
        opt: &Options,
    ) -> Option<(String, Rect)> {
        let r = elems
            .iter()
            .filter_map(|e| Some(scene.get(e.id)?.bounds.expand(e.style.width + 6.0)))
            .reduce(|a, b| a.union(b))?
            .expand(14.0);
        let r = opt.crop.unwrap_or(r);
        let mut s = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{:.2} {:.2} {:.2} {:.2}\" width=\"{:.2}\" height=\"{:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\">\n",
            r.min.x,
            r.min.y,
            r.width(),
            r.height(),
            r.width(),
            r.height()
        );
        if opt.background {
            let _ = writeln!(
                s,
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"#ffffff\"/>",
                r.min.x,
                r.min.y,
                r.width(),
                r.height()
            );
        }
        for e in elems {
            let Some(c) = scene.get(e.id) else { continue };
            let turn = if c.rot.0 == 0.0 {
                String::new()
            } else {
                let (a, p) = (c.rot.0.to_degrees(), c.rot.1);
                format!(" transform=\"rotate({a:.3} {:.2} {:.2})\"", p.x, p.y)
            };
            let link = match &e.link {
                Some(Goto::Web(url)) => web_address(url),
                _ => None,
            };
            if let Some(url) = &link {
                let _ = writeln!(s, "<a href=\"{}\" target=\"_blank\">", esc(url));
            }
            let _ = writeln!(s, "<g opacity=\"{:.2}\">", e.style.opacity);
            for p in &c.prims {
                let _ = match p {
                    Prim::Fill { pts, paint, .. } => {
                        let fill = match paint {
                            Paint::Rgb(c) => hex(*c),
                            Paint::Paper => "#ffffff".into(),
                        };
                        writeln!(s, "<path d=\"{}\" fill=\"{fill}\"/>", d(pts, true))
                    }
                    Prim::Image { key, rect } => match images.get(key) {
                        Some(b) => writeln!(
                            s,
                            "<image{turn} x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" preserveAspectRatio=\"none\" href=\"{}\"/>",
                            rect.min.x,
                            rect.min.y,
                            rect.width(),
                            rect.height(),
                            data_url(b)
                        ),
                        None => Ok(()),
                    },
                    Prim::Logo { brand, rect } => writeln!(
                        s,
                        "<g{turn}><path transform=\"translate({:.2} {:.2}) scale({:.5})\" fill=\"{}\" d=\"{}\"/></g>",
                        rect.min.x,
                        rect.min.y,
                        rect.width() / brand.view,
                        hex(brand.color),
                        brand.path
                    ),
                    Prim::Stroke { pts, closed, width, color } => writeln!(
                        s,
                        "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{width:.2}\"/>",
                        d(pts, *closed),
                        hex(*color)
                    ),
                    Prim::Text { line, x, baseline, center, size, font, color, up, .. } => {
                        let turn = match up {
                            Some(p) => format!(" transform=\"rotate(-90 {:.2} {:.2})\"", p.x, p.y),
                            None => turn.clone(),
                        };
                        let f = &self.faces[Font::ALL.iter().position(|k| k == font).unwrap_or(0)];
                        let generic = ["cursive", "sans-serif", "monospace"][*font as usize];
                        writeln!(
                            s,
                            "<text{turn} xml:space=\"preserve\" x=\"{x:.2}\" y=\"{baseline:.2}\" text-anchor=\"{}\" font-family=\"'{}', {generic}\" font-weight=\"{}\" font-size=\"{size}\" fill=\"{}\">{}</text>",
                            if *center { "middle" } else { "start" },
                            esc(&f.family),
                            f.weight,
                            hex(*color),
                            esc(line)
                        )
                    }
                };
            }
            s.push_str(if link.is_some() { "</g>\n</a>\n" } else { "</g>\n" });
        }
        s.push_str("</svg>\n");
        Some((s, r))
    }

    /// Satu halaman dokumen jadi lembar A4. Kosong kalau nggak ada gambar maupun catatannya.
    pub fn sheets(&self, ctx: &Context, drawing: Option<(String, Vec2)>, text: &str) -> Vec<pdf::Sheet> {
        if text.trim().is_empty() {
            return drawing.map(|(svg, size)| pdf::Sheet::drawing(svg, size)).into_iter().collect();
        }
        notes::sheets(ctx, &self.notes, drawing, text)
    }

    pub fn pdf(&self, title: &str, sheets: &[pdf::Sheet]) -> Result<Vec<u8>, String> {
        pdf::write(title, sheets, &self.pdf_fonts)
    }

    pub fn png(&self, svg: &str, scale: f32) -> Result<Vec<u8>, String> {
        let db = self.db.clone();
        let exotic = !svg.is_ascii();
        let fonts = usvg::FontdbResolver::new(move || {
            let mut db = (*db).clone();
            // Emoji, CJK, dll. butuh font sistem; dimuat cuma kalau perlu karena agak lama.
            if exotic {
                db.load_system_fonts();
            }
            db
        });
        let res = usvg::Resolvers { font: &fonts, ..Default::default() };
        let tree = usvg::Tree::from_str(svg, &usvg::Options::default(), &res).map_err(|e| e.to_string())?;
        // Kanvas raksasa diturunin skalanya daripada gagal alokasi memori.
        let size = tree.size();
        let scale = scale.min(16_000.0 / size.width().max(size.height()));
        let dim = |v: f32| ((v * scale).ceil() as u32).max(1);
        let mut pix = tiny_skia::Pixmap::new(dim(size.width()), dim(size.height()))
            .ok_or_else(|| tr("Drawing is too large to export"))?;
        resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pix.as_mut());
        pix.encode_png().map_err(|e| e.to_string())
    }
}
