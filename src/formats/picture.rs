//! Gambar satu elemen, untuk format lain yang nggak punya shape-nya.
use super::export::{Exporter, Options};
use crate::domain::images::Images;
use crate::domain::{Dash, Element, FillStyle, Style};
use crate::render::Scene;
use crate::render::scene::{Prim, text_width};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use egui::{Context, Pos2, Rect};

pub struct Painter<'a> {
    pub ctx: &'a Context,
    pub exporter: &'a Exporter,
    pub images: &'a Images,
}

impl Painter<'_> {
    /// Isi base64 dari SVG sebesar `rect` elemennya, tegak.
    pub fn svg(&self, e: &Element, rect: Rect) -> String {
        let mut e = e.clone();
        e.angle = 0.0;
        let mut scene = Scene::default();
        scene.update(self.ctx, std::slice::from_ref(&e));
        // Tulisan di dalam gambar nggak ikut berubah warna di mode gelap, jadi latarnya harus ada.
        let opt = Options { background: e.is_gantt(), crop: Some(rect) };
        B64.encode(self.exporter.svg(&[&e], &scene, self.images, &opt).map_or(String::new(), |s| s.0))
    }

    pub fn width(&self, st: &Style, line: &str) -> f32 {
        text_width(self.ctx, st, line)
    }

    /// Bentuk dasarnya tanpa coretan, beserta sudut dan poros tulisannya. Coretannya ditambahkan
    /// sendiri oleh aplikasi tujuannya.
    pub fn prims(&self, e: &Element) -> (Vec<Prim>, (f32, Pos2)) {
        let mut e = e.clone();
        e.style.sketch = 0;
        e.style.fill_style = FillStyle::Solid;
        // Garis putusnya juga dari aplikasi tujuan.
        e.style.dash = Dash::Solid;
        let mut scene = Scene::default();
        scene.update(self.ctx, std::slice::from_ref(&e));
        scene.take(e.id).map_or((vec![], (0.0, Pos2::ZERO)), |c| (c.prims, c.rot))
    }
}
