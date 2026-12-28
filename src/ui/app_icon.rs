//! Ikon aplikasi: dua shape yang disambung.
use crate::domain::ShapeKind;
use egui::{Pos2, Rect, pos2, vec2};
use resvg::{tiny_skia, usvg};

fn svg() -> String {
    let points =
        |v: &[Pos2]| v.iter().map(|q| format!("{:.1},{:.1}", q.x, q.y)).collect::<Vec<_>>().join(" ");
    let a = ShapeKind::Rounded.outline(Rect::from_min_size(pos2(232.0, 262.0), vec2(270.0, 190.0)));
    let b = ShapeKind::Ellipse.outline(Rect::from_min_size(pos2(530.0, 560.0), vec2(262.0, 200.0)));
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1024 1024\" width=\"1024\" height=\"1024\">\
         <rect x=\"100\" y=\"100\" width=\"824\" height=\"824\" rx=\"185\" fill=\"#2F4BD8\"/>\
         <g fill=\"none\" stroke=\"#fff\" stroke-width=\"34\" stroke-linejoin=\"round\" stroke-linecap=\"round\">\
         <polygon points=\"{}\"/><polygon points=\"{}\" fill=\"#fff\"/>\
         <path d=\"M367 452 C362 560 380 662 500 660 M446 606 L502 660 L446 714\"/></g></svg>",
        points(&a),
        points(&b)
    )
}

pub fn render(px: u32) -> Option<tiny_skia::Pixmap> {
    let tree = usvg::Tree::from_str(&svg(), &Default::default(), &Default::default()).ok()?;
    let mut pix = tiny_skia::Pixmap::new(px, px)?;
    let k = px as f32 / 1024.0;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pix.as_mut());
    Some(pix)
}
