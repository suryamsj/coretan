//! Halaman dokumen.
use super::Editor;
use crate::domain::*;
use crate::editor::DEFAULT_VIEW;
use crate::lang::trf;

impl Editor {
    pub fn go_to_page(&mut self, i: usize) {
        self.finish_edit();
        self.page = i;
        self.selection.clear();
    }

    pub fn add_page(&mut self) {
        // Nomornya nggak dipakai ulang walau bahasanya sudah diganti.
        let taken = |n: &u32| self.doc.pages.iter().any(|p| p.default_number() == Some(*n));
        let n = (1..).find(|n| !taken(n)).unwrap_or(1);
        let name = trf("Page {}", &[&n]);
        self.doc.pages.push(Page { name, ..Page::default() });
        self.views.push(DEFAULT_VIEW);
        self.go_to_page(self.doc.pages.len() - 1);
    }

    pub fn remove_page(&mut self, i: usize) {
        if self.doc.pages.len() > 1 {
            self.finish_edit();
            self.doc.pages.remove(i);
            forget_page(&mut self.doc.pages, i);
            self.views.remove(i);
            let page = if self.page > i { self.page - 1 } else { self.page };
            self.go_to_page(page.min(self.doc.pages.len() - 1));
        }
    }
}
