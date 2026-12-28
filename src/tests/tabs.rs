//! Pengaturan khusus diagram dan gaya umum nggak pernah tampil bareng di panel kanan.
use super::*;
use crate::command::Command;
use crate::editor::Tool;

/// `own` = sesuatu yang cuma ada di tab khususnya.
fn split(h: &mut H, tab: &str, own: &str) {
    assert!(h.query_by_label(tab).is_some(), "tab {tab} nggak ada");
    assert!(h.query_all_by_label(own).count() > 0, "{own} harusnya langsung tampil");
    assert!(h.query_by_label("Solid line").is_none(), "gaya ikut tampil di tab {tab}");
    shot(h, &format!("tab-{}.png", tab.to_lowercase()));
    h.get_by_label("Style").click();
    h.run_steps(3);
    assert_eq!(h.query_all_by_label(own).count(), 0, "{own} ikut tampil di tab gaya");
    assert!(h.query_by_label("Solid line").is_some());
    h.get_by_label(tab).click();
    h.run_steps(3);
    assert!(h.query_all_by_label(own).count() > 0);
}

fn select(h: &mut H, ids: Vec<Id>) {
    h.state_mut().editor.selection = ids;
    h.run_steps(3);
}

#[test]
fn every_kind_with_its_own_settings_gets_its_own_tab() {
    let mut h = harness(Doc::default());
    let table = shape(&mut h, ShapeKind::Card, 0.0, 0.0, 200.0, 120.0);
    let pool = shape(&mut h, ShapeKind::Pool, 0.0, 200.0, 600.0, 240.0);
    let gantt = shape(&mut h, ShapeKind::Gantt, 0.0, 500.0, 600.0, 240.0);
    let a = shape(&mut h, ShapeKind::Rect, 300.0, 0.0, 100.0, 60.0);
    let b = shape(&mut h, ShapeKind::Rect, 500.0, 0.0, 100.0, 60.0);
    let ed = &mut h.state_mut().editor;
    let line = ed.add_connector(bound(a, None, Head::None), bound(b, None, Head::Arrow));

    for (id, tab, own) in [
        (table, "Columns", "Add column"),
        (pool, "Lanes", "Add lane"),
        (gantt, "Tasks", "Add task"),
        (line, "Connector", "Elbow connector"),
    ] {
        select(&mut h, vec![id]);
        if id == line {
            // Judul panelnya bernama sama dengan tabnya.
            assert!(h.query_by_label("Solid line").is_none());
            shot(&mut h, "tab-connector.png");
            h.get_by_label("Style").click();
            h.run_steps(3);
            assert!(h.query_by_label(own).is_none() && h.query_by_label("Solid line").is_some());
            h.get_by_role_and_label(egui::accesskit::Role::Button, tab).click();
            h.run_steps(3);
            assert!(h.query_by_label(own).is_some());
        } else {
            split(&mut h, tab, own);
        }
    }

    // Beberapa sekaligus: yang menata letaknya juga terpisah dari gaya.
    select(&mut h, vec![a, b, line]);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Connector").click();
    h.run_steps(3);
    assert!(h.query_by_label("Elbow connector").is_some());
    h.get_by_label("Arrange").click();
    h.run_steps(3);
    split(&mut h, "Arrange", "Align left");

    // Auto layout.
    select(&mut h, vec![a, b]);
    h.state_mut().queue.push(Command::AutoLayout);
    h.run_steps(3);
    split(&mut h, "Layout", "Remove auto layout");

    // Shape biasa nggak punya pengaturan khusus, jadi nggak perlu tab.
    let plain = shape(&mut h, ShapeKind::Rect, 800.0, 0.0, 100.0, 60.0);
    select(&mut h, vec![plain]);
    assert!(h.query_by_label("Style").is_none() && h.query_by_label("Solid line").is_some());
}

#[test]
fn the_style_tab_stays_open_across_selections() {
    let mut h = harness(Doc::default());
    let table = shape(&mut h, ShapeKind::Card, 0.0, 0.0, 200.0, 120.0);
    let pool = shape(&mut h, ShapeKind::Pool, 0.0, 200.0, 600.0, 240.0);
    select(&mut h, vec![table]);
    h.get_by_label("Style").click();
    h.run_steps(3);
    select(&mut h, vec![pool]);
    assert!(h.query_by_label("Solid line").is_some() && h.query_by_label("Add lane").is_none());
}

#[test]
fn new_connectors_have_the_same_tabs() {
    let mut h = harness(Doc::default());
    h.state_mut().editor.tool = Tool::Arrow;
    h.run_steps(3);
    h.get_by_label("Elbow connector").click();
    h.run_steps(3);
    assert!(h.state().editor.route == Route::Elbow && h.query_by_label("Solid line").is_none());
    h.state_mut().editor.tool = Tool::Shape(ShapeKind::Rect);
    h.run_steps(3);
    assert!(h.query_by_label("Elbow connector").is_none() && h.query_by_label("Solid line").is_some());
}
