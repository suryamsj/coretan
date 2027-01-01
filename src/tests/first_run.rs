//! Tur pertama kali, file terakhir, dan file yang dibuka dari luar aplikasi.
use super::*;
use crate::app::Dialog;
use crate::command::{Command, RECENT};
use crate::lang::Lang;

fn click(h: &mut H, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(4);
}

fn touring(h: &H) -> bool {
    matches!(h.state().dialog, Some(Dialog::Tour(_)))
}

fn saved(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, demo().to_json()).unwrap();
    path
}

#[test]
fn the_tour_greets_once_and_shows_every_part() {
    let mut h = harness(Doc::default());
    h.state_mut().welcome();
    h.run_steps(4);
    assert!(touring(&h));
    shot(&mut h, "tour-0.png");
    click(&mut h, "Bahasa Indonesia");
    assert_eq!(h.state().prefs.lang, Lang::Indonesian);
    shot(&mut h, "tour-0-id.png");
    click(&mut h, "English");
    click(&mut h, "Show me around");
    for i in 1..=5 {
        shot(&mut h, &format!("tour-{i}.png"));
        // Laci bentuk cuma terbuka di langkahnya sendiri.
        assert_eq!(h.state().prefs.left, i == 2, "langkah {i}");
        if i == 3 {
            click(&mut h, "Back");
            assert!(h.query_by_label("Every shape is in here").is_some());
            click(&mut h, "Next");
        }
        click(&mut h, "Next");
    }
    shot(&mut h, "tour-6.png");
    click(&mut h, "Start drawing");
    assert!(!touring(&h) && h.state().prefs.toured && !h.state().prefs.left);
    h.state_mut().welcome();
    assert!(!touring(&h), "sambutannya cuma sekali");
    h.state_mut().queue.push(Command::Tour);
    h.run_steps(3);
    assert!(touring(&h), "tetap bisa diulang dari menu");
}

#[test]
fn the_tour_blocks_the_canvas_and_can_be_skipped() {
    let mut h = harness(Doc::default());
    h.state_mut().welcome();
    h.run_steps(4);
    h.key_press(Key::ArrowRight);
    h.run_steps(4);
    assert!(h.query_by_label("Your tools").is_some());
    h.state_mut().editor.tool = Tool::Shape(ShapeKind::Rect);
    drag(&mut h, pos2(300.0, 250.0), pos2(420.0, 330.0));
    h.run_steps(3);
    assert!(h.state().editor.elems().is_empty() && touring(&h));
    // Panah nggak boleh membawa fokus ke tombol di balik tur, misalnya "tambah halaman".
    for key in [Key::ArrowDown, Key::ArrowUp, Key::ArrowDown] {
        h.key_press(key);
        h.run_steps(3);
    }
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert!(h.query_by_label("Every shape is in here").is_some());
    assert_eq!(h.state().editor.doc.pages.len(), 1);
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(!touring(&h) && h.state().prefs.toured);
}

#[test]
fn the_tour_ends_in_a_template() {
    let mut h = harness(Doc::default());
    h.state_mut().start_tour();
    h.run_steps(4);
    for _ in 0..6 {
        h.key_press(Key::ArrowRight);
        h.run_steps(4);
    }
    // Tombol yang sama juga ada di kanvas kosong, di baliknya.
    h.query_all_by_label("Browse templates").last().unwrap().click();
    h.run_steps(4);
    assert!(matches!(h.state().dialog, Some(Dialog::Templates(_))));
}

#[test]
fn the_tour_fits_a_small_window() {
    let mut h = harness(Doc::default());
    h.set_size(vec2(760.0, 480.0));
    h.state_mut().start_tour();
    h.run_steps(4);
    for i in 0..7 {
        for label in ["Next", "Back"] {
            if let Some(b) = h.query_by_label(label) {
                assert!(
                    Rect::from_min_size(Pos2::ZERO, vec2(760.0, 480.0)).contains_rect(b.rect()),
                    "{i} {label}"
                );
            }
        }
        shot(&mut h, &format!("tour-small-{i}.png"));
        h.key_press(Key::ArrowRight);
        h.run_steps(4);
    }
}

#[test]
fn recent_files_are_listed_newest_first() {
    let dir = tmp("recent");
    let (a, b) = (saved(&dir, "a.coretan"), saved(&dir, "b.coretan"));
    let mut h = harness(Doc::default());
    for p in [&a, &b, &a] {
        h.state_mut().open_path(p);
    }
    assert_eq!(h.state().session.recent, [a.clone(), b.clone()]);
    let other = dir.join("lain");
    std::fs::create_dir(&other).unwrap();
    h.state_mut().save_to(&other.join("a.coretan"));
    assert_eq!(
        h.state().recent_names(),
        [
            "a.coretan (lain)",
            &format!("a.coretan ({})", dir.file_name().unwrap().to_string_lossy()),
            "b.coretan"
        ]
    );

    // Tampil di kanvas kosong, dan bisa diklik.
    let ctx = h.ctx.clone();
    h.state_mut().request(&ctx, Pending::New);
    h.run_steps(4);
    shot(&mut h, "recent.png");
    h.query_all_by_label_contains("b.coretan").next().unwrap().click();
    h.run_steps(4);
    assert_eq!(h.state().session.path.as_ref(), Some(&b));

    // Yang sudah dihapus dari disk keluar dari daftar begitu gagal dibuka.
    std::fs::remove_file(&a).unwrap();
    let gone = h.state().session.recent.iter().position(|p| *p == a).unwrap();
    h.state_mut().queue.push(Command::Recent(gone as u8));
    h.run_steps(3);
    assert!(!h.state().session.recent.contains(&a) && h.state().session.path.as_ref() == Some(&b));

    for i in 0..RECENT + 3 {
        h.state_mut().remember(&dir.join(format!("{i}.coretan")));
    }
    assert_eq!(h.state().session.recent.len(), RECENT);
    h.state_mut().queue.push(Command::ClearRecent);
    h.run_steps(3);
    assert!(h.state().session.recent.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn files_opened_from_outside() {
    let dir = tmp("outside");
    let (a, b) = (saved(&dir, "a.coretan"), saved(&dir, "b.coretan"));
    let mut h = harness(Doc::default());
    let ctx = h.ctx.clone();
    h.state_mut().welcome();
    h.run_steps(3);
    h.state_mut().open_from_outside(&ctx, vec![a.clone()]);
    h.run_steps(3);
    assert!(!touring(&h) && !h.state().prefs.toured);
    assert_eq!(h.state().session.path.as_ref(), Some(&a));

    // Diklik dua kali lagi: yang belum disimpan nggak boleh hilang.
    h.state_mut().editor.select_all();
    h.state_mut().editor.delete_selection();
    h.run_steps(2);
    h.state_mut().open_from_outside(&ctx, vec![a.clone()]);
    h.run_steps(2);
    assert!(h.state().editor.elems().is_empty() && h.state().session.pending.is_none());
    h.state_mut().open_from_outside(&ctx, vec![b.clone()]);
    h.run_steps(2);
    assert_eq!(h.state().session.pending, Some(Pending::Open(Some(b))));
    std::fs::remove_dir_all(dir).unwrap();
}

#[derive(Default)]
struct Memory(std::collections::HashMap<String, String>);

impl eframe::Storage for Memory {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.into(), value);
    }
    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }
    fn flush(&mut self) {}
}

/// Tutup lalu buka lagi, dengan pengaturan dan cadangan yang sama.
fn reopen(mut h: H, dir: &std::path::Path, memory: &mut Memory, skip: bool) -> H {
    eframe::App::save(h.state_mut(), memory);
    eframe::App::on_exit(h.state_mut());
    drop(h);
    let mut h = harness(Doc::default());
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    app.load_prefs(&ctx, Some(memory));
    app.session.recovery = Recovery::open(dir);
    let restored = app.restore();
    app.resume(restored, skip);
    h.run_steps(3);
    h
}

/// Tempat terakhir tetap dicatat walau setelah itu nggak ada yang disentuh.
#[test]
fn the_last_place_is_noted_while_idle() {
    let mut h = harness(Doc::default());
    let wakes = |h: &H| {
        let out = &h.output().viewport_output[&egui::ViewportId::ROOT];
        out.repaint_delay.as_secs() <= crate::app::SAVE_EVERY + 1
    };
    let mut memory = Memory::default();
    h.state_mut().editor.add_page();
    h.run_steps(60);
    eframe::App::save(h.state_mut(), &mut memory);
    h.run_steps(60);
    assert!(!wakes(&h), "sudah dicatat, jadi boleh tidur");
    h.state_mut().editor.go_to_page(0);
    h.run_steps(60);
    assert!(wakes(&h));
}

#[test]
fn coretan_opens_where_it_was_closed() {
    let dir = tmp("resume");
    let file = saved(&dir, "a.coretan");
    let memory = &mut Memory::default();
    let mut h = harness(Doc::default());
    h.state_mut().session.recovery = Recovery::open(&dir);
    h.state_mut().open_path(&file);
    h.run_steps(2);
    h.state_mut().editor.add_page();
    h.state_mut().editor.add_page();
    h.state_mut().editor.go_to_page(1);
    h.run_steps(2);
    assert!(h.state_mut().save_to(&file));
    let place =
        |h: &H| (h.state().session.path.clone(), h.state().editor.doc.pages.len(), h.state().editor.page);

    let mut h = reopen(h, &dir, memory, false);
    assert_eq!(place(&h), (Some(file.clone()), 3, 1));
    assert!(!h.state().editor.is_dirty() && !h.state().editor.can_undo());

    // Mati mendadak dengan perubahan yang belum disimpan: halamannya juga ikut.
    h.state_mut().editor.go_to_page(2);
    shape(&mut h, ShapeKind::Star, 0.0, 0.0, 100.0, 100.0);
    let h = reopen(h, &dir, memory, false);
    assert_eq!(place(&h), (Some(file.clone()), 3, 2));
    assert!(h.state().editor.is_dirty() && h.state().editor.elems().len() == 1);

    // Jendela kedua mulai kosong, supaya dua jendela nggak saling menimpa file yang sama.
    let mut second = harness(Doc::default());
    let ctx = second.ctx.clone();
    second.state_mut().load_prefs(&ctx, Some(&*memory));
    second.state_mut().session.recovery = Recovery::open(&dir);
    second.state_mut().resume(false, false);
    assert_eq!(second.state().session.path, None);
    drop(second);

    let mut h = h;
    assert!(h.state_mut().save_to(&file));
    let h = reopen(h, &dir, memory, true);
    assert_eq!(place(&h), (None, 1, 0), "yang diminta dari luar didahulukan");
    let mut h = h;
    h.state_mut().open_path(&file);
    h.run_steps(2);
    std::fs::remove_file(&file).unwrap();
    let h = reopen(h, &dir, memory, false);
    assert_eq!(place(&h), (None, 1, 0), "filenya sudah nggak ada");
    drop(h);
    std::fs::remove_dir_all(dir).unwrap();
}
