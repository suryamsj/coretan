//! Bahasa antarmuka.
use super::*;
use crate::app::{Dialog, Tab};
use crate::command::{Command, MENUS};
use crate::domain::brand::BrandGroup;
use crate::domain::sim::Role;
use crate::lang::{self, Lang, MISSING, tr};
use crate::templates;
use std::path::Path;

/// Isi tanda kutip yang dimulai di awal `s`.
fn literal(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = s.trim_start().strip_prefix('"')?.chars();
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => out.push(chars.next()?),
            c => out.push(c),
        }
    }
}

fn called_with_text(dir: &Path, out: &mut Vec<String>) {
    for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
        if f.is_dir() {
            if !f.ends_with("tests") {
                called_with_text(&f, out);
            }
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap();
        for call in ["tr(", "trf("] {
            // `attr(` dan sejenisnya bukan panggilan `tr`.
            let whole = |at: &usize| !text[..*at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
            let calls = text.match_indices(call).map(|(at, _)| at).filter(whole);
            out.extend(calls.filter_map(|at| literal(&text[at + call.len()..])));
        }
    }
}

#[test]
fn every_text_has_a_translation() {
    let table = lang::table();
    let mut wanted: Vec<String> = vec![];
    called_with_text(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut wanted);
    assert!(wanted.len() > 60);
    let labels = Command::all()
        .map(Command::label)
        .chain(MENUS.iter().map(|m| m.0))
        .chain(ShapeKind::ALL.iter().map(|k| k.label()))
        .chain(Category::ALL.iter().map(|c| c.label()))
        .chain(Head::ALL.iter().map(|h| h.label()))
        .chain(BrandGroup::ALL.iter().map(|g| g.label()))
        .chain(Role::ALL.iter().map(|r| r.label()))
        .chain(Skin::ALL.iter().map(|s| s.label()))
        .chain(templates::ALL.iter().flat_map(|t| [t.name, t.topic.label()]));
    wanted.extend(labels.map(str::to_owned));
    let missing: Vec<&String> = wanted.iter().filter(|w| !table.iter().any(|t| t.0 == **w)).collect();
    assert!(missing.is_empty(), "belum diterjemahkan: {missing:#?}");

    for (i, (en, id)) in table.iter().enumerate() {
        assert_eq!(en.matches("{}").count(), id.matches("{}").count(), "{en}");
        assert!(table[..i].iter().all(|t| t.0 != *en), "dobel: {en}");
    }
}

/// Buka semua panel dan dialog dalam bahasa Indonesia, lalu lihat apa yang masih lolos.
#[test]
fn whole_app_speaks_indonesian() {
    let mut h = harness(Doc::default());
    h.state_mut().queue.push(Command::Indonesian);
    h.run_steps(3);
    assert_eq!(h.state().editor.doc.pages[0].name, "Halaman 1");
    assert!(!h.state().editor.has_unsaved_changes());
    assert!(h.query_by_label("Tambah halaman").is_some());
    shot(&mut h, "id-empty.png");

    h.state_mut().editor.doc = demo();
    h.run_steps(2);
    h.state_mut().editor.select_all();
    h.run_steps(2);
    shot(&mut h, "id.png");
    let ids: Vec<Id> = h.state().editor.elems().iter().map(|e| e.id).collect();
    for id in ids {
        h.state_mut().editor.selection = vec![id];
        h.run_steps(2);
    }
    for c in [Command::Templates, Command::FromText, Command::Shortcuts, Command::Settings, Command::Find] {
        h.state_mut().dialog = None;
        h.state_mut().queue.push(c);
        h.run_steps(3);
        shot(&mut h, &format!("id-{c:?}.png"));
    }
    for tab in Tab::ALL {
        h.state_mut().dialog = Some(Dialog::Settings(tab));
        h.run_steps(2);
    }
    MISSING.with_borrow(|m| assert!(m.is_empty(), "belum diterjemahkan: {m:#?}"));

    // Nomor halaman nyambung walau bahasanya diganti di tengah jalan.
    h.state_mut().editor.doc.pages[0].name = "Page 1".into();
    h.state_mut().editor.add_page();
    assert_eq!(h.state().editor.doc.pages[1].name, "Halaman 2");

    // Pilihannya ikut tersimpan, dan bisa balik.
    assert_eq!(h.state().prefs.lang, Lang::Indonesian);
    h.state_mut().set_lang(Lang::English);
    assert_eq!(tr("Save"), "Save");
}

#[test]
fn templates_draw_in_indonesian() {
    lang::set(Lang::Indonesian);
    for (i, t) in templates::ALL.iter().enumerate() {
        let mut doc = Doc::default();
        doc.pages[0].elements = (t.build)(&Style::default());
        let h = harness(doc);
        std::fs::write(
            shots().join(format!("template-id-{i}.png")),
            h.state().render_png(false, true).unwrap(),
        )
        .unwrap();
    }
    lang::set(Lang::English);
}

#[test]
fn palette_finds_shapes_in_both_languages() {
    let mut h = harness(Doc::default());
    h.state_mut().prefs.left = true;
    for word in ["segitiga", "triangle"] {
        h.state_mut().panels.search = word.into();
        h.run_steps(2);
        assert!(h.query_by_label("Triangle").is_some(), "{word}");
    }
}
