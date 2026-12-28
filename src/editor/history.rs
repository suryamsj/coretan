//! Undo, redo, dan status "belum disimpan".
use super::Editor;
use crate::domain::*;
use crate::editor::DEFAULT_VIEW;

/// Riwayat berupa salinan utuh dokumen; isi gambar dibagi lewat `Arc`, jadi tetap hemat.
pub struct History {
    undo: Vec<Doc>,
    redo: Vec<Doc>,
    last: Doc,
    saved: Doc,
    dirty: bool,
    /// Setelah buka file, ukuran teks dihitung ulang dulu baru dijadikan patokan "tersimpan".
    rebase: Option<bool>,
    /// Naik tiap ada langkah baru, dipakai untuk tahu kapan cadangan perlu ditulis.
    revision: u64,
}

impl History {
    pub fn new(doc: &Doc) -> Self {
        Self {
            undo: vec![],
            redo: vec![],
            last: doc.clone(),
            saved: doc.clone(),
            dirty: false,
            rebase: Some(true),
            revision: 0,
        }
    }
}

impl Editor {
    /// Dokumen baru saja dimuat. `saved` = isinya sama dengan yang ada di disk.
    pub fn restart_history(&mut self, saved: bool) {
        if !saved {
            self.history.saved = Doc { coretan: 0, ..Doc::default() };
        }
        self.history.rebase = Some(saved);
    }

    pub fn mark_saved(&mut self) {
        self.history.saved = self.doc.clone();
        self.history.dirty = false;
        self.history.revision += 1;
    }

    pub fn is_dirty(&self) -> bool {
        self.history.dirty
    }

    /// Sama seperti `is_dirty`, tapi juga menghitung perubahan yang belum jadi langkah undo.
    pub fn has_unsaved_changes(&self) -> bool {
        self.history.rebase.is_none() && self.doc != self.history.saved
    }

    pub fn is_loading(&self) -> bool {
        self.history.rebase.is_some()
    }

    pub fn revision(&self) -> u64 {
        self.history.revision
    }

    /// Versi terakhir yang utuh, tanpa perubahan yang masih berjalan.
    pub fn committed(&self) -> &Doc {
        &self.history.last
    }

    /// Keadaannya sebelum langkah pertama yang masih diingat.
    pub fn original(&self) -> &Doc {
        self.history.undo.first().unwrap_or(&self.history.last)
    }

    /// Ganti seluruh isinya sebagai satu langkah, jadi masih bisa dibatalkan.
    pub fn replace(&mut self, doc: Doc) {
        self.finish_edit();
        self.next_id = self.next_id.max(doc.max_id());
        self.doc = doc;
        self.keep_in_range();
        self.selection.clear();
        self.commit();
    }

    /// Batalkan perubahan yang belum jadi langkah undo.
    pub fn put_back(&mut self, doc: Doc, page: usize, selection: Vec<Id>) {
        (self.doc, self.page, self.selection) = (doc, page, selection);
        self.keep_in_range();
    }

    /// Halaman, tampilan, dan pilihannya disesuaikan dengan dokumen yang baru saja berganti.
    fn keep_in_range(&mut self) {
        self.views.resize(self.doc.pages.len(), DEFAULT_VIEW);
        self.page = self.page.min(self.doc.pages.len() - 1);
        let page = &self.doc.pages[self.page];
        self.selection.retain(|i| page.get(*i).is_some());
    }

    fn reset_history(&mut self, saved: bool) {
        self.history.undo.clear();
        self.history.redo.clear();
        self.history.last = self.doc.clone();
        if saved {
            self.history.saved = self.doc.clone();
        }
        self.history.dirty = self.doc != self.history.saved;
    }

    /// Dipanggil tiap frame saat nggak ada interaksi: kalau dokumen berubah, jadikan satu langkah undo.
    pub fn commit(&mut self) {
        if let Some(saved) = self.history.rebase.take() {
            self.reset_history(saved);
        } else if self.doc != self.history.last {
            self.history.undo.push(std::mem::replace(&mut self.history.last, self.doc.clone()));
            if self.history.undo.len() > 200 {
                self.history.undo.remove(0);
            }
            self.history.redo.clear();
            self.history.dirty = self.doc != self.history.saved;
        } else {
            return;
        }
        self.history.revision += 1;
    }

    pub fn can_undo(&self) -> bool {
        !self.history.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.history.redo.is_empty()
    }

    pub fn step_history(&mut self, back: bool) {
        if self.editing.is_some() {
            return;
        }
        self.commit();
        let (from, to) = if back {
            (&mut self.history.undo, &mut self.history.redo)
        } else {
            (&mut self.history.redo, &mut self.history.undo)
        };
        let Some(doc) = from.pop() else { return };
        to.push(std::mem::replace(&mut self.doc, doc));
        self.history.last = self.doc.clone();
        self.history.dirty = self.doc != self.history.saved;
        self.history.revision += 1;
        self.keep_in_range();
    }
}
