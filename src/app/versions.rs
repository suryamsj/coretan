//! Riwayat versi: kapan versinya disimpan, dan dialog untuk melihat dan kembali ke sana.
use super::dialogs::{Dialog, modal};
use super::preview::Preview;
use super::{App, Pending};
use crate::domain::{Doc, notes};
use crate::lang::{tr, trf};
use crate::platform::versions::{self, DRAFT_DAYS, Version, Why};
use crate::ui::theme::Theme;
use egui::{
    Align2, Button, Context, FontId, Rect, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, Ui,
    WidgetInfo, vec2,
};
use std::time::{Duration, Instant};

/// Jeda versi otomatis selama ada yang dikerjakan.
const EVERY: Duration = Duration::from_secs(5 * 60);
/// Lebar daftarnya.
const LIST: f32 = 236.0;

pub struct History {
    list: Vec<Entry>,
    /// Isinya diagram yang belum pernah disimpan, bukan versi dari yang lagi dibuka.
    drafts: bool,
    /// Lagi ditanya yakin mau menghapus atau nggak.
    removing: bool,
    chosen: usize,
    page: usize,
    shown: Option<Shown>,
}

struct Entry {
    version: Version,
    about: String,
}

struct Shown {
    /// Versi dan halaman yang lagi digambar.
    of: (usize, usize),
    doc: Doc,
    same: bool,
    preview: Preview,
}

/// Jaraknya dari sekarang. Jam dinding butuh zona waktu, yang nggak ada di pustaka standar.
pub fn ago(when: u64, now: u64) -> String {
    let minutes = now.saturating_sub(when) / 60_000;
    match (minutes, minutes / 60, minutes / 60 / 24) {
        (0, ..) => tr("Just now").into(),
        (m, 0, _) => trf("{} min ago", &[&m]),
        (_, h, 0) => trf("{} h ago", &[&h]),
        (.., 1) => tr("1 day ago").into(),
        (.., d) => trf("{} days ago", &[&d]),
    }
}

fn reason(why: Why) -> &'static str {
    match why {
        Why::Opened => tr("Before you started editing"),
        Why::Auto => tr("Kept automatically"),
        Why::Saved => tr("Saved"),
        Why::Agent => tr("Before an AI changed it"),
        Why::Restore => tr("Before going back"),
    }
}

/// Beberapa tulisan pertamanya, supaya diagram tanpa nama tetap bisa dikenali.
fn summary(doc: &Doc) -> String {
    let words: Vec<&str> = doc
        .pages
        .iter()
        .flat_map(|p| &p.elements)
        .map(|e| e.title().trim())
        .filter(|t| !t.is_empty())
        .take(4)
        .collect();
    let count: usize = doc.pages.iter().map(|p| p.elements.len()).sum();
    match (words.is_empty(), count) {
        (false, _) => words.join(", "),
        // Cuma ada catatannya.
        (true, 0) => {
            let mut lines = doc.pages.iter().flat_map(|p| p.notes.lines()).map(notes::plain);
            lines.find(|l| !l.trim().is_empty()).unwrap_or_default()
        }
        (true, 1) => tr("1 shape, no text").into(),
        (true, n) => trf("{} shapes, no text", &[&n]),
    }
}

impl App {
    fn version_key(&mut self) -> String {
        match &self.session.path {
            Some(p) => versions::key_of(&std::path::absolute(p).unwrap_or(p.clone())),
            None => self.session.draft.get_or_insert_with(versions::draft_key).clone(),
        }
    }

    /// Riwayat sifatnya usaha terbaik: gagal menulis nggak boleh mengganggu kerja.
    pub fn keep(&mut self, doc: &Doc, why: Why) {
        let key = self.version_key();
        if let Some(v) = &self.versions {
            let _ = v.keep(&key, doc, why);
            self.session.kept_at = Some(Instant::now());
        }
    }

    pub fn keep_version(&mut self, why: Why) {
        if self.versions.is_some() {
            let doc = self.editor.doc.clone();
            self.keep(&doc, why);
        }
    }

    /// Dokumennya baru saja disimpan ke tempatnya sekarang.
    pub fn keep_saved(&mut self) {
        let draft = self.session.draft.take();
        let key = self.version_key();
        if let (Some(v), Some(draft)) = (&self.versions, draft) {
            v.adopt(&draft, &key);
        }
        self.keep_version(Why::Saved);
    }

    /// Isinya mau diganti atau aplikasinya ditutup. Yang belum pernah disimpan bisa dicari lagi
    /// lewat `open_drafts`.
    pub fn keep_leaving(&mut self) {
        if self.editor.has_unsaved_changes() {
            self.keep_version(Why::Auto);
        }
    }

    /// Dipanggil tiap frame.
    pub fn keep_versions(&mut self) {
        let now = self.editor.revision();
        if self.versions.is_none() || self.editor.is_loading() || self.session.seen == Some(now) {
            return;
        }
        self.session.seen = Some(now);
        if !self.editor.is_dirty() {
            return;
        }
        match self.session.kept_at {
            None => {
                let first = self.editor.original().clone();
                self.keep(&first, Why::Opened);
                // Dokumen kosong nggak disimpan, tapi waktunya tetap mulai dihitung.
                self.session.kept_at = Some(Instant::now());
            }
            Some(at) if at.elapsed() >= EVERY => {
                let doc = self.editor.committed().clone();
                self.keep(&doc, Why::Auto);
            }
            _ => {}
        }
    }

    pub fn open_versions(&mut self) {
        self.editor.finish_edit();
        let key = self.version_key();
        let list = self.versions.as_ref().map(|v| v.list(&key)).unwrap_or_default();
        let entry = |version: Version| Entry { about: reason(version.why).to_owned(), version };
        self.show_history(list.into_iter().map(entry).collect(), false);
    }

    /// Diagram yang ditutup tanpa pernah disimpan, selain yang lagi dibuka.
    pub fn open_drafts(&mut self) {
        self.editor.finish_edit();
        let list = self.versions.as_ref().map(|v| v.drafts()).unwrap_or_default();
        let entry = |version: Version| Some(Entry { about: summary(&version.read()?), version });
        let own = self.session.draft.clone();
        let others = list.into_iter().filter(|v| own.is_none() || v.key() != own);
        self.show_history(others.filter_map(entry).collect(), true);
    }

    fn show_history(&mut self, list: Vec<Entry>, drafts: bool) {
        let page = if drafts { 0 } else { self.editor.page };
        let h = History { list, drafts, removing: false, chosen: 0, page, shown: None };
        self.dialog = Some(Dialog::Versions(h));
    }

    pub fn recover(&mut self, v: &Version) {
        let Some(doc) = v.read() else { return self.notify(tr("This version can't be read.")) };
        self.load(doc, None, false);
        // Riwayatnya diteruskan, dan ikut pindah begitu dokumennya disimpan.
        self.session.draft = v.key();
        self.notify(tr("It's back. Save it to keep it."));
    }

    fn remove_draft(&mut self, h: &mut History) {
        let key = h.list.get(h.chosen).and_then(|e| e.version.key());
        if let (Some(v), Some(key)) = (&self.versions, key) {
            match v.remove(&key) {
                Ok(()) => drop(h.list.remove(h.chosen)),
                Err(e) => self.notify(trf("Could not delete it: {}", &[&e])),
            }
        }
        h.chosen = h.chosen.min(h.list.len().saturating_sub(1));
        (h.shown, h.page, h.removing) = (None, 0, false);
    }

    fn show_version(&self, ctx: &Context, h: &mut History) {
        let of = (h.chosen, h.page);
        if h.shown.as_ref().is_some_and(|s| s.of == of) {
            return;
        }
        let old = h.shown.take().filter(|s| s.of.0 == h.chosen).map(|s| s.doc);
        let Some(doc) = old.or_else(|| h.list.get(h.chosen)?.version.read()) else { return };
        let page = &doc.pages[h.page.min(doc.pages.len() - 1)];
        let preview = Preview::with_images(ctx, page.elements.clone(), &doc.images);
        let same = !h.drafts && doc.pages == self.editor.doc.pages;
        h.shown = Some(Shown { of, doc, same, preview });
    }

    pub fn versions_dialog(&mut self, ctx: &Context, t: &Theme, mut h: History) {
        let dark = self.prefs.dark;
        let screen = ctx.content_rect().size();
        let size = vec2(760f32.min(screen.x - 80.0), 420f32.min(screen.y - 200.0));
        self.show_version(ctx, &mut h);
        let (mut restore, mut remove) = (false, false);
        let (title, about, none, action) = match h.drafts {
            false => (
                tr("Version history"),
                tr("Coretan keeps a version when you save, and every few minutes while you work.").to_owned(),
                tr("No versions of this diagram yet."),
                tr("Go back to this version"),
            ),
            true => (
                tr("Recover unsaved"),
                trf("Diagrams you closed without ever saving them stay here for {} days.", &[&DRAFT_DAYS]),
                tr("Nothing here. Everything you closed was saved."),
                tr("Open it again"),
            ),
        };
        let r = modal(ctx, "versions", |ui| {
            ui.set_width(size.x);
            ui.label(RichText::new(title).size(16.0).strong());
            ui.label(about);
            ui.add_space(8.0);
            if h.list.is_empty() {
                ui.label(RichText::new(none).color(t.muted));
                ui.add_space(8.0);
                return ui.button(tr("Close")).clicked();
            }
            let (all, _) = ui.allocate_exact_size(size, Sense::hover());
            let (left, right) = all.split_left_right_at_x(all.min.x + LIST);
            let part = |r: Rect, id: &'static str| egui::UiBuilder::new().max_rect(r).id_salt(id);
            ui.scope_builder(part(left, "list"), |ui| {
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    let now = versions::now();
                    for (i, e) in h.list.iter().enumerate() {
                        if version_row(ui, &ago(e.version.when, now), &e.about, h.chosen == i, t) {
                            (h.chosen, h.removing) = (i, false);
                        }
                    }
                });
            });
            ui.scope_builder(part(right, "version"), |ui| picture(ui, &mut h, dark, t));
            ui.advance_cursor_after_rect(all);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let same = h.shown.as_ref().is_some_and(|s| s.same);
                let button = Button::new(RichText::new(action).color(t.paper));
                restore = ui.add_enabled(h.shown.is_some() && !same, button.fill(t.accent)).clicked();
                let close = ui.button(tr("Close")).clicked();
                if h.drafts && !h.removing {
                    h.removing = ui.button(tr("Delete")).clicked();
                } else if h.removing {
                    ui.label(RichText::new(tr("Delete it for good?")).color(t.guide));
                    remove = ui.button(tr("Yes, delete")).clicked();
                    h.removing = !ui.button(tr("Keep")).clicked();
                }
                if same {
                    ui.label(RichText::new(tr("This is what you have now.")).color(t.muted));
                }
                close
            })
            .inner
        });
        if remove {
            self.remove_draft(&mut h);
        }
        if restore && h.drafts {
            let v = h.list.swap_remove(h.chosen).version;
            return self.request(ctx, Pending::Recover(v));
        }
        if restore && let Some(s) = h.shown {
            return self.go_back_to(s.doc);
        }
        if !(r.inner || r.should_close()) {
            self.dialog = Some(Dialog::Versions(h));
        }
    }

    fn go_back_to(&mut self, doc: Doc) {
        self.editor.commit();
        self.keep_version(Why::Restore);
        self.editor.replace(doc);
        self.saved_design = None;
        self.notify(tr("Went back. Undo returns to what you had."));
    }
}

/// Gambar versi yang dipilih, dengan pilihan halaman kalau lebih dari satu.
fn picture(ui: &mut Ui, h: &mut History, dark: bool, t: &Theme) {
    if let Some(s) = h.shown.as_ref().filter(|s| s.doc.pages.len() > 1) {
        let last = s.doc.pages.len() - 1;
        ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal(|ui| {
                for (i, p) in s.doc.pages.iter().enumerate() {
                    if ui.selectable_label(h.page.min(last) == i, &p.name).clicked() {
                        h.page = i;
                    }
                }
            });
        });
        ui.add_space(4.0);
    }
    let area = ui.available_rect_before_wrap();
    ui.painter().rect(area, 6.0, t.paper, Stroke::new(1.0, t.line), StrokeKind::Inside);
    let text = match &h.shown {
        Some(s) if !s.preview.elems.is_empty() => {
            return s.preview.show(ui, area.shrink(16.0), dark, t.paper);
        }
        Some(_) => tr("This page is empty."),
        None => tr("This version can't be read."),
    };
    ui.painter().text(area.center(), Align2::CENTER_CENTER, text, FontId::proportional(13.5), t.muted);
}

fn version_row(ui: &mut Ui, when: &str, why: &str, on: bool, t: &Theme) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 46.0), Sense::click());
    let (bg, ink) = match (on, resp.hovered()) {
        (true, _) => (t.tint, t.accent),
        (_, true) => (t.raised, t.text),
        _ => (egui::Color32::TRANSPARENT, t.text),
    };
    let line = if resp.has_focus() { Stroke::new(1.5, t.accent) } else { Stroke::NONE };
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect(r, 8.0, bg, line, StrokeKind::Inside);
    let row = |y: f32| Rect::from_min_size(r.min + vec2(10.0, y), vec2(r.width(), 18.0)).left_center();
    p.text(row(5.0), Align2::LEFT_CENTER, when, FontId::proportional(13.5), ink);
    p.text(row(23.0), Align2::LEFT_CENTER, why, FontId::proportional(12.0), t.muted);
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, format!("{when}, {why}")));
    resp.clicked()
}
