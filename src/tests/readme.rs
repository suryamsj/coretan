//! Gambar untuk README. Dijalankan kalau tampilannya berubah:
//! `cargo test readme_pictures -- --ignored`
use super::*;
use crate::command::Command;
use crate::lang::{self, Lang};
use crate::templates;

fn page(name: &str) -> Doc {
    // Isi template ditulis dalam bahasa yang lagi dipakai.
    lang::set(Lang::Indonesian);
    let mut doc = Doc::default();
    let t = templates::ALL.iter().find(|t| t.name == name).unwrap();
    doc.pages[0].name = lang::tr(name).to_owned();
    doc.pages[0].elements = (t.build)(&Style::default());
    doc
}

fn open(doc: Doc) -> H {
    let mut h = egui_kittest::Harness::builder()
        .with_size(vec2(1120.0, 700.0))
        .with_pixels_per_point(2.0)
        .with_step_dt(1.0 / 60.0)
        .allow_missing_glyphs()
        .build_eframe(move |cc| App::new(&cc.egui_ctx, doc));
    h.state_mut().set_lang(Lang::Indonesian);
    h.run_steps(3);
    h.state_mut().editor.fit(false);
    h.run_steps(3);
    h
}

fn picture(h: &mut H, name: &str) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs");
    std::fs::create_dir_all(&dir).unwrap();
    let img = image::DynamicImage::from(h.render().unwrap()).to_rgb8();
    img.save(dir.join(name)).unwrap();
}

#[test]
#[ignore = "menulis ke docs/, cuma perlu kalau tampilannya berubah"]
fn readme_pictures() {
    let mut h = open(page("Flowchart"));
    h.state_mut().prefs.left = true;
    h.run_steps(3);
    h.state_mut().editor.fit(false);
    let first = h.state().editor.elems().iter().find(|e| e.shape().is_some()).unwrap().id;
    h.state_mut().editor.selection = vec![first];
    h.run_steps(3);
    picture(&mut h, "utama.png");

    let mut h = open(page("Online store"));
    h.state_mut().queue.push(Command::Simulate);
    h.run_steps(5);
    h.state_mut().sim.as_mut().unwrap().engine.load = 600.0;
    h.run_steps(240);
    picture(&mut h, "simulasi.png");

    let mut h = open(page("Gantt chart"));
    let id = h.state().editor.elems().iter().find(|e| e.is_gantt()).unwrap().id;
    h.state_mut().editor.selection = vec![id];
    h.run_steps(3);
    h.state_mut().editor.fit(false);
    h.run_steps(3);
    picture(&mut h, "gantt.png");

    let mut h = open(page("ER diagram"));
    h.state_mut().queue.push(Command::DarkMode);
    h.run_steps(3);
    picture(&mut h, "erd.png");
    lang::set(Lang::English);
}
