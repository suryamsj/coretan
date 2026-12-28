//! Gestur di kanvas, lewat input tiruan.
use super::*;
use crate::domain::geometry;

#[test]
fn draw_undo_redo() {
    let mut h = harness(Doc::default());
    h.key_press(Key::R);
    h.step();
    assert!(h.state().editor.tool == Tool::Shape(ShapeKind::Rounded));
    drag(&mut h, pos2(0.0, 0.0), pos2(200.0, 100.0));
    let (_, r) = h.state().editor.elems()[0].shape().unwrap();
    assert_eq!((r.min, r.max), (pos2(0.0, 0.0), pos2(200.0, 100.0)));
    assert!(h.state().editor.tool == Tool::Select && h.state().editor.is_dirty());
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert!(h.state().editor.elems().is_empty() && !h.state().editor.is_dirty());
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    h.run_steps(2);
    assert_eq!(h.state().editor.elems().len(), 1);
}

#[test]
fn arrow_binds_and_follows_moved_shape() {
    let mut h = harness(Doc::default());
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 100.0, 60.0);
    let b = shape(&mut h, ShapeKind::Rect, 300.0, 0.0, 100.0, 60.0);
    h.key_press(Key::A);
    h.step();
    drag(&mut h, pos2(50.0, 30.0), pos2(350.0, 30.0));
    let id = h.state().editor.elems()[2].id;
    let c = con(&h, id);
    assert_eq!((c.a.bind.unwrap().id, c.b.bind.unwrap().id), (a, b));
    let before = *path(&h, id).last().unwrap();
    h.key_press(Key::Escape);
    h.step();
    // Shape kosong: tarik dari dalamnya.
    drag(&mut h, pos2(330.0, 20.0), pos2(330.0, 220.0));
    let moved = h.state().editor.get(b).unwrap().shape().unwrap().1;
    assert_eq!(moved.min.y, 200.0);
    let after = *path(&h, id).last().unwrap();
    assert!(after.distance(before) > 50.0);
    assert!(geometry::dist_polyline(after, &ShapeKind::Rect.outline(moved), true) < 4.0);
}

#[test]
fn arrow_snaps_to_side_anchor() {
    let mut h = harness(Doc::default());
    shape(&mut h, ShapeKind::Ellipse, 0.0, 0.0, 100.0, 60.0);
    shape(&mut h, ShapeKind::Diamond, 300.0, 0.0, 100.0, 60.0);
    h.state_mut().editor.tool = Tool::Arrow;
    drag(&mut h, pos2(100.0, 30.0), pos2(350.0, 0.0));
    let c = con(&h, h.state().editor.elems()[2].id);
    assert_eq!(c.a.bind.unwrap().side, Some(Side::Right));
    assert_eq!(c.b.bind.unwrap().side, Some(Side::Top));
}

#[test]
fn deleting_shape_leaves_connector_in_place() {
    let mut h = harness(Doc::default());
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 100.0, 60.0);
    h.state_mut().editor.quick_clone(a, Side::Right);
    h.run_steps(2);
    let id = h.state().editor.elems()[2].id;
    let end = path(&h, id)[0];
    h.state_mut().editor.selection = vec![a];
    h.key_press(Key::Delete);
    h.run_steps(2);
    let c = con(&h, id);
    assert!(c.a.bind.is_none() && c.b.bind.is_some());
    assert!(path(&h, id)[0].distance(end) < 0.5);
}

#[test]
fn quick_arrow_click_clones_and_connects() {
    let mut h = harness(Doc::default());
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 100.0, 60.0);
    h.state_mut().editor.selection = vec![a];
    h.step();
    click(&mut h, pos2(122.0, 30.0));
    h.step();
    assert_eq!(h.state().editor.elems().len(), 3);
    let new = h.state().editor.get(h.state().editor.selection[0]).unwrap().shape().unwrap().1;
    assert_eq!(new.min, pos2(180.0, 0.0));
}

#[test]
fn double_click_edits_label() {
    let mut h = harness(Doc::default());
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 160.0, 80.0);
    click(&mut h, pos2(80.0, 40.0));
    click(&mut h, pos2(80.0, 40.0));
    h.run_steps(2);
    assert!(h.state().editor.editing.is_some());
    // Huruf shortcut nggak boleh ganti tool saat ngetik.
    h.event(Event::Text("Router".into()));
    h.key_press(Key::R);
    h.run_steps(2);
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert_eq!(h.state().editor.get(a).unwrap().text, "Router");
    assert!(h.state().editor.tool == Tool::Select);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert_eq!(h.state().editor.get(a).unwrap().text, "");
}

#[test]
fn empty_text_element_disappears() {
    let mut h = harness(Doc::default());
    click(&mut h, pos2(0.0, 0.0));
    click(&mut h, pos2(0.0, 0.0));
    h.step();
    assert!(h.state().editor.editing.is_some());
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(h.state().editor.elems().is_empty() && !h.state().editor.can_undo());
}

#[test]
fn resize_and_marquee_and_group() {
    let mut h = harness(Doc::default());
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 100.0, 60.0);
    let b = shape(&mut h, ShapeKind::Rect, 200.0, 0.0, 100.0, 60.0);
    h.state_mut().editor.selection = vec![a];
    h.step();
    drag(&mut h, pos2(104.0, 64.0), pos2(150.0, 120.0));
    assert_eq!(h.state().editor.get(a).unwrap().shape().unwrap().1.max, pos2(150.0, 120.0));
    drag(&mut h, pos2(-60.0, -60.0), pos2(340.0, 160.0));
    assert_eq!(h.state().editor.selection, vec![a, b]);
    h.key_press_modifiers(Modifiers::COMMAND, Key::G);
    h.step();
    h.key_press(Key::Escape);
    h.step();
    click(&mut h, pos2(250.0, 1.0));
    assert_eq!(h.state().editor.selection.len(), 2);
}

#[test]
fn rotate_by_handle_then_resize_keeps_far_corner() {
    let mut h = harness(Doc::default());
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 200.0, 100.0);
    h.state_mut().editor.selection = vec![a];
    h.step();
    // Dari sudut kanan atas ke titik yang diputar 90 derajat terhadap pusat (100,50).
    let from = pos2(220.0, -20.0);
    drag(&mut h, from, pos2(100.0 + 70.0, 50.0 + 120.0));
    let e = h.state().editor.get(a).unwrap().clone();
    assert!((e.angle - std::f32::consts::FRAC_PI_2).abs() < 0.001, "{}", e.angle);
    let g = e.geo().unwrap();
    assert!(g.aabb().size().x < 101.0 && g.aabb().size().y > 199.0);

    // Tarik pegangan bawah-kanan (lokal); sudut kiri atas lokal harus diam.
    let fixed = g.place(g.rect.left_top());
    let grab = g.place(g.rect.max + vec2(5.0, 5.0));
    drag(&mut h, grab, grab + vec2(-40.0, 60.0));
    let g2 = h.state().editor.get(a).unwrap().geo().unwrap();
    assert!(g2.place(g2.rect.left_top()).distance(fixed) < 0.5);
    assert!(g2.rect.width() > g.rect.width() + 50.0);

    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert_eq!(h.state().editor.get(a).unwrap().angle, 0.0);
}

#[test]
fn rotated_text_does_not_drift() {
    let mut h = harness(demo());
    let id = h.state().editor.elems().iter().find(|e| e.is_text()).unwrap().id;
    h.state_mut().editor.selection = vec![id];
    h.state_mut().editor.rotate_selection(0.7);
    h.run_steps(2);
    let before = h.state().editor.doc.clone();
    h.run_steps(20);
    assert_eq!(h.state().editor.doc, before);
}

#[test]
fn align_and_distribute() {
    let mut h = harness(Doc::default());
    let ids: Vec<Id> = [(0.0, 0.0), (130.0, 40.0), (400.0, 90.0)]
        .iter()
        .map(|p| shape(&mut h, ShapeKind::Rect, p.0, p.1, 100.0, 50.0))
        .collect();
    h.state_mut().editor.selection = ids.clone();
    h.state_mut().editor.align(true, -1);
    h.state_mut().editor.distribute(false);
    let min: Vec<Pos2> =
        ids.iter().map(|i| h.state().editor.get(*i).unwrap().shape().unwrap().1.min).collect();
    assert_eq!(min, vec![pos2(0.0, 0.0), pos2(200.0, 0.0), pos2(400.0, 0.0)]);
}

#[test]
fn pages_and_undo_across_pages() {
    let mut h = harness(Doc::default());
    h.get_by_label("Add page").click();
    h.run_steps(2);
    assert_eq!((h.state().editor.doc.pages.len(), h.state().editor.page), (2, 1));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert_eq!((h.state().editor.doc.pages.len(), h.state().editor.page), (1, 0));
}
