//! Perbandingan dua rancangan sistem.
use super::*;
use crate::app::{Compare, Dialog};
use crate::command::Command;
use crate::domain::sim::{Network, Role, Sim, Verdict, judge, measure};
use crate::templates;

/// Client -> API -> database, opsional dengan Redis di samping database.
fn system(cache: bool) -> Vec<Element> {
    let shape = |id: Id, kind, x: f32, y: f32, text: &str, role: Role| Element {
        sim: Some(role.defaults()),
        ..Element::new(
            id,
            Style::default(),
            text,
            Kind::Shape {
                shape: kind,
                rect: Rect::from_min_size(pos2(x, y), vec2(130.0, 70.0)),
                wrap: false,
            },
        )
    };
    let arrow = |id: Id, a: Id, b: Id| {
        let end = |id, head| End { pos: Pos2::ZERO, bind: Some(Bind::new(id, None)), head };
        Element::new(
            id,
            Style::default(),
            "",
            Kind::Connector(Connector::new(end(a, Head::None), end(b, Head::Arrow), Route::Elbow)),
        )
    };
    let mut out = vec![
        shape(1, ShapeKind::User, 0.0, 0.0, "Users", Role::Client),
        shape(2, ShapeKind::Rounded, 240.0, 0.0, "API", Role::Service),
        shape(3, ShapeKind::Cylinder, 480.0, 0.0, "PostgreSQL", Role::Database),
        arrow(4, 1, 2),
        arrow(5, 2, 3),
    ];
    if let Some(s) = &mut out[1].sim {
        s.copies = 4;
    }
    if cache {
        out.push(shape(6, ShapeKind::Rounded, 480.0, 150.0, "Redis", Role::Cache));
        out.push(arrow(7, 2, 6));
    }
    out
}

#[test]
fn adding_a_cache_shows_up_as_better() {
    let [a, b] = [false, true].map(|c| measure(&Network::read(&system(c)), 500.0));
    assert_eq!(judge(a.done, b.done, true), Verdict::Better);
    assert_eq!(judge(a.p99, b.p99, false), Verdict::Better);
    assert_eq!(judge(a.failed, b.failed, false), Verdict::Better);
    assert!(b.limit.load > a.limit.load * 1.5);
    assert_eq!(a.limit.gives, Some(3));
    // Diulang, angkanya persis sama.
    assert_eq!(a, measure(&Network::read(&system(false)), 500.0));
    assert_eq!(judge(100.0, 103.0, true), Verdict::Same);
    assert_eq!(judge(0.0, 0.02, false), Verdict::Same);
}

#[test]
fn compare_from_the_panel() {
    let mut doc = Doc::default();
    doc.pages[0].elements = system(false);
    let mut h = harness(doc);
    h.state_mut().queue.push(Command::Simulate);
    h.step();
    h.state_mut().sim.as_mut().unwrap().engine.load = 500.0;
    h.state_mut().sim.as_mut().unwrap().playing = false;
    h.run();
    h.get_by_label("Compare...").click();
    h.run();
    assert!(h.query_by_label("Save as picture...").is_none());
    h.get_by_label("Save this version as before").click();
    h.run();
    assert!(h.state().dialog.is_none());

    h.state_mut().editor.page_mut().elements = system(true);
    h.run();
    h.get_by_label("Compare...").click();
    h.run();
    assert!(h.query_by_label("Redis").is_some() && h.query_by_label("Added").is_some());
    shot(&mut h, "compare.png");

    let Some(Dialog::Compare(c)) = &h.state().dialog else { panic!() };
    let elems = h.state().report_elements(c).unwrap();
    let png = h.state().report_png(&h.ctx, &elems).unwrap();
    std::fs::write(shots().join("compare-report.png"), png).unwrap();
    let ids: std::collections::HashSet<Id> = elems.iter().map(|e| e.id).collect();
    assert_eq!(ids.len(), elems.len());

    h.get_by_label("Add as a page").click();
    h.run_steps(8);
    assert_eq!((h.state().editor.page, h.state().editor.doc.pages.len()), (1, 2));
    assert_eq!(h.state().editor.elems().len(), elems.len());
    shot(&mut h, "compare-page.png");
}

/// Dua halaman langsung bisa dibandingkan tanpa menyimpan apa-apa dulu.
#[test]
fn compare_two_pages() {
    let mut doc = Doc::default();
    doc.pages[0].elements = templates::ALL
        .iter()
        .find(|t| t.name == "Online store")
        .map(|t| (t.build)(&Style::default()))
        .unwrap();
    doc.pages.push(Page { name: "Tanpa cache".into(), elements: system(false), ..Page::default() });
    let mut h = harness(doc);
    h.state_mut().open_compare(300.0);
    h.run();
    shot(&mut h, "compare-pages.png");
    let Some(Dialog::Compare(Compare { before, .. })) = &h.state().dialog else { panic!() };
    assert_eq!(*before, Some(crate::app::Pick::Page(1)));
    assert!(h.query_by_label("Save as picture...").is_some());
    let elems = system(false);
    assert!(elems.iter().filter_map(Sim::of).count() == 3);
}
