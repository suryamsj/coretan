//! Teks jadi diagram, template, PDF, dan salin gambar.
use super::*;
use crate::command::Command;
use crate::formats::text::{self, Diagram, diagram::Spot};
use crate::templates;

fn ok(s: &str) -> Diagram {
    match text::read(s) {
        Some(Ok(p)) => p.diagram,
        Some(Err(e)) => panic!("{e}\n{s}"),
        None => panic!("nggak dikenali: {s}"),
    }
}

fn err(s: &str) -> String {
    text::read(s).expect("dikenali").err().expect("harusnya gagal")
}

fn texts(d: &Diagram) -> Vec<&str> {
    d.nodes.iter().map(|n| n.text.as_str()).collect()
}

fn pairs(d: &Diagram) -> Vec<(Spot, Spot)> {
    d.links.iter().map(|l| (l.from, l.to)).collect()
}

#[test]
fn flowchart_shapes_links_and_labels() {
    let d = ok("```mermaid\n---\ntitle: x\n---\nflowchart LR\n%% komentar\n\
        A[Satu] -->|ya| B{\"Dua; (2)\"} -- tidak --> C([Tiga<br/>baris]); C -.-> D[(DB)]\n\
        A & B ==> E((E)) & F{{F}}\nE --- G[/miring/]\nG --o my-node\nD <--> A\nclassDef x fill:#fff\nstyle A fill:#ff0000\n```");
    use ShapeKind::*;
    assert_eq!(texts(&d), ["Satu", "Dua; (2)", "Tiga\nbaris", "DB", "E", "F", "miring", "my-node"]);
    let kinds: Vec<_> = d.nodes.iter().map(|n| n.shape).collect();
    assert_eq!(kinds, [Rect, Diamond, Terminator, Cylinder, OnPage, Hexagon, Parallelogram, Rect]);
    assert_eq!(d.links.len(), 3 + 4 + 3);
    assert_eq!((d.links[0].text.as_str(), d.links[1].text.as_str()), ("ya", "tidak"));
    assert_eq!(d.links[2].dash, Dash::Dashed);
    assert!(d.links[3].width > 2.0);
    assert_eq!(d.links[7].heads, (Head::None, Head::None));
    assert_eq!(d.links[8].heads.1, Head::Dot);
    assert_eq!(d.links[9].heads, (Head::Arrow, Head::Arrow));
    assert_eq!(d.nodes[0].fill, Some([255, 0, 0]));
}

#[test]
fn compact_arrows_and_edge_names() {
    let d = ok("graph TD\nA-->B\nB-->orders\nB---x1\nA--teks-->C\nA-.titik.->C\nA==tebal==>C");
    assert_eq!(texts(&d), ["A", "B", "orders", "x1", "C"]);
    let labels: Vec<_> = d.links.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(labels, ["", "", "", "teks", "titik", "tebal"]);
}

#[test]
fn subgraphs_hold_their_shapes() {
    let d =
        ok("flowchart TD\nsubgraph one [Pertama]\nA --> B\nsubgraph two\nC\nend\nend\nX --> one\nB --> C");
    assert_eq!(d.groups.len(), 2);
    assert_eq!(d.groups[1].parent, Some(0));
    assert_eq!(pairs(&d)[1].1, Spot::Group(0));
    let elems = d.elements(&Style::default());
    let rect = |id: Id| elems.iter().find(|e| e.id == id).unwrap().shape().unwrap().1;
    let n = d.nodes.len() as Id;
    let c = texts(&d).iter().position(|t| *t == "C").unwrap() as Id + 1;
    assert!(rect(n + 1).contains_rect(rect(n + 2)) && rect(n + 2).contains_rect(rect(c)));
    assert!(rect(n + 1).contains_rect(rect(1)) && !rect(n + 1).intersects(rect(n)));
}

/// Beberapa diagram ruwet untuk dilihat mata.
#[test]
fn screenshot_messy_texts() {
    let sources = [
        "flowchart LR\nA[Lint] --> B[Build]\nB --> C[Test]\nC --> D{Ok?}\nD -->|yes| E[Deploy]\nD -->|no| A\nA --> E\nE --> F[Done]\nB --> F\nC --> C",
        "flowchart TD\nsubgraph api [Backend]\nauth[Auth] --> user[User service]\nuser --> db[(Database)]\nend\nsubgraph web [Frontend]\nhome[Home] --> login[Login]\nend\nlogin --> auth\nhome --> cdn[CDN]\nweb --> log[Logs]\napi --> log",
        "stateDiagram-v2\n[*] --> Idle\nIdle --> Running : start\nRunning --> Idle : stop\nRunning --> Paused : pause\nPaused --> Running : resume\nRunning --> [*]\nstate Paused {\n[*] --> Waiting\n}",
    ];
    for (i, s) in sources.iter().enumerate() {
        let mut doc = Doc::default();
        doc.pages[0].elements = ok(s).elements(&Style::default());
        let h = harness(doc);
        std::fs::write(shots().join(format!("text-{i}.png")), h.state().render_png(false, true).unwrap())
            .unwrap();
    }
}

#[test]
fn states_er_and_mindmap() {
    let d = ok(
        "stateDiagram-v2\n[*] --> Still\nStill --> Moving : go\nMoving --> [*]\nstate \"Long name\" as L\nL --> Still",
    );
    assert_eq!(d.nodes.len(), 5);
    assert!(texts(&d).contains(&"Long name"));
    let d = ok(
        "erDiagram\nCUSTOMER ||--o{ ORDER : places\nCUSTOMER {\nstring name PK \"the name\"\nint age\n}\nORDER }|..|| ITEM : has",
    );
    assert_eq!(d.nodes[0].text, "CUSTOMER\nname: string PK\nage: int");
    assert_eq!(d.links[0].heads, (Head::None, Head::Many));
    assert_eq!(d.links[1].heads.0, Head::Many);
    let d = ok("mindmap\n  root((Akar))\n    A\n      A1\n    B\n");
    assert_eq!(texts(&d), ["Akar", "A", "A1", "B"]);
    assert_eq!(pairs(&d)[1], (Spot::Node(1), Spot::Node(2)));
}

#[test]
fn sql_tables_keys_and_relations() {
    let d = ok(
        "-- skema\nCREATE TABLE IF NOT EXISTS `shop`.`users` (\n `id` BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,\n \
        name varchar(100) DEFAULT 'a, b; c', price DECIMAL(10,2), key VARCHAR(5),\n PRIMARY KEY (`id`), KEY idx_name (name)\n) ENGINE=InnoDB;\n\
        create table orders (id serial primary key, user_id int references users(id) on delete cascade, boss int,\n\
        CONSTRAINT fk FOREIGN KEY (boss) REFERENCES orders (id));\n\
        CREATE TABLE [dbo].[tags] ([id] INT);\nALTER TABLE ONLY public.tags ADD CONSTRAINT t FOREIGN KEY (id) REFERENCES public.users(id);",
    );
    assert_eq!(
        d.nodes[0].text,
        "users\nid: bigint PK\nname: varchar(100)\nprice: decimal(10,2)\nkey: varchar(5)"
    );
    assert_eq!(d.nodes[1].text, "orders\nid: serial PK\nuser_id: int FK\nboss: int FK");
    assert_eq!(d.nodes[2].text, "tags\nid: int FK");
    let s = Spot::Node;
    assert_eq!(pairs(&d), [(s(0), s(1)), (s(1), s(1)), (s(0), s(2))]);
}

#[test]
fn errors_name_the_line_and_plain_text_is_left_alone() {
    assert!(err("flowchart TD\nA --> B\nA --> [").contains("Line 3"));
    assert!(err("sequenceDiagram\nA->>B: hi").contains("sequenceDiagram"));
    assert!(err("mindmap\n a\n b").contains("one root"));
    assert!(err("CREATE TABLE a (id int").contains("closing"));
    assert!(err("graph TD\nend").contains("Line 2"));
    for s in [
        "",
        "halo",
        "graph paper is nice",
        "timeline kita mepet",
        "pie",
        "we create a table (big)",
        "state",
        "{",
    ] {
        if s != "pie" {
            assert!(text::read(s).is_none(), "{s:?}");
        }
    }
    // Potongan acak nggak boleh bikin panik.
    let full = "flowchart TD\nA[\"é\"] -- ñ --> B{x} & C[/y\\]:::k@{ a: b }\nsubgraph s [t]\nend";
    let sql = "CREATE TABLE a (id int primary key, constraint, b int references c(d), key, foreign key (x) references);";
    for source in [
        full,
        sql,
        "erDiagram\nA ||--o{ B : é\nC {\nint é\n}",
        "stateDiagram\nstate \"é\" as X {\n[*] --> Y : z\n}",
    ] {
        for (i, _) in source.char_indices() {
            if let Some(Ok(p)) = text::read(&source[..i]) {
                p.diagram.elements(&Style::default());
            }
        }
    }
}

#[test]
fn pasting_mermaid_makes_shapes_and_undo_removes_them() {
    let mut h = harness(Doc::default());
    h.event(Event::Paste("flowchart TD\nA --> B".into()));
    h.run_steps(4);
    assert_eq!(h.state().editor.elems().len(), 3);
    h.state_mut().queue.push(Command::Undo);
    h.run_steps(3);
    assert!(h.state().editor.elems().is_empty());
    let old = shape(&mut h, ShapeKind::Rect, -400.0, -400.0, 2000.0, 1600.0);
    h.event(Event::Paste("mindmap\n  A\n    B".into()));
    h.run_steps(4);
    let ed = &h.state().editor;
    let used = ed.get(old).unwrap().shape().unwrap().1;
    let mut rest = ed.elems().iter().filter(|e| e.id != old).filter_map(|e| e.shape());
    assert!(rest.all(|s| !s.1.intersects(used)), "menumpuk isi yang sudah ada");
    for _ in 0..2 {
        h.state_mut().queue.push(Command::Undo);
        h.run_steps(3);
    }
    h.event(Event::Paste("just a note".into()));
    h.run_steps(4);
    assert_eq!(h.state().editor.elems().len(), 1);
}

#[test]
fn text_dialog_previews_and_inserts() {
    let mut h = harness(Doc::default());
    h.get_by_label("Diagram from text").click();
    h.run_steps(4);
    h.get_by_label("Tables").click();
    h.run_steps(4);
    shot(&mut h, "text-dialog.png");
    h.get_by_label("Insert").click();
    h.run_steps(4);
    assert!(h.state().dialog.is_none());
    assert_eq!(h.state().editor.elems().len(), 3);
    shot(&mut h, "text-inserted.png");
}

#[test]
fn templates_never_replace_work() {
    let mut h = harness(Doc::default());
    h.get_by_label("Browse templates").click();
    h.run_steps(4);
    shot(&mut h, "templates.png");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Flowchart").click();
    h.run_steps(4);
    let ed = &h.state().editor;
    assert_eq!((ed.doc.pages.len(), ed.doc.pages[0].name.as_str()), (1, "Flowchart"));
    let first = ed.elems().len();
    h.state_mut().queue.push(Command::Templates);
    h.run_steps(4);
    h.get_by_label("Org chart").click();
    h.run_steps(4);
    let ed = &h.state().editor;
    assert_eq!((ed.doc.pages.len(), ed.doc.pages[1].name.as_str()), (2, "Org chart"));
    assert_eq!(ed.doc.pages[0].elements.len(), first);
}

#[test]
fn every_template_draws() {
    for (i, t) in templates::ALL.iter().enumerate() {
        let elems = (t.build)(&Style::default());
        let ids: std::collections::HashSet<Id> = elems.iter().map(|e| e.id).collect();
        assert_eq!(ids.len(), elems.len(), "{} punya id kembar", t.name);
        let mut doc = Doc::default();
        doc.pages[0].elements = elems;
        let mut h = harness(doc);
        h.state_mut().editor.fit(false);
        h.run_steps(3);
        std::fs::write(shots().join(format!("template-{i}.png")), h.state().render_png(false, true).unwrap())
            .unwrap();
    }
}

#[test]
fn pdf_has_one_page_per_drawing() {
    let mut doc = demo();
    doc.pages.push(Page { name: "Kosong".into(), elements: vec![] });
    let mut er = (templates::ALL[1].build)(&Style::default());
    er[0].text = "Nilai é → 你好".into();
    doc.pages.push(Page { name: "ER".into(), elements: er });
    let h = harness(doc);
    let pdf = h.state().render_pdf(&h.ctx).unwrap();
    std::fs::write(shots().join("export.pdf"), &pdf).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    let raw = String::from_utf8_lossy(&pdf);
    assert_eq!(raw.matches("/MediaBox").count(), 2);
    let h = harness(Doc::default());
    assert!(h.state().render_pdf(&h.ctx).is_err());
}

#[test]
fn copy_as_image_puts_a_picture_on_the_clipboard() {
    let mut h = harness(demo());
    h.state_mut().editor.selection = vec![2];
    h.state_mut().queue.push(Command::CopyImage);
    let mut found = None;
    for _ in 0..3 {
        h.step();
        for c in &h.output().platform_output.commands {
            if let egui::OutputCommand::CopyImage(i) = c {
                found = Some(i.clone());
            }
        }
    }
    let img = found.expect("gambar tersalin");
    assert!(img.resolution()[0] > 100 && img.pixels()[0] == egui::Color32::WHITE);
}
