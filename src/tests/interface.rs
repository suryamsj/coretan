//! Menu, shortcut, sidebar, dan palet.
use super::*;
use crate::command::{Command, MENUS};

#[test]
fn shortcuts_are_unique_and_map_back() {
    let all: Vec<Command> = Command::all().collect();
    for c in &all {
        if let Some(s) = c.shortcut() {
            assert_eq!(Command::from_key(s.logical_key, s.modifiers.shift), Some(*c));
        }
        assert_eq!(all.iter().filter(|o| *o == c).count(), 1, "{c:?} dobel di menu");
    }
}

#[test]
fn menu_commands_follow_the_document() {
    let mut h = harness(Doc::default());
    let ctx = h.ctx.clone();
    let on = |h: &H, c| h.state().status(&ctx, c).enabled;
    assert!(!on(&h, Command::Undo) && !on(&h, Command::Delete) && !on(&h, Command::ExportPng));
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 100.0, 60.0);
    h.state_mut().editor.selection = vec![a];
    assert!(on(&h, Command::Undo) && on(&h, Command::Delete) && on(&h, Command::ExportPng));

    // Lagi mengetik: Delete dan kawan-kawan nggak boleh menyentuh shape-nya.
    h.state_mut().editor.start_edit(a);
    assert!(on(&h, Command::Copy) && on(&h, Command::Save) && !on(&h, Command::Delete));
    h.state_mut().run(&ctx, Command::Delete);
    assert_eq!(h.state().editor.elems().len(), 1);
}

#[test]
fn every_menu_command_runs() {
    // Sisanya membuka dialog file milik sistem.
    let dialogs = [
        Command::Open,
        Command::Save,
        Command::SaveAs,
        Command::InsertImage,
        Command::ExportPng,
        Command::ExportPngTransparent,
        Command::ExportSvg,
        Command::ExportPdf,
        Command::ExportDrawio,
        Command::ExportExcalidraw,
    ];
    for c in Command::all().filter(|c| !dialogs.contains(c)) {
        let mut h = harness(demo());
        h.state_mut().editor.select_all();
        h.state_mut().queue.push(c);
        h.run_steps(3);
    }
    assert!(MENUS.len() >= 5);
}

#[test]
fn panels_float_and_hide() {
    let mut h = harness(demo());
    let slim = h.state().editor.viewport;
    // Panel gaya baru muncul kalau ada yang dipilih.
    assert!(h.query_by_label("Fill").is_none() && h.query_by_label("Find a shape or logo").is_none());
    h.state_mut().editor.selection = vec![2];
    h.run_steps(3);
    assert!(h.query_by_label("Fill").is_some());
    h.get_by_label("Shapes sidebar").click();
    h.run_steps(3);
    assert!(h.query_by_label("Find a shape or logo").is_some());
    assert!(h.state().editor.viewport.min.x > slim.min.x + 100.0);
    h.key_press_modifiers(Modifiers::COMMAND, Key::B);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::B);
    h.run_steps(3);
    let wide = h.state().editor.viewport;
    assert!(wide.min.x == slim.min.x && wide.max.x > slim.max.x + 150.0, "{slim:?} {wide:?}");
    assert!(h.query_by_label("Fill").is_none());
    shot(&mut h, "sidebars-hidden.png");
}

/// Klik di panel nggak boleh tembus ke kanvas di baliknya.
#[test]
fn panels_block_the_canvas() {
    let mut h = harness(Doc::default());
    h.state_mut().editor.tool = Tool::Shape(ShapeKind::Rect);
    h.state_mut().prefs.left = true;
    h.run_steps(3);
    let p = h.get_by_label("Find a shape or logo").rect().center() + vec2(0.0, 400.0);
    drag_screen(&mut h, p, p + vec2(30.0, 20.0));
    assert!(h.state().editor.elems().is_empty());
}

fn drag_screen(h: &mut H, a: Pos2, b: Pos2) {
    h.hover_at(a);
    h.step();
    h.drag_at(a);
    h.step();
    for i in 1..=6 {
        h.hover_at(a.lerp(b, i as f32 / 6.0));
        h.step();
    }
    h.drop_at(b);
    h.run_steps(3);
}

#[test]
fn sidebars_resize_by_dragging_their_edge() {
    let mut h = harness(demo());
    h.state_mut().prefs.left = true;
    h.state_mut().editor.selection = vec![2];
    h.run_steps(3);
    let (v, p) = (h.state().editor.viewport, h.state().prefs);
    let y = v.center().y;
    drag_screen(&mut h, pos2(v.min.x - 15.0, y), pos2(v.min.x + 88.0, y));
    assert!((h.state().prefs.left_width - p.left_width - 100.0).abs() < 4.0);
    drag_screen(&mut h, pos2(v.max.x + 15.0, y), pos2(v.max.x - 78.0, y));
    assert!((h.state().prefs.right_width - p.right_width - 90.0).abs() < 4.0);
    // Menarik tepi nggak boleh ikut mengubah dokumen atau pilihannya.
    assert_eq!(h.state().editor.selection, [2]);
    assert!(!h.state().editor.is_dirty());
    shot(&mut h, "sidebars-wide.png");
    // Ditarik sampai mentok berarti ditutup.
    let x = h.state().editor.viewport.min.x - 15.0;
    drag_screen(&mut h, pos2(x, y), pos2(70.0, y));
    assert!(!h.state().prefs.left && h.state().prefs.right);
}

#[test]
fn palette_search_and_drop() {
    let mut h = harness(Doc::default());
    h.get_by_label("Shapes sidebar").click();
    h.run_steps(3);
    h.get_by_label("Find a shape or logo").click();
    h.step();
    h.event(Event::Text("datab".into()));
    h.run_steps(2);
    assert!(h.query_by_label("Rectangle").is_none());
    let from = h.get_by_label("Database").rect().center();
    let to = h.state().editor.viewport.center();
    drag_screen(&mut h, from, to);
    assert_eq!(h.state().editor.elems()[0].shape().unwrap().0, ShapeKind::Cylinder);
}

#[test]
fn every_category_has_shapes() {
    for c in Category::ALL {
        assert!(ShapeKind::in_category(*c).count() >= 8, "{c:?}");
    }
    for k in ShapeKind::ALL {
        assert_eq!(ShapeKind::ALL.iter().filter(|o| o.label() == k.label()).count(), 1, "{k:?}");
    }
}

/// Jendela terkecil dengan semua panel terbuka masih bisa dipakai.
#[test]
fn smallest_window_still_fits() {
    let mut h = harness(demo());
    h.set_size(vec2(760.0, 480.0));
    h.state_mut().prefs.left = true;
    h.state_mut().editor.selection = vec![2];
    h.run_steps(4);
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(760.0, 480.0));
    for label in ["Select", "Keep tool after drawing", "Settings...", "Add page", "Fit page"] {
        assert!(screen.contains_rect(h.get_by_label(label).rect()), "{label}");
    }
    shot(&mut h, "small.png");
}

/// Tulisan dan tombol tetap kebaca di semua tema.
#[test]
fn every_theme_is_readable() {
    let light = |c: egui::Color32| {
        let f = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    };
    let contrast = |a, b| {
        let (a, b): (f32, f32) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    };
    for skin in Skin::ALL {
        for dark in [false, true] {
            let t = theme(skin, dark);
            for (what, a, b, least) in [
                ("text", t.text, t.panel, 7.0),
                ("text raised", t.text, t.raised, 7.0),
                ("muted", t.muted, t.panel, 4.5),
                ("muted raised", t.muted, t.raised, 4.5),
                ("accent", t.accent, t.panel, 4.5),
                ("button", t.paper, t.accent, 4.5),
                ("guide", t.guide, t.paper, 3.0),
            ] {
                assert!(contrast(a, b) >= least, "{skin:?} {dark} {what}: {}", contrast(a, b));
            }
        }
    }
}

#[test]
fn settings_apply_right_away() {
    let mut h = harness(demo());
    h.key_press_modifiers(Modifiers::COMMAND, Key::Comma);
    h.run_steps(3);
    shot(&mut h, "settings.png");
    h.get_by_label("Grape").click();
    h.run_steps(2);
    h.get_by_label("Dark").click();
    h.run_steps(2);
    let p = h.state().prefs;
    assert_eq!((p.skin, p.dark, p.follow_system), (Skin::Grape, true, false));
    assert_eq!(h.ctx.global_style().visuals.panel_fill, theme(Skin::Grape, true).panel);
    shot(&mut h, "settings-grape.png");
    // Bentuk yang lagi ada nggak ikut berubah.
    let before = h.state().editor.doc.clone();
    h.get_by_label("Drawing").click();
    h.run_steps(2);
    h.get_by_label("Clean").click();
    h.get_by_label("Regular").click();
    h.run_steps(2);
    h.get_by_label("Show grid dots").click();
    h.run_steps(2);
    shot(&mut h, "settings-drawing.png");
    let ed = &h.state().editor;
    assert_eq!((ed.style.sketch, ed.style.font), (0, Font::Sans));
    assert!(!h.state().prefs.grid && ed.doc == before);
    // Alat yang lagi dipakai nggak kereset gara-gara ganti tema.
    h.state_mut().editor.style.sketch = 2;
    h.get_by_label("Appearance").click();
    h.run_steps(2);
    h.get_by_label("Forest").click();
    h.run_steps(2);
    assert_eq!(h.state().editor.style.sketch, 2);
    h.get_by_label("Close").click();
    h.run_steps(2);
    assert!(h.state().dialog.is_none());
}

/// "Ikut sistem" mengikuti sistem, dan berhenti begitu orangnya memilih sendiri.
#[test]
fn system_mode_follows_the_system() {
    let mut h = harness(Doc::default());
    let ctx = h.ctx.clone();
    h.state_mut().set_prefs(&ctx, Prefs { follow_system: true, ..Prefs::default() });
    for (now, dark) in [(egui::Theme::Dark, true), (egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        h.input_mut().system_theme = Some(now);
        h.run_steps(3);
        assert_eq!(h.state().prefs.dark, dark);
    }
    h.state_mut().queue.push(Command::DarkMode);
    h.run_steps(3);
    assert!(!h.state().prefs.dark && !h.state().prefs.follow_system);
}

/// Pengaturan dari versi sebelumnya tetap kebaca, dan yang belum ada diisi bawaannya.
#[test]
fn older_preferences_still_load() {
    let old = r#"{"dark":true,"lang":"Indonesian","shapes_open":true,"snap":false}"#;
    let p: Prefs = serde_json::from_str(old).unwrap();
    assert!(p.dark && p.left && !p.snap && !p.follow_system && p.grid);
    assert_eq!((p.skin, p.sketch), (Skin::Blue, 1));
}

#[test]
fn themes_gallery() {
    for skin in Skin::ALL {
        for dark in [false, true] {
            let mut h = harness(demo());
            let ctx = h.ctx.clone();
            h.state_mut().set_prefs(&ctx, Prefs { skin, dark, ..Prefs::default() });
            h.state_mut().editor.fit(false);
            h.state_mut().editor.selection = vec![2];
            h.run_steps(3);
            shot(&mut h, &format!("theme-{skin:?}-{}.png", if dark { "dark" } else { "light" }));
        }
    }
}
