//! Buka file draw.io dan Excalidraw.
use super::*;

const DRAWIO: &str = include_str!("../../tests/fixtures/shop.drawio");

const EXCALIDRAW: &str = include_str!("../../tests/fixtures/idea.excalidraw");

fn import(s: &str) -> crate::formats::Imported {
    crate::formats::detect(s).expect("format dikenali").expect("bisa dibaca")
}

fn by_text<'a>(p: &'a Page, t: &str) -> &'a Element {
    p.elements.iter().find(|e| e.text == t).unwrap_or_else(|| panic!("nggak ada {t:?}"))
}

fn link(p: &Page, a: Id, b: Id) -> (&Element, &Connector) {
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
    assert_eq!(
        api.shape().unwrap(),
        (ShapeKind::Rounded, Rect::from_min_size(pos2(210., 110.), vec2(140., 60.)))
    );
    assert_eq!(api.style.fill, Some([0xda, 0xe8, 0xfc]));
    let ok = by_text(p, "In stock?");
    let (_, c) = link(p, api.id, ok.id);
    assert_eq!(
        (c.route, c.a.bind.unwrap().side, c.b.bind.unwrap().side),
        (Route::Elbow, Some(Side::Right), Some(Side::Left))
    );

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
    assert_eq!(
        (b.style.stroke, b.style.text, b.style.width),
        ([0x19, 0x71, 0xc2], Some([0xe0, 0x31, 0x31]), 1.75)
    );
    let find = |k| p.elements.iter().find(|e| e.shape().is_some_and(|s| s.0 == k)).unwrap();
    let (dia, ell) = (find(ShapeKind::Diamond), find(ShapeKind::Ellipse));
    assert!(dia.group.is_some() && dia.group == ell.group);
    assert_eq!((dia.angle, dia.style.sketch, dia.style.opacity), (0.3, 2, 0.8));
    assert_eq!(link(p, b.id, dia.id).0.text, "vote");
    let (_, c) = link(p, b.id, ell.id);
    assert_eq!(
        (c.route, c.a.bind.unwrap().side, c.b.bind.unwrap().side),
        (Route::Elbow, Some(Side::Bottom), Some(Side::Left))
    );
    assert_eq!((c.a.head, c.b.head), (Head::Dot, Head::Triangle));
    assert!(p.elements.iter().any(|e| matches!(&e.kind, Kind::Draw { pts } if pts.len() == 6)));
    assert!(find(ShapeKind::Image).image.is_some());
    assert_eq!(p.elements.len(), 9);
}

#[test]
fn import_rejects_garbage_without_panicking() {
    use crate::formats::detect;
    for s in [
        "<",
        "<html></html>",
        "<mxfile/>",
        "<mxfile><diagram>!!!</diagram></mxfile>",
        "<svg xmlns='http://www.w3.org/2000/svg'/>",
    ] {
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
    let f = crate::formats::html::strip_html;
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
    assert!(h.state().session.path.is_none() && h.state().editor.is_dirty());
    assert_eq!(h.state().doc_name(), "shop");
    shot(&mut h, "import-drawio.png");
    let png = h.state().render_png(false, true).unwrap();
    std::fs::write(shots().join("import-drawio-export.png"), png).unwrap();
    let doc = h.state().editor.doc.clone();
    assert_eq!(Doc::from_json(&doc.to_json()).unwrap(), doc);

    std::fs::write(dir.join("idea.excalidraw"), EXCALIDRAW).unwrap();
    h.state_mut().open_path(&dir.join("idea.excalidraw"));
    h.run_steps(4);
    shot(&mut h, "import-excalidraw.png");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), DRAWIO);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn drawio_shape_names_find_their_match() {
    let kind = |style: &str| {
        let xml = format!(
            "<mxGraphModel><root><mxCell id=\"0\"/><mxCell id=\"1\" parent=\"0\"/>\
             <mxCell id=\"2\" vertex=\"1\" parent=\"1\" style=\"{style}\">\
             <mxGeometry width=\"120\" height=\"60\" as=\"geometry\"/></mxCell></root></mxGraphModel>"
        );
        let e = import(&xml).doc.pages.remove(0).elements.remove(0);
        (e.shape().unwrap().0, e.angle.to_degrees().round())
    };
    assert_eq!(kind("shape=mxgraph.flowchart.terminator;"), (ShapeKind::Terminator, 0.0));
    assert_eq!(kind("shape=mxgraph.flowchart.or;"), (ShapeKind::Or, 0.0));
    assert_eq!(kind("shape=offPageConnector;"), (ShapeKind::OffPage, 0.0));
    assert_eq!(kind("shape=singleArrow;direction=south;"), (ShapeKind::BlockArrow, 90.0));
    assert_eq!(kind("shape=mxgraph.basic.star;"), (ShapeKind::Star, 0.0));
    assert_eq!(kind("shape=mxgraph.aws4.storage;"), (ShapeKind::Rounded, 0.0));
    assert_eq!(kind("shape=process;"), (ShapeKind::Process, 0.0));
}
