//! File yang dibuka dari luar aplikasi: diklik dua kali, diseret ke ikon, atau lewat "Open with".
//! Windows dan Linux mengirimnya sebagai argumen program; macOS lewat pesan ke aplikasi yang jalan.
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static WAITING: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);
static WAKE: OnceLock<egui::Context> = OnceLock::new();

/// Bangunkan jendela ini kalau ada file baru.
pub fn listen(ctx: &egui::Context) {
    let _ = WAKE.set(ctx.clone());
}

/// Yang datang sejak terakhir ditanya.
pub fn take() -> Vec<PathBuf> {
    WAITING.lock().map(|mut w| std::mem::take(&mut *w)).unwrap_or_default()
}

/// Jalankan aplikasi sampai ditutup.
#[cfg(not(target_os = "macos"))]
pub fn run(name: &str, options: eframe::NativeOptions, creator: eframe::AppCreator<'_>) -> eframe::Result {
    eframe::run_native(name, options, creator)
}

#[cfg(target_os = "macos")]
pub use mac::run;

#[cfg(target_os = "macos")]
mod mac {
    use super::{WAITING, WAKE};
    use objc2::ffi::class_addMethod;
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use objc2::{MainThreadMarker, sel};
    use objc2_app_kit::NSApplication;
    use objc2_foundation::{NSArray, NSURL};
    use winit::event_loop::EventLoop;

    type OpenUrls = extern "C-unwind" fn(&AnyObject, Sel, &AnyObject, &NSArray<NSURL>);

    extern "C-unwind" fn open_urls(_: &AnyObject, _: Sel, _: &AnyObject, urls: &NSArray<NSURL>) {
        let files = urls.iter().filter_map(|u| u.to_file_path());
        if let Ok(mut w) = WAITING.lock() {
            w.extend(files);
        }
        if let Some(ctx) = WAKE.get() {
            ctx.request_repaint();
        }
    }

    /// Delegate-nya milik winit dan nggak boleh diganti, jadi metodenya ditambahkan ke kelasnya.
    fn accept_files() {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let app = NSApplication::sharedApplication(mtm);
        let Some(delegate) = app.delegate() else { return };
        let object: &AnyObject = (*delegate).as_ref();
        let class: *const AnyClass = object.class();
        // SAFETY: tanda tangan `open_urls` sama dengan `application:openURLs:`: void, self, _cmd,
        // dan dua objek. Kelasnya sudah terdaftar, dan ini jalan di thread utama.
        unsafe {
            let imp = std::mem::transmute::<OpenUrls, Imp>(open_urls);
            class_addMethod(class.cast_mut(), sel!(application:openURLs:), imp, c"v@:@@".as_ptr());
        }
        // AppKit mencatat kemampuan delegate saat dipasang, jadi pasang ulang.
        app.setDelegate(None);
        app.setDelegate(Some(&delegate));
    }

    /// Penerimanya harus siap sebelum aplikasi selesai dibuka. File yang membukanya datang duluan.
    pub fn run(
        name: &str,
        options: eframe::NativeOptions,
        creator: eframe::AppCreator<'_>,
    ) -> eframe::Result {
        let events = EventLoop::<eframe::UserEvent>::with_user_event().build()?;
        accept_files();
        let mut app = eframe::create_native(name, options, creator, &events);
        events.run_app(&mut app)?;
        Ok(())
    }
}
