//! Ikon aplikasi: huruf C yang merangkul dua bentuk, kotak dan lingkaran.
use resvg::{tiny_skia, usvg};

const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">
<defs>
<linearGradient id="bg" x1="0.1" y1="0" x2="0.7" y2="1">
<stop offset="0" stop-color="#5C9DFF"/><stop offset="1" stop-color="#1D4FD8"/>
</linearGradient>
</defs>
<rect x="100" y="100" width="824" height="824" rx="190" fill="url(#bg)"/>
<g transform="translate(20 0)">
<path d="M517 289 A224 224 0 1 0 517 735" fill="none" stroke="#fff" stroke-width="84" stroke-linecap="round"/>
<rect x="591" y="294" width="160" height="160" rx="46" fill="#fff"/>
<circle cx="671" cy="650" r="84" fill="#BBD7FF"/>
</g>
</svg>"##;

pub fn render(px: u32) -> Option<tiny_skia::Pixmap> {
    let tree = usvg::Tree::from_str(SVG, &Default::default(), &Default::default()).ok()?;
    let mut pix = tiny_skia::Pixmap::new(px, px)?;
    let k = px as f32 / 1024.0;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pix.as_mut());
    Some(pix)
}
