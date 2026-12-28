//! Salin, tempel, dan gandakan.
use super::Editor;
use super::Tool;
use crate::domain::images::{self, Images};
use crate::domain::*;
use egui::{Pos2, Rect, Vec2, vec2};

const CLIP_KEY: &str = "coretan_clip";

#[derive(serde::Serialize, serde::Deserialize)]
struct Clip(#[serde(with = "images::as_base64")] Images);

impl Editor {
    /// Pilihan sekarang sebagai teks clipboard. `None` kalau nggak ada yang dipilih.
    pub fn copy(&self) -> Option<String> {
        if self.selection.is_empty() {
            return None;
        }
        // Gambar ikut di clipboard supaya bisa ditempel ke jendela Coretan lain.
        let elems = self.detached_selection();
        let page = Page { name: String::new(), elements: elems.clone() };
        let images = Doc { pages: vec![page], ..self.doc.clone() }.pruned().images;
        Some(serde_json::json!({ CLIP_KEY: elems, "images": Clip(images) }).to_string())
    }

    pub fn paste(&mut self, text: &str, at: Pos2) {
        let clip = serde_json::from_str::<serde_json::Value>(text).ok().and_then(|mut v| {
            let elems = serde_json::from_value::<Vec<Element>>(v.get_mut(CLIP_KEY)?.take()).ok()?;
            let images = v.get_mut("images").and_then(|i| serde_json::from_value::<Clip>(i.take()).ok());
            self.doc.images.extend(images.map(|c| c.0).unwrap_or_default());
            Some(elems)
        });
        if let Some(elems) = clip {
            self.paste_at(&elems, at);
        } else if !text.trim().is_empty() {
            let id = self.add_shape(ShapeKind::Text, Rect::from_min_size(at, vec2(10.0, 25.0)));
            self.get_mut(id).unwrap().text = text.trim_end().replace("\r\n", "\n").replace('\t', "    ");
            self.selection = vec![id];
            self.tool = Tool::Select;
        }
    }

    /// Tempel dengan tengahnya di `at`.
    pub fn paste_at(&mut self, elems: &[Element], at: Pos2) {
        let pts = elems.iter().flat_map(|e| match &e.kind {
            Kind::Shape { rect, .. } => vec![rect.min, rect.max],
            Kind::Draw { pts } => pts.clone(),
            // Ujung yang menempel mengikuti shape-nya, jadi posisinya sendiri nggak dihitung.
            Kind::Connector(c) => [c.a, c.b].iter().filter(|e| e.bind.is_none()).map(|e| e.pos).collect(),
        });
        let c = pts.fold(Rect::NOTHING, |mut r, p| {
            r.extend_with(p);
            r
        });
        if c.is_finite() {
            self.paste_elems(elems, self.snapped(at - c.center().to_vec2()).to_vec2());
        }
    }

    pub fn paste_elems(&mut self, elems: &[Element], offset: Vec2) {
        let mut new = remap(elems, &mut self.next_id);
        for e in &mut new {
            e.map_points(|p| p + offset);
        }
        self.selection = new.iter().map(|e| e.id).collect();
        self.elems_mut().extend(new);
        self.tool = Tool::Select;
    }

    pub fn duplicate(&mut self) {
        let e: Vec<_> = self.detached_selection();
        self.paste_elems(&e, vec2(20.0, 20.0));
    }

    /// Salinan pilihan; ujung konektor yang nempel ke shape di luar pilihan dilepas di posisinya.
    pub fn detached_selection(&self) -> Vec<Element> {
        let mut v: Vec<Element> = self.selected().cloned().collect();
        for e in &mut v {
            let Some(path) = self.scene.get(e.id).map(|c| c.path.clone()) else { continue };
            if let (Some(c), Some(a), Some(b)) = (e.connector_mut(), path.first(), path.last()) {
                (c.a.pos, c.b.pos) = (*a, *b);
                for end in [&mut c.a, &mut c.b] {
                    end.bind = end.bind.filter(|b| self.selection.contains(&b.id));
                }
            }
        }
        v
    }
}
