//! Beberapa SVG jadi satu PDF, satu gambar per halaman A4. Teksnya tetap bisa dicari dan disalin.
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, TextStr};
use std::collections::HashMap;
use std::sync::Arc;
use svg2pdf::usvg;

/// A4 dalam poin, sisi pendek dulu.
const A4: (f32, f32) = (595.0, 842.0);
const MARGIN: f32 = 36.0;
/// Satu unit kanvas = satu piksel 96 dpi. Gambar kecil nggak dibesarkan melebihi ini.
const POINT: f32 = 0.75;

/// Font yang sama dengan yang dipakai di layar.
#[derive(Default)]
pub struct Fonts(usvg::fontdb::Database);

impl Fonts {
    pub fn add(&mut self, bytes: Vec<u8>) {
        self.0.load_font_data(bytes);
    }
}

pub fn write(title: &str, svgs: &[String], fonts: &Fonts) -> Result<Vec<u8>, String> {
    let mut db = fonts.0.clone();
    if svgs.iter().any(|s| !s.is_ascii()) {
        db.load_system_fonts();
    }
    let opt = usvg::Options { fontdb: Arc::new(db), ..Default::default() };

    let mut alloc = Ref::new(1);
    let (catalog, tree, info) = (alloc.bump(), alloc.bump(), alloc.bump());
    let mut pdf = Pdf::new();
    let mut pages = vec![];
    for svg in svgs {
        let drawing = usvg::Tree::from_str(svg, &opt).map_err(|e| e.to_string())?;
        let (chunk, id) = svg2pdf::to_chunk(&drawing, svg2pdf::ConversionOptions::default())
            .map_err(|e| format!("{e:?}"))?;
        let mut ids = HashMap::new();
        pdf.extend(&chunk.renumber(|old| *ids.entry(old).or_insert_with(|| alloc.bump())));
        let (page, content) = (alloc.bump(), alloc.bump());
        pages.push(page);

        let (w, h) = (drawing.size().width(), drawing.size().height());
        let paper = if w > h { (A4.1, A4.0) } else { A4 };
        let fit = ((paper.0 - MARGIN * 2.0) / w).min((paper.1 - MARGIN * 2.0) / h).min(POINT);
        let (w, h) = (w * fit, h * fit);

        let mut p = pdf.page(page);
        p.media_box(Rect::new(0.0, 0.0, paper.0, paper.1)).parent(tree).contents(content);
        p.resources().x_objects().pair(Name(b"D"), ids[&id]);
        p.finish();
        let mut c = Content::new();
        c.transform([w, 0.0, 0.0, h, (paper.0 - w) / 2.0, (paper.1 - h) / 2.0]);
        c.x_object(Name(b"D"));
        pdf.stream(content, &c.finish());
    }
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree).count(pages.len() as i32).kids(pages);
    pdf.document_info(info).title(TextStr(title)).creator(TextStr("Coretan"));
    Ok(pdf.finish())
}
