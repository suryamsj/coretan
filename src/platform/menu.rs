//! Menu bawaan sistem: di menu bar macOS, dan di bawah judul jendela Windows.
//! Di sistem lain `install` balikin `None` dan aplikasi menampilkan menunya sendiri.
use crate::command::{Command, Status};

#[cfg(any(target_os = "macos", windows))]
pub use native::NativeMenu;

#[cfg(not(any(target_os = "macos", windows)))]
pub struct NativeMenu;

#[cfg(not(any(target_os = "macos", windows)))]
impl NativeMenu {
    pub fn install(_: &eframe::CreationContext<'_>) -> Option<Self> {
        None
    }
    pub fn poll(&self) -> Vec<Command> {
        vec![]
    }
    pub fn sync(&self, _: impl Fn(Command) -> Status) {}
    pub fn relabel(&self) {}
    pub fn set_recent(&self, _: &[String]) {}
}

#[cfg(any(target_os = "macos", windows))]
mod native {
    use super::{Command, Status};
    use crate::command::{Item, MENUS, RECENT};
    use crate::lang::tr;
    use muda::accelerator::Accelerator;
    use muda::{
        AboutMetadata, CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu,
    };
    use std::cell::RefCell;
    use std::sync::{Arc, mpsc};

    /// Judul menu dan butir bawaan sistem, beserta tulisan Inggrisnya.
    enum Title {
        Menu(Submenu),
        System(PredefinedMenuItem),
    }

    enum Entry {
        Action(MenuItem),
        Toggle(CheckMenuItem),
    }

    pub struct NativeMenu {
        entries: Vec<(Command, Entry)>,
        titles: Vec<(&'static str, Title)>,
        clicks: mpsc::Receiver<MenuId>,
        recent: Submenu,
        /// Isi submenu itu sekarang; `None` = belum pernah diisi.
        listed: RefCell<Option<Vec<String>>>,
        /// Menu hilang dari layar kalau ini dibuang.
        _menu: Menu,
    }

    fn id(c: Command) -> String {
        format!("{c:?}")
    }

    /// Dibaca muda dalam bentuk "CmdOrCtrl+Shift+S".
    pub(super) fn accelerator(c: Command) -> Option<Accelerator> {
        let s = c.shortcut()?;
        let shift = if s.modifiers.shift { "Shift+" } else { "" };
        // egui menulis minus dengan tanda minus matematika, yang nggak dikenal muda.
        let key = s.logical_key.symbol_or_name().replace('−', "-");
        format!("CmdOrCtrl+{shift}{key}").parse().ok()
    }

    fn action(c: Command) -> MenuItem {
        MenuItem::with_id(id(c), c.label(), true, accelerator(c))
    }

    fn about() -> PredefinedMenuItem {
        let info = AboutMetadata {
            name: Some("Coretan".into()),
            version: Some(crate::platform::update::VERSION.into()),
            license: Some("MIT".into()),
            website: Some(env!("CARGO_PKG_REPOSITORY").into()),
            ..Default::default()
        };
        PredefinedMenuItem::about(Some("About Coretan"), Some(info))
    }

    impl NativeMenu {
        pub fn install(cc: &eframe::CreationContext<'_>) -> Option<Self> {
            let (menu, entries, titles, recent) = build().ok()?;
            attach(&menu, cc)?;
            let (send, clicks) = mpsc::channel();
            let ctx = cc.egui_ctx.clone();
            MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
                let _ = send.send(e.id);
                ctx.request_repaint();
            })));
            let made = Self { entries, titles, clicks, recent, listed: RefCell::new(None), _menu: menu };
            made.relabel();
            Some(made)
        }

        /// Menu yang diklik sejak terakhir ditanya.
        pub fn poll(&self) -> Vec<Command> {
            let find = |clicked: MenuId| {
                let recent = (0..RECENT as u8).map(Command::Recent);
                Command::all().chain(recent).find(|c| clicked == id(*c))
            };
            self.clicks.try_iter().filter_map(find).collect()
        }

        /// Tulis ulang semuanya dalam bahasa yang lagi dipakai.
        pub fn relabel(&self) {
            for (c, entry) in &self.entries {
                match entry {
                    Entry::Action(i) => i.set_text(tr(c.label())),
                    Entry::Toggle(i) => i.set_text(tr(c.label())),
                }
            }
            // Tulisan di dalamnya ikut ganti bahasa saat disusun ulang.
            *self.listed.borrow_mut() = None;
            for (text, title) in &self.titles {
                match title {
                    Title::Menu(m) => m.set_text(tr(text)),
                    Title::System(i) => i.set_text(tr(text)),
                }
            }
        }

        /// Isi submenu file terakhir. Cuma disusun ulang kalau daftarnya berubah.
        pub fn set_recent(&self, names: &[String]) {
            if self.listed.borrow().as_deref() == Some(names) {
                return;
            }
            while self.recent.remove_at(0).is_some() {}
            for (i, name) in names.iter().enumerate() {
                // Satu "&" dibaca sebagai penanda huruf pintas.
                let text = name.replace('&', "&&");
                let item = MenuItem::with_id(id(Command::Recent(i as u8)), text, true, None);
                let _ = self.recent.append(&item);
            }
            let clear = Command::ClearRecent;
            let _ = self.recent.append(&PredefinedMenuItem::separator());
            let _ = self.recent.append(&MenuItem::with_id(id(clear), tr(clear.label()), true, None));
            self.recent.set_enabled(!names.is_empty());
            *self.listed.borrow_mut() = Some(names.to_vec());
        }

        /// Samakan status redup dan centang dengan keadaan aplikasi.
        pub fn sync(&self, status: impl Fn(Command) -> Status) {
            for (c, entry) in &self.entries {
                let s = status(*c);
                match entry {
                    Entry::Action(i) if i.is_enabled() != s.enabled => i.set_enabled(s.enabled),
                    Entry::Action(_) => {}
                    Entry::Toggle(i) => {
                        if i.is_enabled() != s.enabled {
                            i.set_enabled(s.enabled);
                        }
                        if i.is_checked() != s.checked {
                            i.set_checked(s.checked);
                        }
                    }
                }
            }
        }
    }

    type Built = (Menu, Vec<(Command, Entry)>, Vec<(&'static str, Title)>, Submenu);

    fn build() -> muda::Result<Built> {
        let menu = Menu::new();
        let mut entries = vec![];
        let mut titles = vec![];
        let recent = Submenu::new("Open recent", true);
        let mut system = |text, item: PredefinedMenuItem| {
            titles.push((text, Title::System(item.clone())));
            item
        };
        let about = system("About Coretan", about());
        let quit = action(Command::Quit);
        let settings = action(Command::Settings);
        if cfg!(target_os = "macos") {
            let app = Submenu::new("Coretan", true);
            app.append_items(&[
                &about,
                &PredefinedMenuItem::separator(),
                &settings,
                &PredefinedMenuItem::separator(),
                &system("Services", PredefinedMenuItem::services(None)),
                &PredefinedMenuItem::separator(),
                &system("Hide Coretan", PredefinedMenuItem::hide(None)),
                &system("Hide Others", PredefinedMenuItem::hide_others(None)),
                &system("Show All", PredefinedMenuItem::show_all(None)),
                &PredefinedMenuItem::separator(),
                &quit,
            ])?;
            menu.append(&app)?;
        }
        let window = Submenu::new("Window", true);
        if cfg!(target_os = "macos") {
            window.append_items(&[
                &system("Minimize", PredefinedMenuItem::minimize(None)),
                &system("Zoom", PredefinedMenuItem::maximize(None)),
                &system("Toggle Full Screen", PredefinedMenuItem::fullscreen(None)),
            ])?;
        }
        for (title, items) in MENUS {
            if cfg!(target_os = "macos") && *title == "Help" {
                menu.append(&window)?;
                titles.push(("Window", Title::Menu(window.clone())));
            }
            let sub = Submenu::new(title, true);
            for item in *items {
                match item {
                    Item::Line => sub.append(&PredefinedMenuItem::separator())?,
                    Item::Recent => {
                        sub.append(&recent)?;
                        titles.push(("Open recent", Title::Menu(recent.clone())));
                    }
                    Item::Do(c) => {
                        let i = action(*c);
                        sub.append(&i)?;
                        entries.push((*c, Entry::Action(i)));
                    }
                    Item::Toggle(c) => {
                        let i = CheckMenuItem::with_id(id(*c), c.label(), true, false, accelerator(*c));
                        sub.append(&i)?;
                        entries.push((*c, Entry::Toggle(i)));
                    }
                }
            }
            if cfg!(windows) {
                match *title {
                    "File" => {
                        let line = PredefinedMenuItem::separator;
                        sub.append_items(&[&line(), &settings, &line(), &quit])?
                    }
                    "Help" => sub.append_items(&[&PredefinedMenuItem::separator(), &about])?,
                    _ => {}
                }
            }
            menu.append(&sub)?;
            titles.push((title, Title::Menu(sub)));
        }
        entries.push((Command::Quit, Entry::Action(quit)));
        entries.push((Command::Settings, Entry::Action(settings)));
        Ok((menu, entries, titles, recent))
    }

    #[cfg(target_os = "macos")]
    fn attach(menu: &Menu, _: &eframe::CreationContext<'_>) -> Option<()> {
        menu.init_for_nsapp();
        Some(())
    }

    /// Shortcut di Windows tetap ditangani lewat keyboard biasa; menunya cuma menampilkan tulisannya.
    #[cfg(windows)]
    fn attach(menu: &Menu, cc: &eframe::CreationContext<'_>) -> Option<()> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let RawWindowHandle::Win32(w) = cc.window_handle().ok()?.as_raw() else { return None };
        // SAFETY: handle-nya milik jendela yang sedang dibuat dan hidup selama aplikasi jalan.
        unsafe { menu.init_for_hwnd(w.hwnd.get()) }.ok()
    }
}

#[cfg(all(test, any(target_os = "macos", windows)))]
mod tests {
    use super::*;

    #[test]
    fn every_shortcut_is_understood_by_the_native_menu() {
        for c in Command::all().filter(|c| c.shortcut().is_some()) {
            assert!(native::accelerator(c).is_some(), "{c:?}");
        }
    }
}
