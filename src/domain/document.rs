//! Dokumen `.coretan`: halaman, elemen, dan gambar.
use super::element::{Element, Id};
use super::images::{self, Images};
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Page {
    pub name: String,
    pub elements: Vec<Element>,
}

impl Page {
    pub fn get(&self, id: Id) -> Option<&Element> {
        self.elements.iter().find(|e| e.id == id)
    }
    pub fn get_mut(&mut self, id: Id) -> Option<&mut Element> {
        self.elements.iter_mut().find(|e| e.id == id)
    }
}

/// 2: rotasi, warna teks sendiri, gambar. 3: katalog shape diperluas.
pub const FORMAT_VERSION: u32 = 3;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Doc {
    pub coretan: u32,
    pub pages: Vec<Page>,
    #[serde(default, with = "images::as_base64", skip_serializing_if = "Images::is_empty")]
    pub images: Images,
}

impl Default for Doc {
    fn default() -> Self {
        Self {
            coretan: FORMAT_VERSION,
            pages: vec![Page { name: "Page 1".into(), elements: vec![] }],
            images: Images::new(),
        }
    }
}

impl Doc {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("model selalu bisa diserialisasi")
    }

    /// Salinan tanpa gambar yang sudah nggak dipakai elemen mana pun.
    pub fn pruned(&self) -> Self {
        let mut d = self.clone();
        let used: std::collections::HashSet<&String> =
            self.pages.iter().flat_map(|p| &p.elements).filter_map(|e| e.image.as_ref()).collect();
        d.images.retain(|k, _| used.contains(k));
        d
    }

    pub fn from_json(s: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Version {
            coretan: u32,
        }
        let invalid = |e: serde_json::Error| format!("Not a valid Coretan file: {e}");
        // Versinya dicek duluan: file yang lebih baru bisa berisi hal yang belum dikenal.
        let version = serde_json::from_str::<Version>(s).map_err(invalid)?.coretan;
        if version > FORMAT_VERSION {
            return Err(format!("This file was made by a newer Coretan (format {version})."));
        }
        let mut doc: Doc = serde_json::from_str(s).map_err(invalid)?;
        doc.coretan = FORMAT_VERSION;
        if doc.pages.is_empty() {
            doc.pages = Doc::default().pages;
        }
        Ok(doc)
    }

    pub fn max_id(&self) -> Id {
        self.pages.iter().flat_map(|p| &p.elements).map(|e| e.id.max(e.group.unwrap_or(0))).max().unwrap_or(0)
    }
}
