#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent;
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

use app::App;
use platform::{
    library::Library, menu::NativeMenu, open_files, recovery::Recovery, update::Updater, versions::Versions,
};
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
    app.versions = eframe::storage_dir(APP_NAME).map(|d| Versions::new(&d));
    if let Some(v) = &app.versions {
        v.sweep();
    }
    app.updates = eframe::storage_dir(APP_NAME).map(|d| Updater::new(&d));
    app.agents.dir = eframe::storage_dir(APP_NAME);
    let restored = app.restore();
    app.resume(restored, file.is_some());
    app.welcome();
    open_files::listen(&cc.egui_ctx);
    app.open_from_outside(&cc.egui_ctx, file.map(Into::into).into_iter().collect());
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
    // Dijalankan AI agent, bukan orangnya: nggak ada jendela yang dibuka.
    if args.first().is_some_and(|a| a == agent::ARGUMENT || a == "--mcp") {
        let _ = agent::run(eframe::storage_dir(APP_NAME).as_deref());
        return Ok(());
    }
    let file = (!args.is_empty()).then(|| args.remove(0));
    let options = eframe::NativeOptions { viewport: viewport(), ..Default::default() };
    open_files::run(APP_NAME, options, Box::new(move |cc| Ok(Box::new(start(cc, file)))))
}
