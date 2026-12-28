//! Menaruh komponen dari palet, dan logo di shape yang sudah ada.
use super::{Editor, Tool};
use crate::domain::brand::Brand;
use crate::domain::{Element, Id, ShapeKind};
use crate::lang::tr;
use egui::{Rect, Vec2, vec2};

impl Tool {
    /// Bentuk yang ditaruh alat ini, dan ukurannya kalau cuma diklik.
    pub fn stamp(self) -> Option<(ShapeKind, Vec2)> {
        let plain = |k: ShapeKind| Some((k, k.default_size()));
        match self {
            Tool::Shape(k) => plain(k),
            Tool::Part(role) => plain(role.shape()),
            Tool::Logo(_) => Some((ShapeKind::Rounded, vec2(180.0, 80.0))),
            _ => None,
        }
    }
}

impl Editor {
    pub fn add_stamp(&mut self, tool: Tool, rect: Rect) -> Option<Id> {
        let id = self.add_shape(tool.stamp()?.0, rect);
        let e = self.get_mut(id)?;
        match tool {
            Tool::Logo(brand) => put_logo(e, Brand::find(brand)),
            Tool::Part(role) => {
                e.text = tr(role.label()).to_owned();
                e.sim = Some(role.defaults());
            }
            _ => {}
        }
        Some(id)
    }

    pub fn set_logo(&mut self, id: Id, brand: Option<&Brand>) {
        if let Some(e) = self.get_mut(id) {
            put_logo(e, brand);
        }
    }

    /// Pasang logo ke yang namanya dikenal: di pilihan, atau di seluruh halaman kalau nggak ada pilihan.
    pub fn logos_by_name(&mut self) -> usize {
        let chosen = self.selection.clone();
        let mut count = 0;
        for e in self.elems_mut() {
            let wanted = chosen.is_empty() || chosen.contains(&e.id);
            if wanted && e.brand.is_none() && e.takes_logo() {
                e.brand = Brand::named_in(e.title()).map(|b| b.id.to_owned());
                count += e.brand.is_some() as usize;
            }
        }
        count
    }
}

fn put_logo(e: &mut Element, brand: Option<&Brand>) {
    e.brand = brand.map(|b| b.id.to_owned());
    // Kotak kosong langsung diberi nama, supaya nggak perlu mengetiknya lagi.
    if let Some(b) = brand.filter(|_| e.text.trim().is_empty()) {
        e.text = b.title.to_owned();
    }
}
