//! Baca file gambar dan samakan formatnya sebelum disimpan di dokumen.
use crate::domain::images::Blob;
use crate::lang::tr;
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use egui::{ColorImage, Vec2, vec2};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, metadata::Orientation};
use resvg::{tiny_skia, usvg};
use std::io::Cursor;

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
        .ok_or_else(|| tr("Clipboard image is damaged"))?;
    encode_png(&DynamicImage::ImageRgba8(buf))
}

pub fn to_color_image(bytes: &[u8]) -> Result<ColorImage, String> {
    let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?.to_rgba8();
    Ok(ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img))
}

fn rasterize(svg: &[u8]) -> Result<(Vec<u8>, Vec2), String> {
    let fonts = usvg::FontdbResolver::system();
    let res = usvg::Resolvers { font: &fonts, ..Default::default() };
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default(), &res).map_err(|e| e.to_string())?;
    let size = tree.size();
    let k = 2f32.min(2048.0 / size.width().max(size.height()));
    let dim = |v: f32| ((v * k).ceil() as u32).max(1);
    let mut pix = tiny_skia::Pixmap::new(dim(size.width()), dim(size.height()))
        .ok_or_else(|| tr("Image is too large"))?;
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
        .map_err(|_| tr("Not an image Coretan can read").to_string())?;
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
