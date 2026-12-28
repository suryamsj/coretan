//! Konektor yang menghindari shape lain, dan diagram yang tumbuh dari keyboard.
use super::*;

fn connect(h: &mut H, a: Id, b: Id, route: Route) -> Id {
    let ed = &mut h.state_mut().editor;
    let id = ed.add_connector(bound(a, None, Head::None), bound(b, None, Head::Arrow));
    ed.get_mut(id).unwrap().connector_mut().unwrap().route = route;
    h.run_steps(2);
    id
}

pub fn crosses(path: &[Pos2], r: Rect) -> bool {
    let r = r.shrink(2.0);
    path.windows(2).any(|w| (0..=30).any(|i| r.contains(w[0].lerp(w[1], i as f32 / 30.0))))
}

fn rect(h: &H, id: Id) -> Rect {
    h.state().editor.get(id).unwrap().shape().unwrap().1
}

#[test]
fn lines_go_around_other_shapes() {
    for route in [Route::Elbow, Route::Curved] {
        let mut h = harness(Doc::default());
        let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 120.0, 80.0);
        let b = shape(&mut h, ShapeKind::Rect, 600.0, 0.0, 120.0, 80.0);
        let id = connect(&mut h, a, b, route);
        let straight = path(&h, id);
        assert!(straight.iter().all(|p| (p.y - 40.0).abs() < 1.0));
        // Shape baru di tengah jalan: garisnya langsung menyingkir, dan balik lagi saat dihapus.
        let wall = shape(&mut h, ShapeKind::Rect, 280.0, -40.0, 120.0, 160.0);
        let near = shape(&mut h, ShapeKind::Rect, 430.0, 20.0, 100.0, 100.0);
        shot(&mut h, &format!("route-{route:?}.png"));
        for w in [wall, near, a, b] {
            assert!(!crosses(&path(&h, id), rect(&h, w)), "{route:?} {:?}", path(&h, id));
        }
        h.state_mut().editor.delete(&[wall, near]);
        h.run_steps(2);
        assert_eq!(path(&h, id), straight);
    }
}

#[test]
fn frames_are_crossed_but_their_contents_are_not() {
    let mut h = harness(Doc::default());
    let frame = shape(&mut h, ShapeKind::Rect, 200.0, -100.0, 300.0, 300.0);
    let inner = shape(&mut h, ShapeKind::Rect, 280.0, 10.0, 120.0, 80.0);
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 10.0, 120.0, 80.0);
    let b = shape(&mut h, ShapeKind::Rect, 600.0, 10.0, 120.0, 80.0);
    let id = connect(&mut h, a, b, Route::Elbow);
    let p = path(&h, id);
    assert!(crosses(&p, rect(&h, frame)) && !crosses(&p, rect(&h, inner)), "{p:?}");
}

#[test]
fn many_shapes_stay_quick_while_dragging() {
    let mut h = harness(Doc::default());
    let ids: Vec<Id> = (0..400)
        .map(|i| {
            let (x, y) = ((i % 20) as f32 * 220.0, (i / 20) as f32 * 160.0);
            h.state_mut()
                .editor
                .add_shape(ShapeKind::Rect, Rect::from_min_size(pos2(x, y), vec2(160.0, 80.0)))
        })
        .collect();
    for i in 0..400usize {
        let to = (i * 7 + 43) % 400;
        let ed = &mut h.state_mut().editor;
        ed.add_connector(bound(ids[i], None, Head::None), bound(ids[to], None, Head::Arrow));
    }
    let start = std::time::Instant::now();
    h.step();
    let first = start.elapsed();
    let start = std::time::Instant::now();
    for _ in 0..10 {
        h.state_mut().editor.shift(&ids[210..211], vec2(3.0, 0.0));
        h.step();
    }
    let each = start.elapsed() / 10;
    println!("pertama {first:?}, tiap geser {each:?}");
    // Tes ini jalan tanpa optimasi, jadi batasnya longgar.
    assert!(first.as_secs_f32() < 20.0 && each.as_secs_f32() < 2.0, "{first:?} {each:?}");
}

fn type_text(h: &mut H, s: &str) {
    h.run_steps(2);
    h.event(Event::Text(s.into()));
    h.run_steps(2);
}

#[test]
fn tab_grows_a_tree_without_the_mouse() {
    let mut h = harness(Doc::default());
    let root = shape(&mut h, ShapeKind::Rounded, 0.0, 0.0, 160.0, 80.0);
    h.state_mut().editor.selection = vec![root];
    h.run_steps(2);
    h.key_press(Key::Tab);
    type_text(&mut h, "Satu");
    h.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    type_text(&mut h, "Dua");
    h.key_press(Key::Tab);
    type_text(&mut h, "Cucu");
    h.key_press(Key::Escape);
    h.run_steps(2);
    shot(&mut h, "tab.png");
    let ed = &h.state().editor;
    let of = |t: &str| ed.elems().iter().find(|e| e.text == t).unwrap_or_else(|| panic!("{t}"));
    let r = |t: &str| of(t).shape().unwrap().1;
    let links: Vec<(Id, Id)> = ed
        .elems()
        .iter()
        .filter_map(Element::connector)
        .map(|c| (c.a.bind.unwrap().id, c.b.bind.unwrap().id))
        .collect();
    assert_eq!(links, [(root, of("Satu").id), (root, of("Dua").id), (of("Dua").id, of("Cucu").id)]);
    assert!(r("Satu").min.x > 160.0 && r("Dua").min.x == r("Satu").min.x && r("Dua").min.y > r("Satu").max.y);
    assert!(r("Cucu").min.x > r("Dua").max.x);
    assert!(ed.editing.is_none() && ed.selection == [of("Cucu").id]);
}

#[test]
fn command_arrows_pick_the_side() {
    let mut h = harness(Doc::default());
    let root = shape(&mut h, ShapeKind::Rounded, 0.0, 0.0, 160.0, 80.0);
    h.state_mut().editor.selection = vec![root];
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::ArrowDown);
    type_text(&mut h, "Bawah");
    // Tab meneruskan arah alurnya.
    h.key_press(Key::Tab);
    type_text(&mut h, "Terus");
    let r = |t: &str| h.state().editor.elems().iter().find(|e| e.text == t).unwrap().shape().unwrap().1;

    assert!(r("Bawah").min.y > 80.0 && r("Bawah").center().x == 80.0);
    assert_eq!(h.state().editor.elems().len(), 5);
}
