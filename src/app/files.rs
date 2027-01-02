//! Buka, simpan, export, dan jaga-jaga supaya kerjaan nggak hilang.
use super::App;
use super::canvas::Canvas;
use crate::domain::{Doc, DocError, Element, Id, Page};
use crate::formats::picture::Painter;
use crate::formats::{self, drawio, excalidraw, export, image_file};
use crate::lang::{tr, trf};
use crate::platform::recovery::Recovery;
use crate::platform::versions::Version;
use crate::render::Scene;
use egui::{Context, Pos2, Vec2, ViewportCommand};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Hal yang ditunda sampai orangnya memutuskan mau menyimpan atau nggak.
#[derive(Clone, PartialEq, Debug)]
pub enum Pending {
    Close,
    New,
    /// `None` = tanya dulu file yang mana.
    Open(Option<PathBuf>),
    /// Diagram yang dulu ditutup tanpa disimpan.
    Recover(Version),
}

/// Hubungan dokumen yang terbuka dengan disk.
#[derive(Default)]
pub struct Session {
    pub path: Option<PathBuf>,
    pub pending: Option<Pending>,
    pub recovery: Option<Recovery>,
    /// Terbaru di depan.
    pub recent: Vec<PathBuf>,
    /// File dan halaman yang terbuka waktu Coretan terakhir ditutup.
    pub last: Option<(Option<PathBuf>, usize)>,
    /// Yang terakhir dicatat ke disk.
    pub noted: Option<(Option<PathBuf>, usize)>,
    /// Folder riwayat selama dokumennya belum punya file.
    pub draft: Option<String>,
    /// Kapan versi terakhir disimpan, dan revisi yang terakhir dilihat.
    pub kept_at: Option<Instant>,
    pub seen: Option<u64>,
    /// Nama awal untuk hasil import yang belum disimpan.
    suggested: Option<String>,
    /// Revisi terakhir yang sudah dicadangkan.
    backed_up: Option<u64>,
    allow_close: bool,
    title: String,
}

fn explain(e: DocError) -> String {
    match e {
        DocError::Newer(version) => trf("This file was made by a newer Coretan (format {}).", &[&version]),
        DocError::Invalid(why) => trf("Not a valid Coretan file: {}", &[&why]),
    }
}

/// Dokumen kosong, dengan nama halaman dalam bahasa yang lagi dipakai.
fn blank() -> Doc {
    let mut doc = Doc::default();
    doc.pages[0].name = trf("Page {}", &[&1]);
    doc
}

/// Jeda minimal antar penulisan cadangan, dalam detik.
const BACKUP_DELAY: f64 = 2.0;

fn file_name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn is_image(p: &Path) -> bool {
    let ext = p.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    // SVG export draw.io masih menyimpan diagramnya: buka itu, bukan gambarnya.
    let diagram = || {
        ext == "svg"
            && std::fs::read_to_string(p)
                .is_ok_and(|s| s.contains("mxfile") && formats::drawio::read(&s).is_ok())
    };
    image_file::EXTENSIONS.contains(&ext.as_str()) && !diagram()
}

/// Tulis ke file sementara dulu, jadi file lama nggak rusak kalau gagal di tengah jalan.
fn write_safely(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("coretan.tmp");
    let res = std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, path));
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

impl App {
    pub fn doc_name(&self) -> String {
        let from_path = self.session.path.as_ref().and_then(|p| p.file_stem());
        from_path
            .map(|s| s.to_string_lossy().into_owned())
            .or_else(|| self.session.suggested.clone())
            .unwrap_or_else(|| tr("Untitled").into())
    }

    /// Nama halaman bawaan ikut diganti, asal belum ada yang dikerjakan.
    pub fn rename_blank(&mut self) {
        let untouched = self.editor.doc.pages.iter().all(|p| p.is_blank() && p.has_default_name());
        if untouched && self.session.path.is_none() && !self.editor.is_dirty() {
            self.load(blank(), None, true);
        }
    }

    // ---- buka ----

    pub fn load(&mut self, doc: Doc, path: Option<PathBuf>, saved: bool) {
        self.keep_leaving();
        self.editor.load(doc, saved);
        (self.session.draft, self.session.kept_at, self.session.seen) = (None, None, None);
        self.canvas = Canvas::default();
        self.panels.writing = Default::default();
        self.textures.clear();
        self.saved_design = None;
        self.session.path = path;
        self.session.suggested = None;
    }

    pub fn open_path(&mut self, path: &Path) {
        let read = std::fs::read_to_string(path).map_err(|e| e.to_string());
        let opened = read.and_then(|s| match formats::detect(&s) {
            Some(imported) => imported.map(|i| self.load_import(i, path)),
            None => Doc::from_json(&s).map_err(explain).map(|d| self.load(d, Some(path.to_owned()), true)),
        });
        if let Err(e) = opened {
            self.forget(path);
            self.notify(trf("Could not open {}: {}", &[&path.display(), &e]));
        } else {
            self.remember(path);
        }
    }

    /// Hasil import jadi dokumen baru, file aslinya nggak pernah ditimpa.
    fn load_import(&mut self, i: formats::Imported, path: &Path) {
        self.load(i.doc, None, false);
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        self.session.suggested = Some(stem.trim_end_matches(".drawio").to_owned());
        let name = file_name(path);
        self.notify(match i.skipped {
            0 => trf("Imported {}", &[&name]),
            1 => trf("Imported {}. 1 item could not be converted.", &[&name]),
            n => trf("Imported {}. {} items could not be converted.", &[&name, &n]),
        });
    }

    fn pick_document(&mut self) {
        let all: Vec<&str> = std::iter::once("coretan").chain(formats::IMPORTS.iter().copied()).collect();
        if let Some(p) = rfd::FileDialog::new().add_filter(tr("Diagrams"), &all).pick_file() {
            self.open_path(&p);
        }
    }

    /// Jalankan `p`, tapi tanya dulu kalau ada perubahan yang belum disimpan.
    pub fn request(&mut self, ctx: &Context, p: Pending) {
        self.editor.finish_edit();
        if self.editor.has_unsaved_changes() {
            self.session.pending = Some(p);
        } else {
            self.run_pending(ctx, p);
        }
    }

    pub fn run_pending(&mut self, ctx: &Context, p: Pending) {
        self.session.pending = None;
        match p {
            Pending::Close => {
                self.session.allow_close = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Pending::New => self.load(blank(), None, true),
            Pending::Open(Some(p)) => self.open_path(&p),
            Pending::Open(None) => self.pick_document(),
            Pending::Recover(v) => self.recover(&v),
        }
    }

    pub fn accept_dropped_files(&mut self, ctx: &Context) {
        let (files, at) = ctx.input(|i| {
            let files: Vec<PathBuf> = i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect();
            (files, i.pointer.latest_pos())
        });
        let (pics, docs): (Vec<_>, Vec<_>) = files.into_iter().partition(|p| is_image(p));
        if !pics.is_empty() {
            let area = self.editor.viewport;
            let at = at.filter(|p| self.editor.canvas.contains(*p)).unwrap_or(area.center());
            self.add_image_files(&pics, self.editor.view().to_world(at));
        }
        if let Some(p) = docs.into_iter().next() {
            self.request(ctx, Pending::Open(Some(p)));
        }
    }

    // ---- gambar ----

    pub fn add_image(&mut self, bytes: &[u8], at: Pos2) -> Result<Id, String> {
        let (blob, size) = image_file::load(bytes)?;
        Ok(self.editor.add_image(blob, size, at))
    }

    fn add_image_files(&mut self, paths: &[PathBuf], at: Pos2) {
        for (i, p) in paths.iter().enumerate() {
            let at = at + Vec2::splat(24.0 * i as f32);
            let read = std::fs::read(p).map_err(|e| e.to_string());
            if let Err(e) = read.and_then(|b| self.add_image(&b, at)) {
                self.notify(trf("Could not add {}: {}", &[&file_name(p), &e]));
            }
        }
    }

    pub fn pick_images(&mut self) {
        self.editor.finish_edit();
        let dialog = rfd::FileDialog::new().add_filter(tr("Images"), image_file::EXTENSIONS);
        if let Some(p) = dialog.pick_files() {
            let at = self.editor.view().to_world(self.editor.viewport.center());
            self.add_image_files(&p, at);
        }
    }

    // ---- simpan ----

    /// Return false kalau batal atau gagal.
    pub fn save_file(&mut self, ask: bool) -> bool {
        self.editor.finish_edit();
        let known = self.session.path.clone().filter(|_| !ask);
        let path = known.or_else(|| {
            rfd::FileDialog::new()
                .add_filter("Coretan", &["coretan"])
                .set_file_name(format!("{}.coretan", self.doc_name()))
                .save_file()
        });
        path.is_some_and(|p| self.save_to(&p))
    }

    pub fn save_to(&mut self, path: &Path) -> bool {
        match write_safely(path, &self.editor.doc.pruned().to_json()) {
            Ok(()) => {
                self.editor.mark_saved();
                self.session.path = Some(path.to_owned());
                self.keep_saved();
                self.remember(path);
                self.notify(tr("Saved"));
                true
            }
            Err(e) => {
                self.notify(trf("Could not save: {}", &[&e]));
                false
            }
        }
    }

    // ---- export ----

    pub fn render_svg(&self, only_selection: bool, background: bool) -> Option<String> {
        let ed = &self.editor;
        let elems: Vec<&Element> =
            if only_selection { ed.selected().collect() } else { ed.elems().iter().collect() };
        let opt = export::Options { background, crop: None };
        Some(self.exporter.svg(&elems, &ed.scene, &ed.doc.images, &opt)?.0)
    }

    pub fn render_png(&self, only_selection: bool, background: bool) -> Result<Vec<u8>, String> {
        let svg = self.render_svg(only_selection, background).ok_or_else(|| tr("Nothing to export yet"))?;
        self.exporter.png(&svg, 2.0)
    }

    /// Export pilihan, atau sehalaman kalau nggak ada yang dipilih.
    pub fn export(&mut self, png: bool, background: bool) {
        self.editor.finish_edit();
        let only = !self.editor.selection.is_empty();
        let (kind, ext) = if png { ("PNG", "png") } else { ("SVG", "svg") };
        let data = if png {
            self.render_png(only, background)
        } else {
            let svg = self.render_svg(only, background);
            svg.map(String::into_bytes).ok_or_else(|| tr("Nothing to export yet").into())
        };
        self.save_export(kind, ext, data);
    }

    pub fn save_export(&mut self, kind: &str, ext: &str, data: Result<Vec<u8>, String>) {
        match data {
            Ok(b) => self.save_export_as(kind, ext, b, |name| trf("Exported {}", &[&name])),
            Err(e) => self.notify(e),
        }
    }

    fn save_export_as(&mut self, kind: &str, ext: &str, bytes: Vec<u8>, done: impl Fn(&str) -> String) {
        let dialog = rfd::FileDialog::new()
            .add_filter(kind, &[ext])
            .set_file_name(format!("{}.{ext}", self.doc_name()));
        let Some(p) = dialog.save_file() else { return };
        self.notify(match std::fs::write(&p, bytes) {
            Ok(()) => done(&file_name(&p)),
            Err(e) => trf("Could not export: {}", &[&e]),
        });
    }

    pub fn write_drawio(&self, ctx: &Context) -> drawio::Written {
        let doc = &self.editor.doc;
        let pages: Vec<&Page> = doc.pages.iter().collect();
        drawio::write(&pages, &Painter { ctx, exporter: &self.exporter, images: &doc.images })
    }

    /// Seluruh dokumen; draw.io juga kenal halaman.
    pub fn export_drawio(&mut self, ctx: &Context) {
        self.editor.finish_edit();
        let w = self.write_drawio(ctx);
        let n = w.pictures;
        self.save_export_as("draw.io", "drawio", w.text.into_bytes(), |name| match n {
            0 => trf("Exported {}", &[&name]),
            _ => trf(
                "Exported {}. {} shapes went in as pictures because draw.io doesn't have them.",
                &[&name, &n],
            ),
        });
    }

    pub fn write_excalidraw(&self, ctx: &Context) -> excalidraw::Written {
        let ed = &self.editor;
        let whole = ed.selection.is_empty();
        let elems: Vec<&Element> =
            ed.elems().iter().filter(|e| whole || ed.selection.contains(&e.id)).collect();
        let paint = Painter { ctx, exporter: &self.exporter, images: &ed.doc.images };
        excalidraw::write(&elems, &ed.scene, &paint)
    }

    /// Pilihan, atau halaman ini; satu file Excalidraw cuma satu kanvas.
    pub fn export_excalidraw(&mut self, ctx: &Context) {
        self.editor.finish_edit();
        let w = self.write_excalidraw(ctx);
        let n = w.loose;
        self.save_export_as("Excalidraw", "excalidraw", w.text.into_bytes(), |name| match n {
            0 => trf("Exported {}", &[&name]),
            _ => trf(
                "Exported {}. {} shapes went in as loose lines because Excalidraw doesn't have them.",
                &[&name, &n],
            ),
        });
    }

    /// Semua halaman yang ada isinya, dengan catatannya di bawah gambarnya.
    pub fn render_pdf(&self, ctx: &Context) -> Result<Vec<u8>, String> {
        let doc = &self.editor.doc;
        let sheets: Vec<_> = doc
            .pages
            .iter()
            .flat_map(|p| {
                let mut scene = Scene::default();
                scene.update(ctx, &p.elements);
                let elems: Vec<&Element> = p.elements.iter().collect();
                let opt = export::Options { background: false, crop: None };
                let drawing = self.exporter.svg(&elems, &scene, &doc.images, &opt);
                self.exporter.sheets(ctx, drawing.map(|(svg, r)| (svg, r.size())), &p.notes)
            })
            .collect();
        if sheets.is_empty() {
            Err(tr("Nothing to export yet").into())
        } else {
            self.exporter.pdf(&self.doc_name(), &sheets)
        }
    }

    pub fn export_pdf(&mut self, ctx: &Context) {
        self.editor.finish_edit();
        let data = self.render_pdf(ctx);
        self.save_export("PDF", "pdf", data);
    }

    /// Salin pilihan (atau sehalaman) sebagai gambar, siap ditempel di Word atau chat.
    pub fn copy_image(&mut self, ctx: &Context) {
        let png = self.render_png(!self.editor.selection.is_empty(), true);
        match png.and_then(|b| image_file::to_color_image(&b)) {
            Ok(img) => {
                ctx.copy_image(img);
                self.notify(tr("Copied as an image"));
            }
            Err(e) => self.notify(trf("Could not copy: {}", &[&e])),
        }
    }

    /// Salin pilihan (atau sehalaman) sebagai teks Mermaid. Pagarnya ikut, jadi di README
    /// atau issue GitHub langsung tampil sebagai diagram.
    pub fn copy_mermaid(&mut self, ctx: &Context) {
        let ed = &self.editor;
        let whole = ed.selection.is_empty();
        let elems: Vec<Element> =
            ed.elems().iter().filter(|e| whole || ed.selection.contains(&e.id)).cloned().collect();
        let Some(w) = formats::mermaid::write(&elems) else {
            return self.notify(tr("Add some shapes first"));
        };
        ctx.copy_text(format!("```mermaid\n{}```\n", w.text));
        self.notify(match w.skipped {
            0 => tr("Copied as Mermaid, ready for a README").into(),
            1 => tr("Copied as Mermaid. 1 item has no Mermaid equivalent.").to_owned(),
            n => trf("Copied as Mermaid. {} items have no Mermaid equivalent.", &[&n]),
        });
    }

    // ---- cadangan dan penutupan ----

    /// Return true kalau ada yang dipulihkan.
    pub fn restore(&mut self) -> bool {
        let saved = self.session.recovery.as_ref().and_then(Recovery::read);
        let found = saved.is_some();
        if let Some(b) = saved {
            self.load(b.doc, b.path, false);
            self.session.draft = b.draft;
            self.notify(tr("Restored unsaved work from last time"));
        }
        found
    }

    pub fn write_recovery(&mut self) {
        let Some(r) = &self.session.recovery else { return };
        if self.editor.is_dirty() && !self.session.allow_close {
            r.write(self.session.path.as_deref(), self.editor.committed(), self.session.draft.as_deref());
        } else {
            r.clear();
        }
        self.session.backed_up = Some(self.editor.revision());
    }

    /// Dipanggil tiap frame; menulis paling sering tiap beberapa detik.
    pub fn keep_recovery(&mut self, ctx: &Context) {
        let current = self.session.backed_up == Some(self.editor.revision());
        if current || self.editor.is_loading() || self.session.recovery.is_none() {
            return;
        }
        let timer = egui::Id::unique("recovery-timer");
        let now = ctx.input(|i| i.time);
        let since = ctx.data_mut(|d| *d.get_temp_mut_or(timer, now));
        if !self.editor.is_dirty() || now - since > BACKUP_DELAY {
            self.write_recovery();
            ctx.data_mut(|d| d.remove::<f64>(timer));
        } else {
            ctx.request_repaint_after_secs(BACKUP_DELAY as f32 + 0.1);
        }
    }

    pub fn guard_close(&mut self, ctx: &Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.session.allow_close {
            self.editor.finish_edit();
            if self.editor.has_unsaved_changes() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.session.pending = Some(Pending::Close);
            }
        }
    }

    pub fn finish_session(&mut self) {
        if !self.session.allow_close {
            self.editor.finish_edit();
            self.editor.commit();
        }
        // Yang bakal dipulihkan sendiri dari cadangan nggak perlu muncul juga di daftar.
        if self.session.allow_close || self.session.path.is_some() {
            self.keep_leaving();
        }
        self.write_recovery();
    }

    pub fn update_title(&mut self, ctx: &Context) {
        let mark = if self.editor.is_dirty() { "• " } else { "" };
        let title = format!("{mark}{} - Coretan", self.doc_name());
        if title != self.session.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.session.title = title;
        }
    }
}
