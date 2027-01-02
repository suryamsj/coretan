//! Terjemahan antara dokumen dan format file lain.
pub mod drawio;
pub mod excalidraw;
pub mod export;
pub mod html;
pub mod image_file;
pub mod mermaid;
mod notes;
pub mod pdf;
pub mod picture;
pub mod text;
mod values;

use crate::domain::{Doc, Style};
use serde_json::Value;

pub struct Imported {
    pub doc: Doc,
    /// Elemen yang dilewati karena nggak didukung.
    pub skipped: usize,
}

/// Ekstensi file luar yang bisa dibuka.
pub const IMPORTS: &[&str] = &["excalidraw", "drawio", "dio", "xml", "mmd", "mermaid", "sql"];

/// `None` kalau isinya bukan format luar (berarti coba sebagai file Coretan).
pub fn detect(s: &str) -> Option<Result<Imported, String>> {
    let t = s.trim_start_matches('\u{feff}').trim_start();
    if t.starts_with('<') {
        return Some(drawio::read(t));
    }
    if !t.starts_with('{') {
        return Some(text::read(t)?.map(|p| {
            let mut doc = Doc::default();
            doc.pages[0].elements = p.elements(&Style::default());
            Imported { doc, skipped: 0 }
        }));
    }
    let v: Value = serde_json::from_str(t).ok()?;
    (v.get("type")?.as_str()? == "excalidraw").then(|| excalidraw::read(&v))
}
