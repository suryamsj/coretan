//! Mode presentasi.
use super::*;
use crate::command::Command;

#[test]
fn present_walks_filled_pages_and_returns() {
    let mut doc = demo();
    let elements = doc.pages[0].elements[..3].to_vec();
    doc.pages.push(Page { name: "Kosong".into(), elements: vec![] });
    doc.pages.push(Page { name: "Akhir".into(), elements });
    let before = doc.clone();
    let mut h = harness(doc);
    h.state_mut().queue.push(Command::Present);
    h.run_steps(3);
    assert!(h.query_by_label("Dark mode").is_none());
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
    assert!(h.query_by_label("Dark mode").is_some());
}

#[test]
fn present_needs_something_to_show() {
    let mut h = harness(Doc::default());
    h.state_mut().queue.push(Command::Present);
    h.run_steps(3);
    assert!(h.state().show.is_none());
}
