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
fn sidebars_hide_and_show() {
    let mut h = harness(Doc::default());
    let full = h.state().editor.viewport;
    h.key_press_modifiers(Modifiers::COMMAND, Key::B);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::B);
    h.run_steps(40);
    let wide = h.state().editor.viewport;
    assert!(wide.min.x < full.min.x - 100.0 && wide.max.x > full.max.x + 150.0, "{full:?} {wide:?}");
    shot(&mut h, "sidebars-hidden.png");
    h.get_by_label("Shapes sidebar").click();
    h.get_by_label("Style sidebar").click();
    h.run_steps(40);
    assert_eq!(h.state().editor.viewport, full);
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
    let v = h.state().editor.viewport;
    let y = v.center().y;
    drag_screen(&mut h, pos2(v.min.x, y), pos2(v.min.x + 120.0, y));
    let wide = h.state().editor.viewport;
    assert!((wide.min.x - v.min.x - 120.0).abs() < 4.0, "{v:?} {wide:?}");
    drag_screen(&mut h, pos2(wide.max.x, y), pos2(wide.max.x - 100.0, y));
    let both = h.state().editor.viewport;
    assert!((both.max.x - v.max.x + 100.0).abs() < 4.0, "{v:?} {both:?}");
    // Menarik tepi nggak boleh ikut mengubah dokumen.
    assert!(!h.state().editor.is_dirty());
    shot(&mut h, "sidebars-wide.png");
}

#[test]
fn palette_search_and_drop() {
    let mut h = harness(Doc::default());
    h.get_by_label("Find a shape").click();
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
