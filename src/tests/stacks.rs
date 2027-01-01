//! Auto layout.
use super::*;
use crate::command::Command;
use crate::domain::layout::Flow;

fn rect(h: &H, id: Id) -> Rect {
    h.state().editor.get(id).unwrap().shape().unwrap().1
}

fn stack(h: &H, id: Id) -> Stack {
    h.state().editor.get(id).unwrap().stack.clone().unwrap()
}

/// Tiga kotak berantakan yang dibungkus jadi satu baris.
fn row(h: &mut H) -> (Id, [Id; 3]) {
    let a = shape(h, ShapeKind::Rounded, 0.0, 0.0, 100.0, 60.0);
    let b = shape(h, ShapeKind::Rounded, 140.0, 25.0, 80.0, 40.0);
    let c = shape(h, ShapeKind::Rounded, 260.0, -10.0, 120.0, 80.0);
    h.state_mut().editor.selection = vec![a, b, c];
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::A);
    h.run_steps(3);
    (h.state().editor.single().unwrap().id, [a, b, c])
}

fn assert_row(h: &H, host: Id, ids: &[Id]) {
    let (s, r) = (stack(h, host), rect(h, host));
    assert_eq!(s.items, ids);
    let mut x = r.min.x + s.pad;
    for id in ids {
        let i = rect(h, *id);
        assert!((i.min.x - x).abs() < 0.1, "{i:?} {x}");
        assert!((i.center().y - r.center().y).abs() < 0.1);
        x = i.max.x + s.gap;
    }
    assert!((r.max.x - (x - s.gap + s.pad)).abs() < 0.1);
}

#[test]
fn wrapping_lines_things_up_and_undoes_in_one_step() {
    let mut h = harness(Doc::default());
    let (host, ids) = row(&mut h);
    assert_eq!((stack(&h, host).down, stack(&h, host).gap), (false, 40.0));
    assert_row(&h, host, &ids);
    // Sudah rapi berarti diam: nggak ada langkah undo tambahan.
    let doc = h.state().editor.doc.clone();
    h.run_steps(5);
    assert_eq!(h.state().editor.doc, doc);
    h.state_mut().editor.step_history(true);
    assert_eq!(h.state().editor.elems().len(), 3);
    assert_eq!(rect(&h, ids[1]).min, pos2(140.0, 25.0));
}

#[test]
fn dragging_reorders_takes_out_and_puts_in() {
    let mut h = harness(Doc::default());
    let (host, [a, b, c]) = row(&mut h);
    h.state_mut().editor.selection.clear();
    h.step();
    // Dari kiri ke ujung kanan.
    let to = rect(&h, c).center() + vec2(45.0, 0.0);
    let from = rect(&h, a).center();
    drag(&mut h, from, to);
    assert_row(&h, host, &[b, c, a]);
    // Keluar: sisanya merapat.
    let from = rect(&h, c).center();
    drag(&mut h, from, pos2(200.0, 250.0));
    assert_row(&h, host, &[b, a]);
    assert!(!rect(&h, host).intersects(rect(&h, c)));
    // Masuk lagi di tengah.
    let to = pos2(rect(&h, a).min.x + 20.0, rect(&h, host).center().y);
    let from = rect(&h, c).center();
    drag(&mut h, from, to);
    assert_row(&h, host, &[b, c, a]);
    // Menyeret kotaknya membawa isinya.
    let before = (rect(&h, host).min, rect(&h, a).min);
    let grip = rect(&h, host).left_top() + vec2(8.0, 30.0);
    drag(&mut h, grip, grip + vec2(0.0, 100.0));
    let by = rect(&h, host).min - before.0;
    assert!((by - vec2(0.0, 100.0)).length() < 10.0);
    assert_eq!(rect(&h, a).min, before.1 + by);
    assert_row(&h, host, &[b, c, a]);
}

#[test]
fn command_drag_ignores_the_box() {
    let mut h = harness(Doc::default());
    let (host, ids) = row(&mut h);
    let d = shape(&mut h, ShapeKind::Rounded, 100.0, 300.0, 60.0, 40.0);
    let (a, b) = (at(&h, pos2(130.0, 320.0)), at(&h, rect(&h, host).center()));
    let m = Modifiers::COMMAND;
    h.hover_at(a);
    h.step();
    h.event(Event::PointerButton {
        pos: a,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: m,
    });
    h.event(Event::ModifiersChanged(m));
    h.step();
    for i in 1..=4 {
        h.hover_at(a.lerp(b, i as f32 / 4.0));
        h.step();
    }
    h.event(Event::PointerButton {
        pos: b,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: m,
    });
    h.run_steps(2);
    assert_row(&h, host, &ids);
    assert!(rect(&h, host).contains(rect(&h, d).center()));
}

#[test]
fn arrow_keys_swap_the_order() {
    let mut h = harness(Doc::default());
    let (host, [a, b, c]) = row(&mut h);
    h.state_mut().editor.selection = vec![a];
    h.key_press(Key::ArrowRight);
    h.run_steps(2);
    assert_row(&h, host, &[b, a, c]);
    h.key_press(Key::ArrowUp);
    h.run_steps(2);
    assert_row(&h, host, &[b, a, c]);
}

#[test]
fn boxes_nest_copy_and_delete_with_their_contents() {
    let mut h = harness(Doc::default());
    let (inner, ids) = row(&mut h);
    let d = shape(&mut h, ShapeKind::Rounded, 0.0, 300.0, 100.0, 60.0);
    h.state_mut().editor.selection = vec![inner, d];
    h.state_mut().queue.push(Command::AutoLayout);
    h.run_steps(3);
    let outer = h.state().editor.single().unwrap().id;
    assert!(stack(&h, outer).down);
    assert_eq!(stack(&h, outer).items, [inner, d]);
    // Isi yang paling dalam membesar, kedua kotaknya ikut.
    let before = rect(&h, outer);
    if let Some(Kind::Shape { rect, .. }) = h.state_mut().editor.get_mut(ids[2]).map(|e| &mut e.kind) {
        rect.max.x += 90.0;
    }
    h.run_steps(2);
    assert_eq!(rect(&h, outer).width(), before.width() + 90.0);
    assert_row(&h, inner, &ids);

    h.state_mut().editor.duplicate();
    h.run_steps(2);
    let copy = h.state().editor.single().unwrap().id;
    assert_eq!(h.state().editor.elems().len(), 12);
    let inside = h.state().editor.page_ref().with_contents(&[copy]);
    assert!(inside.len() == 6 && !inside.contains(&d));
    h.key_press(Key::Delete);
    h.run_steps(2);
    assert_eq!(h.state().editor.elems().len(), 6);

    // Salinan isi masuk ke kotak yang sama.
    h.state_mut().editor.selection = vec![ids[0]];
    h.state_mut().editor.duplicate();
    h.run_steps(2);
    let copy = h.state().editor.single().unwrap().id;
    assert_row(&h, inner, &[ids[0], copy, ids[1], ids[2]]);
}

#[test]
fn an_existing_box_adopts_what_is_on_it() {
    let mut h = harness(Doc::default());
    let a = shape(&mut h, ShapeKind::Server, 40.0, 60.0, 80.0, 60.0);
    let b = shape(&mut h, ShapeKind::Cylinder, 50.0, 180.0, 80.0, 60.0);
    // Dibuat belakangan, jadi awalnya menutupi isinya.
    let host = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 300.0, 300.0);
    h.state_mut().editor.get_mut(host).unwrap().text = "Backend".into();
    h.state_mut().editor.selection = vec![host];
    h.state_mut().queue.push(Command::AutoLayout);
    h.run_steps(3);
    assert_eq!(stack(&h, host).items, [a, b]);
    assert_eq!(h.state().editor.elems()[0].id, host);
    // Judulnya di atas isinya, dan label ikon muat di dalam.
    let label = h.state().editor.scene.get(host).unwrap().label;
    assert!(
        label.max.y <= rect(&h, a).min.y && rect(&h, host).contains_rect(label),
        "{label:?} {:?} {:?}",
        rect(&h, a),
        rect(&h, host)
    );
    h.state_mut().editor.get_mut(host).unwrap().text = "Satu\nDua\nTiga".into();
    h.run_steps(3);
    let label = h.state().editor.scene.get(host).unwrap().label;
    assert!(label.max.y <= rect(&h, a).min.y + 1.0, "{label:?} {:?}", rect(&h, a));
    h.state_mut().queue.push(Command::RemoveAutoLayout);
    h.run_steps(2);
    assert!(h.state().editor.get(host).unwrap().stack.is_none());
}

/// Panah yang balik arah lewat di dalam kotak, bukan menimpa garis tepinya.
#[test]
fn returning_arrow_stays_off_the_border() {
    let mut h = harness(Doc::default());
    let (host, [a, _, c]) = row(&mut h);
    let id = h.state_mut().editor.add_connector(bound(c, None, Head::None), bound(a, None, Head::Arrow));
    h.run_steps(2);
    let inside = rect(&h, host).shrink(4.0);
    assert!(path(&h, id).iter().all(|p| inside.contains(*p)), "{inside:?} {:?}", path(&h, id));
}

/// Ganti arah lewat panel: panah di antara isinya tetap lurus, dan bisa balik lagi.
#[test]
fn turning_the_box_turns_its_arrows() {
    let mut h = harness(Doc::default());
    let (_, [a, b, _]) = row(&mut h);
    let ends = (bound(a, Some(Side::Right), Head::None), bound(b, Some(Side::Left), Head::Arrow));
    let id = h.state_mut().editor.add_connector(ends.0, ends.1);
    h.run_steps(2);
    let sides = |h: &H| {
        let c = h.state().editor.get(id).unwrap().connector().unwrap().clone();
        (c.a.bind.unwrap().side.unwrap(), c.b.bind.unwrap().side.unwrap())
    };
    h.get_by_label("Stack down").click();
    h.run_steps(3);
    assert_eq!(sides(&h), (Side::Bottom, Side::Top));
    let x = path(&h, id)[0].x;
    assert!(path(&h, id).iter().all(|p| (p.x - x).abs() < 0.5), "{:?}", path(&h, id));
    h.get_by_label("Stack across").click();
    h.run_steps(3);
    assert_eq!(sides(&h), (Side::Right, Side::Left));
}

#[test]
fn stretch_and_manual_size() {
    let mut h = harness(Doc::default());
    let (host, ids) = row(&mut h);
    let s = h.state_mut().editor.get_mut(host).unwrap().stack.as_mut().unwrap();
    (s.down, s.align) = (true, StackAlign::Stretch);
    h.run_steps(2);
    assert!(ids.iter().all(|i| rect(&h, *i).width() == 120.0));
    let s = h.state_mut().editor.get_mut(host).unwrap();
    s.stack.as_mut().unwrap().fixed.0 = true;
    if let Kind::Shape { rect, .. } = &mut s.kind {
        rect.max.x = rect.min.x + 114.0;
    }
    h.run_steps(2);
    assert!(ids.iter().all(|i| rect(&h, *i).width() == 50.0));
}

#[test]
fn growing_drawing_and_tidying_respect_the_box() {
    let mut h = harness(Doc::default());
    let (host, [a, b, c]) = row(&mut h);
    h.state_mut().editor.selection = vec![a];
    h.state_mut().editor.quick_clone(a, Side::Right);
    h.run_steps(2);
    let new = h.state().editor.single().unwrap().id;
    assert_row(&h, host, &[a, new, b, c]);
    let out = shape(&mut h, ShapeKind::Rounded, 0.0, 300.0, 100.0, 60.0);
    h.state_mut().editor.add_connector(bound(b, None, Head::None), bound(out, None, Head::Arrow));
    h.run_steps(2);
    h.state_mut().editor.selection.clear();
    assert!(h.state_mut().editor.tidy(Flow::Down));
    h.run_steps(2);
    assert_row(&h, host, &[a, new, b, c]);
    assert!(rect(&h, out).min.y > rect(&h, host).max.y);
}

#[test]
fn damaged_files_do_not_hang() {
    let mut doc = demo();
    let s = |items| Stack {
        down: true,
        gap: 8.0,
        pad: 8.0,
        align: StackAlign::Center,
        fixed: (false, false),
        items,
    };
    doc.pages[0].elements[1].stack = Some(s(vec![3, 3, 999, 2]));
    doc.pages[0].elements[2].stack = Some(s(vec![2]));
    doc.pages[0].elements[8].stack = Some(s(vec![5]));
    let doc = Doc::from_json(&doc.to_json()).unwrap();
    let mut h = harness(doc);
    h.run_steps(3);
    assert!(h.state().editor.elems().iter().all(|e| e.stack.is_none()));
}

#[test]
fn screenshot_auto_layout() {
    let mut h = harness(Doc::default());
    let mut add = |k: ShapeKind, text: &str, x: f32, y: f32, fill: Rgb| {
        let id = shape(&mut h, k, x, y, k.default_size().x, k.default_size().y);
        let e = h.state_mut().editor.get_mut(id).unwrap();
        e.text = text.into();
        (e.style.sketch, e.style.font, e.style.fill, e.style.fill_style) =
            (0, Font::Sans, Some(fill), FillStyle::Solid);
        (e.style.font_size, e.style.width) = (16.0, 1.0);
        id
    };
    let web = add(ShapeKind::Rounded, "Web app", 0.0, 0.0, [210, 222, 255]);
    let ids = [
        add(ShapeKind::Rounded, "Auth", 300.0, 0.0, [200, 240, 208]),
        add(ShapeKind::Rounded, "Orders", 310.0, 130.0, [200, 240, 208]),
        add(ShapeKind::Rounded, "Payments", 290.0, 260.0, [200, 240, 208]),
    ];
    let db = add(ShapeKind::Cylinder, "Postgres", 640.0, 100.0, [255, 240, 173]);
    let ed = &mut h.state_mut().editor;
    ed.selection = ids.to_vec();
    assert!(ed.wrap_in_stack());
    let host = ed.single().unwrap().id;
    let e = ed.get_mut(host).unwrap();
    e.text = "Backend".into();
    e.stack.as_mut().unwrap().align = StackAlign::Stretch;
    e.stack.as_mut().unwrap().gap = 16.0;
    for (a, b) in [(web, host), (host, db)] {
        let c = ed.add_connector(bound(a, None, Head::None), bound(b, None, Head::Arrow));
        (ed.get_mut(c).unwrap().style.sketch, ed.get_mut(c).unwrap().style.width) = (0, 1.0);
    }
    ed.selection = vec![host];
    h.run_steps(3);
    h.state_mut().editor.fit(false);
    h.run_steps(3);
    shot(&mut h, "stack.png");
    // Setengah jalan menyeret isinya ke bawah.
    let a = at(&h, rect(&h, ids[0]).center());
    let b = at(&h, rect(&h, ids[2]).center()) + vec2(25.0, 0.0);
    h.hover_at(a);
    h.step();
    h.drag_at(a);
    h.step();
    for i in 1..=5 {
        h.hover_at(a.lerp(b, i as f32 / 5.0));
        h.step();
    }
    shot(&mut h, "stack-drag.png");
    h.drop_at(b);
    h.run_steps(2);
    assert_eq!(stack(&h, host).items, [ids[1], ids[2], ids[0]]);
}
