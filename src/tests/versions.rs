//! Riwayat versi: kapan disimpan, apa yang dibuang, dan kembali ke versi lama.
use super::*;
use crate::command::Command;
use crate::platform::versions::{Versions, Why, key_of};

const MINUTE: u64 = 60_000;

fn with_history(dir: &std::path::Path) -> H {
    let mut h = harness(Doc::default());
    h.state_mut().versions = Some(Versions::new(dir));
    h.run_steps(2);
    h
}

fn whys(h: &H, path: &std::path::Path) -> Vec<Why> {
    h.state().versions.as_ref().unwrap().list(&key_of(path)).iter().map(|v| v.why).collect()
}

#[test]
fn saving_keeps_versions_and_going_back_can_be_undone() {
    let dir = tmp("versions");
    let file = dir.join("a.coretan");
    let mut h = with_history(&dir);
    shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 100.0, 60.0);
    assert!(h.state_mut().save_to(&file));
    assert!(h.state_mut().save_to(&file), "isinya sama, jadi nggak perlu versi baru");
    assert_eq!(whys(&h, &file), [Why::Saved]);
    shape(&mut h, ShapeKind::Cloud, 200.0, 0.0, 100.0, 60.0);
    h.state_mut().editor.add_page();
    h.run_steps(2);
    assert!(h.state_mut().save_to(&file));
    assert_eq!(whys(&h, &file), [Why::Saved, Why::Saved]);

    h.state_mut().editor.go_to_page(0);
    h.run_steps(2);
    h.state_mut().queue.push(Command::Versions);
    h.run_steps(4);
    assert!(h.query_by_label("This is what you have now.").is_some());
    shot(&mut h, "versions.png");
    h.query_all_by_label_contains("Saved").last().unwrap().click();
    h.run_steps(4);
    h.get_by_label("Go back to this version").click();
    h.run_steps(4);
    assert_eq!((h.state().editor.doc.pages.len(), h.state().editor.elems().len()), (1, 1));
    assert!(h.state().editor.is_dirty() && h.state().session.path.is_some());
    h.state_mut().queue.push(Command::Undo);
    h.run_steps(3);
    assert_eq!(h.state().editor.doc.pages.len(), 2);
    assert_eq!(h.state().editor.doc.pages[0].elements.len(), 2);
    // Id baru nggak boleh bentrok dengan yang ada di versi lain.
    let new = shape(&mut h, ShapeKind::Rect, 0.0, 300.0, 100.0, 60.0);
    assert_eq!(h.state().editor.doc.max_id(), new);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn editing_an_opened_file_keeps_how_it_was() {
    let dir = tmp("versions-open");
    let file = dir.join("a.coretan");
    std::fs::write(&file, demo().to_json()).unwrap();
    let mut h = with_history(&dir);
    h.state_mut().open_path(&file);
    h.run_steps(3);
    assert!(whys(&h, &file).is_empty(), "cuma dibuka, belum diubah");
    let before = h.state().editor.doc.clone();
    shape(&mut h, ShapeKind::Rect, 900.0, 900.0, 100.0, 60.0);
    let list = h.state().versions.as_ref().unwrap().list(&key_of(&file));
    assert_eq!(whys(&h, &file), [Why::Opened]);
    assert_eq!(list[0].read().unwrap(), before);
    // Dibuang tanpa disimpan: yang terakhir masih bisa dicari.
    let ctx = h.ctx.clone();
    h.state_mut().run_pending(&ctx, Pending::New);
    h.run_steps(3);
    assert_eq!(whys(&h, &file), [Why::Auto, Why::Opened]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_unsaved_diagram_brings_its_history_along() {
    let dir = tmp("versions-draft");
    let file = dir.join("new.coretan");
    let mut h = with_history(&dir);
    shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 100.0, 60.0);
    h.state_mut().keep_version(Why::Auto);
    shape(&mut h, ShapeKind::Rect, 200.0, 0.0, 100.0, 60.0);
    assert!(h.state_mut().save_to(&file));
    assert_eq!(whys(&h, &file), [Why::Saved, Why::Auto]);
    let left = std::fs::read_dir(dir.join("versions")).unwrap().count();
    assert_eq!(left, 1, "folder sementaranya nggak ditinggal");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn old_versions_thin_out_but_stay_spread() {
    let dir = tmp("versions-thin");
    let v = Versions::new(&dir);
    let start = 1_000_000_000;
    let mut doc = demo();
    for i in 0..200u64 {
        doc.pages[0].name = format!("versi {i}");
        assert!(v.keep_at("file-x", &doc, Why::Auto, start + i * 5 * MINUTE).unwrap());
    }
    let list = v.list("file-x");
    assert_eq!(list.len(), 60);
    let last = start + 199 * 5 * MINUTE;
    assert_eq!((list[0].when, list[59].when), (last, start));
    let recent = list.iter().filter(|v| last - v.when < 60 * MINUTE).count();
    assert!(recent >= 10, "sejam terakhir masih rapat: {recent}");
    let widest = list.windows(2).map(|w| w[0].when - w[1].when).max().unwrap();
    assert!(widest < 200 * MINUTE, "nggak ada lubang besar: {} menit", widest / MINUTE);
    assert!(!v.keep_at("file-y", &Doc::default(), Why::Saved, start).unwrap(), "kosong nggak disimpan");
    std::fs::remove_dir_all(dir).unwrap();
}
