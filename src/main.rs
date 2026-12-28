#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod export;
mod fonts;
mod geom;
mod images;
mod import;
mod model;
mod scene;
#[cfg(test)]
mod tests;
mod ui;

use resvg::{tiny_skia, usvg};
use std::path::PathBuf;

fn icon(px: u32) -> Option<tiny_skia::Pixmap> {
    let tree = usvg::Tree::from_str(&ui::app_icon_svg(), &Default::default(), &Default::default()).ok()?;
    let mut pix = tiny_skia::Pixmap::new(px, px)?;
    let k = px as f32 / 1024.0;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pix.as_mut());
    Some(pix)
}

fn data_dir() -> Option<PathBuf> {
    let var = |k| std::env::var_os(k).map(PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support")
    } else if cfg!(windows) {
        var("APPDATA")?
    } else {
        var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?
    };
    Some(base.join("Coretan"))
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Dipakai bundle.sh untuk bikin ikon .app.
    if let [flag, px, out] = &args[..] {
        if flag == "--write-icon" {
            let pix = icon(px.parse().unwrap_or(1024)).expect("ikon valid");
            pix.save_png(out).expect("gagal nulis ikon");
            return Ok(());
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([900.0, 560.0])
        .with_drag_and_drop(true);
    if let Some(p) = icon(256) {
        // Ikonnya pakai alpha premultiplied; cuma tepi yang semi-transparan, jadi aman dipakai langsung.
        viewport = viewport.with_icon(egui::IconData { rgba: p.data().to_vec(), width: 256, height: 256 });
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "Coretan",
        options,
        Box::new(move |cc| {
            let mut app = app::App::new(&cc.egui_ctx, model::Doc::default());
            app.recovery = data_dir().and_then(|d| app::Recovery::open(&d));
            app.restore();
            if let Some(path) = args.first() {
                app.request(&cc.egui_ctx, app::Pending::Open(Some(path.into())));
            }
            Ok(Box::new(app))
        }),
    )
}
