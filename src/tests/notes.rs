//! Catatan halaman: formatnya, panelnya, penyimpanannya, dan PDF-nya.
use super::*;
use crate::command::Command;
use crate::domain::notes::{
    Block, Mark, add_divider, after_enter, drop_marker, indent, plain, read, set_block, spans, toggle_check,
    toggle_mark,
};

const LABEL: &str = "Notes for this page";

fn noted(text: &str) -> Doc {
    let mut doc = demo();
    doc.pages[0].notes = text.into();
    doc
}

fn open(doc: Doc) -> H {
    let mut h = harness(doc);
    h.state_mut().queue.push(Command::Notes);
    h.run_steps(4);
    h
}

fn write(h: &mut H, s: &str) {
    for (i, part) in s.split('\n').enumerate() {
        if i > 0 {
            h.key_press(Key::Enter);
            h.run_steps(2);
        }
        if !part.is_empty() {
            h.event(Event::Text(part.into()));
            h.run_steps(2);
        }
    }
}

fn text(h: &H) -> String {
    h.state().editor.doc.pages[h.state().editor.page].notes.clone()
}

fn sheets(doc: Doc) -> (usize, Vec<u8>) {
    let h = harness(doc);
    let pdf = h.state().render_pdf(&h.ctx).unwrap();
    (String::from_utf8_lossy(&pdf).matches("/MediaBox").count(), pdf)
}

#[test]
fn lines_are_recognised_and_nothing_is_lost() {
    for (line, block) in [
        ("# Judul", Block::Heading(1)),
        ("### Kecil", Block::Heading(3)),
        ("#tagar", Block::Text),
        ("  - isi", Block::Bullet),
        ("- [x] beres", Block::Check(true)),
        ("12. dua belas", Block::Number),
        ("2026.5 naik", Block::Text),
        ("> kata", Block::Quote),
        ("---", Block::Divider),
        ("--", Block::Text),
        ("", Block::Text),
    ] {
        let l = read(line);
        assert_eq!(l.block, block, "{line}");
        assert_eq!(format!("{}{}{}", l.indent, l.marker, l.body), line);
    }
    for body in [
        "a **b** c",
        "**",
        "****",
        "**a",
        "2 ** 3",
        "***a***",
        "*a **b** c*",
        "~~x *y*~~",
        "2 * 3 * 4",
        "~",
        "*",
        "é **ü** **你好**",
    ] {
        assert_eq!(spans(body).iter().map(|s| s.text).collect::<String>(), body);
    }
    assert!(spans("a **b** c").iter().any(|s| s.look.bold && s.text == "b"));
    assert_eq!(plain("- [ ] beli **kopi**"), "beli kopi");
}

#[test]
fn formatting_can_be_put_on_and_taken_off() {
    let mut s = "satu\n\ndua".to_owned();
    let r = set_block(&mut s, 0..9, Block::Bullet);
    assert_eq!((s.as_str(), r.clone()), ("- satu\n\n- dua", 0..13));
    let r = set_block(&mut s, r, Block::Check(false));
    assert_eq!(s, "- [ ] satu\n\n- [ ] dua");
    set_block(&mut s, r, Block::Check(false));
    assert_eq!(s, "satu\n\ndua");

    let mut s = "é kata".to_owned();
    let r = toggle_mark(&mut s, 3..7, Mark::Bold);
    assert_eq!((s.as_str(), &s[r.clone()]), ("é **kata**", "kata"));
    assert_eq!((toggle_mark(&mut s, r, Mark::Bold), s.as_str()), (3..7, "é kata"));

    let mut s = "x\n- [ ] é".to_owned();
    assert!(!toggle_check(&mut s, 0) && !toggle_check(&mut s, 10));
    assert!(toggle_check(&mut s, 5));
    assert_eq!(s, "x\n- [x] é");

    let mut s = "3. tiga\n".to_owned();
    assert_eq!(after_enter(&mut s, 8), Some(11));
    assert_eq!(s, "3. tiga\n4. ");
}

#[test]
fn styles_can_be_mixed() {
    let looks = |s: &str| -> Vec<(String, [bool; 3])> {
        let shown = spans(s).into_iter().filter(|s| !s.mark);
        shown.map(|s| (s.text.to_owned(), [s.look.bold, s.look.italic, s.look.strike])).collect()
    };
    assert_eq!(looks("***a***"), [("a".into(), [true, true, false])]);
    assert_eq!(looks("*a **b***"), [("a ".into(), [false, true, false]), ("b".into(), [true, true, false])]);
    assert_eq!(looks("~~x~~"), [("x".into(), [false, false, true])]);
    assert_eq!(looks("2 * 3 * 4"), [("2 * 3 * 4".into(), [false; 3])]);

    // Tebal dan miring dipasang, lalu dilepas satu per satu.
    let mut s = "kata".to_owned();
    let r = toggle_mark(&mut s, 0..4, Mark::Bold);
    let r = toggle_mark(&mut s, r, Mark::Italic);
    assert_eq!((s.as_str(), &s[r.clone()]), ("***kata***", "kata"));
    let r = toggle_mark(&mut s, r, Mark::Bold);
    assert_eq!(s, "*kata*");
    toggle_mark(&mut s, r, Mark::Italic);
    assert_eq!(s, "kata");

    // Tanpa pilihan, kata di kursornya yang kena dan kursornya nggak pindah huruf.
    let mut s = "dua kata".to_owned();
    assert_eq!(toggle_mark(&mut s, 6..6, Mark::Strike), 8..8);
    assert_eq!(s, "dua ~~kata~~");
    assert_eq!((toggle_mark(&mut s, 8..8, Mark::Strike), s.as_str()), (6..6, "dua kata"));
}

#[test]
fn lines_can_be_indented_and_freed() {
    let mut s = "- a\n- b".to_owned();
    assert_eq!(indent(&mut s, 7..7, false), 11..11);
    assert_eq!(s, "- a\n    - b");
    assert_eq!(indent(&mut s, 0..11, false), 4..19);
    assert_eq!(s, "    - a\n        - b");
    assert_eq!(indent(&mut s, 4..19, true), 0..11);
    assert_eq!(indent(&mut s, 5..5, true), 4..4);
    assert_eq!(s, "- a\n- b");

    assert_eq!((drop_marker(&mut s, 7), drop_marker(&mut s, 6)), (None, Some(4)));
    assert_eq!(s, "- a\nb");
    assert_eq!(add_divider(&mut s, 5), 10);
    assert_eq!(s, "- a\nb\n---\n");
    assert_eq!((add_divider(&mut s, 10), s.as_str()), (14, "- a\nb\n---\n---\n"));
}

#[test]
fn keyboard_formats_while_writing() {
    let mut h = open(demo());
    write(&mut h, "satu");
    h.key_press_modifiers(Modifiers::COMMAND, Key::B);
    h.run_steps(3);
    assert_eq!(text(&h), "**satu**");
    assert!(!h.state().prefs.left, "panel bentuk ikut kebuka");
    h.key_press_modifiers(Modifiers::COMMAND, Key::I);
    h.run_steps(3);
    assert_eq!(text(&h), "***satu***");

    for (label, want) in
        [("Numbered list", "1. ***satu***"), ("Quote", "> ***satu***"), ("Quote", "***satu***")]
    {
        h.get_by_label(label).click();
        h.run_steps(3);
        assert_eq!(text(&h), want);
    }
    let heading = "Heading, click again for a smaller one";
    for want in ["# ***satu***", "## ***satu***", "### ***satu***", "***satu***"] {
        h.get_by_label(heading).click();
        h.run_steps(3);
        assert_eq!(text(&h), want);
    }

    // Tab menjorokkan, bukan menambah shape atau pindah ke tombol lain.
    let count = h.state().editor.elems().len();
    h.key_press(Key::Tab);
    h.run_steps(3);
    assert_eq!(text(&h), "    ***satu***");
    h.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    h.run_steps(3);
    assert_eq!((text(&h).as_str(), h.state().editor.elems().len()), ("***satu***", count));

    // Di luar catatan, Cmd+B kembali membuka panel bentuk.
    h.key_press(Key::Escape);
    h.run_steps(3);
    h.key_press_modifiers(Modifiers::COMMAND, Key::B);
    h.run_steps(3);
    assert!(h.state().prefs.left);
}

#[test]
fn backspace_frees_a_list_line() {
    let mut h = open(demo());
    write(&mut h, "- [ ] ");
    h.key_press(Key::Backspace);
    h.run_steps(3);
    assert_eq!(text(&h), "");
}

#[test]
fn typing_continues_lists_and_stays_on_its_page() {
    let mut h = open(demo());
    let before = h.state().editor.elems().to_vec();
    write(&mut h, "# Alur\n- masuk\nbayar\n\nselesai");
    assert_eq!(text(&h), "# Alur\n- masuk\n- bayar\nselesai");
    // Huruf yang juga tombol alat nggak bocor ke kanvas.
    assert!(h.state().editor.tool == Tool::Select && h.state().editor.elems() == before);

    h.state_mut().editor.add_page();
    h.run_steps(3);
    assert_eq!(text(&h), "");
    h.get_by_label(LABEL).focus();
    h.run_steps(2);
    // Undo di kotak teks nggak boleh mengambil catatan halaman sebelah.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    assert_eq!(text(&h), "");
    write(&mut h, "dua");
    h.state_mut().editor.go_to_page(0);
    h.run_steps(3);
    assert!(text(&h).starts_with("# Alur"));
    assert_eq!(h.state().editor.doc.pages[1].notes, "dua");
}

#[test]
fn notes_become_undo_steps_after_a_pause() {
    let mut h = open(demo());
    write(&mut h, "halo");
    assert!(h.state().editor.has_unsaved_changes() && !h.state().editor.can_undo());
    h.run_steps(80);
    assert!(h.state().editor.is_dirty() && h.state().editor.committed().pages[0].notes == "halo");
    // Klik kanvas melepas kotak teksnya, jadi undo kembali milik dokumen.
    click(&mut h, pos2(-60.0, 480.0));
    h.run_steps(3);
    h.state_mut().queue.push(Command::Undo);
    h.run_steps(3);
    assert_eq!(text(&h), "");
}

#[test]
fn toolbar_formats_the_current_line() {
    let mut h = open(demo());
    write(&mut h, "beli kopi");
    h.get_by_label("Checklist").click();
    h.run_steps(4);
    assert_eq!(text(&h), "- [ ] beli kopi");
    // Kursornya tetap di ujung, siap dilanjutkan.
    write(&mut h, "!");
    assert_eq!(text(&h), "- [ ] beli kopi!");

    let r = h.get_by_label(LABEL).rect();
    let tick = r.min + vec2(9.0, 12.0);
    h.hover_at(tick);
    h.step();
    h.drag_at(tick);
    h.step();
    h.drop_at(tick);
    h.run_steps(3);
    assert_eq!(text(&h), "- [x] beli kopi!");
}

#[test]
fn notes_are_saved_with_the_file() {
    let dir = tmp("notes");
    let file = dir.join("a.coretan");
    let mut h = harness(noted("## Kenapa\nkarena **perlu**"));
    assert!(h.state_mut().save_to(&file));
    let back = Doc::from_json(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(back.pages[0].notes, "## Kenapa\nkarena **perlu**");
    std::fs::remove_dir_all(dir).unwrap();

    // File lama nggak punya catatan, dan halaman tanpa catatan nggak menulisnya.
    let old = r#"{"coretan":7,"pages":[{"name":"A","elements":[]}]}"#;
    let doc = Doc::from_json(old).unwrap();
    assert!(doc.pages[0].is_blank() && !doc.to_json().contains("notes"));
}

#[test]
fn notes_and_style_share_the_right_side() {
    let mut h = open(noted("halo"));
    h.state_mut().editor.selection = vec![2];
    h.run_steps(3);
    assert!(h.query_by_label("Fill").is_some() && h.query_by_label(LABEL).is_some());
    h.set_size(vec2(780.0, 600.0));
    h.run_steps(3);
    assert!(h.query_by_label("Fill").is_some() && h.query_by_label(LABEL).is_none());
    h.state_mut().editor.selection.clear();
    h.run_steps(3);
    assert!(h.query_by_label(LABEL).is_some());
}

#[test]
fn pdf_puts_notes_under_the_drawing() {
    assert_eq!(sheets(noted(" \n")).0, 1);
    let short = "# Alur pembayaran\nPelanggan masuk lewat **API gateway**, terus dicek <sudah> & belum.\n\n\
                 ## Yang perlu dicek\n- Sesi yang **sudah habis** dilempar balik ke halaman masuk, jadi \
                 pelanggan harus mengisi ulang datanya sebelum lanjut membayar pesanannya\n- Pesanan\n    - Dobel\n\
                 1. Satu\n2. Dua\n- [x] Gateway\n- [ ] Pembayaran é\n\n> Uang *nggak boleh* berkurang dua kali, ~~walau pelanggannya~~ sekalipun \
                 tombolnya ditekan berkali-kali oleh pelanggan yang nggak sabar menunggu.\n\n---\n\
                 ***Semua*** biasa.";
    let (n, pdf) = sheets(noted(short));
    std::fs::write(shots().join("notes.pdf"), pdf).unwrap();
    assert_eq!(n, 1);

    let long =
        format!("{}\n# Penutup\nselesai", "Kalimat yang cukup panjang untuk satu baris. \n\n".repeat(60));
    let (n, pdf) = sheets(noted(&long));
    std::fs::write(shots().join("notes-long.pdf"), pdf).unwrap();
    assert!(n > 1);

    // Halaman yang cuma berisi catatan juga ikut.
    let mut doc = Doc::default();
    doc.pages[0].notes = "cuma tulisan".into();
    let h = harness(doc.clone());
    assert!(h.state().status(&h.ctx, Command::ExportPdf).enabled);
    assert_eq!(sheets(doc).0, 1);
}

#[test]
fn screenshot_notes() {
    let text = "# Alur pembayaran\nPelanggan masuk lewat **API gateway**.\n\n## Yang perlu dicek\n- Sesi yang \
                sudah habis dilempar balik ke halaman masuk\n- Pesanan dobel\n\n- [x] Gateway\n- [ ] Pembayaran\n\n1. Satu\n2. Dua *miring* dan \
                ~~dicoret~~\n    - Anak\n\n> Uang nggak boleh berkurang dua kali walau tombolnya ditekan terus.\n\n---\n\
                Penutup";
    let mut h = open(noted(text));
    h.state_mut().editor.fit(false);
    h.run_steps(3);
    shot(&mut h, "notes.png");
    h.state_mut().editor.selection = vec![2];
    h.state_mut().queue.push(Command::DarkMode);
    h.run_steps(4);
    shot(&mut h, "notes-dark.png");
    let mut h = open(Doc::default());
    shot(&mut h, "notes-empty.png");
}
