//! Mode presentasi.
use super::*;
use crate::command::Command;

#[test]
fn present_walks_filled_pages_and_returns() {
    let mut doc = demo();
    let elements = doc.pages[0].elements[..3].to_vec();
    doc.pages.push(Page { name: "Kosong".into(), ..Page::default() });
    doc.pages.push(Page { name: "Akhir".into(), elements, ..Page::default() });
    let before = doc.clone();
    let mut h = harness(doc);
    h.state_mut().queue.push(Command::Present);
    h.run_steps(3);
    assert!(h.query_by_label("Settings...").is_none());
    shot(&mut h, "present.png");
    // Perintah edit mati selama presentasi.
    h.state_mut().queue.push(Command::SelectAll);
    h.key_press(Key::Delete);
    h.run_steps(2);
    for k in [Key::ArrowRight, Key::ArrowRight, Key::ArrowLeft, Key::End] {
        h.key_press(k);
        h.run_steps(2);
    }
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(h.state().show.is_none());
    assert_eq!(h.state().editor.page, 2);
    assert_eq!(h.state().editor.doc.pages.len(), before.pages.len());
    assert_eq!(h.state().editor.doc.pages[0].elements.len(), before.pages[0].elements.len());
    assert!(h.query_by_label("Settings...").is_some());
}

#[test]
fn present_needs_something_to_show() {
    let mut h = harness(Doc::default());
    h.state_mut().queue.push(Command::Present);
    h.run_steps(3);
    assert!(h.state().show.is_none());
}

fn order(text: &str) -> Vec<Vec<String>> {
    let elems = crate::formats::text::read(text).unwrap().unwrap().elements(&Style::default());
    names(&elems, reveal(&elems))
}

fn names(elems: &[Element], steps: Vec<Vec<Id>>) -> Vec<Vec<String>> {
    assert_eq!(steps.iter().map(Vec::len).sum::<usize>(), elems.len());
    let name = |id: &Id| elems.iter().find(|e| e.id == *id).unwrap().text.clone();
    steps.iter().map(|s| s.iter().map(name).filter(|t| !t.is_empty()).collect()).collect()
}

#[test]
fn contents_appear_in_reading_order() {
    // Balik ke awal nggak bikin urutannya macet, dan label konektor muncul bareng tujuannya.
    let v = order("flowchart TD\nA --> B{x}\nB -->|ya| C\nB -->|no| A\nC --> D");
    assert_eq!(v, [vec!["A"], vec!["x", "no"], vec!["C", "ya"], vec!["D"]]);
    let v = order("flowchart TD\nsubgraph s [Kotak]\nA --> B\nend\nB --> C");
    assert_eq!(v, [vec!["Kotak"], vec!["A"], vec!["B"], vec!["C"]]);
    let v = order("sequenceDiagram\nA->>B: satu\nloop ulang\nB->>A: dua\nend\nA->>B: tiga");
    assert_eq!(v, [vec!["A", "B"], vec!["satu"], vec!["loop [ulang]"], vec!["dua"], vec!["tiga"]]);
}

#[test]
fn chosen_steps_win() {
    let text = "flowchart TD\nA --> B\nB --> C\nC --> D";
    let mut elems = crate::formats::text::read(text).unwrap().unwrap().elements(&Style::default());
    let mut set = |t: &str, n| elems.iter_mut().find(|e| e.text == t).unwrap().step = Some(n);
    set("D", 1);
    set("A", 1);
    set("B", 99);
    let v = names(&elems, reveal(&elems));
    assert_eq!(v, [vec!["A", "D"], vec!["C"], vec!["B"]]);
    assert!(reveal(&[]).is_empty());
}

#[test]
fn stepping_through_a_page_with_the_laser() {
    let mut doc = Doc::default();
    let text = "flowchart LR\nA[Ide] --> B[Rancang]\nB --> C[Bikin]\nC --> D[Rilis]";
    doc.pages[0].elements = crate::formats::text::read(text).unwrap().unwrap().elements(&Style::default());
    let mut second = doc.pages[0].clone();
    second.name = "Page 2".into();
    doc.pages.push(second);
    let mut h = harness(doc);
    h.state_mut().queue.push(Command::PresentSteps);
    h.run_steps(3);
    let at = |h: &H| h.state().show.as_ref().unwrap().progress();
    assert_eq!(at(&h), (0, 1, 4));
    h.key_press(Key::ArrowRight);
    h.run_steps(2);
    h.key_press(Key::Space);
    h.run_steps(2);
    assert_eq!(at(&h), (0, 3, 4));
    h.key_press(Key::ArrowLeft);
    h.run_steps(2);
    assert_eq!(at(&h), (0, 2, 4));
    h.key_press(Key::L);
    for i in 0..8 {
        h.hover_at(pos2(500.0 + i as f32 * 14.0, 300.0 + (i as f32 * 0.6).sin() * 30.0));
        h.step();
    }
    shot(&mut h, "present-steps.png");
    for _ in 0..3 {
        h.key_press(Key::ArrowRight);
        h.run_steps(2);
    }
    // Halaman berikutnya mulai dari awal; mundur menampilkan halaman sebelumnya lengkap.
    assert_eq!(at(&h), (1, 1, 4));
    h.key_press(Key::ArrowLeft);
    h.run_steps(2);
    assert_eq!(at(&h), (0, 4, 4));
    h.key_press(Key::S);
    h.run_steps(2);
    h.key_press(Key::ArrowRight);
    h.run_steps(2);
    assert_eq!(at(&h), (1, 4, 4));
}
