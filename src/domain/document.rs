//! Dokumen `.coretan`: halaman, elemen, dan gambar.
use super::element::{Element, Id};
use super::images::{self, Images};
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Page {
    pub name: String,
    pub elements: Vec<Element>,
    /// Catatan dengan format ala Markdown; lihat `notes`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
}

impl Page {
    pub fn has_notes(&self) -> bool {
        !self.notes.trim().is_empty()
    }

    /// Nggak ada gambar maupun catatannya.
    pub fn is_blank(&self) -> bool {
        self.elements.is_empty() && !self.has_notes()
    }

    /// Belum diberi nama sendiri.
    pub fn has_default_name(&self) -> bool {
        self.default_number().is_some()
    }

    /// Nomor di nama bawaannya, dalam bahasa mana pun.
    pub fn default_number(&self) -> Option<u32> {
        let number = ["Page ", "Halaman "].iter().find_map(|p| self.name.strip_prefix(p));
        number?.parse().ok()
    }

    pub fn get(&self, id: Id) -> Option<&Element> {
        self.elements.iter().find(|e| e.id == id)
    }
    pub fn get_mut(&mut self, id: Id) -> Option<&mut Element> {
        self.elements.iter_mut().find(|e| e.id == id)
    }
}

/// 2: rotasi, warna teks sendiri, gambar. 3: katalog shape diperluas.
/// 4: konektor menempel ke baris tabel, lifeline, urutan tampil di presentasi.
/// 5: auto layout. 6: logo teknologi dan pengaturan simulasi.
/// 7: tulisan di ujung konektor, swimlane, shape Gantt dan BPMN, kunci, dan tautan.
/// 8: catatan halaman.
pub const FORMAT_VERSION: u32 = 8;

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
            pages: vec![Page { name: "Page 1".into(), ..Page::default() }],
            images: Images::new(),
        }
    }
}

/// Kenapa sebuah file nggak bisa dibuka.
#[derive(Debug, PartialEq)]
pub enum DocError {
    Invalid(String),
    /// Dari versi format yang belum dikenal.
    Newer(u32),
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

    pub fn from_json(s: &str) -> Result<Self, DocError> {
        #[derive(Deserialize)]
        struct Version {
            coretan: u32,
        }
        let invalid = |e: serde_json::Error| DocError::Invalid(e.to_string());
        // Versinya dicek duluan: file yang lebih baru bisa berisi hal yang belum dikenal.
        let version = serde_json::from_str::<Version>(s).map_err(invalid)?.coretan;
        if version > FORMAT_VERSION {
            return Err(DocError::Newer(version));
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
