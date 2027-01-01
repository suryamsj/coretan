//! File yang terakhir dibuka atau disimpan, terbaru di depan.
use super::{App, Pending};
use crate::command::RECENT;
use crate::lang::tr;
use crate::platform::recovery::Recovery;
use crate::ui::theme::Theme;
use egui::{Align, Button, Context, Layout, RichText, Ui, vec2};
use std::path::{Path, PathBuf};

/// Sebanyak ini yang tampil di kanvas kosong; sisanya di menu.
const SHOWN: usize = 5;

fn text(p: Option<&std::ffi::OsStr>) -> String {
    p.unwrap_or_default().to_string_lossy().into_owned()
}

fn folder(p: &Path) -> String {
    text(p.parent().and_then(Path::file_name))
}

impl App {
    pub fn remember(&mut self, path: &Path) {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        self.forget(&path);
        self.session.recent.insert(0, path);
        self.session.recent.truncate(RECENT);
    }

    pub fn forget(&mut self, path: &Path) {
        self.session.recent.retain(|p| p != path);
    }

    /// Nama untuk menu. Yang namanya kembar dibedakan dengan foldernya.
    pub fn recent_names(&self) -> Vec<String> {
        let list = &self.session.recent;
        let twin = |p: &PathBuf| list.iter().filter(|o| o.file_name() == p.file_name()).count() > 1;
        let label = |p: &PathBuf| match twin(p) {
            true => format!("{} ({})", text(p.file_name()), folder(p)),
            false => text(p.file_name()),
        };
        list.iter().map(label).collect()
    }

    pub fn open_recent(&mut self, ctx: &Context, i: usize) {
        if let Some(p) = self.session.recent.get(i).cloned() {
            self.request(ctx, Pending::Open(Some(p)));
        }
    }

    /// File dan halaman yang lagi dilihat.
    pub fn place(&self) -> (Option<PathBuf>, usize) {
        (self.session.path.clone(), self.editor.page)
    }

    /// eframe cuma mencatat waktu layarnya digambar. Kalau didiamkan setelah pindah halaman,
    /// bangunkan sekali lagi supaya tempat terakhirnya nggak hilang kalau mati mendadak.
    pub fn keep_place(&self, ctx: &Context) {
        if self.session.noted.as_ref() != Some(&self.place()) {
            ctx.request_repaint_after_secs(super::SAVE_EVERY as f32 + 0.5);
        }
    }

    /// Lanjutkan dari yang terakhir: file yang sama, di halaman yang sama. Kalau ada kerjaan yang
    /// baru dipulihkan dari cadangan, cukup halamannya. `skip` = ada file lain
    /// yang diminta.
    pub fn resume(&mut self, restored: bool, skip: bool) {
        let Some((path, page)) = self.session.last.take() else { return };
        // Dua jendela dengan file yang sama bisa saling menimpa.
        let alone = self.session.recovery.as_ref().is_none_or(Recovery::alone);
        if !restored
            && !skip
            && alone
            && let Some(p) = path.as_ref().filter(|p| p.is_file())
        {
            self.open_path(p);
        }
        if self.session.path == path && page < self.editor.doc.pages.len() {
            self.editor.go_to_page(page);
        }
    }

    /// Dari Finder, "Open with", atau argumen program. Satu jendela cuma memuat satu dokumen.
    pub fn open_from_outside(&mut self, ctx: &Context, files: Vec<PathBuf>) {
        let Some(path) = files.into_iter().next() else { return };
        let path = std::path::absolute(&path).unwrap_or(path);
        self.close_tour();
        self.dialog = None;
        self.show = None;
        // Sudah terbuka: cukup jendelanya yang maju, jangan buang yang belum disimpan.
        if self.session.path.as_ref() != Some(&path) {
            self.request(ctx, Pending::Open(Some(path)));
        }
    }

    /// Daftar di kanvas yang masih kosong. Return nomor yang diklik.
    pub fn recent_list(&self, ui: &mut Ui, t: &Theme) -> Option<usize> {
        const WIDTH: f32 = 320.0;
        let list = &self.session.recent;
        if list.is_empty() {
            return None;
        }
        ui.add_space(18.0);
        ui.label(RichText::new(tr("Recent files")).size(12.0).color(t.muted));
        let mut picked = None;
        for (i, p) in list.iter().take(SHOWN).enumerate() {
            let file = text(p.file_name());
            let left = RichText::new(&file).color(t.text);
            let right = RichText::new(folder(p)).size(12.0).color(t.muted);
            let b = Button::new(left).right_text(right).frame_when_inactive(false).truncate();
            let r = ui.allocate_ui_with_layout(vec2(WIDTH, 28.0), Layout::top_down(Align::Min), |ui| {
                ui.add_sized(vec2(WIDTH, 28.0), b)
            });

            if r.inner.on_hover_text(p.display().to_string()).clicked() {
                picked = Some(i);
            }
        }
        picked
    }
}
