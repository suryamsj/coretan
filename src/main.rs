#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod command;
mod domain;
mod editor;
mod formats;
mod lang;
mod platform;
mod render;
mod templates;
#[cfg(test)]
mod tests;
mod ui;

use app::{App, Pending};
use platform::{library::Library, menu::NativeMenu, recovery::Recovery};
use ui::app_icon;

const APP_NAME: &str = "Coretan";

fn viewport() -> egui::ViewportBuilder {
    let v = egui::ViewportBuilder::default()
        .with_app_id(APP_NAME)
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([760.0, 480.0])
        .with_drag_and_drop(true);
    match app_icon::render(256) {
        // Alpha-nya premultiplied; cuma tepi yang semi-transparan, jadi aman dipakai langsung.
        Some(p) => v.with_icon(egui::IconData { rgba: p.data().to_vec(), width: 256, height: 256 }),
        None => v,
    }
}

fn start(cc: &eframe::CreationContext<'_>, file: Option<String>) -> App {
    let mut app = App::new(&cc.egui_ctx, domain::Doc::default());
    app.load_prefs(&cc.egui_ctx, cc.storage);
    app.menu = NativeMenu::install(cc);
    app.session.recovery = eframe::storage_dir(APP_NAME).and_then(|d| Recovery::open(&d));
    app.library = eframe::storage_dir(APP_NAME).map(|d| Library::new(&d));
    app.restore();
    if let Some(path) = file {
        app.request(&cc.egui_ctx, Pending::Open(Some(path.into())));
    }
    app
}

fn main() -> eframe::Result {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // Dipakai bundle.sh untuk bikin ikon .app.
    if let [flag, px, out] = &args[..]
        && flag == "--write-icon"
    {
        let icon = app_icon::render(px.parse().unwrap_or(1024)).expect("ikon valid");
        icon.save_png(out).expect("gagal nulis ikon");
        return Ok(());
    }
    let file = (!args.is_empty()).then(|| args.remove(0));
    let options = eframe::NativeOptions { viewport: viewport(), ..Default::default() };
    eframe::run_native(APP_NAME, options, Box::new(move |cc| Ok(Box::new(start(cc, file)))))
}
