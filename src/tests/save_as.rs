//! Ekspor ke draw.io dan Excalidraw, dibuktikan dengan membukanya lagi.
use super::*;
use crate::formats::{Imported, detect};
use crate::templates;

fn drawio(doc: Doc) -> (Doc, String, usize) {
    let h = harness(doc);
    let w = h.state().write_drawio(&h.ctx);
    let Imported { doc, skipped } = detect(&w.text).unwrap().unwrap();
    assert_eq!(skipped, 0);
    (doc, w.text, w.pictures)
}

fn excalidraw(doc: Doc) -> (Doc, String, usize) {
    let h = harness(doc);
    let w = h.state().write_excalidraw(&h.ctx);
    // Isian poligon lepas belum bisa dibaca balik, jadi `skipped` nggak nol.
    let doc = detect(&w.text).unwrap().unwrap().doc;
    (doc, w.text, w.loose)
}

fn one(elements: Vec<Element>) -> Doc {
    let mut doc = Doc::default();
    doc.pages[0].elements = elements;
    doc
}

fn save(doc: Doc, name: &str) {
    let h = harness(doc);
    std::fs::write(shots().join(name), h.state().render_png(false, true).unwrap()).unwrap();
}

#[test]
fn every_shape_survives_drawio() {
    let rect = |i: usize| {
        Rect::from_min_size(pos2(300.0 * (i % 8) as f32, 400.0 * (i / 8) as f32), vec2(120.0, 80.0))
    };
    let wide = |k: &ShapeKind| matches!(k, ShapeKind::Pool | ShapeKind::Gantt | ShapeKind::Image);
    let elements: Vec<Element> = ShapeKind::ALL
        .iter()
        .filter(|k| !wide(k))
        .enumerate()
        .map(|(i, k)| {
            let kind = Kind::Shape { shape: *k, rect: rect(i), wrap: true };
            let style = Style { fill: Some([210, 222, 255]), ..Style::default() };
            Element::new(i as Id + 1, style, format!("<{k:?}> & \"x\"\ndua"), kind)
        })
        .collect();
    let before = harness(one(elements)).state().editor.doc.clone();
    let (after, _, pictures) = drawio(before.clone());
    assert!(pictures > 5 && pictures < 25, "{pictures}");
    let (a, b) = (&before.pages[0].elements, &after.pages[0].elements);
    for e in a {
        let (kind, r) = e.shape().unwrap();
        let same = |o: &&Element| o.shape().is_some_and(|s| s.0 == kind && s.1.min.distance(r.min) < 1.0);
        let o = b.iter().find(same).unwrap_or_else(|| panic!("{kind:?} hilang"));
        assert_eq!(o.text, e.text, "{kind:?}");
        assert_eq!((o.style.stroke, o.style.fill), (e.style.stroke, e.style.fill), "{kind:?}");
    }
    assert_eq!(a.len(), b.len());
    save(after, "drawio-shapes.png");
}

#[test]
fn drawio_keeps_links_groups_and_looks() {
    let mut doc = demo();
    let v = &mut doc.pages[0].elements;
    v[1].locked = true;
    v[1].link = Some(Goto::Web("https://example.com/?a=1&b=2".into()));
    v[2].link = Some(Goto::Page(1));
    v[3].angle = 0.4;
    v[4].group = Some(900);
    v[5].group = Some(900);
    for (i, h) in
        [Head::OpenDiamond, Head::OneMany, Head::ZeroMany, Head::ZeroOne, Head::One].iter().enumerate()
    {
        v[8 + i].connector_mut().unwrap().b.head = *h;
    }
    v[8].connector_mut().unwrap().ends = ["1".into(), "0..*".into()];
    doc.pages.push(Page { name: "Dua & tiga".into(), ..Page::default() });
    let before = harness(doc).state().editor.doc.clone();
    let (after, text, _) = drawio(before.clone());
    assert_eq!(after.pages[1].name, "Dua & tiga");
    let (a, b) = (&before.pages[0].elements, &after.pages[0].elements);
    assert_eq!(a.len(), b.len(), "{text}");
    let find = |t: &str| b.iter().find(|e| e.text == t && e.shape().is_some()).unwrap();
    assert_eq!((find("API gateway").locked, &find("API gateway").link), (true, &a[1].link));
    assert_eq!(find("Signed in?").link, Some(Goto::Page(1)));
    assert!((find("Orders").angle - 0.4).abs() < 0.001);
    assert!(find("Login page").group.is_some() && find("Login page").group == find("Payments").group);
    assert!(find("Login page").shape().unwrap().1.min.distance(a[4].shape().unwrap().1.min) < 0.1);
    assert_eq!(find(&a[6].text).shape().unwrap().0, ShapeKind::Card);
    let lines =
        |v: &[Element]| -> Vec<Connector> { v.iter().filter_map(|e| e.connector().cloned()).collect() };
    for (x, y) in lines(a).iter().zip(lines(b)) {
        assert_eq!((x.route, x.a.head, x.b.head, &x.ends), (y.route, y.a.head, y.b.head, &y.ends));
        let name =
            |v: &[Element], e: End| v.iter().find(|o| o.id == e.bind.unwrap().id).unwrap().text.clone();
        assert_eq!((name(a, x.a), name(a, x.b)), (name(b, y.a), name(b, y.b)));
    }
    assert!(b.iter().any(|e| matches!(e.kind, Kind::Draw { .. })));
    save(after, "drawio-demo.png");
}

#[test]
fn templates_survive_both_formats() {
    for (i, t) in templates::ALL.iter().enumerate() {
        let doc = harness(one((t.build)(&Style::default()))).state().editor.doc.clone();
        let count = |d: &Doc, f: fn(&Element) -> bool| d.pages[0].elements.iter().filter(|e| f(e)).count();
        let logo = |e: &Element| e.brand.is_some();
        let arrow = |e: &Element| e.connector().is_some_and(|c| c.a.bind.is_some() && c.b.bind.is_some());
        let (after, _, _) = drawio(doc.clone());
        assert_eq!(count(&doc, arrow), count(&after, arrow), "{}", t.name);
        assert_eq!(count(&doc, logo), count(&after, logo), "{}", t.name);
        assert_eq!(count(&doc, Element::is_pool), count(&after, Element::is_pool), "{}", t.name);
        assert_eq!(count(&doc, Element::is_table), count(&after, Element::is_table), "{}", t.name);
        save(after, &format!("drawio-{i}.png"));
        let (after, text, _) = excalidraw(doc);
        std::fs::write(shots().join(format!("template-{i}.excalidraw")), text).unwrap();
        save(after, &format!("excalidraw-{i}.png"));
    }
}

#[test]
fn drawio_reads_its_own_pools() {
    // Persis yang dibuat draw.io dari menu Advanced > Vertical/Horizontal Pool.
    let lane = |id: &str, y: f32| {
        format!(
            "<mxCell id=\"{id}\" value=\"Lane {id}\" style=\"swimlane;startSize=20;horizontal=0;html=1;\" vertex=\"1\" parent=\"p\"><mxGeometry y=\"{y}\" width=\"450\" height=\"120\" as=\"geometry\"/></mxCell>"
        )
    };
    let xml = format!(
        "<mxGraphModel><root><mxCell id=\"0\"/><mxCell id=\"1\" parent=\"0\"/>\
         <mxCell id=\"p\" value=\"Pool\" style=\"swimlane;childLayout=stackLayout;resizeParent=1;resizeParentMax=0;startSize=20;html=1;\" vertex=\"1\" parent=\"1\"><mxGeometry x=\"100\" y=\"100\" width=\"450\" height=\"260\" as=\"geometry\"/></mxCell>\
         {}{}<mxCell id=\"a\" value=\"A\" style=\"\" vertex=\"1\" parent=\"y\"><mxGeometry x=\"40\" y=\"30\" width=\"80\" height=\"40\" as=\"geometry\"/></mxCell></root></mxGraphModel>",
        lane("x", 20.0),
        lane("y", 140.0)
    );
    let doc = detect(&xml).unwrap().unwrap().doc;
    let page = &doc.pages[0];
    let pool = page.elements.iter().find(|e| e.is_pool()).unwrap();
    let names: Vec<&str> = pool.lanes.as_ref().unwrap().list.iter().map(|l| l.name.as_str()).collect();
    assert_eq!((pool.text.as_str(), names), ("Pool", vec!["Lane x", "Lane y"]));
    let a = page.elements.iter().find(|e| e.text == "A").unwrap();
    assert_eq!(a.shape().unwrap().1.min, pos2(140.0, 270.0));
    assert_eq!(page.pool_contents(pool.id), [(a.id, 1)]);
}

#[test]
fn excalidraw_file_is_well_formed() {
    let (after, text, loose) = excalidraw(demo());
    assert!(loose > 0);
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let list = v["elements"].as_array().unwrap();
    let ids: std::collections::HashSet<&str> = list.iter().map(|e| e["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), list.len());
    for e in list {
        for id in [&e["containerId"], &e["startBinding"]["elementId"], &e["endBinding"]["elementId"]] {
            assert!(id.is_null() || ids.contains(id.as_str().unwrap()), "{id}");
        }
        if e["elbowed"] == true {
            // Jalur siku harus benar-benar siku, kalau nggak Excalidraw menolaknya.
            let p = e["points"].as_array().unwrap();
            for w in p.windows(2) {
                let d = |i: usize| (w[0][i].as_f64().unwrap() - w[1][i].as_f64().unwrap()).abs();
                assert!(d(0) < 0.01 || d(1) < 0.01, "{p:?}");
            }
        }
    }
    let p = &after.pages[0].elements;
    let api = p.iter().find(|e| e.text == "API gateway").unwrap();
    assert_eq!((api.shape().unwrap().0, api.style.fill_style), (ShapeKind::Rounded, FillStyle::Hachure));
    let ok = p.iter().find(|e| e.text == "Signed in?").unwrap();
    assert!(
        p.iter()
            .filter_map(Element::connector)
            .any(|c| { c.a.bind.map(|b| b.id) == Some(api.id) && c.b.bind.map(|b| b.id) == Some(ok.id) })
    );
    save(after, "excalidraw-demo.png");
}
