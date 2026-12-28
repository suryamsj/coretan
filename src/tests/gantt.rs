//! Gantt chart: tanggal, urutan, geser batang, dan bolak-balik Mermaid.
use super::*;
use crate::formats::{mermaid, text};

fn day(s: &str) -> Date {
    Date::parse(s).unwrap()
}

fn read(s: &str) -> Vec<Element> {
    text::read(s).unwrap().unwrap().elements(&Style::default())
}

fn chart(h: &H, id: Id) -> Gantt {
    h.state().editor.get(id).unwrap().gantt.clone().unwrap()
}

fn on_page(elements: Vec<Element>) -> H {
    let mut doc = Doc::default();
    doc.pages[0].elements = elements;
    let mut h = harness(doc);
    h.state_mut().editor.fit_next = true;
    h.run_steps(3);
    h
}

const SAMPLE: &str = "gantt
    title Peluncuran
    dateFormat YYYY-MM-DD
    excludes weekends
    section Desain
    Wireframe :done, a1, 2026-01-05, 5d
    Visual :active, a2, after a1, 7d
    section Bikin
    Front end :crit, b1, after a2, 10d
    Uji :b2, after b1, 2026-02-20
    Rilis :milestone, after b2 a1, 0d
";

#[test]
fn dates_match_the_calendar() {
    for (s, days) in
        [("1970-01-01", 0), ("2000-02-29", 11_016), ("2026-12-28", 20_815), ("1900-01-01", -25_567)]
    {
        assert_eq!((day(s).0, day(s).to_string().as_str()), (days, s));
    }
    // 28 Desember 2026 hari Senin.
    assert_eq!(day("2026-12-28").weekday(), 0);
    assert_eq!(day("31/12/2026"), day("2026-12-31"));
    for bad in ["2026-02-30", "2025-02-29", "2026-13-01", "besok", "2026-1", "1-1-1-1", ""] {
        assert!(Date::parse(bad).is_none(), "{bad}");
    }
    for d in (-30_000..90_000).step_by(17) {
        assert_eq!(Date::parse(&Date(d).to_string()), Some(Date(d)));
    }
}

#[test]
fn tasks_wait_for_each_other() {
    let g = read(SAMPLE)[0].gantt.clone().unwrap();
    let start: Vec<String> = g.tasks.iter().filter(|t| !t.section).map(|t| t.start.to_string()).collect();
    // Lima hari kerja sejak Senin, jadi lanjutannya Senin berikutnya.
    assert_eq!(start, ["2026-01-05", "2026-01-12", "2026-01-21", "2026-02-04", "2026-02-20"]);
    assert_eq!(g.tasks.iter().map(|t| t.days).collect::<Vec<_>>(), [0, 5, 7, 0, 10, 12, 0]);
    assert_eq!((g.tasks[1].done, g.tasks[2].done, g.tasks[4].critical), (100, 50, true));

    // Saling menunggu diputus, bukan bikin macet.
    let mut g = Gantt::sample(["A", "B", "C"], false);
    g.tasks[0].after = Some(2);
    g.settle();
    assert!(g.tasks.iter().any(|t| t.after.is_none()));
    // Angka ngawur dari file.
    g.tasks[0] = Task { days: u32::MAX, done: 255, ..Task::new("X", Date(i32::MAX), 0) };
    g.settle();
    assert!(g.span().1.0 < 200_000);
    // Nomor yang ditunggu ikut pindah.
    let mut g = Gantt::sample(["A", "B", "C"], false);
    g.swap(0, 1);
    assert_eq!((g.tasks[0].after, g.tasks[1].after, g.tasks[2].after), (Some(1), None, Some(0)));
    g.remove(1);
    assert_eq!((g.tasks[0].after, g.tasks[1].after), (None, Some(0)));
}

#[test]
fn mermaid_goes_both_ways() {
    let first = read(SAMPLE);
    let written = mermaid::write(&first).unwrap().text;
    let again = read(&written);
    assert_eq!((&again[0].gantt, &again[0].text), (&first[0].gantt, &first[0].text), "{written}");

    let err = |s: &str| text::read(s).unwrap().err().unwrap();
    assert!(err("gantt\nA :after x, 3d").contains('x'));
    assert!(err("gantt\nA :2026-99-99, 3d").contains('2'));
    assert!(err("gantt\ntitle Kosong").contains("no shapes"));
    let g = read("gantt\ndateFormat DD/MM/YYYY\nA :05/01/2026, 36h\nB :2w\nC :x, 01/02/2026, until x")[0]
        .gantt
        .clone()
        .unwrap();
    assert_eq!(
        (g.tasks[0].start, g.tasks[0].days, g.tasks[1].after, g.tasks[1].days),
        (day("2026-01-05"), 2, Some(0), 14)
    );
}

#[test]
fn bars_can_be_dragged() {
    let mut h = harness(Doc::default());
    let id = shape(&mut h, ShapeKind::Gantt, 0.0, 0.0, 720.0, 100.0);
    h.state_mut().editor.selection = vec![id];
    h.run_steps(2);
    let e = |h: &H| h.state().editor.get(id).unwrap().clone();
    // Tingginya mengikuti isinya.
    assert!(e(&h).shape().unwrap().1.contains_rect(e(&h).task_rect(2).unwrap()));
    let before = chart(&h, id);
    let w = e(&h).day_width().unwrap();
    let bar = e(&h).task_bar(0).unwrap();
    drag(&mut h, bar.right_center() - vec2(1.0, 0.0), bar.right_center() + vec2(w * 3.0, 0.0));
    assert_eq!(chart(&h, id).tasks[0].days, 8);
    assert_eq!(chart(&h, id).tasks[1].start, before.tasks[1].start.plus(3));

    // Yang digeser sendiri berhenti menunggu, dan yang menunggunya ikut.
    let (bar, w) = (e(&h).task_bar(1).unwrap(), e(&h).day_width().unwrap());
    drag(&mut h, bar.center(), bar.center() + vec2(w * 2.0, 0.0));
    let g = chart(&h, id);
    assert_eq!((g.tasks[1].after, g.tasks[1].start), (None, before.tasks[1].start.plus(5)));
    assert_eq!(g.tasks[2].start, g.end(&g.tasks[1]));

    // Klik biasa nggak mengubah apa pun, klik ganda menyunting namanya.
    let bar = e(&h).task_bar(1).unwrap().center();
    click(&mut h, bar);
    assert_eq!(chart(&h, id), g);
    let at = e(&h).task_name(0).unwrap().center();
    h.run_steps(40);
    click(&mut h, at);
    click(&mut h, at);
    h.run_steps(2);
    h.event(Event::Text("Riset".into()));
    h.run_steps(2);
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert_eq!(chart(&h, id).tasks[0].name, "Riset");
    assert_eq!(h.state().editor.find_text("riset"), [(0, id)]);
}

#[test]
fn panel_adds_tasks() {
    let mut h = on_page(read(SAMPLE));
    let id = h.state().editor.elems()[0].id;
    h.state_mut().editor.selection = vec![id];
    h.run_steps(2);
    h.get_by_label("Skip weekends").click();
    h.run_steps(2);
    assert!(!chart(&h, id).workdays);
    h.get_by_label("Skip weekends").click();
    h.run_steps(2);
    let tall = h.state().editor.get(id).unwrap().shape().unwrap().1.height();
    h.get_by_label("Add task").click();
    h.run_steps(3);
    let g = chart(&h, id);
    assert_eq!((g.tasks.len(), g.tasks[7].after), (8, Some(6)));
    assert!(h.state().editor.get(id).unwrap().shape().unwrap().1.height() > tall);
    shot(&mut h, "gantt.png");
}
