//! Tabel dengan kolom, dan konektor yang menempel ke kolomnya.
use super::*;

fn table(h: &mut H, x: f32, text: &str) -> Id {
    let id = shape(h, ShapeKind::Card, x, 0.0, 180.0, 160.0);
    let e = h.state_mut().editor.get_mut(id).unwrap();
    e.text = text.into();
    (e.style.font, e.style.font_size, e.style.sketch) = (Font::Mono, 14.0, 0);
    h.run_steps(2);
    id
}

fn row(h: &H, id: Id, i: usize) -> Pos2 {
    h.state().editor.get(id).unwrap().row_rect(i).unwrap().center()
}

#[test]
fn columns_parse_and_print() {
    for s in ["id: int PK", "user_id: int PK FK", "nama", "total: decimal(10,2)", "x: FK"] {
        assert_eq!(Column::parse(s).unwrap().to_string(), s);
    }
    assert!(Column::parse("+bayar(jumlah: int)").is_none() && Column::parse("--").is_none());
}

#[test]
fn relations_attach_to_columns_and_survive_edits() {
    let mut h = harness(Doc::default());
    let a = table(&mut h, 0.0, "users\nid: int PK\nname: varchar(100)");
    let b = table(&mut h, 400.0, "orders\nid: int PK\ntotal: decimal\nuser_id: int FK");
    h.state_mut().editor.tool = Tool::Arrow;
    let (from, to) = (row(&h, a, 0), row(&h, b, 2));
    drag(&mut h, from + vec2(60.0, 0.0), to - vec2(60.0, 0.0));
    let id = h.state().editor.elems().last().unwrap().id;
    let rows = |h: &H| [con(h, id).a, con(h, id).b].map(|e| e.bind.unwrap().row);
    assert_eq!(rows(&h), [Some(0), Some(2)]);
    let ends = |h: &H| (path(h, id)[0], *path(h, id).last().unwrap());
    let r = |h: &H, i| h.state().editor.get(i).unwrap().shape().unwrap().1;
    assert!((ends(&h).0.y - row(&h, a, 0).y).abs() < 0.1 && ends(&h).0.x >= r(&h, a).max.x);
    assert!((ends(&h).1.y - row(&h, b, 2).y).abs() < 0.1 && ends(&h).1.x <= r(&h, b).min.x);
    shot(&mut h, "table-rows.png");

    // Kolom dipindah, dihapus, dan ditambah: garisnya tetap di kolom yang benar.
    h.state_mut().editor.move_row(b, 2, 1);
    assert_eq!(rows(&h), [Some(0), Some(1)]);
    h.state_mut().editor.remove_row(b, 0);
    assert_eq!(rows(&h), [Some(0), Some(0)]);
    h.state_mut().editor.start_edit(b);
    h.state_mut().editor.editing.as_mut().unwrap().text = "orders\nbaru: int\nuser_id: bigint FK".into();
    h.state_mut().editor.finish_edit();
    assert_eq!(rows(&h), [Some(0), Some(1)]);
    h.state_mut().editor.remove_row(b, 1);
    assert_eq!(rows(&h), [Some(0), None]);
    h.run_steps(2);
    assert!(path(&h, id).iter().all(|p| p.is_finite()));
}

#[test]
fn tables_grow_to_fit_their_columns() {
    let mut h = harness(Doc::default());
    let a = table(&mut h, 0.0, "users");
    for i in 0..12 {
        h.state_mut().editor.add_row(a, &format!("kolom_yang_agak_panjang_{i}: varchar(255) FK"));
    }
    h.run_steps(2);
    let e = h.state().editor.get(a).unwrap().clone();
    let (_, r) = e.shape().unwrap();
    assert!(e.row_rect(11).unwrap().max.y <= r.max.y && r.width() > 180.0);
}

#[test]
fn rows_survive_saving_and_old_files_still_open() {
    let mut doc = demo();
    let c = doc.pages[0].elements.iter_mut().find_map(Element::connector_mut).unwrap();
    c.a.bind = c.a.bind.map(|b| b.row(Some(2)));
    assert_eq!(Doc::from_json(&doc.to_json()).unwrap(), doc);
    assert!(Doc::from_json(&demo().to_json().replace("\"coretan\": 4", "\"coretan\": 3")).is_ok());
}

#[test]
fn sidebar_edits_columns() {
    let mut h = harness(Doc::default());
    let a = table(&mut h, 0.0, "users");
    h.state_mut().editor.selection = vec![a];
    h.run_steps(2);
    h.get_by_label("Add column").click();
    h.run_steps(3);
    h.get_by_label("Column name").click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(Event::Text("e".into()));
    h.run_steps(2);
    h.event(Event::Text("mail".into()));
    h.run_steps(2);
    // Selagi mengetik belum jadi langkah undo; setelah pindah fokus jadi satu langkah.
    assert_eq!(h.state().editor.get(a).unwrap().text, "users\nemail: text");
    click(&mut h, pos2(-100.0, -200.0));
    h.run_steps(2);
    h.state_mut().editor.step_history(true);
    assert_eq!(h.state().editor.get(a).unwrap().text, "users\ncolumn: text");
    h.state_mut().editor.step_history(false);
    h.state_mut().editor.selection = vec![a];
    h.run_steps(2);
    h.get_by_label("Column options").click();
    h.run_steps(3);
    h.get_by_label("Primary key").click();
    h.run_steps(3);
    assert_eq!(h.state().editor.get(a).unwrap().text, "users\nemail: text PK");
    h.get_by_label("Add column").click();
    h.run_steps(3);
    shot(&mut h, "columns.png");
}

#[test]
fn sql_and_mermaid_relations_find_their_columns() {
    let sql = "CREATE TABLE customers (id INT PRIMARY KEY, name TEXT);
        CREATE TABLE orders (id INT PRIMARY KEY, total INT, customer_id INT REFERENCES customers(id));";
    let er = "erDiagram\n CUSTOMER ||--o{ ORDER : places\n CUSTOMER {\n int id PK\n string name\n }\n ORDER {\n int id PK\n int total\n int customer_id FK\n }";
    for text in [sql, er] {
        let p = crate::formats::text::read(text).unwrap().unwrap();
        let elems = p.elements(&Style::default());
        let c = elems.iter().find_map(Element::connector).unwrap();
        assert_eq!([c.a, c.b].map(|e| e.bind.unwrap().row), [Some(0), Some(2)], "{text}");
    }
}
