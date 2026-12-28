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

/// Tutup tanpa menyimpan, seperti orangnya klik "Don't save".
fn discard(h: &mut H) {
    let ctx = h.ctx.clone();
    h.state_mut().request(&ctx, Pending::New);
    h.run_steps(3);
    assert!(h.query_by_label_contains("for 30 days").is_some());
    h.get_by_label("Don't save").click();
    h.run_steps(4);
    assert!(h.state().editor.elems().is_empty());
}

#[test]
fn a_diagram_that_was_never_saved_can_be_recovered() {
    let dir = tmp("drafts");
    let file = dir.join("kept.coretan");
    let mut h = with_history(&dir);
    let id = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 160.0, 80.0);
    h.state_mut().editor.get_mut(id).unwrap().text = "Skripsi bab 3".into();
    h.run_steps(2);
    discard(&mut h);
    shape(&mut h, ShapeKind::Cloud, 0.0, 0.0, 160.0, 80.0);
    discard(&mut h);

    // Yang lagi dibuka nggak ikut terdaftar, dan ditanya dulu sebelum diganti.
    shape(&mut h, ShapeKind::Star, 0.0, 0.0, 100.0, 100.0);
    h.state_mut().keep_version(Why::Auto);
    h.state_mut().queue.push(Command::Recover);
    h.run_steps(4);
    assert_eq!(h.query_all_by_label_contains("Just now, ").count(), 2);
    h.get_by_label_contains("Skripsi bab 3").click();
    h.run_steps(4);
    shot(&mut h, "recover.png");
    h.get_by_label("Open it again").click();
    h.run_steps(3);
    assert!(h.state().session.pending.is_some());
    h.get_by_label("Don't save").click();
    h.run_steps(4);
    assert_eq!(h.state().editor.elems()[0].text, "Skripsi bab 3");
    assert!(h.state().editor.is_dirty());

    // Begitu disimpan, dia bukan lagi yang belum disimpan.
    assert!(h.state_mut().save_to(&file));
    assert_eq!(h.state().versions.as_ref().unwrap().drafts().len(), 2);
    assert!(!whys(&h, &file).is_empty());

    h.state_mut().queue.push(Command::Recover);
    h.run_steps(4);
    for left in [1, 0] {
        h.get_by_label("Delete").click();
        h.run_steps(3);
        h.get_by_label("Yes, delete").click();
        h.run_steps(4);
        assert_eq!(h.state().versions.as_ref().unwrap().drafts().len(), left);
    }
    assert!(h.query_by_label("Nothing here. Everything you closed was saved.").is_some());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn work_restored_after_a_crash_keeps_its_history() {
    let dir = tmp("drafts-crash");
    let mut h = with_history(&dir);
    h.state_mut().session.recovery = Recovery::open(&dir);
    shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 100.0, 60.0);
    h.state_mut().keep_version(Why::Auto);
    let draft = h.state().session.draft.clone();
    eframe::App::on_exit(h.state_mut());
    drop(h);
    let mut h = with_history(&dir);
    h.state_mut().session.recovery = Recovery::open(&dir);
    h.state_mut().restore();
    h.run_steps(3);
    assert!(draft.is_some() && h.state().session.draft == draft);
    h.state_mut().queue.push(Command::Recover);
    h.run_steps(4);
    assert!(h.query_by_label("Nothing here. Everything you closed was saved.").is_some());
    drop(h);
    // Cadangan dari versi sebelumnya belum punya catatan riwayat.
    let r = Recovery::open(&dir).unwrap();
    let old = serde_json::to_string(&(None::<String>, demo())).unwrap();
    std::fs::write(dir.join("recovery-0.json"), old).unwrap();
    let b = r.read().unwrap();
    assert!(b.path.is_none() && b.draft.is_none() && b.doc == demo());
    std::fs::remove_dir_all(dir).unwrap();
}
