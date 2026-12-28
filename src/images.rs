//! Gambar di dalam dokumen: baca, normalkan, simpan, dan jadikan tekstur.
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use egui::{ColorImage, Context, TextureHandle, TextureOptions, Vec2, vec2};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, metadata::Orientation};
use resvg::{tiny_skia, usvg};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;
use std::sync::Arc;

/// Isi file gambar apa adanya. Di JSON ditulis base64.
#[derive(Clone, PartialEq, Eq)]
pub struct Blob(pub Vec<u8>);

impl std::fmt::Debug for Blob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Blob({} bytes)", self.0.len())
    }
}

/// `Arc` supaya riwayat undo nggak ikut menggandakan isi gambar.
pub type Images = BTreeMap<String, Arc<Blob>>;

pub mod as_base64 {
    use super::*;

    pub fn serialize<S: Serializer>(v: &Images, s: S) -> Result<S::Ok, S::Error> {
        v.iter().map(|(k, b)| (k, B64.encode(&b.0))).collect::<BTreeMap<_, _>>().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Images, D::Error> {
        BTreeMap::<String, String>::deserialize(d)?
            .into_iter()
            .map(|(k, v)| Ok((k, Arc::new(Blob(B64.decode(v).map_err(serde::de::Error::custom)?)))))
            .collect()
    }
}

/// Sisi terpanjang untuk tekstur; file aslinya tetap disimpan utuh.
const MAX_TEXTURE: u32 = 4096;

pub const EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"];

fn mime(bytes: &[u8]) -> Option<&'static str> {
    match image::guess_format(bytes).ok()? {
        ImageFormat::Png => Some("image/png"),
        ImageFormat::Jpeg => Some("image/jpeg"),
        ImageFormat::Gif => Some("image/gif"),
        ImageFormat::WebP => Some("image/webp"),
        _ => None,
    }
}

pub fn data_url(b: &Blob) -> String {
    format!("data:{};base64,{}", mime(&b.0).unwrap_or("image/png"), B64.encode(&b.0))
}

pub fn encode_png(img: &DynamicImage) -> Result<Vec<u8>, String> {
    let mut out = Cursor::new(vec![]);
    img.write_to(&mut out, ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

pub fn from_color_image(img: &ColorImage) -> Result<Vec<u8>, String> {
    let rgba = img.pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    let buf = image::RgbaImage::from_raw(img.resolution()[0] as u32, img.resolution()[1] as u32, rgba)
        .ok_or("Clipboard image is damaged")?;
    encode_png(&DynamicImage::ImageRgba8(buf))
}

fn rasterize(svg: &[u8]) -> Result<(Vec<u8>, Vec2), String> {
    let fonts = usvg::FontdbResolver::system();
    let res = usvg::Resolvers { font: &fonts, ..Default::default() };
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default(), &res).map_err(|e| e.to_string())?;
    let size = tree.size();
    let k = 2f32.min(2048.0 / size.width().max(size.height()));
    let dim = |v: f32| ((v * k).ceil() as u32).max(1);
    let mut pix = tiny_skia::Pixmap::new(dim(size.width()), dim(size.height())).ok_or("Image is too large")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pix.as_mut());
    Ok((pix.encode_png().map_err(|e| e.to_string())?, vec2(size.width(), size.height())))
}

/// Terima file gambar apa pun yang didukung, balikin isi yang aman disimpan + ukurannya.
pub fn load(bytes: &[u8]) -> Result<(Blob, Vec2), String> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]).to_lowercase();
    if head.contains("<svg") || head.trim_start().starts_with("<?xml") {
        return rasterize(bytes).map(|(b, s)| (Blob(b), s));
    }
    let mut dec = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .into_decoder()
        .map_err(|_| "Not an image Coretan can read".to_string())?;
    let turn = dec.orientation().unwrap_or(Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(dec).map_err(|e| e.to_string())?;
    // Foto HP sering miring dan cuma ditandai di EXIF, padahal SVG/PNG export nggak baca itu.
    let blob = if turn != Orientation::NoTransforms || mime(bytes).is_none() {
        img.apply_orientation(turn);
        encode_png(&img)?
    } else {
        bytes.to_vec()
    };
    Ok((Blob(blob), vec2(img.width() as f32, img.height() as f32)))
}

/// Nama stabil dari isi (FNV-1a), jadi gambar yang sama cuma disimpan sekali.
pub fn insert(images: &mut Images, blob: Blob) -> String {
    let hash = blob.0.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3));
    let mut key = format!("{hash:016x}-{}", blob.0.len());
    while images.get(&key).is_some_and(|b| **b != blob) {
        key.push('x');
    }
    images.entry(key.clone()).or_insert_with(|| Arc::new(blob));
    key
}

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
            let opt = TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };
            ctx.load_texture(key, img, opt)
        });
        self.0.insert(key.to_owned(), img);
    }
}
