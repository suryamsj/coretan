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
}

#[cfg(any(target_os = "macos", windows))]
mod native {
    use super::{Command, Status};
    use crate::command::{Item, MENUS};
    use muda::accelerator::Accelerator;
    use muda::{
        AboutMetadata, CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu,
    };
    use std::sync::{Arc, mpsc};

    enum Entry {
        Action(MenuItem),
        Toggle(CheckMenuItem),
    }

    pub struct NativeMenu {
        entries: Vec<(Command, Entry)>,
        clicks: mpsc::Receiver<MenuId>,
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
            version: Some(env!("CARGO_PKG_VERSION").into()),
            license: Some("MIT".into()),
            website: Some(env!("CARGO_PKG_REPOSITORY").into()),
            ..Default::default()
        };
        PredefinedMenuItem::about(Some("About Coretan"), Some(info))
    }

    impl NativeMenu {
        pub fn install(cc: &eframe::CreationContext<'_>) -> Option<Self> {
            let (menu, entries) = build().ok()?;
            attach(&menu, cc)?;
            let (send, clicks) = mpsc::channel();
            let ctx = cc.egui_ctx.clone();
            MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
                let _ = send.send(e.id);
                ctx.request_repaint();
            })));
            Some(Self { entries, clicks, _menu: menu })
        }

        /// Menu yang diklik sejak terakhir ditanya.
        pub fn poll(&self) -> Vec<Command> {
            let find = |clicked: MenuId| Command::all().find(|c| clicked == id(*c));
            self.clicks.try_iter().filter_map(find).collect()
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

    fn build() -> muda::Result<(Menu, Vec<(Command, Entry)>)> {
        let menu = Menu::new();
        let mut entries = vec![];
        let quit = action(Command::Quit);
        if cfg!(target_os = "macos") {
            let app = Submenu::new("Coretan", true);
            app.append_items(&[
                &about(),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::services(None),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::hide(None),
                &PredefinedMenuItem::hide_others(None),
                &PredefinedMenuItem::show_all(None),
                &PredefinedMenuItem::separator(),
                &quit,
            ])?;
            menu.append(&app)?;
        }
        for (title, items) in MENUS {
            if cfg!(target_os = "macos") && *title == "Help" {
                menu.append(&window_menu()?)?;
            }
            let sub = Submenu::new(title, true);
            for item in *items {
                match item {
                    Item::Line => sub.append(&PredefinedMenuItem::separator())?,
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
                    "File" => sub.append_items(&[&PredefinedMenuItem::separator(), &quit])?,
                    "Help" => sub.append_items(&[&PredefinedMenuItem::separator(), &about()])?,
                    _ => {}
                }
            }
            menu.append(&sub)?;
        }
        entries.push((Command::Quit, Entry::Action(quit)));
        Ok((menu, entries))
    }

    fn window_menu() -> muda::Result<Submenu> {
        let window = Submenu::new("Window", true);
        window.append_items(&[
            &PredefinedMenuItem::minimize(None),
            &PredefinedMenuItem::maximize(None),
            &PredefinedMenuItem::fullscreen(None),
        ])?;
        Ok(window)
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
