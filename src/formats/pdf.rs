//! Lembar-lembar A4 berisi SVG jadi satu PDF. Teksnya tetap bisa dicari dan disalin.
use egui::{Rect, Vec2, vec2};
use pdf_writer::{Content, Finish, Name, Pdf, Rect as Rectangle, Ref, TextStr};
use std::collections::HashMap;
use std::sync::Arc;
use svg2pdf::usvg;

/// Dalam poin.
pub const A4: Vec2 = vec2(595.0, 842.0);
pub const MARGIN: f32 = 36.0;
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

/// Satu lembar kertas. Ukuran dan letaknya dalam poin, dihitung dari kiri atas.
pub struct Sheet {
    pub paper: Vec2,
    pub parts: Vec<(String, Rect)>,
}

/// Ukuran gambar di dalam `room`.
pub fn fit(size: Vec2, room: Vec2) -> Vec2 {
    size * (room / size).min_elem().min(POINT)
}

impl Sheet {
    /// Gambar di tengah kertas yang diputar mengikuti bentuknya.
    pub fn drawing(svg: String, size: Vec2) -> Self {
        let paper = if size.x > size.y { A4.yx() } else { A4 };
        let size = fit(size, paper - Vec2::splat(MARGIN * 2.0));
        Self { paper, parts: vec![(svg, Rect::from_center_size((paper / 2.0).to_pos2(), size))] }
    }
}

pub fn write(title: &str, sheets: &[Sheet], fonts: &Fonts) -> Result<Vec<u8>, String> {
    let mut db = fonts.0.clone();
    if sheets.iter().flat_map(|s| &s.parts).any(|p| !p.0.is_ascii()) {
        db.load_system_fonts();
    }
    let opt = usvg::Options { fontdb: Arc::new(db), ..Default::default() };

    let mut alloc = Ref::new(1);
    let (catalog, tree, info) = (alloc.bump(), alloc.bump(), alloc.bump());
    let mut pdf = Pdf::new();
    let mut pages = vec![];
    for sheet in sheets {
        let mut c = Content::new();
        let mut placed = vec![];
        for (i, (svg, r)) in sheet.parts.iter().enumerate() {
            let drawing = usvg::Tree::from_str(svg, &opt).map_err(|e| e.to_string())?;
            let (chunk, id) = svg2pdf::to_chunk(&drawing, svg2pdf::ConversionOptions::default())
                .map_err(|e| format!("{e:?}"))?;
            let mut ids = HashMap::new();
            pdf.extend(&chunk.renumber(|old| *ids.entry(old).or_insert_with(|| alloc.bump())));
            let name = format!("D{i}");
            c.save_state();
            // Sumbu tegak PDF naik dari bawah.
            c.transform([r.width(), 0.0, 0.0, r.height(), r.min.x, sheet.paper.y - r.max.y]);
            c.x_object(Name(name.as_bytes()));
            c.restore_state();
            placed.push((name, ids[&id]));
        }
        let (page, content) = (alloc.bump(), alloc.bump());
        pages.push(page);
        let mut p = pdf.page(page);
        p.media_box(Rectangle::new(0.0, 0.0, sheet.paper.x, sheet.paper.y)).parent(tree).contents(content);
        p.resources().x_objects().pairs(placed.iter().map(|(name, id)| (Name(name.as_bytes()), *id)));
        p.finish();
        pdf.stream(content, &c.finish());
    }
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree).count(pages.len() as i32).kids(pages);
    pdf.document_info(info).title(TextStr(title)).creator(TextStr("Coretan"));
    Ok(pdf.finish())
}
