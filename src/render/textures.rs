//! Gambar dokumen jadi tekstur GPU.
use crate::domain::Element;
use crate::domain::brand::Brand;
use crate::domain::images::Images;
use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};
use resvg::{tiny_skia, usvg};
use std::collections::HashMap;

/// Sisi terpanjang untuk tekstur; file aslinya tetap disimpan utuh.
const MAX_TEXTURE: u32 = 4096;
/// Sisi tekstur logo. Dipilih yang paling dekat dengan ukuran tampilnya, supaya tepinya tetap halus.
const LOGO_SIZES: [u32; 4] = [32, 64, 128, 256];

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

    /// Muat semua gambar dan logo yang dipakai `elems`.
    pub fn prepare(&mut self, ctx: &Context, elems: &[Element], images: &Images) {
        for e in elems {
            if let Some(key) = &e.image {
                self.ensure(ctx, key, images);
            }
            if let Some(b) = e.logo() {
                for size in LOGO_SIZES {
                    self.logo_at(ctx, b, size as f32);
                }
            }
        }
    }

    /// Logo putih polos untuk tampil selebar `side` piksel; warnanya dari pelukisnya.
    pub fn logo_at(&mut self, ctx: &Context, b: &Brand, side: f32) -> Option<&TextureHandle> {
        let size = logo_size(side);
        let load = || Some(ctx.load_texture(b.id, logo_mask(b, size)?, TextureOptions::LINEAR));
        self.0.entry(logo_key(b, size)).or_insert_with(load).as_ref()
    }

    pub fn loaded_logo(&self, b: &Brand, side: f32) -> Option<&TextureHandle> {
        self.get(&logo_key(b, logo_size(side)))
    }

    fn ensure(&mut self, ctx: &Context, key: &str, images: &Images) {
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

fn logo_size(side: f32) -> u32 {
    LOGO_SIZES.into_iter().find(|s| *s as f32 >= side).unwrap_or(LOGO_SIZES[3])
}

fn logo_key(b: &Brand, size: u32) -> String {
    format!("logo:{}:{size}", b.id)
}

fn logo_mask(b: &Brand, size: u32) -> Option<ColorImage> {
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {0} {0}\" width=\"{size}\" height=\"{size}\"><path d=\"{1}\"/></svg>",
        b.view, b.path
    );
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let mut pix = tiny_skia::Pixmap::new(size, size)?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut pix.as_mut());
    let alpha = pix.pixels().iter().map(|p| Color32::from_white_alpha(p.alpha())).collect();
    Some(ColorImage::new([size as usize; 2], alpha))
}
