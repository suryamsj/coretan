//! Simpan, buka, cadangan, dan clipboard.
use super::*;

#[test]
fn rejects_foreign_and_newer_files() {
    assert!(Doc::from_json("{}").is_err());
    let newer = Doc { coretan: 99, ..Doc::default() };
    assert!(Doc::from_json(&newer.to_json()).unwrap_err() == DocError::Newer(99));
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
fn save_open_export_and_guard() {
    let dir = tmp("save");
    let file = dir.join("a.coretan");
    let mut h = harness(demo());
    let before = h.state().editor.doc.clone();
    assert!(h.state_mut().save_to(&file));
    let ctx = h.ctx.clone();
    h.state_mut().request(&ctx, Pending::New);
    h.run_steps(3);
    assert!(h.state().editor.elems().is_empty() && !h.state().editor.is_dirty());
    h.state_mut().open_path(&file);
    h.run_steps(3);
    assert_eq!(h.state().editor.doc, before);
    assert!(!h.state().editor.is_dirty() && !h.state().editor.can_undo());

    let svg = h.state().render_svg(false, true).unwrap();
    assert!(svg.contains("API gateway") && !svg.contains("NaN"));
    let png = h.state().render_png(false, true).unwrap();
    std::fs::write(shots().join("export.png"), &png).unwrap();
    std::fs::write(shots().join("export.svg"), &svg).unwrap();

    // Ada perubahan: harus nanya dulu, bukan langsung buang.
    h.state_mut().editor.select_all();
    h.state_mut().editor.delete_selection();
    h.run_steps(2);
    h.state_mut().request(&ctx, Pending::New);
    h.run_steps(2);
    assert!(h.state().session.pending.is_some());
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    assert!(h.state().session.pending.is_none() && h.state().session.path.is_some());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn recovery_restores_unsaved_work() {
    let dir = tmp("recovery");
    let mut h = harness(Doc::default());
    h.state_mut().session.recovery = Recovery::open(&dir);
    shape(&mut h, ShapeKind::Cloud, 0.0, 0.0, 100.0, 60.0);
    eframe::App::on_exit(h.state_mut());
    drop(h);
    let mut h = harness(Doc::default());
    h.state_mut().session.recovery = Recovery::open(&dir);
    h.state_mut().restore();
    h.run_steps(3);
    assert_eq!(h.state().editor.elems().len(), 1);
    assert!(h.state().editor.is_dirty());
    drop(h);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn copy_paste_keeps_connections_between_copies() {
    let mut h = harness(Doc::default());
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 100.0, 60.0);
    h.state_mut().editor.quick_clone(a, Side::Right);
    h.step();
    h.state_mut().editor.select_all();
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
    let e = h.state().editor.elems();
    assert_eq!(e.len(), 6);
    let c = e[5].connector().unwrap();
    assert_eq!((c.a.bind.unwrap().id, c.b.bind.unwrap().id), (e[3].id, e[4].id));
    let mut ids: Vec<_> = e.iter().map(|e| e.id).collect();
    ids.dedup();
    assert_eq!(ids.len(), 6);
}

#[test]
fn image_roundtrip_rotation_and_export() {
    let mut h = harness(Doc::default());
    let id = h.state_mut().add_image(&quad_png(200, 100), pos2(0.0, 0.0)).unwrap();
    h.state_mut().editor.rotate_selection(std::f32::consts::FRAC_PI_2);
    h.run_steps(3);

    // Diputar 90 derajat searah jarum jam: kuadran kiri-atas jadi biru, kanan-atas merah.
    let png = h.state().render_png(false, true).unwrap();
    let out = image::load_from_memory(&png).unwrap().to_rgba8();
    let (w, hh) = out.dimensions();
    let px = |x: f32, y: f32| out.get_pixel((w as f32 * x) as u32, (hh as f32 * y) as u32).0;
    assert_eq!(px(0.35, 0.3), [0, 0, 255, 255]);
    assert_eq!(px(0.65, 0.3), [255, 0, 0, 255]);

    // Di layar harus sama.
    h.state_mut().editor.selection.clear();
    h.run_steps(2);
    let scr = h.render().unwrap();
    let ppp = scr.width() as f32 / 1280.0;
    let at = |h: &H, p| {
        let q = at(h, p) * ppp;
        scr.get_pixel(q.x as u32, q.y as u32).0
    };
    assert_eq!(at(&h, pos2(-25.0, -50.0)), [0, 0, 255, 255]);
    assert_eq!(at(&h, pos2(25.0, -50.0)), [255, 0, 0, 255]);

    let doc = h.state().editor.doc.clone();
    assert_eq!(Doc::from_json(&doc.to_json()).unwrap(), doc);
    h.state_mut().editor.delete(&[id]);
    assert!(h.state().editor.doc.pruned().images.is_empty() && !h.state().editor.doc.images.is_empty());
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
    assert_eq!(other.state().editor.elems().len(), 1);
    assert_eq!(other.state().editor.doc.images, h.state().editor.doc.images);
}

#[test]
fn clipboard_svg_and_broken_images() {
    let mut h = harness(Doc::default());
    let img = egui::ColorImage::filled([30, 20], egui::Color32::RED);
    h.event(Event::PasteImage(std::sync::Arc::new(img)));
    h.run_steps(2);
    assert_eq!(h.state().editor.elems()[0].shape().unwrap().1.size(), vec2(30.0, 20.0));
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="30"><rect width="60" height="30"/></svg>"#;
    h.state_mut().add_image(svg, Pos2::ZERO).unwrap();
    assert_eq!(h.state().editor.elems()[1].shape().unwrap().1.size(), vec2(60.0, 30.0));
    assert!(h.state_mut().add_image(b"bukan gambar", Pos2::ZERO).is_err());
    let png = quad_png(50, 50);
    assert!(h.state_mut().add_image(&png[..80], Pos2::ZERO).is_err());
    assert_eq!(h.state().editor.elems().len(), 2);
}
