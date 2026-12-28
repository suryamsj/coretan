//! Tulisan di kedua ujung konektor.
use super::*;
use crate::editor::Part;
use crate::formats::{drawio, mermaid};

/// Dua kotak dengan jarak lebar, disambung garis bertanda di kedua ujungnya.
fn linked(h: &mut H, to: Pos2, heads: (Head, Head)) -> (Id, Id, Id) {
    let a = shape(h, ShapeKind::Rect, 0.0, 0.0, 120.0, 60.0);
    let b = shape(h, ShapeKind::Rect, to.x, to.y, 120.0, 60.0);
    let ed = &mut h.state_mut().editor;
    let id = ed.add_connector(bound(a, None, heads.0), bound(b, None, heads.1));
    let e = ed.get_mut(id).unwrap();
    e.text = "punya".into();
    e.connector_mut().unwrap().ends = ["1".into(), "0..*".into()];
    h.run_steps(2);
    (a, b, id)
}

#[test]
fn end_labels_stay_clear_of_the_line_and_the_shapes() {
    for (to, heads) in [
        (pos2(420.0, 0.0), (Head::None, Head::Many)),
        (pos2(0.0, 300.0), (Head::OpenDiamond, Head::Triangle)),
        (pos2(420.0, 260.0), (Head::None, Head::Arrow)),
        (pos2(-420.0, -200.0), (Head::Diamond, Head::Hollow)),
    ] {
        let mut h = harness(Doc::default());
        let (a, b, id) = linked(&mut h, to, heads);
        let ed = &h.state().editor;
        let c = ed.scene.get(id).unwrap();
        for (r, host, tip) in [(c.ends[0], a, c.path[0]), (c.ends[1], b, *c.path.last().unwrap())] {
            assert!(r.is_positive() && !r.intersects(ed.get(host).unwrap().shape().unwrap().1), "{to:?}");
            assert!(r.distance_to_pos(tip) < 30.0, "{to:?}: {r:?} jauh dari {tip:?}");
            let crossed =
                c.path.windows(2).any(|w| (0..=40).any(|i| r.contains(w[0].lerp(w[1], i as f32 / 40.0))));
            assert!(!crossed, "{to:?}: garis menimpa tulisan ujungnya");
            assert!(c.bounds.contains_rect(r) && ed.hit(r.center()) == Some(id));
        }
    }
}

#[test]
fn double_click_near_an_end_writes_there() {
    let mut h = harness(Doc::default());
    let (_, _, id) = linked(&mut h, pos2(420.0, 0.0), (Head::None, Head::Arrow));
    let ed = &mut h.state_mut().editor;
    let c = ed.scene.get(id).unwrap();
    let (first, last, middle) = (c.path[0], *c.path.last().unwrap(), c.label.center());
    let label = c.ends[1].center();
    let part = |p| ed.part_at(id, p);
    assert_eq!(part(first + vec2(12.0, 0.0)), Part::Start);
    assert_eq!((part(last - vec2(12.0, 0.0)), part(label)), (Part::End, Part::End));
    assert_eq!(part(middle), Part::Label);
    ed.start_edit_part(id, Part::End);
    h.run_steps(2);
    assert_eq!(h.query_all_by_label("End label").count(), 2);
    h.state_mut().editor.editing.as_mut().unwrap().text = "1..5\n".into();
    h.state_mut().editor.finish_edit();
    assert_eq!(con(&h, id).ends, ["1", "1..5"]);
    assert_eq!(h.state().editor.get(id).unwrap().text, "punya");
    // Ikut ketemu saat dicari.
    assert_eq!(h.state().editor.find_text("1..5"), [(0, id)]);
}

#[test]
fn end_labels_survive_files_and_mermaid() {
    let mut h = harness(Doc::default());
    let (a, _, id) = linked(&mut h, pos2(420.0, 0.0), (Head::None, Head::Arrow));
    let doc = Doc::from_json(&h.state().editor.doc.to_json()).unwrap();
    assert_eq!(doc.pages[0].get(id).unwrap().connector().unwrap().ends, ["1", "0..*"]);
    let text = mermaid::write(h.state().editor.elems()).unwrap().text;
    assert!(text.contains("|\"1 punya 0..*\"|"), "{text}");
    for e in h.state_mut().editor.elems_mut().iter_mut().filter(|e| e.shape().is_some()) {
        e.kind = Kind::Shape { shape: ShapeKind::Card, rect: e.shape().unwrap().1, wrap: false };
        e.text = if e.id == a { "Bank\n+nama()" } else { "Akun\n+saldo()" }.into();
    }
    let text = mermaid::write(h.state().editor.elems()).unwrap().text;
    assert!(text.contains("Bank \"1\" --> \"0..*\" Akun : punya"), "{text}");
}

#[test]
fn drawio_end_labels_go_to_the_ends() {
    let xml = r#"<mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/>
        <mxCell id="a" vertex="1" parent="1"><mxGeometry width="80" height="40" as="geometry"/></mxCell>
        <mxCell id="b" vertex="1" parent="1"><mxGeometry x="300" width="80" height="40" as="geometry"/></mxCell>
        <mxCell id="e" edge="1" parent="1" source="a" target="b" value="punya"><mxGeometry relative="1" as="geometry"/></mxCell>
        <mxCell id="l" style="edgeLabel" value="1" vertex="1" connectable="0" parent="e"><mxGeometry x="-0.8" relative="1" as="geometry"/></mxCell>
        <mxCell id="m" style="edgeLabel" value="0..*" vertex="1" connectable="0" parent="e"><mxGeometry x="0.8" relative="1" as="geometry"/></mxCell>
        </root></mxGraphModel>"#;
    let doc = drawio::read(xml).unwrap().doc;
    let e = doc.pages[0].elements.iter().find(|e| e.connector().is_some()).unwrap();
    assert_eq!((e.text.as_str(), &e.connector().unwrap().ends), ("punya", &["1".into(), "0..*".into()]));
}

#[test]
fn screenshot_end_labels() {
    let mut h = harness(Doc::default());
    let (_, _, id) = linked(&mut h, pos2(420.0, 0.0), (Head::None, Head::Many));
    linked(&mut h, pos2(0.0, 300.0), (Head::OpenDiamond, Head::None));
    linked(&mut h, pos2(420.0, 300.0), (Head::None, Head::Triangle));
    h.state_mut().editor.fit_next = true;
    h.state_mut().editor.selection = vec![id];
    h.run_steps(3);
    shot(&mut h, "ends.png");
}

#[test]
fn relations_follow_their_notation() {
    let mut h = harness(Doc::default());
    let (_, _, id) = linked(&mut h, pos2(420.0, 0.0), (Head::None, Head::Arrow));
    h.state_mut().editor.selection = vec![id];
    for r in RELATIONS {
        h.state_mut().editor.set_relation(r);
        h.run_steps(1);
        let e = h.state().editor.get(id).unwrap().clone();
        // Garis polos sengaja nggak ditebak sebagai asosiasi.
        let shown = Relation::of(e.connector().unwrap(), e.style.dash);
        assert!(shown == Some(r) || r.label == "Association", "{r:?} terbaca {shown:?}");
    }
    let pick = |h: &mut H, n: Notation, label: &str| {
        let r = RELATIONS.iter().find(|r| r.notation == n && r.label == label).unwrap();
        h.state_mut().editor.set_relation(r);
        let c = con(h, id);
        ((c.a.head, c.b.head), c.ends)
    };
    assert_eq!(pick(&mut h, Notation::Class, "Composition").0, (Head::Diamond, Head::None));
    let (heads, ends) = pick(&mut h, Notation::Uml, "One to many");
    assert_eq!((heads, ends), ((Head::Diamond, Head::None), ["1".into(), "0..*".into()]));
    let (heads, ends) = pick(&mut h, Notation::Erd, "Many to many");
    assert_eq!((heads, ends), ((Head::ZeroMany, Head::ZeroMany), Default::default()));
}

#[test]
fn relation_is_picked_from_the_panel() {
    let mut h = harness(Doc::default());
    let (_, _, id) = linked(&mut h, pos2(420.0, 0.0), (Head::None, Head::Arrow));
    h.state_mut().editor.selection = vec![id];
    h.run_steps(2);
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Relation").click();
    h.run_steps(3);
    h.query_all_by_label("One to many").next().unwrap().click();
    h.run_steps(3);
    let c = con(&h, id);
    assert_eq!((c.a.head, c.b.head), (Head::One, Head::ZeroMany));
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Relation").click();
    h.run_steps(3);
    shot(&mut h, "relation-menu.png");
}

#[test]
fn screenshot_crows_feet() {
    let mut doc = Doc::default();
    let text = "erDiagram\nA ||--|| B : satu-satu\nA ||--o{ C : satu-banyak\nA |o--|{ D : opsional\nE }o--o{ F : banyak-banyak";
    let read = |s: &str| crate::formats::text::read(s).unwrap().unwrap().elements(&Style::default());
    doc.pages[0].elements = read(text);
    let written = mermaid::write(&doc.pages[0].elements).unwrap().text;
    for mark in ["||--||", "||--o{", "|o--|{", "}o--o{"] {
        assert!(written.contains(mark), "{mark}: {written}");
    }
    let h = harness(doc);
    std::fs::write(shots().join("crows-feet.png"), h.state().render_png(false, true).unwrap()).unwrap();
}
