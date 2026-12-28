//! Swimlane: lajur yang bisa ditambah, dipindah, dan diputar, beserta isinya.
use super::*;
use crate::command::Command;

/// Swimlane 720x360 dengan tiga lajur, satu kotak di tiap lajur, tersambung berurutan.
fn pool(h: &mut H) -> (Id, [Id; 3], [Id; 2]) {
    let p = shape(h, ShapeKind::Pool, 0.0, 0.0, 720.0, 360.0);
    let boxes = [0, 1, 2]
        .map(|i| shape(h, ShapeKind::Rect, 100.0 + i as f32 * 200.0, 30.0 + i as f32 * 120.0, 120.0, 60.0));
    let ed = &mut h.state_mut().editor;
    let links = [0, 1]
        .map(|i| ed.add_connector(bound(boxes[i], None, Head::None), bound(boxes[i + 1], None, Head::Arrow)));
    ed.selection.clear();
    h.run_steps(2);
    (p, boxes, links)
}

fn rect(h: &H, id: Id) -> Rect {
    h.state().editor.get(id).unwrap().shape().unwrap().1
}

fn sizes(h: &H, id: Id) -> Vec<f32> {
    h.state().editor.get(id).unwrap().lanes.as_ref().unwrap().list.iter().map(|l| l.size).collect()
}

fn lane_of(h: &H, pool: Id, id: Id) -> usize {
    h.state().editor.page_ref().pool_contents(pool).iter().find(|c| c.0 == id).unwrap().1
}

#[test]
fn contents_follow_the_pool() {
    let mut h = harness(Doc::default());
    let (p, boxes, links) = pool(&mut h);
    assert_eq!(sizes(&h, p), [120.0; 3]);
    let before = boxes.map(|b| rect(&h, b));
    // Dipegang di nama lajurnya.
    drag(&mut h, pos2(12.0, 20.0), pos2(112.0, 120.0));
    let by = rect(&h, p).min.to_vec2();
    assert!(by.length() > 100.0);
    for (b, r) in boxes.iter().zip(before) {
        assert_eq!(rect(&h, *b), r.translate(by));
    }
    h.state_mut().editor.selection = vec![p];
    h.key_press(Key::ArrowRight);
    h.run_steps(2);
    assert_eq!(rect(&h, boxes[0]).min.x, before[0].min.x + by.x + 10.0);
    // Digandakan dan dihapus juga beserta isinya.
    h.state_mut().editor.duplicate();
    h.run_steps(2);
    assert_eq!(h.state().editor.elems().len(), 12);
    assert_eq!(h.state().editor.selection.len(), 1);
    h.state_mut().editor.delete_selection();
    h.run_steps(2);
    let left: Vec<Id> = h.state().editor.elems().iter().map(|e| e.id).collect();
    assert!(left.len() == 6 && left.contains(&p) && left.contains(&links[1]));
}

#[test]
fn moving_a_lane_carries_its_contents() {
    let mut h = harness(Doc::default());
    let (p, boxes, _) = pool(&mut h);
    let y = |h: &H, i: usize| rect(h, boxes[i]).min.y;
    h.state_mut().editor.page_mut().size_lane(p, 0, 200.0);
    h.run_steps(2);
    assert_eq!((y(&h, 0), y(&h, 1), y(&h, 2)), (30.0, 230.0, 350.0));
    h.state_mut().editor.page_mut().move_lane(p, 0, 2);
    h.run_steps(2);
    assert_eq!(sizes(&h, p), [120.0, 120.0, 200.0]);
    assert_eq!((y(&h, 0), y(&h, 1), y(&h, 2)), (270.0, 30.0, 150.0));
    assert_eq!(lane_of(&h, p, boxes[0]), 2);
    // Lajur baru di ujung; yang dihapus digabung ke sebelahnya tanpa menggeser isinya.
    h.state_mut().editor.page_mut().add_lane(p, "Baru");
    h.run_steps(2);
    assert_eq!(rect(&h, p).height(), 640.0);
    h.state_mut().editor.page_mut().remove_lane(p, 1);
    h.run_steps(2);
    assert_eq!(sizes(&h, p), [240.0, 200.0, 200.0]);
    assert_eq!((y(&h, 0), y(&h, 1), y(&h, 2)), (270.0, 30.0, 150.0));
}

#[test]
fn borders_drag_and_edges_keep_other_lanes_still() {
    let mut h = harness(Doc::default());
    let (p, boxes, _) = pool(&mut h);
    h.state_mut().editor.selection = vec![p];
    h.run_steps(2);
    drag(&mut h, pos2(500.0, 120.0), pos2(500.0, 160.0));
    assert_eq!(sizes(&h, p), [160.0, 120.0, 120.0]);
    assert_eq!(rect(&h, boxes[1]).min.y, 190.0);
    // Tepi atas ditarik: cuma lajur pertama yang membesar.
    let top = rect(&h, p).center_top() - vec2(0.0, 5.0 / h.state().editor.view().zoom);
    drag(&mut h, top, top - vec2(0.0, 40.0));
    assert_eq!(sizes(&h, p)[1..], [120.0, 120.0]);
    assert!(sizes(&h, p)[0] > 190.0);
    assert_eq!(rect(&h, boxes[1]).min.y, 190.0);
    h.state_mut().editor.commit();
    h.state_mut().editor.step_history(true);
    h.state_mut().editor.step_history(true);
    h.run_steps(2);
    assert_eq!(sizes(&h, p), [120.0; 3]);
}

#[test]
fn turning_keeps_everything_in_its_lane() {
    let mut h = harness(Doc::default());
    let (p, boxes, _) = pool(&mut h);
    h.state_mut().editor.page_mut().turn_lanes(p);
    h.run_steps(2);
    for (i, b) in boxes.iter().enumerate() {
        assert_eq!(lane_of(&h, p, *b), i);
        assert!(h.state().editor.get(p).unwrap().lane_rect(i).unwrap().contains_rect(rect(&h, *b)));
    }
    let y = boxes.map(|b| rect(&h, b).min.y);
    assert!(y[0] < y[1] && y[1] < y[2]);
    assert!(rect(&h, boxes[1]).min.y >= rect(&h, boxes[0]).max.y);
    shot(&mut h, "lanes-turned.png");
}

#[test]
fn inside_is_see_through_but_a_click_still_selects() {
    let mut h = harness(Doc::default());
    let (p, boxes, _) = pool(&mut h);
    // Seret dari dalam yang kosong: memilih isinya, bukan menggeser kotaknya.
    drag(&mut h, pos2(60.0, 10.0), pos2(260.0, 110.0));
    assert_eq!(h.state().editor.selection, [boxes[0]]);
    assert_eq!(rect(&h, p).min, Pos2::ZERO);
    click(&mut h, pos2(440.0, 60.0));
    h.run_steps(30);
    assert_eq!(h.state().editor.selection, [p]);
    // Klik ganda di namanya.
    click(&mut h, pos2(12.0, 180.0));
    click(&mut h, pos2(12.0, 180.0));
    h.run_steps(2);
    h.event(Event::Text("Gudang".into()));
    h.run_steps(2);
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert_eq!(h.state().editor.get(p).unwrap().lanes.as_ref().unwrap().list[1].name, "Gudang");
    assert_eq!(h.state().editor.find_text("gudang"), [(0, p)]);
}

#[test]
fn tidy_up_stays_in_the_lanes() {
    let mut h = harness(Doc::default());
    let (p, boxes, _) = pool(&mut h);
    h.state_mut().editor.shift(&boxes[1..2], vec2(-190.0, 10.0));
    h.state_mut().queue.push(Command::TidyAcross);
    h.run_steps(3);
    for (i, b) in boxes.iter().enumerate() {
        assert_eq!(lane_of(&h, p, *b), i);
        assert_eq!(rect(&h, *b).center().y, 60.0 + 120.0 * i as f32);
    }
    let x = boxes.map(|b| rect(&h, b).min.x);
    assert!(x[0] < x[1] && x[1] < x[2]);
}

#[test]
fn lanes_become_groups_in_mermaid() {
    let mut h = harness(Doc::default());
    pool(&mut h);
    let text = crate::formats::mermaid::write(h.state().editor.elems()).unwrap().text;
    assert_eq!(text.matches("subgraph").count(), 3, "{text}");
    assert!(text.contains("\"Lane 2\""), "{text}");
}

#[test]
fn drawing_order_never_empties_a_pool() {
    let mut h = harness(Doc::default());
    let (p, boxes, _) = pool(&mut h);
    let count = |h: &H| h.state().editor.page_ref().pool_contents(p).len();
    assert_eq!(count(&h), 5);
    for (id, to) in [(p, 2), (boxes[0], -2), (p, 1), (boxes[1], -1), (p, -2)] {
        h.state_mut().editor.selection = vec![id];
        h.state_mut().editor.reorder(to);
        assert_eq!(count(&h), 5);
    }
    // Swimlane yang digambar belakangan tetap memuat yang sudah ada di situ.
    let id = shape(&mut h, ShapeKind::Rect, 900.0, 500.0, 60.0, 40.0);
    let late = shape(&mut h, ShapeKind::Pool, 800.0, 400.0, 300.0, 200.0);
    assert_eq!(h.state().editor.page_ref().pool_contents(late)[0].0, id);
}

#[test]
fn lanes_panel_edits_them() {
    let mut h = harness(Doc::default());
    let (p, _, _) = pool(&mut h);
    h.state_mut().editor.selection = vec![p];
    h.run_steps(2);
    h.get_by_label("Add lane").click();
    h.run_steps(2);
    assert_eq!(sizes(&h, p).len(), 4);
    h.state_mut().editor.get_mut(p).unwrap().text = "Pesanan".into();
    h.state_mut().editor.fit_next = true;
    h.run_steps(3);
    shot(&mut h, "lanes.png");
}
