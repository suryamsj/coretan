//! MCP: AI agent di laptop ini bisa membaca dan menggambar di Coretan yang lagi terbuka.
//!
//! Agent menjalankan `coretan mcp` dan bicara lewat stdin dan stdout (`bridge`). Tiap alat yang
//! dipanggilnya diteruskan ke jendela Coretan lewat sambungan lokal (`link`), dan dikerjakan
//! `app::agents`.
mod bridge;
pub mod link;
pub mod protocol;
pub mod tools;

pub use bridge::run;

use serde_json::{Value, json};

/// Sengaja tanpa strip: PowerShell bisa menelan `--`, yang tadinya dibutuhkan untuk memisahkannya
/// dari pilihan milik `claude`.
pub const ARGUMENT: &str = "mcp";

/// Isi satu jawaban: potongan teks atau gambar, dalam bentuk yang diminta MCP.
pub struct Reply {
    pub content: Vec<Value>,
    pub failed: bool,
}

impl Reply {
    pub fn text(text: impl Into<String>) -> Self {
        Self { content: vec![text_part(text)], failed: false }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self { failed: true, ..Self::text(text) }
    }
}

pub fn text_part(text: impl Into<String>) -> Value {
    json!({ "type": "text", "text": text.into() })
}
