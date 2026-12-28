use crate::app::{App, Pending, Recovery, Tool};
use crate::geom;
use crate::model::*;
use egui::{Event, Key, Modifiers, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};

type H = Harness<'static, App>;

fn harness(doc: Doc) -> H {
    let mut h = Harness::builder()
        .with_size(vec2(1280.0, 820.0))
        .with_step_dt(1.0 / 60.0)
        // Harness nggak punya font sistem untuk simbol seperti Command.
        .allow_missing_glyphs()
        .build_eframe(move |cc| App::new(&cc.egui_ctx, doc));
    h.run_steps(3);
    h
}

fn at(h: &H, p: Pos2) -> Pos2 {
    h.state().view().to_screen(p)
}

fn drag(h: &mut H, a: Pos2, b: Pos2) {
    let (a, b) = (at(h, a), at(h, b));
    h.hover_at(a);
    h.step();
    h.drag_at(a);
    h.step();
    for i in 1..=4 {
        h.hover_at(a.lerp(b, i as f32 / 4.0));
        h.step();
    }
    h.drop_at(b);
    h.run_steps(2);
}

fn click(h: &mut H, p: Pos2) {
    let p = at(h, p);
    h.hover_at(p);
    h.step();
    h.drag_at(p);
    h.step();
    h.drop_at(p);
    h.step();
}

fn shape(h: &mut H, k: ShapeKind, x: f32, y: f32, w: f32, hh: f32) -> Id {
    let id = h.state_mut().add_shape(k, Rect::from_min_size(pos2(x, y), vec2(w, hh)));
    h.run_steps(2);
    id
}

fn con(h: &H, id: Id) -> Connector {
    h.state().get(id).unwrap().connector().unwrap().clone()
}

fn path(h: &H, id: Id) -> Vec<Pos2> {
    h.state().scene.get(id).unwrap().path.clone()
}

fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("coretan-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn bound(id: Id, side: Option<Side>, head: Head) -> End {
    End { pos: Pos2::ZERO, bind: Some(Bind { id, side }), head }
}

#[test]
fn elbow_never_cuts_through_its_shapes() {
    let a = Rect::from_min_size(pos2(0.0, 0.0), vec2(120.0, 80.0));
    let geo = |r, angle| Some(geom::Geo { kind: ShapeKind::Rect, rect: r, angle });
    let sides = [None, Some(Side::Top), Some(Side::Right), Some(Side::Bottom), Some(Side::Left)];
    for (dx, dy) in [(260., 0.), (260., 200.), (0., 220.), (-300., 40.), (-240., -200.), (30., 180.), (190., -30.)] {
        let b = a.translate(vec2(dx, dy));
        for sa in sides {
            for sb in sides {
                let c = Connector {
                    a: bound(1, sa, Head::None),
                    b: bound(2, sb, Head::Arrow),
                    route: Route::Elbow,
                    via: vec![],
                };
                // Shape miring: cukup nggak masuk ke outline-nya.
                for angle in [0.4, 1.2, 2.5] {
                    let (ga, gb) = (geo(a, angle), geo(b, -angle));
                    let (p, _) = geom::connector_path(&c, ga, gb);
                    for g in [ga, gb].into_iter().flatten() {
                        let core = geom::Geo { rect: g.rect.shrink(4.0), ..g }.outline();
                        let hit = p.windows(2).any(|w| (0..=20).any(|i| geom::inside(w[0].lerp(w[1], i as f32 / 20.0), &core)));
                        assert!(!hit || g.aabb().intersects(ga.unwrap().aabb().intersect(gb.unwrap().aabb())), "{angle} {dx},{dy} {sa:?}->{sb:?}");
                    }
                }
                let (p, _) = geom::connector_path(&c, geo(a, 0.0), geo(b, 0.0));
                let hits = |r: Rect| {
                    let r = r.shrink(2.0);
                    p.windows(2).any(|w| (0..=20).any(|i| r.contains(w[0].lerp(w[1], i as f32 / 20.0))))
                };
                assert!(!hits(a) && !hits(b), "{dx},{dy} {sa:?}->{sb:?}: {p:?}");
                assert!(p.iter().all(|q| q.is_finite()));
            }
        }
    }
}

#[test]
fn geometry_is_finite_for_every_shape() {
    for k in ShapeKind::ALL {
        for size in [vec2(160.0, 90.0), vec2(10.0, 10.0), vec2(4.0, 300.0)] {
            let r = Rect::from_min_size(pos2(5.0, 5.0), size);
            let poly = geom::outline(*k, r);
            assert!(poly.iter().all(|p| p.is_finite()), "{k:?}");
            assert_eq!(geom::triangulate(&poly).len(), (poly.len() - 2) * 3, "{k:?}");
            assert!(geom::inside(r.center(), &poly), "{k:?} {size:?}");
        }
    }
}

#[test]
fn rejects_foreign_and_newer_files() {
    assert!(Doc::from_json("{}").is_err());
    let newer = Doc { coretan: 99, ..Doc::default() };
    assert!(Doc::from_json(&newer.to_json()).unwrap_err().contains("newer"));
}

#[test]
fn draw_undo_redo() {
    let mut h = harness(Doc::default());
    h.key_press(Key::R);
    h.step();
    assert!(h.state().tool == Tool::Shape(ShapeKind::Rounded));
    drag(&mut h, pos2(0.0, 0.0), pos2(200.0, 100.0));
    let (_, r) = h.state().elems()[0].shape().unwrap();
    assert_eq!((r.min, r.max), (pos2(0.0, 0.0), pos2(200.0, 100.0)));
    assert!(h.state().tool == Tool::Select && h.state().dirty);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert!(h.state().elems().is_empty() && !h.state().dirty);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    h.run_steps(2);
    assert_eq!(h.state().elems().len(), 1);
}

#[test]
fn arrow_binds_and_follows_moved_shape() {
    let mut h = harness(Doc::default());
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 100.0, 60.0);
    let b = shape(&mut h, ShapeKind::Rect, 300.0, 0.0, 100.0, 60.0);
    h.key_press(Key::A);
    h.step();
    drag(&mut h, pos2(50.0, 30.0), pos2(350.0, 30.0));
    let id = h.state().elems()[2].id;
    let c = con(&h, id);
    assert_eq!((c.a.bind.unwrap().id, c.b.bind.unwrap().id), (a, b));
    let before = *path(&h, id).last().unwrap();
    h.key_press(Key::Escape);
    h.step();
    // Shape kosong: tarik dari dalamnya.
    drag(&mut h, pos2(330.0, 20.0), pos2(330.0, 220.0));
    let moved = h.state().get(b).unwrap().shape().unwrap().1;
    assert_eq!(moved.min.y, 200.0);
    let after = *path(&h, id).last().unwrap();
    assert!(after.distance(before) > 50.0);
    assert!(geom::dist_polyline(after, &geom::outline(ShapeKind::Rect, moved), true) < 4.0);
}

#[test]
fn arrow_snaps_to_side_anchor() {
    let mut h = harness(Doc::default());
    shape(&mut h, ShapeKind::Ellipse, 0.0, 0.0, 100.0, 60.0);
    shape(&mut h, ShapeKind::Diamond, 300.0, 0.0, 100.0, 60.0);
    h.state_mut().tool = Tool::Arrow;
    drag(&mut h, pos2(100.0, 30.0), pos2(350.0, 0.0));
    let c = con(&h, h.state().elems()[2].id);
    assert_eq!(c.a.bind.unwrap().side, Some(Side::Right));
    assert_eq!(c.b.bind.unwrap().side, Some(Side::Top));
}

#[test]
fn deleting_shape_leaves_connector_in_place() {
    let mut h = harness(Doc::default());
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 100.0, 60.0);
    h.state_mut().quick_clone(a, Side::Right);
    h.run_steps(2);
    let id = h.state().elems()[2].id;
    let end = path(&h, id)[0];
    h.state_mut().selection = vec![a];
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
    h.state_mut().selection = vec![a];
    h.step();
    click(&mut h, pos2(122.0, 30.0));
    h.step();
    assert_eq!(h.state().elems().len(), 3);
    let new = h.state().get(h.state().selection[0]).unwrap().shape().unwrap().1;
    assert_eq!(new.min, pos2(180.0, 0.0));
}

#[test]
fn double_click_edits_label() {
    let mut h = harness(Doc::default());
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 160.0, 80.0);
    click(&mut h, pos2(80.0, 40.0));
    click(&mut h, pos2(80.0, 40.0));
    h.run_steps(2);
    assert!(h.state().editing.is_some());
    // Huruf shortcut nggak boleh ganti tool saat ngetik.
    h.event(Event::Text("Router".into()));
    h.key_press(Key::R);
    h.run_steps(2);
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert_eq!(h.state().get(a).unwrap().text, "Router");
    assert!(h.state().tool == Tool::Select);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert_eq!(h.state().get(a).unwrap().text, "");
}

#[test]
fn empty_text_element_disappears() {
    let mut h = harness(Doc::default());
    click(&mut h, pos2(0.0, 0.0));
    click(&mut h, pos2(0.0, 0.0));
    h.step();
    assert!(h.state().editing.is_some());
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(h.state().elems().is_empty() && !h.state().can_undo());
}

#[test]
fn resize_and_marquee_and_group() {
    let mut h = harness(Doc::default());
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 100.0, 60.0);
    let b = shape(&mut h, ShapeKind::Rect, 200.0, 0.0, 100.0, 60.0);
    h.state_mut().selection = vec![a];
    h.step();
    drag(&mut h, pos2(104.0, 64.0), pos2(150.0, 120.0));
    assert_eq!(h.state().get(a).unwrap().shape().unwrap().1.max, pos2(150.0, 120.0));
    drag(&mut h, pos2(-60.0, -60.0), pos2(340.0, 160.0));
    assert_eq!(h.state().selection, vec![a, b]);
    h.key_press_modifiers(Modifiers::COMMAND, Key::G);
    h.step();
    h.key_press(Key::Escape);
    h.step();
    click(&mut h, pos2(250.0, 1.0));
    assert_eq!(h.state().selection.len(), 2);
}

#[test]
fn copy_paste_keeps_connections_between_copies() {
    let mut h = harness(Doc::default());
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 100.0, 60.0);
    h.state_mut().quick_clone(a, Side::Right);
    h.step();
    h.state_mut().select_all();
    h.event(Event::Copy);
    h.step();
    let text = h
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            egui::OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        })
        .expect("clipboard terisi");
    h.event(Event::Paste(text));
    h.run_steps(2);
    let e = h.state().elems();
    assert_eq!(e.len(), 6);
    let c = e[5].connector().unwrap();
    assert_eq!((c.a.bind.unwrap().id, c.b.bind.unwrap().id), (e[3].id, e[4].id));
    let mut ids: Vec<_> = e.iter().map(|e| e.id).collect();
    ids.dedup();
    assert_eq!(ids.len(), 6);
}

#[test]
fn align_and_distribute() {
    let mut h = harness(Doc::default());
    let ids: Vec<Id> = [(0.0, 0.0), (130.0, 40.0), (400.0, 90.0)]
        .iter()
        .map(|p| shape(&mut h, ShapeKind::Rect, p.0, p.1, 100.0, 50.0))
        .collect();
    h.state_mut().selection = ids.clone();
    h.state_mut().align(true, -1);
    h.state_mut().distribute(false);
    let min: Vec<Pos2> = ids.iter().map(|i| h.state().get(*i).unwrap().shape().unwrap().1.min).collect();
    assert_eq!(min, vec![pos2(0.0, 0.0), pos2(200.0, 0.0), pos2(400.0, 0.0)]);
}

#[test]
fn save_open_export_and_guard() {
    let dir = tmp("save");
    let file = dir.join("a.coretan");
    let mut h = harness(demo());
    let before = h.state().doc.clone();
    assert!(h.state_mut().save_to(&file));
    let ctx = h.ctx.clone();
    h.state_mut().request(&ctx, Pending::New);
    h.run_steps(3);
    assert!(h.state().elems().is_empty() && !h.state().dirty);
    h.state_mut().open_path(&file);
    h.run_steps(3);
    assert_eq!(h.state().doc, before);
    assert!(!h.state().dirty && !h.state().can_undo());

    let svg = h.state().render_svg(false, true).unwrap();
    assert!(svg.contains("API gateway") && !svg.contains("NaN"));
    let png = h.state().render_png(false, true).unwrap();
    std::fs::write(shots().join("export.png"), &png).unwrap();
    std::fs::write(shots().join("export.svg"), &svg).unwrap();

    // Ada perubahan: harus nanya dulu, bukan langsung buang.
    h.state_mut().select_all();
    h.state_mut().delete_selection();
    h.run_steps(2);
    h.state_mut().request(&ctx, Pending::New);
    h.run_steps(2);
    assert!(h.state().pending.is_some());
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    assert!(h.state().pending.is_none() && h.state().path.is_some());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn recovery_restores_unsaved_work() {
    let dir = tmp("recovery");
    let mut h = harness(Doc::default());
    h.state_mut().recovery = Recovery::open(&dir);
    shape(&mut h, ShapeKind::Cloud, 0.0, 0.0, 100.0, 60.0);
    eframe::App::on_exit(h.state_mut());
    drop(h);
    let mut h = harness(Doc::default());
    h.state_mut().recovery = Recovery::open(&dir);
    h.state_mut().restore();
    h.run_steps(3);
    assert_eq!(h.state().elems().len(), 1);
    assert!(h.state().dirty);
    drop(h);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn pages_and_undo_across_pages() {
    let mut h = harness(Doc::default());
    h.get_by_label("Add page").click();
    h.run_steps(2);
    assert_eq!((h.state().doc.pages.len(), h.state().page), (2, 1));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert_eq!((h.state().doc.pages.len(), h.state().page), (1, 0));
}

// ---- screenshot ----

fn shots() -> std::path::PathBuf {
    let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/shots");
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Diagram contoh yang nyentuh hampir semua fitur gambar.
pub fn demo() -> Doc {
    let mut n = 0;
    let mut v: Vec<Element> = vec![];
    let mut add = |kind, text: &str, f: &dyn Fn(&mut Style)| {
        n += 1;
        let mut style = Style::default();
        f(&mut style);
        v.push(Element { id: n, seed: n * 7919, group: None, style, text: text.into(), angle: 0.0, image: None, kind });
        n
    };
    let s = |shape, x: f32, y: f32, w: f32, h: f32| Kind::Shape {
        shape,
        rect: Rect::from_min_size(pos2(x, y), Vec2::new(w, h)),
        wrap: false,
    };
    let fill = |c: Rgb, fs: FillStyle| {
        move |s: &mut Style| {
            s.fill = Some(c);
            s.fill_style = fs;
        }
    };
    let user = add(s(ShapeKind::Actor, 0., 150., 50., 90.), "Customer", &|_| ());
    let api = add(s(ShapeKind::Rounded, 160., 150., 170., 90.), "API gateway", &fill([210, 222, 255], FillStyle::Hachure));
    let ok = add(s(ShapeKind::Diamond, 420., 130., 170., 130.), "Signed in?", &fill([255, 240, 173], FillStyle::Solid));
    let db = add(s(ShapeKind::Cylinder, 700., 140., 130., 110.), "Orders", &fill([200, 240, 208], FillStyle::Cross));
    let err = add(s(ShapeKind::Document, 425., 360., 160., 90.), "Login page", &fill([255, 214, 214], FillStyle::Solid));
    let cloud = add(s(ShapeKind::Cloud, 670., 340., 190., 120.), "Payments", &fill([190, 236, 242], FillStyle::Solid));
    add(s(ShapeKind::Card, 160., 330., 180., 140.), "orders\nid: uuid\ntotal: int\npaid: bool", &|s| {
        s.sketch = 0;
        s.font = Font::Mono;
        s.font_size = 14.0;
    });
    add(s(ShapeKind::Text, 160., 60., 10., 10.), "Checkout flow", &|s| s.font_size = 32.0);
    let mut c = |a, b, route, heads: (Head, Head), text: &str, f: &dyn Fn(&mut Style)| {
        let k = Connector { a: bound(a, None, heads.0), b: bound(b, None, heads.1), route, via: vec![] };
        add(Kind::Connector(k), text, &|s| {
            s.font_size = 16.0;
            f(s)
        })
    };
    let arrow = (Head::None, Head::Arrow);
    c(user, api, Route::Straight, arrow, "", &|_| ());
    c(api, ok, Route::Elbow, arrow, "", &|_| ());
    c(ok, db, Route::Elbow, arrow, "yes", &|_| ());
    c(ok, err, Route::Elbow, (Head::None, Head::Triangle), "no", &|s| s.stroke = [201, 42, 42]);
    c(err, api, Route::Curved, (Head::None, Head::Hollow), "", &|s| s.dash = Dash::Dashed);
    c(db, cloud, Route::Elbow, (Head::Many, Head::Dot), "", &|_| ());
    add(
        Kind::Draw { pts: (0..60).map(|i| pos2(160. + i as f32 * 3.4, 108. + (i as f32 * 0.7).sin() * 4.)).collect() },
        "",
        &|s| s.stroke = [33, 85, 214],
    );
    Doc { coretan: FORMAT_VERSION, pages: vec![Page { name: "Checkout".into(), elements: v }], ..Doc::default() }
}

fn shot(h: &mut H, name: &str) {
    h.render().unwrap().save(shots().join(name)).unwrap();
}

#[test]
fn screenshots_light_and_dark() {
    let mut h = harness(demo());
    h.state_mut().fit(false);
    h.state_mut().selection = vec![2];
    h.run_steps(2);
    shot(&mut h, "light.png");
    h.get_by_label("Dark").click();
    h.run_steps(3);
    h.state_mut().selection = vec![12];
    h.run_steps(2);
    shot(&mut h, "dark.png");
}

#[test]
fn screenshots_empty_and_clean() {
    let mut h = harness(Doc::default());
    shot(&mut h, "empty.png");
    h.get_by_label("Help").click();
    h.run_steps(3);
    shot(&mut h, "help.png");
    let mut h = harness(demo());
    h.state_mut().set_sketch_all(0);
    h.state_mut().fit(false);
    h.state_mut().select_all();
    h.run_steps(2);
    shot(&mut h, "clean.png");
}

#[test]
fn default_sizes_center_on_the_grid() {
    for k in ShapeKind::ALL.iter().filter(|k| **k != ShapeKind::Text) {
        let s = crate::app::default_size(*k);
        assert!(s.x % 20.0 == 0.0 && s.y % 20.0 == 0.0, "{k:?}");
    }
}

#[test]
fn rotate_by_handle_then_resize_keeps_far_corner() {
    let mut h = harness(Doc::default());
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 200.0, 100.0);
    h.state_mut().selection = vec![a];
    h.step();
    // Dari sudut kanan atas ke titik yang diputar 90 derajat terhadap pusat (100,50).
    let from = pos2(220.0, -20.0);
    drag(&mut h, from, pos2(100.0 + 70.0, 50.0 + 120.0));
    let e = h.state().get(a).unwrap().clone();
    assert!((e.angle - std::f32::consts::FRAC_PI_2).abs() < 0.001, "{}", e.angle);
    let g = e.geo().unwrap();
    assert!(g.aabb().size().x < 101.0 && g.aabb().size().y > 199.0);

    // Tarik pegangan bawah-kanan (lokal); sudut kiri atas lokal harus diam.
    let fixed = g.place(g.rect.left_top());
    let grab = g.place(g.rect.max + vec2(5.0, 5.0));
    drag(&mut h, grab, grab + vec2(-40.0, 60.0));
    let g2 = h.state().get(a).unwrap().geo().unwrap();
    assert!(g2.place(g2.rect.left_top()).distance(fixed) < 0.5);
    assert!(g2.rect.width() > g.rect.width() + 50.0);

    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert_eq!(h.state().get(a).unwrap().angle, 0.0);
}

#[test]
fn rotated_text_does_not_drift() {
    let mut h = harness(demo());
    let id = h.state().elems().iter().find(|e| e.is_text()).unwrap().id;
    h.state_mut().selection = vec![id];
    h.state_mut().rotate_selection(0.7);
    h.run_steps(2);
    let before = h.state().doc.clone();
    h.run_steps(20);
    assert_eq!(h.state().doc, before);
}

#[test]
fn opens_version_1_files() {
    let old = r#"{"coretan":1,"pages":[{"name":"P","elements":[{"id":1,"seed":5,"style":{"stroke":[1,2,3],"fill":null,
        "fill_style":"Solid","width":1.0,"dash":"Solid","sketch":0,"opacity":1.0,"font":"Sans","font_size":20.0},
        "kind":{"Shape":{"shape":"Rect","rect":{"min":{"x":0,"y":0},"max":{"x":9,"y":9}},"wrap":false}}}]}]}"#;
    let d = Doc::from_json(old).unwrap();
    assert_eq!((d.coretan, d.pages[0].elements[0].angle), (FORMAT_VERSION, 0.0));
}

#[test]
fn screenshot_rotation() {
    let mut h = harness(demo());
    for (id, a) in [(2, 0.35), (3, -0.3), (4, 0.6), (7, -0.2), (8, -0.12)] {
        h.state_mut().selection = vec![id];
        h.state_mut().rotate_selection(a);
    }
    h.state_mut().selection = vec![2];
    h.run_steps(2);
    h.state_mut().fit(false);
    h.run_steps(2);
    shot(&mut h, "rotated.png");
    let png = h.state().render_png(false, true).unwrap();
    std::fs::write(shots().join("rotated-export.png"), png).unwrap();
}

/// Empat warna per kuadran, jadi arah dan rotasinya bisa dicek dari piksel.
fn quad_png(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_fn(w, h, |x, y| {
        image::Rgba(match (x < w / 2, y < h / 2) {
            (true, true) => [255, 0, 0, 255],
            (false, true) => [0, 255, 0, 255],
            (true, false) => [0, 0, 255, 255],
            _ => [255, 255, 0, 255],
        })
    });
    crate::images::encode_png(&img.into()).unwrap()
}

#[test]
fn image_roundtrip_rotation_and_export() {
    let mut h = harness(Doc::default());
    let id = h.state_mut().add_image(&quad_png(200, 100), pos2(0.0, 0.0)).unwrap();
    h.state_mut().rotate_selection(std::f32::consts::FRAC_PI_2);
    h.run_steps(3);

    // Diputar 90 derajat searah jarum jam: kuadran kiri-atas jadi biru, kanan-atas merah.
    let png = h.state().render_png(false, true).unwrap();
    let out = image::load_from_memory(&png).unwrap().to_rgba8();
    let (w, hh) = out.dimensions();
    let px = |x: f32, y: f32| out.get_pixel((w as f32 * x) as u32, (hh as f32 * y) as u32).0;
    assert_eq!(px(0.35, 0.3), [0, 0, 255, 255]);
    assert_eq!(px(0.65, 0.3), [255, 0, 0, 255]);

    // Di layar harus sama.
    h.state_mut().selection.clear();
    h.run_steps(2);
    let scr = h.render().unwrap();
    let ppp = scr.width() as f32 / 1280.0;
    let at = |h: &H, p| {
        let q = at(h, p) * ppp;
        scr.get_pixel(q.x as u32, q.y as u32).0
    };
    assert_eq!(at(&h, pos2(-25.0, -50.0)), [0, 0, 255, 255]);
    assert_eq!(at(&h, pos2(25.0, -50.0)), [255, 0, 0, 255]);

    let doc = h.state().doc.clone();
    assert_eq!(Doc::from_json(&doc.to_json()).unwrap(), doc);
    h.state_mut().delete(&[id]);
    assert!(h.state().doc.pruned().images.is_empty() && !h.state().doc.images.is_empty());
}

#[test]
fn image_copy_paste_into_another_document() {
    let mut h = harness(Doc::default());
    h.state_mut().add_image(&quad_png(40, 40), pos2(0.0, 0.0)).unwrap();
    h.step();
    h.event(Event::Copy);
    h.step();
    let text = h.output().platform_output.commands.iter().find_map(|c| match c {
        egui::OutputCommand::CopyText(t) => Some(t.clone()),
        _ => None,
    });
    let mut other = harness(Doc::default());
    other.event(Event::Paste(text.unwrap()));
    other.run_steps(2);
    assert_eq!(other.state().elems().len(), 1);
    assert_eq!(other.state().doc.images, h.state().doc.images);
}

#[test]
fn clipboard_svg_and_broken_images() {
    let mut h = harness(Doc::default());
    let img = egui::ColorImage::filled([30, 20], egui::Color32::RED);
    h.event(Event::PasteImage(std::sync::Arc::new(img)));
    h.run_steps(2);
    assert_eq!(h.state().elems()[0].shape().unwrap().1.size(), vec2(30.0, 20.0));
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="30"><rect width="60" height="30"/></svg>"#;
    h.state_mut().add_image(svg, Pos2::ZERO).unwrap();
    assert_eq!(h.state().elems()[1].shape().unwrap().1.size(), vec2(60.0, 30.0));
    assert!(h.state_mut().add_image(b"bukan gambar", Pos2::ZERO).is_err());
    let png = quad_png(50, 50);
    assert!(h.state_mut().add_image(&png[..80], Pos2::ZERO).is_err());
    assert_eq!(h.state().elems().len(), 2);
}

// ---- import ----

const DRAWIO: &str = include_str!("../tests/fixtures/shop.drawio");
const EXCALIDRAW: &str = include_str!("../tests/fixtures/idea.excalidraw");

fn import(s: &str) -> crate::import::Imported {
    crate::import::detect(s).expect("format dikenali").expect("bisa dibaca")
}

fn by_text<'a>(p: &'a Page, t: &str) -> &'a Element {
    p.elements.iter().find(|e| e.text == t).unwrap_or_else(|| panic!("nggak ada {t:?}"))
}

fn link<'a>(p: &'a Page, a: Id, b: Id) -> (&'a Element, &'a Connector) {
    let hit = |e: &&Element| {
        e.connector().is_some_and(|c| c.a.bind.map(|b| b.id) == Some(a) && c.b.bind.map(|b| b.id) == Some(b))
    };
    let e = p.elements.iter().find(hit).expect("konektor");
    (e, e.connector().unwrap())
}

#[test]
fn drawio_shapes_containers_tables_and_edges() {
    let i = import(DRAWIO);
    assert_eq!(i.doc.pages.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Orders", "Empty"]);
    assert_eq!(i.skipped, 1, "cuma gambar dari internet");
    let p = &i.doc.pages[0];
    assert!(p.elements.iter().all(|e| !e.text.contains("must not")));

    assert_eq!(by_text(p, "Shopper").shape().unwrap().0, ShapeKind::Actor);
    // Posisi anak relatif ke wadahnya, label HTML jadi teks biasa.
    let api = by_text(p, "API\nRust & axum");
    assert_eq!(api.shape().unwrap(), (ShapeKind::Rounded, Rect::from_min_size(pos2(210., 110.), vec2(140., 60.))));
    assert_eq!(api.style.fill, Some([0xda, 0xe8, 0xfc]));
    let ok = by_text(p, "In stock?");
    let (_, c) = link(p, api.id, ok.id);
    assert_eq!((c.route, c.a.bind.unwrap().side, c.b.bind.unwrap().side), (Route::Elbow, Some(Side::Right), Some(Side::Left)));

    // Baris tabel dilebur, relasi antar baris jadi antar tabel.
    let orders = by_text(p, "orders\nPK id\nFK user_id");
    let users = by_text(p, "users\nPK  id");
    let (_, c) = link(p, orders.id, users.id);
    assert_eq!((c.a.head, c.b.head), (Head::Many, Head::None));

    let mail = by_text(p, "Notify");
    assert_eq!((mail.shape().unwrap().0, mail.style.sketch), (ShapeKind::Document, 1));
    assert!((mail.angle.to_degrees() + 10.0).abs() < 0.01);
    let (e, c) = link(p, ok.id, mail.id);
    assert_eq!((e.text.as_str(), c.b.head, e.style.dash), ("No", Head::Hollow, Dash::Dashed));
    assert!(by_text(p, "Queue").image.is_some() && by_text(p, "CDN").image.is_none());
    let free = p.elements.iter().find_map(|e| e.connector().filter(|c| c.via.len() == 2)).unwrap();
    assert_eq!((free.a.pos, free.b.pos), (pos2(40., 270.), pos2(860., 300.)));
    let mut ids: Vec<Id> = p.elements.iter().map(|e| e.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), p.elements.len());
}

#[test]
fn drawio_compressed_and_svg_wrapped() {
    use base64::Engine;
    use std::io::Write;
    let (s, e) = (DRAWIO.find("<mxGraphModel").unwrap(), DRAWIO.find("</mxGraphModel>").unwrap() + 15);
    // Persis cara draw.io: encodeURIComponent, deflate mentah, base64.
    let enc: String = DRAWIO[s..e]
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    let mut z = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::default());
    z.write_all(enc.as_bytes()).unwrap();
    let b64 = base64::engine::general_purpose::STANDARD.encode(z.finish().unwrap());
    let file = format!("<mxfile><diagram name=\"Orders\">{b64}</diagram></mxfile>");
    assert_eq!(import(&file).doc.pages[0], import(DRAWIO).doc.pages[0]);

    let esc = file.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" content=\"{esc}\"><g/></svg>");
    assert_eq!(import(&svg).doc.pages[0], import(DRAWIO).doc.pages[0]);
}

#[test]
fn excalidraw_elements_labels_and_bindings() {
    let i = import(EXCALIDRAW);
    assert_eq!(i.skipped, 1, "gambar tanpa isi file");
    let p = &i.doc.pages[0];
    let b = by_text(p, "Collect ideas");
    assert_eq!(b.shape().unwrap().0, ShapeKind::Rounded);
    assert_eq!((b.style.stroke, b.style.text, b.style.width), ([0x19, 0x71, 0xc2], Some([0xe0, 0x31, 0x31]), 1.75));
    let find = |k| p.elements.iter().find(|e| e.shape().is_some_and(|s| s.0 == k)).unwrap();
    let (dia, ell) = (find(ShapeKind::Diamond), find(ShapeKind::Ellipse));
    assert!(dia.group.is_some() && dia.group == ell.group);
    assert_eq!((dia.angle, dia.style.sketch, dia.style.opacity), (0.3, 2, 0.8));
    assert_eq!(link(p, b.id, dia.id).0.text, "vote");
    let (_, c) = link(p, b.id, ell.id);
    assert_eq!((c.route, c.a.bind.unwrap().side, c.b.bind.unwrap().side), (Route::Elbow, Some(Side::Bottom), Some(Side::Left)));
    assert_eq!((c.a.head, c.b.head), (Head::Dot, Head::Triangle));
    assert!(p.elements.iter().any(|e| matches!(&e.kind, Kind::Draw { pts } if pts.len() == 6)));
    assert!(find(ShapeKind::Image).image.is_some());
    assert_eq!(p.elements.len(), 9);
}

#[test]
fn import_rejects_garbage_without_panicking() {
    use crate::import::detect;
    for s in ["<", "<html></html>", "<mxfile/>", "<mxfile><diagram>!!!</diagram></mxfile>", "<svg xmlns='http://www.w3.org/2000/svg'/>"] {
        assert!(detect(s).unwrap().is_err(), "{s}");
    }
    assert!(detect("{}").is_none() && detect("").is_none());
    // File terpotong di mana pun nggak boleh bikin panic.
    for n in (0..DRAWIO.len()).step_by(97) {
        let _ = detect(&DRAWIO[..n]);
    }
    let weird = r##"{"type":"excalidraw","elements":[{"type":"arrow","points":[[1e99,null]]},{"type":"rectangle","width":1e99,"strokeColor":"#é"},
        {"type":"text"},{"type":"freedraw"},{"type":"wat"},5,null]}"##;
    let d = import(weird).doc;
    let mut h = harness(d);
    h.run_steps(3);
    let cyc = r#"<mxGraphModel><root><mxCell id="a" parent="b" vertex="1"/><mxCell id="b" parent="a" vertex="1"/>
        <mxCell id="c" parent="c" edge="1" source="c" target="c"/></root></mxGraphModel>"#;
    import(cyc);
}

#[test]
fn html_labels() {
    let f = crate::import::strip_html;
    assert_eq!(f("<b>A</b><br><i>b&nbsp;c</i>"), "A\nb c");
    assert_eq!(f("<div>one</div><div>two</div>"), "one\ntwo");
    assert_eq!(f("a < b &amp;&amp; c &gt; d &#39;x&#x27; & y"), "a < b && c > d 'x' & y");
}

#[test]
fn opening_foreign_file_makes_a_new_unsaved_document() {
    let dir = tmp("import");
    let file = dir.join("shop.drawio");
    std::fs::write(&file, DRAWIO).unwrap();
    let mut h = harness(Doc::default());
    h.state_mut().open_path(&file);
    h.run_steps(4);
    assert!(h.state().path.is_none() && h.state().dirty);
    assert_eq!(h.state().file_name(), "shop");
    shot(&mut h, "import-drawio.png");
    let png = h.state().render_png(false, true).unwrap();
    std::fs::write(shots().join("import-drawio-export.png"), png).unwrap();
    let doc = h.state().doc.clone();
    assert_eq!(Doc::from_json(&doc.to_json()).unwrap(), doc);

    std::fs::write(dir.join("idea.excalidraw"), EXCALIDRAW).unwrap();
    h.state_mut().open_path(&dir.join("idea.excalidraw"));
    h.run_steps(4);
    shot(&mut h, "import-excalidraw.png");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), DRAWIO);
    std::fs::remove_dir_all(dir).unwrap();
}
