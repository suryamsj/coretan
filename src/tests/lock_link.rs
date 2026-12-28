//! Kunci objek dan tautan.
use super::*;
use crate::command::Command;

fn locked_background() -> Harness<'static, App> {
    let mut doc = Doc::default();
    let shape = |id, r, fill| {
        let kind = Kind::Shape { shape: ShapeKind::Rect, rect: r, wrap: false };
        Element::new(id, Style { fill, ..Style::default() }, "", kind)
    };
    let r = Rect::from_min_size;
    let mut back = shape(1, r(pos2(0.0, 0.0), vec2(500.0, 300.0)), Some([232, 236, 240]));
    back.locked = true;
    doc.pages[0].elements = vec![back, shape(2, r(pos2(100.0, 100.0), vec2(120.0, 60.0)), Some(INK))];
    harness(doc)
}

#[test]
fn locked_things_stay_put() {
    let mut h = locked_background();
    let before = h.state().editor.elems().to_vec();
    let (a, b) = (pos2(20.0, 20.0), pos2(300.0, 220.0));
    // Menarik dari atas latar memilih isinya, bukan menggeser latarnya.
    drag(&mut h, a, b);
    assert_eq!(h.state().editor.selection, [2]);
    assert_eq!(h.state().editor.elems(), before);
    h.state_mut().queue.push(Command::SelectAll);
    h.run();
    assert_eq!(h.state().editor.selection, [2]);

    // Diklik tetap kepilih, tapi nggak bisa digeser, dihapus, atau diputar.
    click(&mut h, a);
    assert_eq!(h.state().editor.selection, [1]);
    assert!(h.state().editor.frame().is_none());
    h.key_press(egui::Key::ArrowRight);
    h.key_press(egui::Key::Delete);
    h.run();
    shot(&mut h, "locked.png");
    h.state_mut().editor.rotate_selection(1.0);
    assert_eq!(h.state().editor.elems(), before);

    h.state_mut().queue.push(Command::Locked);
    h.run();
    h.key_press(egui::Key::Delete);
    h.run();
    assert_eq!(h.state().editor.elems().len(), 1);
}

#[test]
fn lock_leaves_the_rest_of_the_selection_movable() {
    let mut h = locked_background();
    h.state_mut().editor.selection = vec![1, 2];
    h.key_press(egui::Key::ArrowRight);
    h.run();
    let at = |h: &Harness<'static, App>, i: usize| h.state().editor.elems()[i].shape().unwrap().1.min;
    assert_eq!(at(&h, 0), pos2(0.0, 0.0));
    assert!(at(&h, 1).x > 100.0);
    h.state_mut().queue.push(Command::Duplicate);
    h.run();
    assert!(h.state().editor.selected().all(|e| !e.locked));
    h.state_mut().queue.push(Command::UnlockAll);
    h.run();
    assert!(h.state().editor.elems().iter().all(|e| !e.locked));
}

fn badge(h: &Harness<'static, App>, id: Id) -> Pos2 {
    let ed = &h.state().editor;
    ed.view().rect(ed.box_of(ed.get(id).unwrap())).right_bottom() + vec2(17.0, 15.0)
}

#[test]
fn links_open_pages_and_websites() {
    let mut h = locked_background();
    h.state_mut()
        .editor
        .doc
        .pages
        .push(Page { name: "Detail".into(), elements: demo().pages.remove(0).elements });
    h.state_mut().editor.doc.pages.push(Page { name: "Lain".into(), elements: vec![] });
    let doc = h.state().editor.doc.clone();
    h.state_mut().editor.load(doc, true);
    h.run();
    h.state_mut().editor.selection = vec![2];
    h.state_mut().editor.set_link(Some(Goto::Web("example.com/a".into())));
    h.run();
    shot(&mut h, "link.png");
    let at = badge(&h, 2);
    h.hover_at(at);
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Default::default(),
    });
    h.step();
    let opened = h.output().platform_output.commands.iter().find_map(|c| match c {
        egui::OutputCommand::OpenUrl(u) => Some(u.url.clone()),
        _ => None,
    });
    assert_eq!(opened.as_deref(), Some("https://example.com/a"));
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    });
    h.run();

    h.state_mut().editor.selection = vec![2];
    h.state_mut().editor.set_link(Some(Goto::Page(2)));
    // Halaman di depannya dihapus: tujuannya tetap halaman yang sama.
    h.state_mut().editor.remove_page(1);
    h.state_mut().editor.go_to_page(0);
    h.run();
    assert_eq!(h.state().editor.elems()[1].link, Some(Goto::Page(1)));
    let at = h.state().editor.view().to_world(badge(&h, 2));
    click(&mut h, at);
    assert_eq!(h.state().editor.page, 1);
    h.state_mut().editor.remove_page(1);
    assert_eq!(h.state().editor.elems()[1].link, None);
}

#[test]
fn links_work_while_presenting() {
    let mut h = locked_background();
    let second = demo().pages.remove(0);
    h.state_mut().editor.doc.pages.push(Page { name: "Detail".into(), ..second.clone() });
    h.state_mut().editor.doc.pages.push(Page { name: "Tujuan".into(), ..second });
    h.state_mut().editor.elems_mut()[0].link = Some(Goto::Page(2));
    h.run();
    let ctx = h.ctx.clone();
    h.state_mut().start_show(&ctx, false);
    h.step();
    let middle = h.state().editor.view().to_world(h.ctx.content_rect().center());
    click(&mut h, middle);
    assert_eq!(h.state().show.as_ref().unwrap().progress().0, 2);
}

#[test]
fn only_safe_addresses_open() {
    for (typed, out) in [
        ("example.com", Some("https://example.com")),
        (" https://a.b/c?d=e#f ", Some("https://a.b/c?d=e#f")),
        ("mailto:a@b.co", Some("mailto:a@b.co")),
        ("localhost:3000/x", Some("https://localhost:3000/x")),
        ("javascript:alert(1)", None),
        ("file:///etc/passwd", None),
        ("vscode://open", None),
        ("halo", None),
        ("https://", None),
        ("a b.com", None),
        ("", None),
    ] {
        assert_eq!(web_address(typed).as_deref(), out, "{typed}");
    }
    let mut doc = Doc::default();
    let kind = Kind::Shape {
        shape: ShapeKind::Rect,
        rect: Rect::from_min_size(Pos2::ZERO, vec2(90.0, 60.0)),
        wrap: false,
    };
    let link = |id, url: &str| Element {
        link: Some(Goto::Web(url.into())),
        ..Element::new(id, Style::default(), "", kind.clone())
    };
    doc.pages[0].elements = vec![link(1, "javascript:alert(1)"), link(2, "a.com/?x=1&y=2")];
    let h = harness(doc);
    let svg = h.state().render_svg(false, true).unwrap();
    assert!(svg.contains("<a href=\"https://a.com/?x=1&amp;y=2\"") && !svg.contains("javascript"));
    assert!(!h.state().write_drawio(&h.ctx).text.contains("javascript"));
    assert!(!h.state().write_excalidraw(&h.ctx).text.contains("javascript"));
    assert!(h.state().render_png(false, true).is_ok());
}
