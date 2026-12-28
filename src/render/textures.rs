//! Gambar dokumen jadi tekstur GPU.
use crate::domain::images::Images;
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::HashMap;

/// Sisi terpanjang untuk tekstur; file aslinya tetap disimpan utuh.
const MAX_TEXTURE: u32 = 4096;

/// Tekstur yang sudah dimuat; `None` = gambarnya rusak.
#[derive(Default)]
pub struct Textures(HashMap<String, Option<TextureHandle>>);

impl Textures {
    pub fn get(&self, key: &str) -> Option<&TextureHandle> {
        self.0.get(key)?.as_ref()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn ensure(&mut self, ctx: &Context, key: &str, images: &Images) {
        if self.0.contains_key(key) {
            return;
        }
        let img = images.get(key).and_then(|b| image::load_from_memory(&b.0).ok()).map(|mut img| {
            if img.width().max(img.height()) > MAX_TEXTURE {
                img = img.thumbnail(MAX_TEXTURE, MAX_TEXTURE);
            }
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let img = ColorImage::from_rgba_unmultiplied(size, &rgba);
            let opt =
                TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };
            ctx.load_texture(key, img, opt)
        });
        self.0.insert(key.to_owned(), img);
    }
}
