//! Halaman dokumen.
use super::Editor;
use crate::domain::*;
use crate::editor::DEFAULT_VIEW;

impl Editor {
    pub fn go_to_page(&mut self, i: usize) {
        self.finish_edit();
        self.page = i;
        self.selection.clear();
    }

    pub fn add_page(&mut self) {
        let name =
            (1..).map(|n| format!("Page {n}")).find(|n| self.doc.pages.iter().all(|p| p.name != *n)).unwrap();
        self.doc.pages.push(Page { name, elements: vec![] });
        self.views.push(DEFAULT_VIEW);
        self.go_to_page(self.doc.pages.len() - 1);
    }

    pub fn remove_page(&mut self, i: usize) {
        if self.doc.pages.len() > 1 {
            self.finish_edit();
            self.doc.pages.remove(i);
            self.views.remove(i);
            let page = if self.page > i { self.page - 1 } else { self.page };
            self.go_to_page(page.min(self.doc.pages.len() - 1));
        }
    }
}
