//! Mengubah baris tabel tanpa memutus konektor yang menempel di barisnya.
use super::Editor;
use crate::domain::*;

impl Editor {
    /// Ganti isi tabel. `follow` memberi nomor baru untuk tiap baris lama.
    fn set_rows(&mut self, id: Id, lines: &[String], follow: impl Fn(usize) -> Option<usize>) {
        let Some(e) = self.get_mut(id) else { return };
        let title = e.text.split('\n').next().unwrap_or_default().to_owned();
        e.text = std::iter::once(title).chain(lines.iter().cloned()).collect::<Vec<_>>().join("\n");
        self.follow_rows(id, follow);
    }

    fn follow_rows(&mut self, id: Id, follow: impl Fn(usize) -> Option<usize>) {
        for c in self.elems_mut().iter_mut().filter_map(Element::connector_mut) {
            for b in [&mut c.a, &mut c.b].into_iter().filter_map(|end| end.bind.as_mut()) {
                if b.id == id {
                    b.row = b.row.and_then(&follow);
                }
            }
        }
    }

    pub fn table_rows(&self, id: Id) -> Vec<String> {
        self.get(id).map_or(vec![], |e| rows(&e.text).map(str::to_owned).collect())
    }

    pub fn set_row(&mut self, id: Id, i: usize, text: String) {
        let mut rows = self.table_rows(id);
        if let Some(r) = rows.get_mut(i) {
            *r = text;
            self.set_rows(id, &rows, Some);
        }
    }

    pub fn add_row(&mut self, id: Id, text: &str) {
        let mut rows = self.table_rows(id);
        rows.push(text.into());
        self.set_rows(id, &rows, Some);
    }

    pub fn remove_row(&mut self, id: Id, i: usize) {
        let mut rows = self.table_rows(id);
        if i < rows.len() {
            rows.remove(i);
            // Konektornya tetap menempel ke tabelnya.
            self.set_rows(id, &rows, |k| (k != i).then_some(if k > i { k - 1 } else { k }));
        }
    }

    pub fn move_row(&mut self, id: Id, i: usize, to: usize) {
        let mut rows = self.table_rows(id);
        if i < rows.len() && to < rows.len() {
            rows.swap(i, to);
            self.set_rows(id, &rows, |k| {
                Some(match k {
                    k if k == i => to,
                    k if k == to => i,
                    k => k,
                })
            });
        }
    }

    /// Setelah teksnya ditulis ulang langsung di kanvas: cari lagi baris yang namanya sama.
    pub fn retext_table(&mut self, id: Id, before: &str) {
        let old: Vec<String> = rows(before).map(str::to_owned).collect();
        let new = self.table_rows(id);
        let same = |k: usize| new.iter().position(|r| old.get(k).is_some_and(|o| row_name(o) == row_name(r)));
        self.follow_rows(id, |k| same(k).or((k < new.len() && old.len() == new.len()).then_some(k)));
    }
}
