//! Gambar kecil sebuah diagram, untuk galeri template dan pratinjau teks.
use crate::domain::{Element, Id};
use crate::render::paint::paint;
use crate::render::{Scene, Textures, View};
use egui::{Color32, Context, Rect, Ui};

pub struct Preview {
    pub elems: Vec<Element>,
    scene: Scene,
}

impl Preview {
    pub fn new(ctx: &Context, elems: Vec<Element>) -> Self {
        let mut scene = Scene::default();
        scene.update(ctx, &elems);
        Self { elems, scene }
    }

    pub fn show(&self, ui: &Ui, area: Rect, dark: bool, paper: Color32) {
        let ids: Vec<Id> = self.elems.iter().map(|e| e.id).collect();
        let Some(b) = self.scene.bounds(&ids) else { return };
        let zoom = (area.width() / b.width()).min(area.height() / b.height()).min(1.0);
        let view = View { pan: area.center() - b.center() * zoom, zoom };
        let p = ui.painter_at(area.expand(4.0));
        for c in self.elems.iter().filter_map(|e| self.scene.get(e.id)) {
            paint(&p, c, view, dark, paper, false, &Textures::default());
        }
    }
}
