//! Merangkai editor, kanvas, panel, file, dan menu jadi satu aplikasi.
mod agents;
pub mod canvas;
mod commands;
mod compare;
mod dialogs;
mod files;
mod find;
mod gallery;
mod input;
mod panels;
mod present;
mod preview;
mod recent;
mod report;
mod settings;
mod simulate;
mod text_box;
mod tour;
mod updates;
mod versions;

#[cfg(test)]
pub use compare::{Compare, Pick};
pub use dialogs::Dialog;
pub use files::{Pending, Session};
#[cfg(test)]
pub use panels::palette::Drawer;
pub use settings::Tab;

use crate::command::Command;
use crate::domain::{Doc, Font, Goto, web_address};
use crate::editor::Editor;
use crate::formats::export::Exporter;
use crate::lang::{self, Lang, trf};
use crate::platform::library::Library;
use crate::platform::menu::NativeMenu;
use crate::platform::open_files;
use crate::platform::update::{Updater, VERSION};
use crate::platform::versions::Versions;
use crate::render::Textures;
use crate::render::fonts::Fonts;
use crate::ui::theme::{Skin, Theme, apply_theme, theme};
use canvas::{Canvas, Look};
use eframe::{Frame, Storage};
use egui::{Context, OpenUrl, RawInput, Ui};
use panels::Panels;
use serde::{Deserialize, Serialize};
use std::time::Instant;

pub struct App {
    pub editor: Editor,
    pub canvas: Canvas,
    pub session: Session,
    pub panels: Panels,
    pub prefs: Prefs,
    pub dialog: Option<Dialog>,
    pub find: Option<find::Find>,
    /// Template buatan sendiri; `None` = nggak ada tempat menyimpannya.
    pub library: Option<Library>,
    /// Riwayat versi; `None` = nggak ada tempat menyimpannya.
    pub versions: Option<Versions>,
    /// Presentasi yang lagi jalan.
    pub show: Option<present::Show>,
    /// Simulasi beban yang lagi jalan.
    pub sim: Option<simulate::Run>,
    /// Rancangan sistem yang disimpan untuk dibandingkan.
    pub saved_design: Option<compare::Saved>,
    /// `None` = tampilkan menu di dalam jendela.
    pub menu: Option<NativeMenu>,
    pub agents: agents::Agents,
    /// `None` = nggak ada tempat menyimpan unduhannya.
    pub updates: Option<Updater>,
    /// Buka lagi setelah ditutup, karena mau memasang versi baru.
    pub relaunch: bool,
    /// Pemberitahuan versi barunya sudah ditunda.
    later: bool,
    /// Klik menu native, dijalankan di awal frame berikutnya.
    pub queue: Vec<Command>,
    /// Ada tombol atau isian panel yang punya fokus keyboard di frame sebelumnya.
    panel_focus: bool,
    toast: Option<(String, Instant)>,
    textures: Textures,
    exporter: Exporter,
}

/// Pilihan tampilan yang diingat antar sesi.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub dark: bool,
    /// Terang-gelapnya ikut sistem; `dark` mencatat keadaan terakhirnya.
    pub follow_system: bool,
    pub skin: Skin,
    pub lang: Lang,
    /// Laci bentuk. Namanya di file beda dari versi lama, supaya semua mulai dari tampilan ringkas.
    #[serde(rename = "shapes_open")]
    pub left: bool,
    #[serde(rename = "style_open")]
    pub right: bool,
    pub left_width: f32,
    pub right_width: f32,
    /// Panel catatan halaman.
    pub notes: bool,
    pub notes_width: f32,
    pub snap: bool,
    /// Titik-titik di kanvas.
    pub grid: bool,
    /// Gaya awal untuk gambar baru.
    pub sketch: u8,
    pub font: Font,
    /// Tur pertama kali sudah ditonton atau dilewati.
    pub toured: bool,
    /// AI agent di laptop ini boleh masuk.
    pub agents: bool,
    /// Cari dan pasang versi baru sendiri.
    pub updates: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            dark: false,
            follow_system: false,
            skin: Skin::Blue,
            lang: Lang::English,
            left: false,
            right: true,
            left_width: 218.0,
            right_width: 276.0,
            notes: false,
            notes_width: 300.0,
            snap: true,
            grid: true,
            sketch: 1,
            font: Font::Hand,
            toured: false,
            agents: false,
            updates: true,
        }
    }
}

const PREFS_KEY: &str = "prefs";
const RECENT_KEY: &str = "recent";
const LAST_KEY: &str = "last";
const VERSION_KEY: &str = "version";
/// Jeda antar pencatatan pengaturan dan posisi terakhir, dalam detik.
pub const SAVE_EVERY: u64 = 10;

impl App {
    pub fn new(ctx: &Context, doc: Doc) -> Self {
        let fonts = Fonts::load();
        ctx.set_fonts(fonts.defs.clone());
        // Cmd +/- dipakai untuk zoom kanvas, bukan ukuran antarmuka.
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let prefs = Prefs::default();
        apply_theme(ctx, &theme(prefs.skin, prefs.dark), prefs.follow_system);
        Self {
            editor: Editor::new(doc),
            canvas: Canvas::default(),
            session: Session::default(),
            panels: Panels::default(),
            prefs,
            dialog: None,
            find: None,
            library: None,
            versions: None,
            show: None,
            sim: None,
            saved_design: None,
            menu: None,
            agents: agents::Agents::default(),
            updates: None,
            relaunch: false,
            later: false,
            queue: vec![],
            panel_focus: false,
            toast: None,
            textures: Textures::default(),
            exporter: Exporter::new(&fonts),
        }
    }

    pub fn load_prefs(&mut self, ctx: &Context, storage: Option<&dyn Storage>) {
        if let Some(p) = storage.and_then(|s| eframe::get_value(s, PREFS_KEY)) {
            self.set_prefs(ctx, p);
        }
        if let Some(list) = storage.and_then(|s| eframe::get_value(s, RECENT_KEY)) {
            self.session.recent = list;
        }
        self.session.last = storage.and_then(|s| eframe::get_value(s, LAST_KEY));
        let before: Option<String> = storage.and_then(|s| eframe::get_value(s, VERSION_KEY));
        if before.is_some_and(|v| v != VERSION) {
            self.notify(trf("Coretan is now version {}", &[&VERSION]));
        }
    }

    /// Pakai semua pilihan di `p` sekarang juga.
    pub fn set_prefs(&mut self, ctx: &Context, p: Prefs) {
        self.prefs = p;
        self.editor.snap = p.snap;
        self.editor.style.sketch = p.sketch;
        self.editor.style.font = p.font;
        self.restyle(ctx);
        self.set_lang(p.lang);
    }

    pub fn theme(&self) -> Theme {
        theme(self.prefs.skin, self.prefs.dark)
    }

    fn restyle(&self, ctx: &Context) {
        apply_theme(ctx, &self.theme(), self.prefs.follow_system);
    }

    /// Pilihan sendiri, jadi berhenti ikut sistem.
    pub fn set_dark(&mut self, ctx: &Context, dark: bool) {
        self.prefs.dark = dark;
        self.prefs.follow_system = false;
        self.restyle(ctx);
    }

    fn follow_system(&mut self, ctx: &Context) {
        let dark = ctx.theme() == egui::Theme::Dark;
        if self.prefs.follow_system && dark != self.prefs.dark {
            self.prefs.dark = dark;
            self.restyle(ctx);
        }
    }

    pub fn set_lang(&mut self, lang: Lang) {
        self.prefs.lang = lang;
        lang::set(lang);
        self.rename_blank();
        if let Some(menu) = &self.menu {
            menu.relabel();
        }
    }

    pub fn notify(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }

    fn follow(&mut self, ctx: &Context, link: &Goto) {
        match link {
            Goto::Web(url) => open_web(ctx, url),
            Goto::Page(n) if *n < self.editor.doc.pages.len() => self.editor.go_to_page(*n),
            Goto::Page(_) => {}
        }
    }

    fn show_canvas(&mut self, ui: &mut Ui) {
        self.editor.canvas = ui.available_rect_before_wrap();
        self.editor.viewport = self.clear_area(self.editor.canvas);
        self.keyboard(ui.ctx());
        let look = Look { theme: self.theme(), grid: self.prefs.grid, textures: &mut self.textures };
        self.canvas.show(ui, &mut self.editor, look);
        if let Some(link) = self.canvas.opened.take() {
            self.follow(ui.ctx(), &link);
        }
        self.show_simulation(ui, &self.theme());
    }

    fn sync_menu(&self, ctx: &Context) {
        if let Some(menu) = &self.menu {
            menu.sync(|c| self.status(ctx, c));
            menu.set_recent(&self.recent_names());
        }
    }
}

fn open_web(ctx: &Context, url: &str) {
    if let Some(url) = web_address(url) {
        ctx.open_url(OpenUrl::new_tab(url));
    }
}

impl eframe::App for App {
    /// Shortcut yang ditangkap menu native nggak pernah sampai ke egui. Kalau orangnya lagi
    /// mengetik, perintah teksnya dikembalikan jadi ketukan tombol biasa.
    fn raw_input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let Some(menu) = &self.menu else { return };
        for c in menu.poll() {
            let typed = commands::as_typing(c).filter(|_| ctx.egui_wants_keyboard_input());
            match typed {
                Some(event) => input.events.push(event),
                None => self.queue.push(c),
            }
        }
    }

    fn logic(&mut self, ctx: &Context, _frame: &mut Frame) {
        self.serve_agents(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut Frame) {
        let ctx = ui.ctx().clone();
        self.follow_system(&ctx);
        self.guard_close(&ctx);
        self.accept_dropped_files(&ctx);
        self.open_from_outside(&ctx, open_files::take());
        for c in std::mem::take(&mut self.queue) {
            self.run(&ctx, c);
        }

        let t = self.theme();
        if self.show.is_some() {
            egui::CentralPanel::no_frame().show(ui, |ui| self.present(ui));
        } else {
            egui::CentralPanel::no_frame().show(ui, |ui| self.show_canvas(ui));
            self.show_panels(&ctx, &t);
            self.show_starters(&ctx, &t);
            self.show_find(&ctx, &t);
            self.show_update(&ctx, &t);
        }
        self.show_dialogs(&ctx, &t);

        self.panel_focus = ctx.memory(|m| m.focused().is_some());
        self.keep_recovery(&ctx);
        self.keep_place(&ctx);
        self.keep_versions();
        self.keep_updated(&ctx);
        self.update_title(&ctx);
        self.sync_menu(&ctx);
        self.agents.ready = true;
    }

    fn save(&mut self, storage: &mut dyn Storage) {
        self.prefs.snap = self.editor.snap;
        eframe::set_value(storage, PREFS_KEY, &self.prefs);
        // Nama file yang bukan Unicode nggak bisa ditulis, dan jangan sampai menggagalkan sisanya.
        let recent: Vec<_> = self.session.recent.iter().filter(|p| p.to_str().is_some()).collect();
        eframe::set_value(storage, RECENT_KEY, &recent);
        let path = self.session.path.as_ref().filter(|p| p.to_str().is_some());
        eframe::set_value(storage, VERSION_KEY, &VERSION);
        eframe::set_value(storage, LAST_KEY, &(path, self.editor.page));
        self.session.noted = Some(self.place());
    }

    fn auto_save_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(SAVE_EVERY)
    }

    fn on_exit(&mut self) {
        self.finish_session();
        self.install_update();
    }
}
