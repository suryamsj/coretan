//! Cari teks dan template buatan sendiri.
use super::*;
use crate::command::Command;
use crate::platform::library::{Library, tidy_name};

fn type_text(h: &mut H, s: &str) {
    h.event(Event::Text(s.into()));
    h.run_steps(3);
}

#[test]
fn find_walks_every_page() {
    let mut doc = demo();
    let of = |t: &str| crate::formats::text::read(t).unwrap().unwrap().elements(&Style::default());
    doc.pages[0].elements = of("flowchart TD\nA[Bayar kuliah] --> B[Selesai]");
    doc.pages.push(Page {
        name: "Dua".into(),
        elements: of("flowchart TD\nX[Mulai] -->|belum BAYAR| Y[Tagih]"),
        ..Page::default()
    });
    let mut h = harness(doc);
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    h.run_steps(3);
    type_text(&mut h, "bayar");
    let picked = |h: &H| (h.state().editor.page, h.state().editor.single().unwrap().text.clone());
    assert_eq!(picked(&h), (0, "Bayar kuliah".into()));
    assert!(h.query_by_label("1 of 2").is_some());
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(picked(&h), (1, "belum BAYAR".into()));
    shot(&mut h, "find.png");
    // Hasilnya di tengah layar.
    let ed = &h.state().editor;
    let r = ed.view().rect(ed.scene.bounds(&ed.selection).unwrap());
    assert!(r.center().distance(ed.viewport.center()) < 2.0);
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(picked(&h).0, 0);
    h.key_press_modifiers(Modifiers::SHIFT, Key::Enter);
    h.run_steps(3);
    assert_eq!(picked(&h).0, 1);
    type_text(&mut h, "zzz");
    assert!(h.query_by_label("No results").is_some());
    let before = h.state().editor.doc.clone();
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(h.state().find.is_none());
    assert_eq!(h.state().editor.doc, before);
}

#[test]
fn own_templates_are_saved_reused_and_deleted() {
    let dir = tmp("library");
    let _ = std::fs::remove_dir_all(&dir);
    let mut doc = demo();
    doc.pages[0].name = "Page 1".into();
    let mut h = harness(doc);
    h.state_mut().library = Some(Library::new(&dir));
    let png = quad_png(40, 30);
    h.state_mut().add_image(&png, pos2(0.0, 400.0)).unwrap();
    h.run_steps(2);
    let count = h.state().editor.elems().len();
    h.state_mut().queue.push(Command::SaveTemplate);
    h.run_steps(3);
    type_text(&mut h, "Laporan: v1.2");
    shot(&mut h, "save-template.png");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Save").click();
    h.run_steps(3);
    assert!(h.state().dialog.is_none());
    assert!(Library::new(&dir).has("Laporan v1.2"));

    // Dokumen lain, termasuk gambarnya.
    h.state_mut().editor.load(Doc::default(), true);
    h.state_mut().queue.push(Command::Templates);
    h.run_steps(3);
    shot(&mut h, "own-templates.png");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Laporan v1.2").click();
    h.run_steps(3);
    let ed = &h.state().editor;
    assert_eq!((ed.elems().len(), ed.doc.images.len()), (count, 1));
    assert_eq!(ed.doc.pages[0].name, "Laporan v1.2");

    h.state_mut().queue.push(Command::Templates);
    h.run_steps(3);
    h.get_by_label("Delete Laporan v1.2").click();
    h.run_steps(3);
    h.get_by_label("Keep").click();
    h.run_steps(3);
    assert!(Library::new(&dir).has("Laporan v1.2"));
    h.get_by_label("Delete Laporan v1.2").click();
    h.run_steps(3);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Delete").click();
    h.run_steps(3);
    assert!(Library::new(&dir).list().is_empty());
}

#[test]
fn template_names_become_safe_file_names() {
    assert_eq!(tidy_name("  ../a/b: \"c\"  "), "a b c");
    assert_eq!(tidy_name("..."), "");
    assert_eq!(tidy_name(&"é".repeat(200)).chars().count(), 60);
}
